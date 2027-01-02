//! The MIDI input: the port the user chose (Edit > Preferences) through
//! `midir`. A note on plays the pattern's tracks (the engine's key map) and, when recording, is written to the pattern. The
//! notes cross two ways: a ring the audio callback empties without locking
//! or allocating, and a channel the UI thread reads between frames. A
//! control change goes to the UI thread (the knobs, `Session::midi_control`),
//! as do the notes of the pads bound to a control ([`BoundPads`]), which play
//! no track; the clock goes to `midi_sync` when it is followed.

use ordrumbox_core::midi_bytes::{CONTROL_CHANGE, DATA_MASK, NOTE_OFF, NOTE_ON, channel_of, kind_of};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::Sender;

use midir::{MidiIO, MidiInput, MidiInputConnection};
use ordrumbox_engine::{ClockMessage, MidiNote, NOTE_WORDS, NoteSet};
use ordrumbox_system::Waker;
use ordrumbox_ui::MidiPort;

use crate::midi_sync::{Clock, ClockRun};
use crate::ring::Ring;

/// A note on: its channel, key and velocity (0–1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NoteOn {
    pub channel: u8,
    pub key: u8,
    pub velocity: f32,
}

/// What the MIDI thread tells the UI thread.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Event {
    Note(NoteOn),
    /// A note on the pattern channel: the pattern (from 0) it chooses.
    Pattern(usize),
    /// A control change: the value (0–127) of a controller on a channel.
    Control {
        channel: u8,
        controller: u8,
        value: u8,
    },
    /// A pad bound to a control hit at `velocity` (1–127), or let go (0).
    Pad {
        note: MidiNote,
        velocity: u8,
    },
    /// The machine whose clock is followed started or stopped.
    Clock(ClockRun),
}

/// The notes of the pads bound to a control, which the UI thread writes and
/// the MIDI thread reads.
#[derive(Debug, Default)]
pub struct BoundPads([AtomicU64; NOTE_WORDS]);

impl BoundPads {
    /// The pads bound are now `notes`.
    pub fn set(&self, notes: &NoteSet) {
        for (shared, word) in self.0.iter().zip(notes.words()) {
            shared.store(*word, Ordering::Relaxed);
        }
    }

    fn contains(&self, note: MidiNote) -> bool {
        NoteSet::place(note).is_some_and(|(word, bit)| self.0[word].load(Ordering::Relaxed) & bit != 0)
    }
}

/// Notes the ring holds; past them the oldest wait and the newest are lost.
const RING: usize = 256;

/// The notes on the MIDI thread writes and the audio callback reads, through
/// a [`Ring`]. Without a sound output to read them, it takes no note: nothing
/// would play it, and the notes kept would all play at once when one starts.
#[derive(Debug, Default)]
pub struct Notes {
    ring: Ring<RING>,
    /// The sound outputs running (more than one while one replaces another).
    reader_count: AtomicUsize,
}

impl Notes {
    /// Queue `note`; false when no sound output reads the ring, or when it
    /// is full and the note is lost (counted).
    pub fn push(&self, note: NoteOn) -> bool {
        if self.reader_count.load(Ordering::Acquire) == 0 {
            return false;
        }
        // 0–127 and 0–15 fit their fields; the velocity is rounded to 7 bits.
        let velocity = (note.velocity.clamp(0.0, 1.0) * 127.0).round() as u64;
        self.ring.push(u64::from(note.channel & 15) << 16 | u64::from(note.key & 127) << 8 | velocity)
    }

    /// The oldest note queued.
    pub fn pop(&self) -> Option<NoteOn> {
        let word = self.ring.pop()?;
        Some(NoteOn {
            channel: ((word >> 16) & 15) as u8,
            key: ((word >> 8) & 127) as u8,
            velocity: (word & 127) as f32 / 127.0,
        })
    }

    /// A sound output starts reading the notes (UI thread, as it is built).
    pub fn add_reader(&self) {
        self.reader_count.fetch_add(1, Ordering::AcqRel);
    }

    /// A sound output stops reading the notes (as it is dropped).
    pub fn remove_reader(&self) {
        // Err when already 0: a removal without its addition, which changes nothing.
        self.reader_count.try_update(Ordering::AcqRel, Ordering::Acquire, |count| count.checked_sub(1)).ok();
    }

    /// Forget the notes queued (audio callback, before its first block):
    /// they were played while no output read them, or for another one.
    pub fn clear(&self) {
        self.ring.clear();
    }

    /// The notes lost to a full ring since the last call.
    pub fn take_lost(&self) -> usize {
        self.ring.take_lost()
    }
}

/// The note on a MIDI message is, if it is one (a note on at velocity 0 is a note off).
pub fn note_on(message: &[u8]) -> Option<NoteOn> {
    let [status, key, velocity, ..] = *message else { return None };
    (kind_of(status) == NOTE_ON && velocity > 0 && key <= DATA_MASK).then(|| NoteOn {
        channel: channel_of(status),
        key,
        velocity: f32::from(velocity.min(127)) / 127.0,
    })
}

