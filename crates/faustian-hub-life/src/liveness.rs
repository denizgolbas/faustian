//! Whether a process id names a live process, and whether it is still the same process.
//!
//! Used only where the lock cannot be asked without disturbing it: `hub status` (which must never
//! take the lock, or a starter racing it would see "busy" and give up) and a starter that found
//! the lock busy and reads `hub.json`.
//!
//! A pid can be reused after its process died. `hub.json` therefore records the process's start
//! time beside its pid ([`process_start`]), and [`same_process`] compares both. The authority is
//! still the lock.

/// `true` if a process with this id exists (on Unix also when it belongs to another user).
pub fn pid_alive(pid: u32) -> bool {
    imp::pid_alive(pid)
}

/// An opaque, stable token for when the process started, or `None` if the OS does not tell us
/// (another user's process, an unsupported OS). Only compared for equality.
///
/// - Linux: field 22 of `/proc/<pid>/stat` (clock ticks since boot).
/// - macOS: `proc_pidinfo(PROC_PIDTBSDINFO)` start time in microseconds.
/// - Windows: `GetProcessTimes` creation time (100 ns units).
pub fn process_start(pid: u32) -> Option<u64> {
    if pid == 0 {
        return None;
    }
    imp::process_start(pid)
}

/// The process `pid` is alive and, when `start` is known on both sides, started at `start`.
/// A file from a writer that recorded no start time falls back to the pid alone.
pub fn same_process(pid: u32, start: Option<u64>) -> bool {
    if !pid_alive(pid) {
        return false;
    }
    match (start, process_start(pid)) {
        (Some(recorded), Some(now)) => recorded == now,
        _ => true,
    }
}

#[cfg(unix)]
mod imp {
    pub fn pid_alive(pid: u32) -> bool {
        let Ok(pid) = libc::pid_t::try_from(pid) else {
            return false;
        };
        if pid <= 0 {
            return false;
        }
        // SAFETY: kill with signal 0 only checks that the process exists and may be signalled.
        let r = unsafe { libc::kill(pid, 0) };
        r == 0 || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
    }

    #[cfg(target_os = "linux")]
    pub fn process_start(pid: u32) -> Option<u64> {
        let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
        // `pid (comm) state ppid …`: comm may hold spaces and parentheses, so start after the
        // last ')'. Field 3 is the first one after it; starttime is field 22.
        let rest = &stat[stat.rfind(')')? + 1..];
        rest.split_whitespace().nth(22 - 3)?.parse().ok()
    }

    #[cfg(target_os = "macos")]
    pub fn process_start(pid: u32) -> Option<u64> {
        let pid = libc::c_int::try_from(pid).ok()?;
        // SAFETY: proc_bsdinfo is plain data; proc_pidinfo writes at most `size` bytes into it.
        unsafe {
            let mut info: libc::proc_bsdinfo = std::mem::zeroed();
            let size = std::mem::size_of::<libc::proc_bsdinfo>() as libc::c_int;
            let n = libc::proc_pidinfo(
                pid,
                libc::PROC_PIDTBSDINFO,
                0,
                (&mut info as *mut libc::proc_bsdinfo).cast(),
                size,
            );
            if n != size {
                return None;
            }
            Some(info.pbi_start_tvsec * 1_000_000 + info.pbi_start_tvusec)
        }
    }

    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    pub fn process_start(_pid: u32) -> Option<u64> {
        None
    }
}

#[cfg(windows)]
mod imp {
    use windows_sys::Win32::Foundation::{CloseHandle, FILETIME, STILL_ACTIVE};
    use windows_sys::Win32::System::Threading::{
        GetExitCodeProcess, GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    };

    pub fn pid_alive(pid: u32) -> bool {
        if pid == 0 {
            return false;
        }
        // SAFETY: plain Win32 calls; the handle is closed before returning.
        unsafe {
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if h.is_null() {
                // Access denied still means the process exists.
                return std::io::Error::last_os_error().raw_os_error() == Some(5);
            }
            let mut code: u32 = 0;
            let ok = GetExitCodeProcess(h, &mut code);
            CloseHandle(h);
            ok != 0 && code == STILL_ACTIVE as u32
        }
    }

    pub fn process_start(pid: u32) -> Option<u64> {
        // SAFETY: plain Win32 calls; the handle is closed before returning.
        unsafe {
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if h.is_null() {
                return None;
            }
            let zero = FILETIME {
                dwLowDateTime: 0,
                dwHighDateTime: 0,
            };
            let (mut created, mut exited, mut kernel, mut user) = (zero, zero, zero, zero);
            let ok = GetProcessTimes(h, &mut created, &mut exited, &mut kernel, &mut user);
            CloseHandle(h);
            (ok != 0).then(|| {
                (u64::from(created.dwHighDateTime) << 32) | u64::from(created.dwLowDateTime)
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn this_process_is_alive() {
        assert!(pid_alive(std::process::id()));
        assert!(!pid_alive(0));
    }

    /// pid 1 belongs to root (or to the container's init): `kill(1, 0)` gives `EPERM` to an
    /// ordinary user, which still means alive.
    #[cfg(unix)]
    #[test]
    fn another_users_process_is_alive() {
        assert!(pid_alive(1));
    }

    #[test]
    fn an_ended_child_is_not() {
        let mut child = if cfg!(windows) {
            std::process::Command::new("cmd")
                .args(["/C", "exit 0"])
                .spawn()
        } else {
            std::process::Command::new("true").spawn()
        }
        .unwrap();
        let pid = child.id();
        child.wait().unwrap();
        // Reaped, so the id is free; reuse within this instant is not a realistic worry.
        assert!(!pid_alive(pid));
        assert!(!same_process(pid, None));
    }

    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    #[test]
    fn the_start_time_tells_a_reused_pid_apart() {
        let me = std::process::id();
        let start = process_start(me).expect("our own start time is readable");
        assert_eq!(process_start(me), Some(start), "stable");
        assert!(same_process(me, Some(start)));
        assert!(
            !same_process(me, Some(start ^ 1)),
            "same pid, other start: not ours"
        );
        assert!(same_process(me, None), "an old file without a start time");
    }
}
