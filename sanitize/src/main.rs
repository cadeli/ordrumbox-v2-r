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
mod steps;
mod thread_time;

use std::time::Duration;
use std::{env, thread};

use play::Played;

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args[..] {
        ["fault", name] => faults::make(name),
        ["play", seconds, seed, ref paths @ ..] if !paths.is_empty() => play_all(paths, seconds, seed, |_, _| ()),
        ["time", seconds, seed, ref paths @ ..] if !paths.is_empty() => play_all(paths, seconds, seed, check_times),
        _ => {
            panic!(
                "usage: ordrumbox-sanitize fault <name> | play <seconds> <seed> <library>... | time <seconds> <seed> <library>..."
            )
        }
    }
}

/// The libraries at `paths` played in `seconds` in all, a few at a time: each takes three
/// threads. `seed` draws what is done under them; `check` is given the path of each and what it gave.
fn play_all(paths: &[&str], seconds: &str, seed: &str, check: fn(&str, Played)) {
    let seconds: u32 = seconds.parse().expect("a number of seconds");
    let seed: u64 = seed.parse().expect("a seed, a whole number");
    let workers = thread::available_parallelism().map_or(1, |count| count.get() / 3).clamp(1, 4);
    let time = Duration::from_secs(seconds.into()) / paths.len().div_ceil(workers) as u32;
    thread::scope(|scope| {
        for worker in 0..workers {
            let paths = paths.iter().skip(worker).step_by(workers);
            scope.spawn(move || paths.for_each(|path| check(path, play::play(path, time, seed))));
        }
    });
}

/// No block of the library at `path` took too long.
fn check_times(path: &str, Played { times, commands }: Played) {
    // The command given last, by the number given.
    let command_name = |count: usize| {
        count.checked_sub(1).map_or_else(|| "none".to_owned(), |at| format!("{:?}, command {count}", commands[at]))
    };
    match times.check(play::block_period(), command_name) {
        Ok(line) => println!("{path}: {line}"),
        Err(line) => panic!("{path}: {line}"),
    }
}
