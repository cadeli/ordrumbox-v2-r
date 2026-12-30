//! The MIDI notes an engine sends: those of the events it plays, each ended
//! once it has lasted. Every one is timed in engine clock frames;
//! [`NoteSender::take`] gives them to the audio callback block by block.

use crate::midi::{BlockNote, MidiNote, NOTE_COUNT, NoteOut, midi_velocity};
use crate::pass::Event;

/// MIDI notes (on and off) one block can send; more are not sent. A block
/// would need hundreds of notes on one frame range to fill it.
pub const NOTES_OUT_CAPACITY: usize = 1024;

/// A MIDI note sent and not ended yet.
#[derive(Debug, Clone, Copy)]
struct Held {
    note: MidiNote,
    /// When it started and when it ends, in clock frames.
    on: u64,
    off: u64,
}

/// The notes waiting to be taken, and those still sounding.
#[derive(Debug)]
pub(super) struct NoteSender {
    /// Notes sent and not taken yet.
    queue: Vec<NoteOut>,
    /// The note each key sounds, by key.
    held: Vec<Option<Held>>,
}

impl NoteSender {
    /// A sender with nothing to send, its memories sized before the stream starts.
    pub(super) fn new() -> Self {
        Self { queue: Vec::with_capacity(NOTES_OUT_CAPACITY), held: vec![None; NOTE_COUNT] }
    }

    /// Queue `note`, unless [`NOTES_OUT_CAPACITY`] are waiting already.
    fn push(&mut self, note: NoteOut) {
        if self.queue.len() < self.queue.capacity() {
            self.queue.push(note);
        }
    }

    /// Send `event`'s MIDI note at clock frame `now`, ended its `note_frames`
    /// later; a note still sounding is ended first. One too quiet to be a MIDI
    /// note is not sent, nor a second one on the same channel, key and frame.
    pub(super) fn send(&mut self, event: &Event, now: u64) {
        let Some(note) = event.note else { return };
        let velocity = event.velocity.clamp(0.0, 1.0);
        if midi_velocity(velocity).is_none() {
            return;
        }
        let Some(index) = note.index() else { return };
        match self.held[index] {
            Some(Held { on, .. }) if on == now => return,
            Some(Held { off, .. }) => self.push(NoteOut { clock: off.min(now), note, velocity: None }),
            None => {}
        }
        self.held[index] = Some(Held { note, on: now, off: now + event.note_frames });
        self.push(NoteOut { clock: now, note, velocity: Some(velocity) });
    }

    /// End the notes due before clock frame `until`, each when it is due.
    pub(super) fn end_due(&mut self, until: u64) {
        self.end(|off| (off < until).then_some(off));
    }

    /// End every note at clock frame `now`.
    pub(super) fn end_all(&mut self, now: u64) {
        self.end(|_| Some(now));
    }

    /// End the notes `end_of` gives an end, from when they are due.
    fn end(&mut self, end_of: impl Fn(u64) -> Option<u64>) {
        for index in 0..self.held.len() {
            let Some(Held { note, off, .. }) = self.held[index] else { continue };
            if let Some(clock) = end_of(off) {
                self.held[index] = None;
                self.push(NoteOut { clock, note, velocity: None });
            }
        }
    }

    /// Give the notes sent since the last call to `send`, in time order (a
    /// note-off before a note-on on the same frame), timed from clock frame
    /// `block_start` up to `block_frames` frames.
    pub(super) fn take(&mut self, block_start: u64, block_frames: usize, mut send: impl FnMut(BlockNote)) {
        self.queue.sort_unstable_by_key(|n| (n.clock, n.velocity.is_some()));
        let last = u32::try_from(block_frames.saturating_sub(1)).unwrap_or(u32::MAX);
        for note in self.queue.drain(..) {
            let frame = u32::try_from(note.clock.saturating_sub(block_start)).unwrap_or(u32::MAX).min(last);
            send(BlockNote { frame, note: note.note, velocity: note.velocity });
        }
    }
}
