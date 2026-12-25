//! Whether a process id names a live process, and whether it is still the same process.
//!
//! Used only where the lock cannot be asked without disturbing it: `hub status` (which must never
//! take the lock, or a starter racing it would see "busy" and give up) and a starter that found
//! the lock busy and reads `hub.json`.
//!
//! A pid can be reused after its process died. `hub.json` therefore records the process's start
//! time beside its pid ([`process_start`]), and [`same_process`] compares both. The hub always runs
//! as the same user as whoever reads its file, so a process of another user, or one whose start
//! time cannot be read, is never "the hub". The authority is still the lock.
//!
//! What is read where:
//! - Linux: start time from `/proc/<pid>/stat`, owner from the owner of `/proc/<pid>`.
//! - macOS: start time and owner from `proc_pidinfo(PROC_PIDTBSDINFO)`; another user's process
//!   usually cannot be read at all, which also means "not the hub".
//! - Windows: start time from `GetProcessTimes`, owner by comparing the user SID of the
//!   process's token with ours. Another user's process usually refuses `OpenProcess`, or at
//!   least `OpenProcessToken`, to an ordinary user: then nothing is known and it is "not the
//!   hub". An administrator (CI runners are) may open both; the SIDs then differ.
//! - Other Unix systems: nothing is readable, so `hub.json` never names a live hub there.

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
    process_info(pid).map(|i| i.start)
}

/// What the OS tells us about a live process.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProcessInfo {
    /// See [`process_start`].
    pub start: u64,
    /// It runs as this process's (effective) user: same uid on Unix, same user SID on Windows.
    /// `false` when the owner cannot be read.
    pub mine: bool,
}

pub fn process_info(pid: u32) -> Option<ProcessInfo> {
    if pid == 0 {
        return None;
    }
    imp::process_info(pid)
}

/// The process `pid` is alive, ours (same user), readable, and, when `start` was recorded,
/// started at `start`. A file without a start time (an older writer, the Node hub) is matched by
/// a live, readable process of ours with that pid.
pub fn same_process(pid: u32, start: Option<u64>) -> bool {
    if !pid_alive(pid) {
        return false;
    }
    match process_info(pid) {
        Some(info) => info.mine && start.is_none_or(|s| s == info.start),
        None => false,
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

    use super::ProcessInfo;

    #[cfg(target_os = "linux")]
    pub fn process_info(pid: u32) -> Option<ProcessInfo> {
        use std::os::unix::fs::MetadataExt;
        let owner = std::fs::metadata(format!("/proc/{pid}")).ok()?.uid();
        let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
        // `pid (comm) state ppid …`: comm may hold spaces and parentheses, so start after the
        // last ')'. Field 3 is the first one after it; starttime is field 22.
        let rest = &stat[stat.rfind(')')? + 1..];
        let start = rest.split_whitespace().nth(22 - 3)?.parse().ok()?;
        // SAFETY: geteuid has no preconditions.
        let me = unsafe { libc::geteuid() };
        Some(ProcessInfo {
            start,
            mine: owner == me,
        })
    }

    #[cfg(target_os = "macos")]
    pub fn process_info(pid: u32) -> Option<ProcessInfo> {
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
            Some(ProcessInfo {
                start: info.pbi_start_tvsec * 1_000_000 + info.pbi_start_tvusec,
                mine: info.pbi_uid == libc::geteuid(),
            })
        }
    }

    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    pub fn process_info(_pid: u32) -> Option<ProcessInfo> {
        None
    }
}

#[cfg(windows)]
mod imp {
    use windows_sys::Win32::Foundation::{CloseHandle, FILETIME, HANDLE, STILL_ACTIVE};
    use windows_sys::Win32::Security::{
        EqualSid, GetTokenInformation, TOKEN_QUERY, TOKEN_USER, TokenUser,
    };
    use windows_sys::Win32::System::Threading::{
        GetCurrentProcess, GetExitCodeProcess, GetProcessTimes, OpenProcess, OpenProcessToken,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };

