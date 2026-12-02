//! The MIDI output: the port the user chose (Edit > Preferences) through
//! `midir`. The notes the pattern plays go out on their channel and key (the
//! engine's `take_notes`), and, when asked for, the
//! MIDI clock (`take_clock`): pulses, Start, Continue and Stop.
//!
//! The audio callback writes each message with its place in the block to a
//! ring it never waits on; a thread of its own reads the ring every half
//! millisecond, holds each message until its time, and sends it, so that a
//! note lands where the block put it, not where the callback ran. The
//! messages are not delayed by the sound device's latency: a device that
//! plays late by a few milliseconds hears them a few milliseconds early.
//!
//! Closing the port (another port chosen, the app leaving) first sends the
//! note-offs still waiting and "All Notes Off" on every channel: no note is
//! left held on the instrument.

use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use midir::{MidiOutput, MidiOutputConnection};
use ordrumbox_engine::AudioSide;
use ordrumbox_engine::midi::midi_velocity;
use ordrumbox_ui::MidiPort;

/// Messages the ring holds; past them the newest are lost.
const RING: usize = 1024;
/// Marks a slot as holding a message.
const FULL: u64 = 1 << 63;
/// How often the thread looks for messages and for those due.
const POLL: Duration = Duration::from_micros(500);
/// Channels a MIDI message can be on.
const CHANNEL_COUNT: u8 = 16;
/// The status of a control change, and the controller that ends every note of a channel.
const CONTROL_CHANGE: u8 = 0xB0;
const ALL_NOTES_OFF: u8 = 123;

/// A message and when it is due, from the start of the callback that wrote it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Timed {
    micros: u32,
    bytes: [u8; 3],
    len: usize,
}

/// A single-producer, single-consumer queue of timed messages: the audio
/// callback writes, the output thread reads. No lock, no allocation.
#[derive(Debug)]
struct Ring {
    slots: [AtomicU64; RING],
    head: AtomicUsize,
    tail: AtomicUsize,
    /// Messages lost to a full ring since [`Self::take_lost`].
    lost: AtomicUsize,
}

impl Ring {
    const fn new() -> Self {
        Self {
            slots: [const { AtomicU64::new(0) }; RING],
            head: AtomicUsize::new(0),
            tail: AtomicUsize::new(0),
            lost: AtomicUsize::new(0),
        }
    }

    /// Queue `message`; false when the ring is full and it is lost (counted).
    fn push(&self, message: Timed) -> bool {
        let tail = self.tail.load(Ordering::Relaxed);
        if tail.wrapping_sub(self.head.load(Ordering::Acquire)) >= RING {
            self.lost.fetch_add(1, Ordering::Relaxed);
            return false;
        }
        let [status, first, second] = message.bytes;
        let bytes = u64::from(status) | u64::from(first) << 8 | u64::from(second) << 16 | (message.len as u64) << 24;
        self.slots[tail % RING].store(FULL | u64::from(message.micros) << 26 | bytes, Ordering::Relaxed);
        self.tail.store(tail.wrapping_add(1), Ordering::Release);
        true
    }

    fn pop(&self) -> Option<Timed> {
        let head = self.head.load(Ordering::Relaxed);
        if head == self.tail.load(Ordering::Acquire) {
            return None;
        }
        let word = self.slots[head % RING].load(Ordering::Relaxed);
        self.head.store(head.wrapping_add(1), Ordering::Release);
        Some(Timed {
            micros: ((word >> 26) & u64::from(u32::MAX)) as u32,
            bytes: [word as u8, (word >> 8) as u8, (word >> 16) as u8],
            len: ((word >> 24) & 3) as usize,
        })
    }

    /// The messages lost to a full ring since the last call.
    fn take_lost(&self) -> usize {
        self.lost.swap(0, Ordering::Relaxed)
    }
}

/// What the audio callback feeds and the output thread reads.
static MESSAGES: Ring = Ring::new();
/// A port is open: the notes go to it.
static OPEN: AtomicBool = AtomicBool::new(false);
/// The clock goes to it too.
static CLOCK: AtomicBool = AtomicBool::new(false);
/// Send the clock through the output, or not.
pub fn set_clock(on: bool) {
    CLOCK.store(on, Ordering::Relaxed);
}

/// The names of the MIDI output ports, for Edit > Preferences.
pub fn ports() -> Result<Vec<String>, String> {
    let output = MidiOutput::new("orDrumbox ports").map_err(|e| format!("MIDI out: {e}"))?;
    crate::midi::port_names(&output).map_err(|e| format!("MIDI out: {e}"))
}

