//! Libraries played with the window's thread and the audio thread really
//! running at the same time, for a sanitizer to watch, or for each
//! block to be timed (`run.sh`).

#![feature(sanitize)]

mod block_times;
mod faults;
/// The MIDI clock followed, which the program keeps to itself, as the queue below.
#[path = "../../crates/ordrumbox-app/src/midi_sync.rs"]
mod midi_sync;
mod play;
/// The queue of the MIDI threads and the audio callback, which the program keeps to itself.
#[path = "../../crates/ordrumbox-app/src/ring.rs"]
#[expect(dead_code, reason = "only its two ends are played with")]
mod ring;
mod thread_time;

use std::time::Duration;
use std::{env, thread};

use block_times::BlockTimes;

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args[..] {
        ["fault", name] => faults::make(name),
        ["play", seconds, ref paths @ ..] if !paths.is_empty() => play_all(paths, seconds, |_, _| ()),
        ["time", seconds, ref paths @ ..] if !paths.is_empty() => play_all(paths, seconds, check_times),
        _ => {
            panic!("usage: ordrumbox-sanitize fault <name> | play <seconds> <library>... | time <seconds> <library>...")
        }
    }
}

/// The libraries at `paths` played in `seconds` in all, a few at a time: each takes three
/// threads. `check` is given the path and the block times of each.
fn play_all(paths: &[&str], seconds: &str, check: fn(&str, BlockTimes)) {
    let seconds: u32 = seconds.parse().expect("a number of seconds");
    let workers = thread::available_parallelism().map_or(1, |count| count.get() / 3).clamp(1, 4);
    let time = Duration::from_secs(seconds.into()) / paths.len().div_ceil(workers) as u32;
    thread::scope(|scope| {
        for worker in 0..workers {
            let paths = paths.iter().skip(worker).step_by(workers);
            scope.spawn(move || paths.for_each(|path| check(path, play::play(path, time))));
        }
    });
}

/// No block of the library at `path` took too long.
fn check_times(path: &str, times: BlockTimes) {
    match times.check(play::block_period(), play::command_name) {
        Ok(line) => println!("{path}: {line}"),
        Err(line) => panic!("{path}: {line}"),
    }
}
