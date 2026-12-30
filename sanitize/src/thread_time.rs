//! The processor time of the calling thread: unlike a clock on the wall, it
//! leaves out the time another program had the processor.

use std::ffi::{c_int, c_long};
use std::time::Duration;

#[cfg(not(all(any(target_os = "macos", target_os = "linux"), target_pointer_width = "64")))]
compile_error!("the C declarations below are those of 64-bit macOS and Linux");

/// `CLOCK_THREAD_CPUTIME_ID` of `<time.h>`.
const THREAD_CLOCK: c_int = if cfg!(target_os = "macos") { 16 } else { 3 };

/// `struct timespec` of `<time.h>`.
#[repr(C)]
struct TimeSpec {
    seconds: i64,
    nanoseconds: c_long,
}

unsafe extern "C" {
    fn clock_gettime(clock: c_int, time: *mut TimeSpec) -> c_int;
}

/// The processor time the calling thread has used since it started.
pub fn now() -> Duration {
    let mut time = TimeSpec { seconds: 0, nanoseconds: 0 };
    // SAFETY: `time` is a `struct timespec` of these systems, written by the call and not kept.
    let status = unsafe { clock_gettime(THREAD_CLOCK, &raw mut time) };
    assert_eq!(status, 0, "the thread's clock is read");
    Duration::new(time.seconds as u64, time.nanoseconds as u32)
}