    /// The `TOKEN_USER` of a process (its user's SID), in a buffer aligned for it; `None` when
    /// its token cannot be opened (another user's or a protected process).
    ///
    /// SAFETY: `process` must be a valid process handle with query access.
    unsafe fn token_user(process: HANDLE) -> Option<Vec<u64>> {
        // SAFETY: plain Win32 calls on a valid handle; the token handle is closed before returning.
        unsafe {
            let mut token: HANDLE = std::ptr::null_mut();
            if OpenProcessToken(process, TOKEN_QUERY, &mut token) == 0 {
                return None;
            }
            let mut len = 0u32;
            GetTokenInformation(token, TokenUser, std::ptr::null_mut(), 0, &mut len);
            let mut buf = vec![0u64; (len as usize).div_ceil(8).max(1)];
            let ok = GetTokenInformation(token, TokenUser, buf.as_mut_ptr().cast(), len, &mut len);
            CloseHandle(token);
            (ok != 0).then_some(buf)
        }
    }

    /// Whether the process runs as our user (same SID). Unreadable counts as not ours.
    ///
    /// SAFETY: `process` must be a valid process handle with query access.
    unsafe fn same_user(process: HANDLE) -> bool {
        // SAFETY: both buffers hold a TOKEN_USER whose SID points inside the buffer, and both
        // live until EqualSid returns.
        unsafe {
            let (Some(theirs), Some(ours)) = (token_user(process), token_user(GetCurrentProcess()))
            else {
                return false;
            };
            let sid = |b: &Vec<u64>| (*b.as_ptr().cast::<TOKEN_USER>()).User.Sid;
            EqualSid(sid(&theirs), sid(&ours)) != 0
        }
    }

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

    pub fn process_info(pid: u32) -> Option<super::ProcessInfo> {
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
            let mine = ok != 0 && same_user(h);
            CloseHandle(h);
            (ok != 0).then(|| super::ProcessInfo {
                start: (u64::from(created.dwHighDateTime) << 32) | u64::from(created.dwLowDateTime),
                mine,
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

    /// Another user's process is alive but never "the hub": pid 1 (root's init, or launchd) on
    /// Unix; on Windows pid 4 (System): an ordinary user cannot open it, an administrator (the
    /// CI runner) finds the SYSTEM SID there, not its own.
    #[test]
    fn another_users_process_is_never_the_hub() {
        #[cfg(unix)]
        {
            // SAFETY: geteuid has no preconditions.
            if unsafe { libc::geteuid() } == 0 {
                return; // as root, pid 1 is ours
            }
            assert!(!same_process(1, None));
            assert!(!same_process(1, process_start(1)));
            assert!(!same_process(1, Some(12345)));
        }
        #[cfg(windows)]
        {
            assert!(pid_alive(4), "System is alive");
            assert!(
                process_info(4).is_none_or(|i| !i.mine),
                "{:?}",
                process_info(4)
            );
            assert!(!same_process(4, None));
            assert!(!same_process(4, Some(12345)));
        }
    }

    /// A child's start time differs from ours (so a constant would be caught).
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    #[test]
    fn a_child_has_another_start_time() {
        let mut child = if cfg!(windows) {
            std::process::Command::new("cmd")
                .args(["/C", "more"])
                .stdin(std::process::Stdio::piped())
                .spawn()
        } else {
            std::process::Command::new("cat")
                .stdin(std::process::Stdio::piped())
                .spawn()
        }
        .unwrap();
        let theirs = process_info(child.id());
        let ours = process_info(std::process::id());
        child.kill().unwrap();
        child.wait().unwrap();
        let (theirs, ours) = (theirs.unwrap(), ours.unwrap());
        assert!(theirs.mine && ours.mine);
        // Linux counts in clock ticks (10 ms), so a child started within the same tick as this
        // test binary may share it; macOS (µs) and Windows (100 ns) must differ.
        assert!(theirs.start >= ours.start, "started later");
        if !cfg!(target_os = "linux") {
            assert_ne!(theirs.start, ours.start);
        }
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