/// An open MIDI output; dropping it closes the port.
pub struct Output {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    /// The send error that ended the thread (a device unplugged...), until the UI takes it.
    error: Arc<Mutex<Option<String>>>,
    pub name: String,
}

impl std::fmt::Debug for Output {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Output").field("name", &self.name).finish_non_exhaustive()
    }
}

impl Output {
    /// The error that closed the port since the last call, if any, else the
    /// messages lost to a full ring since then.
    pub fn take_error(&self) -> Option<String> {
        if let Some(error) = self.error.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).take() {
            return Some(error);
        }
        let lost = MESSAGES.take_lost();
        (lost > 0).then(|| format!("MIDI out: {lost} messages lost, too many at once"))
    }
}

impl Output {
    /// Close the port, its held notes released; what went wrong since the
    /// last [`Self::take_error`], releasing them included.
    pub fn close(mut self) -> Result<(), String> {
        self.stop_thread();
        self.take_error().map_or(Ok(()), Err)
    }

    /// Stop the thread, which releases the held notes before it ends.
    fn stop_thread(&mut self) {
        OPEN.store(false, Ordering::Relaxed);
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            // A thread that panicked has nothing left to say: its port is closed all the same.
            thread.join().ok();
        }
    }
}

impl Drop for Output {
    /// When the app leaves: the error of releasing the notes, if any, has no
    /// one left to be told to (`close` tells it).
    fn drop(&mut self) {
        self.stop_thread();
    }
}

/// Open the port `choice` names. `Ok(None)`: no port to open (none chosen,
/// or none connected); the port chosen by its name and not connected is an error.
pub fn open(choice: &MidiPort) -> Result<Option<Output>, String> {
    let output = MidiOutput::new("orDrumbox").map_err(|e| format!("MIDI out: {e}"))?;
    let ports = output.ports();
    let port = match choice {
        MidiPort::Off => return Ok(None),
        MidiPort::First => ports.first(),
        MidiPort::Named(wanted) => ports.iter().find(|p| output.port_name(p).is_ok_and(|name| name == *wanted)),
    };
    let Some(port) = port else {
        return match choice {
            MidiPort::Named(wanted) => Err(format!("MIDI output: \"{wanted}\" not found")),
            _ => Ok(None),
        };
    };
    let name = output.port_name(port).map_err(|e| format!("MIDI out: {e}"))?;
    let connection = output.connect(port, "orDrumbox out").map_err(|e| format!("MIDI out {name}: {e}"))?;
    // What the engine queued while no port was open is not for this one.
    // Emptied before the thread starts: the ring has one reader at a time.
    while MESSAGES.pop().is_some() {}
    let (stop, error) = (Arc::new(AtomicBool::new(false)), Arc::new(Mutex::new(None)));
    let thread = {
        let (stop, error) = (stop.clone(), error.clone());
        std::thread::Builder::new()
            .name("midi-out".into())
            .spawn(move || run(connection, &stop, &error))
            .map_err(|e| format!("MIDI out {name}: {e}"))?
    };
    OPEN.store(true, Ordering::Relaxed);
    Ok(Some(Output { stop, thread: Some(thread), error, name }))
}

/// The thread: messages from the ring, each sent when its time comes; when
/// stopped, the held notes released.
fn run(mut connection: MidiOutputConnection, stop: &AtomicBool, error: &Mutex<Option<String>>) {
    let result = send_until_stopped(&mut connection, stop).and_then(|waiting| {
        let queued = std::iter::from_fn(|| MESSAGES.pop());
        release(&waiting, queued).iter().try_for_each(|bytes| connection.send(bytes))
    });
    if let Err(e) = result {
        *error.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(format!("MIDI out: {e}"));
        OPEN.store(false, Ordering::Relaxed);
    }
}

/// The messages that release the notes held when the port closes: the
/// note-offs of `waiting` and of `queued` (what the ring still holds), then
/// "All Notes Off" on every channel.
fn release(waiting: &[(Instant, Timed)], queued: impl Iterator<Item = Timed>) -> Vec<[u8; 3]> {
    let note_offs = waiting.iter().map(|(_, message)| *message).chain(queued).filter(|m| m.bytes[0] & 0xF0 == 0x80);
    let all_off = (0..CHANNEL_COUNT).map(|channel| [CONTROL_CHANGE | channel, ALL_NOTES_OFF, 0]);
    note_offs.map(|m| m.bytes).chain(all_off).collect()
}

