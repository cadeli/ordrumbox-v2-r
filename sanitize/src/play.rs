//! A library played: the window's part on one thread, the audio callback's on
//! another, and a machine whose MIDI clock is followed on a third.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};
use std::{fs, thread};

use ordrumbox_core::Trigger;
use ordrumbox_core::song::DEFAULT_BPM;
use ordrumbox_engine::{AudioSide, ClockMessage, HostTransport};
use ordrumbox_ui::{Command, LibrarySource, Scale, Session, handed_output};

use crate::block_times::BlockTimes;
use crate::midi_sync::Clock;
use crate::ring::Ring;
use crate::thread_time;

const RATE: u32 = 48_000;
/// Frames per audio callback: short, for the two threads to meet often.
const BLOCK: usize = 128;
/// The GM drum channel.
const DRUMS: u8 = 9;
/// Commands given before the MIDI clock is followed, or let go.
const COMMANDS_PER_CLOCK: usize = 5;
/// Pulses of the machine from its start to its stop, and the time between two (250 BPM).
const PULSES: u8 = 12;
const PULSE_PAUSE: Duration = Duration::from_millis(10);
/// Window updates after each command.
const UPDATES: u8 = 60;
/// The pauses of the two threads: not multiples, so that they meet everywhere.
const AUDIO_PAUSE: Duration = Duration::from_micros(300);
const WINDOW_PAUSE: Duration = Duration::from_micros(400);

/// What is done under the music, over and over.
const COMMANDS: [Command; 15] = [
    Command::PlayPattern,
    Command::NextPattern,
    Command::NextKit,
    Command::Mute,
    Command::TempoUp,
    Command::Perform(Trigger::Fill),
    Command::PerformAuto,
    Command::ClearPattern,
    Command::Undo,
    Command::Panic,
    Command::Metronome,
    Command::PlaySong,
    Command::PlaySong,
    Command::PlayPattern,
    Command::NextPattern,
];

/// What the two threads share beside the engine's own link.
#[derive(Default)]
struct Shared {
    is_over: AtomicBool,
    /// Keys played on a MIDI input.
    keys: Ring<256>,
    /// Messages for a MIDI output.
    sent: Ring<256>,
    clock: Clock,
    /// Commands given.
    command_count: AtomicUsize,
}

/// What the audio thread rendered.
struct Rendered {
    block_count: usize,
    /// Those that followed a clock running.
    followed_count: usize,
    peak: f32,
    is_finite: bool,
    times: BlockTimes,
}

/// How long a block lasts.
pub fn block_period() -> Duration {
    Duration::from_secs_f64(BLOCK as f64 / f64::from(RATE))
}

/// The command given at `count` (from 1), by name.
pub fn command_name(count: usize) -> String {
    count.checked_sub(1).map_or_else(|| "none".to_owned(), |at| format!("{:?}", COMMANDS[at % COMMANDS.len()]))
}

/// The library at `path` played for `time`.
pub fn play(path: &str, time: Duration) -> BlockTimes {
    let (start, sides) = handed_output(RATE);
    let text = fs::read_to_string(path).unwrap_or_else(|error| panic!("{path}: {error}"));
    let mut session = Session::load(start, LibrarySource::Text(text));
    let mut audio = sides.try_recv().expect("the sound started");
    audio.set_clock_out(true);
    let shared = Shared::default();
    let (rendered, command_count, sent_count) = thread::scope(|scope| {
        let callbacks = scope.spawn(|| render(&mut audio, &shared));
        scope.spawn(|| run_machine(&shared));
        let (command_count, sent_count) = drive(&mut session, &shared, time);
        shared.is_over.store(true, Ordering::Relaxed);
        (callbacks.join().expect("the audio thread ends"), command_count, sent_count)
    });
    let Rendered { block_count, followed_count, peak, is_finite, times } = rendered;
    println!(
        "{path}: {block_count} blocks ({followed_count} on a clock), {command_count} commands, {sent_count} MIDI messages, peak {peak:.2}"
    );
    assert!(followed_count > 0 && followed_count < block_count, "{path}: no clock was followed, or let go");
    assert!(command_count >= COMMANDS.len(), "{path}: too short a run for every command");
    assert!(sent_count > 0, "{path}: nothing was sent");
    assert!(is_finite, "{path}: a sample is not a finite number");
    assert!(peak > 0.01 && peak <= 1.0, "{path}: silent, or over full scale: {peak}");
    times
}

