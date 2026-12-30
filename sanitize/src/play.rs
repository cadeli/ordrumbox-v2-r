//! A library played: the window's part on one thread, the audio callback's on
//! another, and a machine whose MIDI clock is followed on a third.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};
use std::{fs, thread};

use ordrumbox_core::song::DEFAULT_BPM;
use ordrumbox_engine::{AudioSide, ClockMessage, HostTransport};
use ordrumbox_ui::{Command, LibrarySource, Scale, Session, handed_output};

use crate::block_times::BlockTimes;
use crate::midi_sync::Clock;
use crate::ring::Ring;
use crate::steps::{Step, Steps};
use crate::thread_time;

const RATE: u32 = 48_000;
/// Frames per audio callback: short, for the two threads to meet often.
const BLOCK: usize = 128;
/// The GM drum channel.
const DRUMS: u8 = 9;
/// Pulses of the machine from its start to its stop, and the time between two (250 BPM).
const PULSES: u8 = 12;
const PULSE_PAUSE: Duration = Duration::from_millis(10);
/// The pauses of the two threads: not multiples, so that they meet everywhere.
const AUDIO_PAUSE: Duration = Duration::from_micros(300);
const WINDOW_PAUSE: Duration = Duration::from_micros(400);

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

/// What playing a library gave.
pub struct Played {
    pub times: BlockTimes,
    /// The commands given, in order.
    pub commands: Vec<Command>,
}

/// The library at `path` played for `time`, under the steps `seed` draws for it.
pub fn play(path: &str, time: Duration, seed: u64) -> Played {
    let (start, sides) = handed_output(RATE);
    let text = fs::read_to_string(path).unwrap_or_else(|error| panic!("{path}: {error}"));
    let mut session = Session::load(start, LibrarySource::Text(text));
    let mut audio = sides.try_recv().expect("the sound started");
    audio.set_clock_out(true);
    let shared = Shared::default();
    let (rendered, commands, sent_count) = thread::scope(|scope| {
        let callbacks = scope.spawn(|| render(&mut audio, &shared));
        scope.spawn(|| run_machine(&shared));
        let mut window = Window { path, session: &mut session, shared: &shared, commands: Vec::new(), sent_count: 0 };
        window.drive(Steps::new(seed, path), time);
        let (commands, sent_count) = (std::mem::take(&mut window.commands), window.sent_count);
        drop(window);
        (callbacks.join().expect("the audio thread ends"), commands, sent_count)
    });
    let Rendered { block_count, followed_count, peak, is_finite, times } = rendered;
    println!(
        "{path}: {block_count} blocks ({followed_count} on a clock), {} commands, {sent_count} MIDI messages, peak {peak:.2}",
        commands.len()
    );
    assert!(
        followed_count > 0 && followed_count < block_count,
        "{path}: too short a run to follow a clock and let it go"
    );
    assert!(sent_count > 0, "{path}: nothing was sent");
    assert!(is_finite, "{path}: a sample is not a finite number");
    assert!(peak > 0.01 && peak <= 1.0, "{path}: silent, or over full scale: {peak}");
    Played { times, commands }
}

/// The window's thread. Its end, a panic included, ends the others; a panic tells the last commands.
struct Window<'a> {
    path: &'a str,
    session: &'a mut Session,
    shared: &'a Shared,
    commands: Vec<Command>,
    sent_count: usize,
}

impl Window<'_> {
    /// `steps` done for `time`.
    fn drive(&mut self, steps: Steps, time: Duration) {
        let begun = Instant::now();
        for step in steps {
            if begun.elapsed() >= time {
                break;
            }
            self.take(step);
            for update in 0..step.update_count {
                self.session.update();
                self.shared.keys.push(36 + update as u64 % 12);
                self.sent_count += std::iter::from_fn(|| self.shared.sent.pop()).count();
                thread::sleep(WINDOW_PAUSE);
            }
        }
    }

    fn take(&mut self, step: Step) {
        self.commands.push(step.command);
        self.shared.command_count.store(self.commands.len(), Ordering::Relaxed);
        if let Some(at) = step.surface {
            self.touch_surface(at);
        }
        self.session.run(step.command);
        if step.toggles_clock {
            let clock = &self.shared.clock;
            clock.set_following(!clock.is_following());
        }
    }

    /// JAM's surface held at `at`: the filter and the echo of the whole mix.
    fn touch_surface(&mut self, at: (i32, i32)) {
        self.session.run(Command::Stage);
        assert!(self.session.surface_press((1500, 1000, Scale::ONE), at), "the surface is at {at:?}");
        self.session.update();
        self.session.run(Command::Grid);
    }
}

impl Drop for Window<'_> {
    fn drop(&mut self) {
        self.shared.is_over.store(true, Ordering::Relaxed);
        if thread::panicking() {
            let count = self.commands.len();
            let last = &self.commands[count.saturating_sub(10)..];
            eprintln!("{}: after {count} commands, the last {last:?}", self.path);
        }
    }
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
