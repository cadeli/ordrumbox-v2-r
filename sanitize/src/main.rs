//! Libraries played with the window's thread and the audio thread really
//! running at the same time, for a sanitizer to watch (`run.sh`).

#![feature(sanitize)]

mod faults;
/// The MIDI clock followed, which the program keeps to itself, as the queue below.
#[path = "../../crates/ordrumbox-app/src/midi_sync.rs"]
mod midi_sync;
mod play;
/// The queue of the MIDI threads and the audio callback, which the program keeps to itself.
#[path = "../../crates/ordrumbox-app/src/ring.rs"]
#[expect(dead_code, reason = "only its two ends are played with")]
mod ring;

use std::time::Duration;
use std::{env, thread};

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args[..] {
        ["fault", name] => faults::make(name),
        ["play", seconds, ref paths @ ..] if !paths.is_empty() => {
            play_all(paths, seconds.parse().expect("a number of seconds"));
        }
        _ => panic!("usage: ordrumbox-sanitize fault <name> | play <seconds> <library>..."),
    }
}

/// The libraries at `paths` played in `seconds` in all, a few at a time: each takes three threads.
fn play_all(paths: &[&str], seconds: u32) {
    let workers = thread::available_parallelism().map_or(1, |count| count.get() / 3).clamp(1, 4);
    let time = Duration::from_secs(seconds.into()) / paths.len().div_ceil(workers) as u32;
    thread::scope(|scope| {
        for worker in 0..workers {
            scope.spawn(move || paths.iter().skip(worker).step_by(workers).for_each(|path| play::play(path, time)));
        }
    });
}