/// The window's thread, for `time`: the commands given and the MIDI messages received.
fn drive(session: &mut Session, shared: &Shared, time: Duration) -> (usize, usize) {
    let begun = Instant::now();
    let (mut command_count, mut sent_count) = (0, 0);
    for command in COMMANDS.into_iter().cycle() {
        if begun.elapsed() >= time {
            break;
        }
        if matches!(command, Command::Panic) {
            touch_surface(session);
        }
        command_count += 1;
        shared.command_count.store(command_count, Ordering::Relaxed);
        session.run(command);
        if command_count % COMMANDS_PER_CLOCK == 0 {
            shared.clock.set_following(!shared.clock.is_following());
        }
        for update in 0..UPDATES {
            session.update();
            shared.keys.push(u64::from(36 + update % 12));
            sent_count += std::iter::from_fn(|| shared.sent.pop()).count();
            thread::sleep(WINDOW_PAUSE);
        }
    }
    (command_count, sent_count)
}

/// JAM's surface pressed: the filter and the echo of the whole mix.
fn touch_surface(session: &mut Session) {
    session.run(Command::Stage);
    assert!(session.surface_press((1500, 1000, Scale::ONE), (1200, 800)), "the surface is there");
    session.update();
    session.run(Command::Grid);
}

/// The machine whose clock is followed, until the window's thread is over: it starts and stops over and over.
fn run_machine(shared: &Shared) {
    while !shared.is_over.load(Ordering::Relaxed) {
        shared.clock.input(ClockMessage::Start);
        for _ in 0..PULSES {
            thread::sleep(PULSE_PAUSE);
            shared.clock.input(ClockMessage::Pulse);
        }
        shared.clock.input(ClockMessage::Stop);
        thread::sleep(PULSE_PAUSE);
    }
}

/// The audio thread, until the window's is over.
fn render(audio: &mut AudioSide, shared: &Shared) -> Rendered {
    let (mut left, mut right) = ([0.0; BLOCK], [0.0; BLOCK]);
    let mut rendered =
        Rendered { block_count: 0, followed_count: 0, peak: 0.0, is_finite: true, times: BlockTimes::default() };
    let mut followed = HostTransport { playing: false, bpm: DEFAULT_BPM, beat: 0.0 };
    while !shared.is_over.load(Ordering::Relaxed) {
        let begun = thread_time::now();
        let is_followed = callback(audio, shared, &mut left, &mut right, &mut followed);
        rendered.times.push(thread_time::now() - begun, shared.command_count.load(Ordering::Relaxed));
        rendered.followed_count += usize::from(is_followed && followed.playing);
        // `max` below ignores a NaN.
        rendered.is_finite &= left.iter().chain(&right).all(|v| v.is_finite());
        rendered.peak = left.iter().chain(&right).fold(rendered.peak, |peak, v| peak.max(v.abs()));
        rendered.block_count += 1;
        thread::sleep(AUDIO_PAUSE);
    }
    rendered
}

/// What the program's audio callback does (`ordrumbox-app/src/audio.rs`):
/// RealtimeSanitizer reports what may wait or allocate in it. `followed` is the
/// transport followed, gone on with; true when the block follows it.
#[sanitize(realtime = "nonblocking")]
#[inline(never)]
fn callback(
    audio: &mut AudioSide,
    shared: &Shared,
    left: &mut [f32],
    right: &mut [f32],
    followed: &mut HostTransport,
) -> bool {
    while let Some(key) = shared.keys.pop() {
        audio.trigger(DRUMS, key as u8, 0.8, 0);
    }
    let is_following = shared.clock.is_following();
    if is_following {
        *followed = shared.clock.transport(0.0).unwrap_or(*followed);
        audio.render_synced(left, right, *followed);
        *followed = followed.after(left.len() as f64 / f64::from(RATE));
    } else {
        audio.render(left, right);
    }
    audio.take_notes(|_| {
        shared.sent.push(1);
    });
    audio.take_clock(|_| {
        shared.sent.push(2);
    });
    is_following
}