/// The control change a MIDI message is, if it is one (the controllers from
/// 120 up are channel modes, not knobs).
pub fn control(message: &[u8]) -> Option<Event> {
    let [status, controller, value, ..] = *message else { return None };
    (kind_of(status) == CONTROL_CHANGE && controller < 120).then(|| Event::Control {
        channel: channel_of(status),
        controller,
        value: value.min(127),
    })
}

/// The pad a note message is of, and how hard it was hit (0: let go).
fn pad(message: &[u8]) -> Option<(MidiNote, u8)> {
    let [status, key, velocity, ..] = *message else { return None };
    let velocity = match kind_of(status) {
        NOTE_ON => velocity.min(DATA_MASK),
        NOTE_OFF => 0,
        _ => return None,
    };
    (key <= DATA_MASK).then_some((MidiNote { channel: channel_of(status), key }, velocity))
}

/// The name the program's MIDI clients give the system, inputs and outputs.
pub(crate) const CLIENT_NAME: &str = "orDrumbox";

/// The names of the MIDI input ports, for Edit > Preferences.
pub fn ports() -> Result<Vec<String>, String> {
    let input = MidiInput::new(CLIENT_NAME).map_err(|e| format!("MIDI in: {e}"))?;
    port_names(&input).map_err(|e| format!("MIDI in: {e}"))
}

/// The names of the ports of `midi` (an input or an output); a name that
/// cannot be read fails the list, since a port is chosen by its name.
pub(crate) fn port_names(midi: &impl MidiIO) -> Result<Vec<String>, midir::PortInfoError> {
    midi.ports().iter().map(|port| midi.port_name(port)).collect()
}

/// The port of `midi` (an input or an output) that `choice` names, and its
/// name. `None`: none chosen, or none connected; the port chosen by its name
/// and not connected is an error.
pub(crate) fn chosen_port<M: MidiIO>(midi: &M, choice: &MidiPort) -> Result<Option<(M::Port, String)>, String> {
    let port = match choice {
        MidiPort::Off => None,
        MidiPort::First => midi.ports().into_iter().next(),
        MidiPort::Named(wanted) => {
            let port = midi.ports().into_iter().find(|p| midi.port_name(p).is_ok_and(|name| name == *wanted));
            Some(port.ok_or_else(|| format!("\"{wanted}\" not found"))?)
        }
    };
    let Some(port) = port else { return Ok(None) };
    let name = midi.port_name(&port).map_err(|e| e.to_string())?;
    Ok(Some((port, name)))
}

/// An open MIDI input; dropping it closes the port.
pub struct Input {
    _connection: MidiInputConnection<()>,
    /// Where its notes go: told here when some are lost.
    notes: Arc<Notes>,
    pub(crate) name: String,
}

impl Input {
    /// The notes lost to a full ring since the last call, if any.
    pub fn take_error(&self) -> Option<String> {
        let lost = self.notes.take_lost();
        (lost > 0).then(|| format!("MIDI in: {lost} notes lost, too many at once"))
    }
}

impl std::fmt::Debug for Input {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Input").field("name", &self.name).finish_non_exhaustive()
    }
}

/// Where an open input sends what it reads: its notes to the sound output
/// and to `ui` (then woken by `waker`), its timing messages to the clock.
#[derive(Debug, Clone)]
pub struct Routes {
    pub(crate) notes: Arc<Notes>,
    pub(crate) clock: Arc<Clock>,
    pub(crate) pads: Arc<BoundPads>,
    pub(crate) ui: Sender<Event>,
    pub(crate) waker: Waker,
}

impl Routes {
    /// What `message` tells the UI thread, its note given to the sound output
    /// when it plays a track and its timing to the clock.
    fn event(&self, message: &[u8]) -> Option<Event> {
        if let Some(timing) = ClockMessage::parse(message) {
            return self.clock.input(timing).map(Event::Clock);
        }
        if let Some((note, velocity)) = pad(message).filter(|(note, _)| self.pads.contains(*note)) {
            return Some(Event::Pad { note, velocity });
        }
        let Some(note) = note_on(message) else { return control(message) };
        if let Some(pattern) = ordrumbox_engine::pattern_key(note.channel, note.key) {
            return Some(Event::Pattern(pattern));
        }
        // A note lost to a full ring is counted there, and told by
        // `take_error`; without a sound output, it is only recorded.
        self.notes.push(note);
        Some(Event::Note(note))
    }
}

