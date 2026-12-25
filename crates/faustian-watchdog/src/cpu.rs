//! CPU time of the calling thread, to tell a thread that worked from one that was kept off the CPU.

use std::time::Duration;

/// CPU time the calling thread has used so far, or `None` where the platform gives none.
///
/// Linux and macOS: `clock_gettime(CLOCK_THREAD_CPUTIME_ID)` (nanosecond resolution).
/// Windows: `GetThreadTimes` (kernel + user, 100 ns units, but the kernel adds time in scheduler
/// ticks of about 15.6 ms, so a turn shorter than a tick may read as 0).
#[cfg(unix)]
pub fn thread_cpu_time() -> Option<Duration> {
    let mut ts = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: `ts` is a valid out pointer for the call.
    let rc = unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut ts) };
    (rc == 0).then(|| Duration::new(ts.tv_sec as u64, ts.tv_nsec as u32))
}

#[cfg(windows)]
pub fn thread_cpu_time() -> Option<Duration> {
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::Threading::{GetCurrentThread, GetThreadTimes};
    let zero = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    let (mut create, mut exit, mut kernel, mut user) = (zero, zero, zero, zero);
    // SAFETY: all four out pointers are valid; the pseudo handle needs no closing.
    let ok = unsafe {
        GetThreadTimes(
            GetCurrentThread(),
            &mut create,
            &mut exit,
            &mut kernel,
            &mut user,
        )
    };
    let ticks = |f: FILETIME| ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64;
    (ok != 0).then(|| Duration::from_nanos((ticks(kernel) + ticks(user)) * 100))
}

#[cfg(not(any(unix, windows)))]
pub fn thread_cpu_time() -> Option<Duration> {
    None
}