/// Send each message of the ring when its time comes, until `stop`; the
/// messages not yet due then.
fn send_until_stopped(
    connection: &mut MidiOutputConnection,
    stop: &AtomicBool,
) -> Result<Vec<(Instant, Timed)>, midir::SendError> {
    let mut waiting: Vec<(Instant, Timed)> = Vec::with_capacity(RING);
    while !stop.load(Ordering::Relaxed) {
        let now = Instant::now();
        while let Some(message) = MESSAGES.pop() {
            waiting.push((now + Duration::from_micros(u64::from(message.micros)), message));
        }
        // Stable: two messages due together go out in the order they were written.
        waiting.sort_by_key(|(due, _)| *due);
        let due = waiting.partition_point(|(due, _)| *due <= now);
        for (_, message) in waiting.drain(..due) {
            connection.send(&message.bytes[..message.len])?;
        }
        std::thread::sleep(POLL);
    }
    Ok(waiting)
}

/// The MIDI the block `audio` just rendered sent (audio callback): its notes,
/// and the clock when it is sent, `offset` frames after the start of the
/// callback, at `rate` frames a second. What no port is open for is dropped.
pub fn send_block(audio: &mut AudioSide, offset: usize, rate: u32) {
    let (open, clock) = (OPEN.load(Ordering::Relaxed), CLOCK.load(Ordering::Relaxed));
    let micros = |timing: u32| {
        let frames = offset as u64 + u64::from(timing);
        u32::try_from(frames * 1_000_000 / u64::from(rate.max(1))).unwrap_or(u32::MAX)
    };
    audio.take_notes(|note| {
        if !open {
            return;
        }
        // The engine sends no note-on that rounds to 0, which would be a note off.
        let (status, velocity) = match note.velocity {
            Some(velocity) => (0x90, midi_velocity(velocity).unwrap_or(1)),
            None => (0x80, 0),
        };
        let bytes = [status | (note.channel & 0x0F), note.key & 0x7F, velocity];
        // A message lost to a full ring is counted there, and told by `Output::take_error`.
        MESSAGES.push(Timed { micros: micros(note.timing), bytes, len: 3 });
    });
    audio.take_clock(|event| {
        if open && clock {
            let (bytes, len) = event.message.bytes();
            MESSAGES.push(Timed { micros: micros(event.timing), bytes, len });
        }
    });
    audio.set_clock_out(open && clock);
}

#[cfg(test)]
mod tests {
    use ordrumbox_engine::ClockMessage;

    use super::*;

    #[test]
    fn closing_sends_the_note_offs_waiting_then_all_notes_off_on_every_channel() {
        let now = Instant::now();
        let on = Timed { micros: 0, bytes: [0x92, 60, 100], len: 3 };
        let off = Timed { micros: 0, bytes: [0x82, 60, 0], len: 3 };
        let pulse = Timed { micros: 0, bytes: [0xF8, 0, 0], len: 1 };
        let queued_off = Timed { micros: 0, bytes: [0x89, 36, 0], len: 3 };
        let sent = release(&[(now, on), (now, off), (now, pulse)], [on, queued_off].into_iter());
        assert_eq!(&sent[..2], [[0x82, 60, 0], [0x89, 36, 0]], "the note-offs only");
        let all_off: Vec<[u8; 3]> = (0..16).map(|channel| [0xB0 | channel, 123, 0]).collect();
        assert_eq!(&sent[2..], all_off);
    }

    #[test]
    fn the_ring_gives_messages_back_in_order_with_their_time_and_refuses_past_its_size() {
        let ring = Ring::new();
        assert_eq!(ring.pop(), None);
        let note = Timed { micros: 12_345, bytes: [0x99, 36, 100], len: 3 };
        let pulse = Timed { micros: 0, bytes: [0xF8, 0, 0], len: 1 };
        assert!(ring.push(note) && ring.push(pulse));
        assert_eq!(ring.pop(), Some(note));
        assert_eq!(ring.pop(), Some(pulse));
        for _ in 0..RING {
            assert!(ring.push(note));
        }
        assert!(!ring.push(note), "full");
        assert_eq!((ring.take_lost(), ring.take_lost()), (1, 0), "counted once");
        assert!(ring.pop().is_some());
        assert!(ring.push(pulse), "room again");
    }

    #[test]
    fn a_timing_message_keeps_its_length_through_the_ring() {
        let ring = Ring::new();
        let (bytes, len) = ClockMessage::Position(300).bytes();
        assert!(ring.push(Timed { micros: u32::MAX, bytes, len }));
        let back = ring.pop().unwrap();
        assert_eq!((back.micros, back.len), (u32::MAX, 3));
        assert_eq!(ClockMessage::parse(&back.bytes[..back.len]), Some(ClockMessage::Position(300)));
    }
}