/// Open the port `choice` names, its notes going to `routes.notes` and to
/// the UI, with its control changes and the starts and stops of the clock
/// followed. `Ok(None)`: no port to open (none chosen, or none connected);
/// the port chosen by its name and not connected is an error.
pub fn open(choice: &MidiPort, routes: Routes) -> Result<Option<Input>, String> {
    let input = MidiInput::new(CLIENT_NAME).map_err(|e| format!("MIDI in: {e}"))?;
    let Some((port, name)) = chosen_port(&input, choice).map_err(|e| format!("MIDI in: {e}"))? else {
        return Ok(None);
    };
    let notes = routes.notes.clone();
    let connection = input
        .connect(
            &port,
            "orDrumbox in",
            move |_, message, ()| {
                // The UI thread is gone when the app quits: nobody to tell.
                if let Some(event) = routes.event(message)
                    && routes.ui.send(event).is_ok()
                {
                    routes.waker.wake();
                }
            },
            (),
        )
        .map_err(|e| format!("MIDI {name}: {e}"))?;
    Ok(Some(Input { _connection: connection, notes, name }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_note_on_with_a_velocity_is_a_note() {
        assert_eq!(note_on(&[0x99, 36, 127]), Some(NoteOn { channel: 9, key: 36, velocity: 1.0 }));
        assert_eq!(note_on(&[0x90, 60, 0]), None, "a note off in disguise");
        assert_eq!(note_on(&[0x80, 60, 64]), None);
        assert_eq!(note_on(&[0xB0, 1, 64]), None);
        assert_eq!(note_on(&[0x90, 60]), None);
    }

    #[test]
    fn a_control_change_is_a_knob_unless_it_is_a_channel_mode() {
        assert_eq!(control(&[0xB2, 21, 99]), Some(Event::Control { channel: 2, controller: 21, value: 99 }));
        assert_eq!(control(&[0xB0, 120, 0]), None, "all sound off");
        assert_eq!(control(&[0x90, 21, 99]), None);
        assert_eq!(control(&[0xB0, 7]), None);
    }

    #[test]
    fn a_pad_bound_to_a_control_plays_no_track_and_says_when_it_is_let_go() {
        let (ui, _events) = std::sync::mpsc::channel();
        let routes =
            Routes { notes: Arc::default(), clock: Arc::default(), pads: Arc::default(), ui, waker: Waker::new(|| {}) };
        routes.notes.add_reader();
        let (on, off, off_as_on) = ([0x99, 36, 100], [0x89, 36, 64], [0x99, 36, 0]);
        let played = NoteOn { channel: 9, key: 36, velocity: 100.0 / 127.0 };
        assert_eq!(routes.event(&on), Some(Event::Note(played)));
        assert_eq!(routes.event(&off), None, "a track's notes have no end");
        assert!(routes.notes.pop().is_some());

        let note = MidiNote { channel: 9, key: 36 };
        let mut bound = NoteSet::default();
        bound.insert(note);
        routes.pads.set(&bound);
        assert_eq!(routes.event(&on), Some(Event::Pad { note, velocity: 100 }));
        for let_go in [off, off_as_on] {
            assert_eq!(routes.event(&let_go), Some(Event::Pad { note, velocity: 0 }));
        }
        assert_eq!(routes.notes.pop(), None, "nothing for the sound output");
        assert!(matches!(routes.event(&[0x99, 38, 100]), Some(Event::Note(_))), "the other keys play");
        routes.pads.set(&NoteSet::default());
        assert!(matches!(routes.event(&on), Some(Event::Note(_))), "let go, it plays its track again");
    }

    #[test]
    fn without_a_sound_output_the_ring_takes_no_note() {
        let ring = Notes::default();
        let note = NoteOn { channel: 9, key: 36, velocity: 1.0 };
        assert!(!ring.push(note), "no output reads it");
        assert_eq!((ring.pop(), ring.take_lost()), (None, 0), "neither kept nor counted as lost");
        ring.add_reader();
        assert!(ring.push(note));
        ring.clear();
        assert_eq!(ring.pop(), None, "a new output forgets what came before it");
        ring.remove_reader();
        ring.remove_reader();
        assert!(!ring.push(note));
        ring.add_reader();
        assert!(ring.push(note), "a removal too many leaves the count at 0");
    }

    #[test]
    fn the_notes_come_back_in_order_and_are_refused_past_the_ring() {
        let ring = Notes::default();
        ring.add_reader();
        assert_eq!(ring.pop(), None);
        for n in 0..RING {
            assert!(ring.push(NoteOn { channel: 9, key: (n % 128) as u8, velocity: 0.5 }));
        }
        assert!(!ring.push(NoteOn { channel: 0, key: 1, velocity: 1.0 }), "full");
        assert_eq!((ring.take_lost(), ring.take_lost()), (1, 0), "counted once");
        let first = ring.pop().unwrap();
        assert_eq!((first.channel, first.key), (9, 0));
        assert!((first.velocity - 0.5).abs() < 0.01);
        assert!(ring.push(NoteOn { channel: 0, key: 1, velocity: 1.0 }), "room again");
        assert_eq!((1..RING).filter_map(|_| ring.pop()).count(), RING - 1);
        assert_eq!(ring.pop().map(|n| n.key), Some(1));
    }
}
