//! The MIDI output: the port the user chose (Edit > Preferences) through
//! `midir`. The notes the pattern plays go out on their channel and key (the
//! engine's `take_notes`), and, when asked for, the
//! MIDI clock (`take_clock`): pulses, Start, Continue and Stop.
//!
//! The audio callback writes each message with its place in the block to a
//! ring it never waits on; a thread of its own reads the ring every half
//! millisecond, holds each message until its time, and sends it, so that a
//! note lands where the block put it, not where the callback ran. Its time
//! counts from when the thread reads it: a block's messages read in two
//! turns of the thread drift apart by up to [`POLL`]. The
//! messages are not delayed by the sound device's latency: a device that
//! plays late by a few milliseconds hears them a few milliseconds early.
//!
//! Closing the port (another port chosen, the app leaving) first sends the
//! note-offs still waiting and "All Notes Off" on every channel: no note is
//! left held on the instrument. The same is sent, the port kept open, when the
//! sound output that played them goes ([`Queue::release`]); a machine that
//! takes the clock is stopped too.

use ordrumbox_core::midi_bytes::{CHANNEL_MASK, CONTROL_CHANGE, DATA_MASK, NOTE_OFF, NOTE_ON, kind_of, status};
use std::fmt::Display;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use midir::MidiOutput;
use ordrumbox_engine::midi::{MidiNote, midi_velocity};
use ordrumbox_engine::{AudioSide, ClockMessage};
use ordrumbox_ui::MidiPort;

use crate::midi::CLIENT_NAME;
use crate::ring::Ring;

/// Messages the ring holds; past them the newest are lost.
const RING: usize = 1024;
/// How often the thread looks for messages and for those due.
const POLL: Duration = Duration::from_micros(500);
/// The controller that ends every note of a channel.
const ALL_NOTES_OFF: u8 = 123;

/// A message and when it is due, from the start of the callback that wrote
/// it (counted from when the thread reads it: up to [`POLL`] late).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Timed {
    micros: u32,
    bytes: [u8; 3],
    len: usize,
}

impl Timed {
    /// The message as one word of the ring: its bytes, its length, its time.
    fn to_word(self) -> u64 {
        let [status, first, second] = self.bytes;
        let bytes = u64::from(status) | u64::from(first) << 8 | u64::from(second) << 16 | (self.len as u64 & 3) << 24;
        u64::from(self.micros) << 26 | bytes
    }

    fn from_word(word: u64) -> Self {
        Self {
            micros: ((word >> 26) & u64::from(u32::MAX)) as u32,
            bytes: [word as u8, (word >> 8) as u8, (word >> 16) as u8],
            len: ((word >> 24) & 3) as usize,
        }
    }
}

/// What the audio callback and the output thread share: the messages the
/// callback writes, through a [`Ring`] the thread reads, and whether a port
/// is open and takes the clock.
#[derive(Debug, Default)]
pub struct Queue {
    messages: Ring<RING>,
    /// A port is open: the notes go to it.
    is_open: AtomicBool,
    /// The clock goes to it too.
    sends_clock: AtomicBool,
    /// What is playing on the instrument is to end ([`Self::release`]).
    is_released: AtomicBool,
}

impl Queue {
    /// Send the clock through the output, or not.
    pub fn set_clock(&self, on: bool) {
        self.sends_clock.store(on, Ordering::Relaxed);
    }

    /// End what the output plays: the sound output that sent it is gone, and
    /// sends no note-off or Stop any more.
    pub fn release(&self) {
        self.is_released.store(true, Ordering::Relaxed);
    }

    /// Queue `message` (audio callback); false when the ring is full and it is lost (counted).
    fn push(&self, message: Timed) -> bool {
        self.messages.push(message.to_word())
    }

    /// The oldest message queued (output thread).
    fn pop(&self) -> Option<Timed> {
        self.messages.pop().map(Timed::from_word)
    }
}

