//! Faults made on purpose, which show that each check works.

use std::cell::UnsafeCell;
use std::sync::Mutex;
use std::thread;

use crate::block_times::BlockTimes;
use crate::play::{self, Played};
use crate::{check_times, thread_time};

/// A count two threads write without a lock.
struct Racy(UnsafeCell<u64>);

// SAFETY: none, this is the fault.
unsafe impl Sync for Racy {}

/// Make the fault `name`.
pub fn make(name: &str) {
    match name {
        "race" => race(),
        "allocation" => allocation(),
        "lock" => {
            let mutex = Mutex::new(0);
            // On macOS a lock allocates the first time it is taken: here, not where it is checked.
            drop(mutex.lock());
            lock(&mutex);
        }
        "late" => late(),
        _ => panic!("unknown fault: {name} (race allocation lock late)"),
    }
}

fn race() {
    let count = Racy(UnsafeCell::new(0));
    let count = &count;
    thread::scope(|scope| {
        for _ in 0..2 {
            // SAFETY: none, this is the fault.
            scope.spawn(move || (0..10_000).for_each(|_| unsafe { *count.0.get() += 1 }));
        }
    });
}

#[sanitize(realtime = "nonblocking")]
#[inline(never)]
fn allocation() {
    drop(std::hint::black_box(vec![1_u8; 99]));
}

#[sanitize(realtime = "nonblocking")]
#[inline(never)]
fn lock(mutex: &Mutex<u8>) {
    *mutex.lock().unwrap() += 1;
}

/// A block that takes longer than it lasts.
fn late() {
    let begun = thread_time::now();
    while thread_time::now() - begun <= play::block_period() {
        std::hint::spin_loop();
    }
    let mut times = BlockTimes::default();
    times.push(thread_time::now() - begun, 0);
    check_times("late", Played { times, commands: Vec::new() });
}
