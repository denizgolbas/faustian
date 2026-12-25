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

/// Context switches of the calling thread so far.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Switches {
    /// The thread gave up the CPU itself: it blocked (sleep, I/O, a lock, a socket).
    pub voluntary: u64,
    /// The scheduler took the CPU away from a thread that was still runnable.
    pub involuntary: u64,
}

/// Context switch counts of the calling thread, where the platform gives them cheaply: Linux only
/// (`getrusage(RUSAGE_THREAD)`). macOS and Windows return `None`.
#[cfg(target_os = "linux")]
pub fn thread_switches() -> Option<Switches> {
    // SAFETY: an all-zero rusage is a valid value, and `ru` is a valid out pointer.
    let mut ru: libc::rusage = unsafe { std::mem::zeroed() };
    let rc = unsafe { libc::getrusage(libc::RUSAGE_THREAD, &mut ru) };
    (rc == 0).then_some(Switches {
        voluntary: ru.ru_nvcsw as u64,
        involuntary: ru.ru_nivcsw as u64,
    })
}

#[cfg(not(target_os = "linux"))]
pub fn thread_switches() -> Option<Switches> {
    None
}

/// Time the calling thread has spent waiting in the run queue (runnable, but another thread had the
/// CPU), from `/proc/thread-self/schedstat` (field 2, nanoseconds). Linux only, and only where the
/// kernel keeps scheduler statistics; `None` elsewhere. Together with CPU time it gives the time the
/// thread spent *not runnable*: wall − cpu − run delay is the time it slept, waited or blocked.
#[cfg(target_os = "linux")]
pub fn thread_run_delay() -> Option<Duration> {
    use std::os::unix::fs::FileExt;
    thread_local! {
        // `/proc/thread-self` is resolved when the file is opened, so one descriptor per thread
        // keeps reading that thread's numbers. Re-reading it is one `pread`, not an open.
        static SCHEDSTAT: Option<std::fs::File> = std::fs::File::open("/proc/thread-self/schedstat").ok();
    }
    SCHEDSTAT.with(|f| {
        let mut buf = [0u8; 128];
        let n = f.as_ref()?.read_at(&mut buf, 0).ok()?;
        parse_run_delay(std::str::from_utf8(&buf[..n]).ok()?)
    })
}

#[cfg(not(target_os = "linux"))]
pub fn thread_run_delay() -> Option<Duration> {
    None
}

/// Field 2 of a schedstat line (`run_ns run_delay_ns timeslices`).
pub fn parse_run_delay(line: &str) -> Option<Duration> {
    let ns: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
    Some(Duration::from_nanos(ns))
}

/// How coarse [`thread_cpu_time`] is: a CPU reading can be this much lower than the work done.
/// Windows adds thread CPU time in scheduler ticks of 15.625 ms; Linux and macOS are exact.
pub fn cpu_resolution() -> Duration {
    if cfg!(windows) {
        Duration::from_micros(15_625)
    } else {
        Duration::ZERO
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schedstat_line_is_parsed() {
        assert_eq!(
            parse_run_delay("123 4567 8\n"),
            Some(Duration::from_nanos(4567))
        );
        assert_eq!(parse_run_delay("123"), None);
        assert_eq!(parse_run_delay("1 x 2"), None);
    }

    #[test]
    fn the_resolution_is_a_tick_on_windows_only() {
        assert_eq!(cpu_resolution() > Duration::ZERO, cfg!(windows));
    }
}