/// The names of the MIDI output ports, for Edit > Preferences.
pub fn ports() -> Result<Vec<String>, String> {
    let output = MidiOutput::new(CLIENT_NAME).map_err(|e| format!("MIDI out: {e}"))?;
    crate::midi::port_names(&output).map_err(|e| format!("MIDI out: {e}"))
}

/// An open MIDI output; dropping it closes the port.
pub struct Output {
    /// What the audio callback sends through it.
    queue: Arc<Queue>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    /// The send error that ended the thread (a device unplugged...), until the UI takes it.
    error: Arc<Mutex<Option<String>>>,
    name: String,
}

impl std::fmt::Debug for Output {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Output").field("name", &self.name).finish_non_exhaustive()
    }
}

impl Output {
    /// The port's name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The error that closed the port since the last call, if any, else the
    /// messages lost to a full ring since then.
    pub fn take_error(&self) -> Option<String> {
        if let Some(error) = self.error.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).take() {
            return Some(error);
        }
        let lost = self.queue.messages.take_lost();
        (lost > 0).then(|| format!("MIDI out: {lost} messages lost, too many at once"))
    }

    /// Close the port, its held notes released; what went wrong since the
    /// last [`Self::take_error`], releasing them included.
    pub fn close(mut self) -> Result<(), String> {
        self.stop_thread();
        self.take_error().map_or(Ok(()), Err)
    }

    /// Stop the thread, which releases the held notes before it ends.
    fn stop_thread(&mut self) {
        self.queue.is_open.store(false, Ordering::Relaxed);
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

/// Open the port `choice` names, which sends what the audio callback
/// writes to `queue`. `Ok(None)`: no port to open (none chosen, or none
/// connected); the port chosen by its name and not connected is an error.
pub fn open(choice: &MidiPort, queue: Arc<Queue>) -> Result<Option<Output>, String> {
    let output = MidiOutput::new(CLIENT_NAME).map_err(|e| format!("MIDI out: {e}"))?;
    let ports = output.ports();
    let port = match choice {
        MidiPort::Off => return Ok(None),
        MidiPort::First => ports.first(),
        MidiPort::Named(wanted) => ports.iter().find(|p| output.port_name(p).is_ok_and(|name| name == *wanted)),
    };
    let Some(port) = port else {
        return match choice {
            MidiPort::Named(wanted) => Err(format!("MIDI out: \"{wanted}\" not found")),
            _ => Ok(None),
        };
    };
    let name = output.port_name(port).map_err(|e| format!("MIDI out: {e}"))?;
    let mut connection = output.connect(port, "orDrumbox out").map_err(|e| format!("MIDI out {name}: {e}"))?;
    start(name, queue, move |bytes| connection.send(bytes)).map(Some)
}

/// The output `name`, which sends what `queue` receives from now on through `send`.
fn start<E: Display>(
    name: String,
    queue: Arc<Queue>,
    send: impl FnMut(&[u8]) -> Result<(), E> + Send + 'static,
) -> Result<Output, String> {
    // What the engine queued, or asked to release, while no port was open is not for this one.
    // Emptied before the thread starts: the ring has one reader at a time.
    queue.messages.clear();
    queue.is_released.store(false, Ordering::Relaxed);
    // Open before the thread starts: it closes the queue when it cannot send.
    queue.is_open.store(true, Ordering::Relaxed);
    let (stop, error) = (Arc::new(AtomicBool::new(false)), Arc::new(Mutex::new(None)));
    let thread = {
        let (queue, stop, error) = (queue.clone(), stop.clone(), error.clone());
        std::thread::Builder::new().name("midi-out".into()).spawn(move || run(send, &queue, &stop, &error))
    };
    let thread = thread.map_err(|e| {
        queue.is_open.store(false, Ordering::Relaxed);
        format!("MIDI out {name}: {e}")
    })?;
    Ok(Output { queue, stop, thread: Some(thread), error, name })
}

/// The thread: messages from the ring, each sent when its time comes; when
/// stopped, the held notes released.
fn run<E: Display>(
    mut send: impl FnMut(&[u8]) -> Result<(), E>,
    queue: &Queue,
    stop: &AtomicBool,
    error: &Mutex<Option<String>>,
) {
    let result = send_until_stopped(&mut send, queue, stop).and_then(|waiting| release_all(&waiting, queue, &mut send));
    if let Err(e) = result {
        *error.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(format!("MIDI out: {e}"));
        queue.is_open.store(false, Ordering::Relaxed);
    }
}

/// Send what ends all that plays through the output ([`release`]), what
/// `queue` holds taken out of it; the Stop of the clock too when it is sent.
fn release_all<E>(
    waiting: &[(Instant, Timed)],
    queue: &Queue,
    mut send: impl FnMut(&[u8]) -> Result<(), E>,
) -> Result<(), E> {
    let queued = std::iter::from_fn(|| queue.pop());
    release(waiting, queued).iter().try_for_each(|bytes| send(bytes))?;
    if queue.sends_clock.load(Ordering::Relaxed) {
        let (bytes, len) = ClockMessage::Stop.bytes();
        send(&bytes[..len])?;
    }
    Ok(())
}

/// The messages that release the notes held: the
/// note-offs of `waiting` and of `queued` (what the ring still holds), then
/// "All Notes Off" on every channel.
fn release(waiting: &[(Instant, Timed)], queued: impl Iterator<Item = Timed>) -> Vec<[u8; 3]> {
    let note_offs =
        waiting.iter().map(|(_, message)| *message).chain(queued).filter(|m| kind_of(m.bytes[0]) == NOTE_OFF);
    let all_off = (0..=CHANNEL_MASK).map(|channel| [status(CONTROL_CHANGE, channel), ALL_NOTES_OFF, 0]);
    note_offs.map(|m| m.bytes).chain(all_off).collect()
}

/// Send each message of the ring when its time comes, until `stop`; the
/// messages not yet due then.
fn send_until_stopped<E>(
    mut send: impl FnMut(&[u8]) -> Result<(), E>,
    queue: &Queue,
    stop: &AtomicBool,
) -> Result<Vec<(Instant, Timed)>, E> {
    let mut waiting: Vec<(Instant, Timed)> = Vec::with_capacity(RING);
    while !stop.load(Ordering::Relaxed) {
        if queue.is_released.swap(false, Ordering::Relaxed) {
            release_all(&waiting, queue, &mut send)?;
            waiting.clear();
        }
        let now = Instant::now();
        while let Some(message) = queue.pop() {
            waiting.push((now + Duration::from_micros(u64::from(message.micros)), message));
        }
        // Stable: two messages due together go out in the order they were written.
        waiting.sort_by_key(|(due, _)| *due);
        let due = waiting.partition_point(|(due, _)| *due <= now);
        for (_, message) in waiting.drain(..due) {
            send(&message.bytes[..message.len])?;
        }
        std::thread::sleep(POLL);
    }
    Ok(waiting)
}

/// The MIDI the block `audio` just rendered sent to `queue` (audio
/// callback): its notes, and the clock when it is sent, `offset` frames after
/// the start of the callback, at `rate` frames a second. What no port is open
/// for is dropped.
pub fn send_block(audio: &mut AudioSide, queue: &Queue, offset: usize, rate: u32) {
    let (open, clock) = (queue.is_open.load(Ordering::Relaxed), queue.sends_clock.load(Ordering::Relaxed));
    let micros = |frame: u32| {
        let frames = offset as u64 + u64::from(frame);
        u32::try_from(frames * 1_000_000 / u64::from(rate.max(1))).unwrap_or(u32::MAX)
    };
    audio.take_notes(|note| {
        if !open {
            return;
        }
        // The engine sends no note-on that rounds to 0, which would be a note off.
        let (kind, velocity) = match note.velocity {
            Some(velocity) => (NOTE_ON, midi_velocity(velocity).unwrap_or(1)),
            None => (NOTE_OFF, 0),
        };
        let MidiNote { channel, key } = note.note;
        let bytes = [status(kind, channel), key & DATA_MASK, velocity];
        // A message lost to a full ring is counted there, and told by `Output::take_error`.
        queue.push(Timed { micros: micros(note.frame), bytes, len: 3 });
    });
    audio.take_clock(|event| {
        if open && clock {
            let (bytes, len) = event.message.bytes();
            queue.push(Timed { micros: micros(event.frame), bytes, len });
        }
    });
    audio.set_clock_out(open && clock);
}

#[cfg(test)]
mod tests {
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

    /// `is_done` within a second.
    fn soon(is_done: impl Fn() -> bool) -> bool {
        (0..1000).any(|_| {
            std::thread::sleep(Duration::from_millis(1));
            is_done()
        })
    }

    #[test]
    fn an_output_that_cannot_send_closes_its_queue_and_says_why() {
        let queue = Arc::new(Queue::default());
        let output = start("a port".into(), queue.clone(), |_: &[u8]| Err("unplugged")).unwrap();
        assert!(queue.is_open.load(Ordering::Relaxed), "open from the start");
        queue.release();
        assert!(soon(|| !queue.is_open.load(Ordering::Relaxed)), "closed by its thread, and for good");
        assert_eq!(output.close(), Err("MIDI out: unplugged".to_owned()));
    }

    #[test]
    fn an_output_sends_what_comes_once_it_is_open_and_nothing_from_before() {
        let queue = Arc::new(Queue::default());
        let on = |key| Timed { micros: 0, bytes: [0x99, key, 100], len: 3 };
        assert!(queue.push(on(36)));
        queue.release();
        let sent = Arc::new(Mutex::new(Vec::new()));
        let kept = sent.clone();
        let send = move |bytes: &[u8]| -> Result<(), String> {
            kept.lock().unwrap().push(bytes.to_vec());
            Ok(())
        };
        let output = start("a port".into(), queue.clone(), send).unwrap();
        assert!(queue.push(on(38)));
        assert!(soon(|| !sent.lock().unwrap().is_empty()));
        assert_eq!(sent.lock().unwrap()[..], [vec![0x99, 38, 100]]);
        assert_eq!(output.close(), Ok(()));
        assert_eq!(sent.lock().unwrap().len(), 17, "then the notes held are released");
        assert!(!queue.is_open.load(Ordering::Relaxed));
    }

    #[test]
    fn a_release_ends_the_notes_and_stops_the_machine_that_takes_the_clock() {
        let queue = Queue::default();
        let sent = || {
            assert!(queue.push(Timed { micros: 0, bytes: [0x89, 36, 0], len: 3 }));
            let mut sent: Vec<Vec<u8>> = Vec::new();
            release_all(&[], &queue, |bytes| -> Result<(), ()> {
                sent.push(bytes.to_vec());
                Ok(())
            })
            .unwrap();
            assert_eq!(queue.pop(), None, "nothing is left to play");
            sent
        };
        let without_clock = sent();
        assert_eq!((without_clock.len(), &without_clock[0][..]), (17, &[0x89, 36, 0][..]));
        queue.set_clock(true);
        assert_eq!(sent().last().map(Vec::as_slice), Some(&[0xFC][..]), "Stop");
    }

    #[test]
    fn the_queue_gives_messages_back_in_order_with_their_time_and_refuses_past_its_ring() {
        let ring = Queue::default();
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
        assert_eq!((ring.messages.take_lost(), ring.messages.take_lost()), (1, 0), "counted once");
        assert!(ring.pop().is_some());
        assert!(ring.push(pulse), "room again");
    }

    #[test]
    fn a_timing_message_keeps_its_length_through_the_ring() {
        let ring = Queue::default();
        let (bytes, len) = ClockMessage::Position(300).bytes();
        assert!(ring.push(Timed { micros: u32::MAX, bytes, len }));
        let back = ring.pop().unwrap();
        assert_eq!((back.micros, back.len), (u32::MAX, 3));
        assert_eq!(ClockMessage::parse(&back.bytes[..back.len]), Some(ClockMessage::Position(300)));
    }
}
