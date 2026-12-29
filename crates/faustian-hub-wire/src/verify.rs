//! Whether a process is the genuine Faustian app (plan/19-pencere-kaniti-tr.md §2).
//!
//! The hub asks this in two places:
//!
//! - A `ui` connection without a right proof, while no proven window is open: when its process
//!   (the system's word for it, [`crate::Conn::peer_pid`]) is genuine, the hub gives it a fresh
//!   window's key on that connection (event `ui.key`) and it is the proven window
//!   ([`crate::server`]).
//! - At start, a signed hub keeps the key piped on its stdin only when the process that started
//!   it is genuine ([`piped_key`]): a hub killed and started again by another program of the
//!   user, with a key of its own, has no proven window until the app comes.
//!
//! [`Real`] is what a hub uses. In this build it verifies nothing: every process is "cannot
//! verify" and the hub counts as unsigned, so no key is given this way and a piped key is kept
//! as before. The checks of each system (macOS: Team ID and hardened runtime; Windows:
//! Authenticode; Linux: the installed path, writable by root only, no tracer, no `LD_PRELOAD`)
//! come with the next item. [`Fixed`] stands in for them in tests.

use std::collections::BTreeSet;

/// The answer about one process: `Err` says why it is not taken as the app.
pub type Verdict = Result<(), String>;

/// See the module docs.
pub trait Verifier: Send + Sync {
    /// Whether process `pid` is the genuine app, as installed.
    fn genuine(&self, pid: u32) -> Verdict;
    /// Whether this hub runs from a signed build: only then is a piped key checked against the
    /// process that started it.
    fn signed(&self) -> bool;
}

/// This build's verifier: verifies nothing, and says so (see the module docs).
#[derive(Debug, Default, Clone, Copy)]
pub struct Real;

/// What [`Real`] says of every process in this build.
pub const CANNOT_VERIFY: &str = "this build cannot verify a process";

impl Verifier for Real {
    fn genuine(&self, _pid: u32) -> Verdict {
        Err(CANNOT_VERIFY.into())
    }

    fn signed(&self) -> bool {
        false
    }
}

/// A verifier for tests: the processes it is given are genuine, no other is.
#[derive(Debug, Default, Clone)]
pub struct Fixed {
    pub genuine: BTreeSet<u32>,
    pub signed: bool,
}

impl Fixed {
    pub fn of(pids: impl IntoIterator<Item = u32>) -> Fixed {
        Fixed {
            genuine: pids.into_iter().collect(),
            signed: false,
        }
    }
}

impl Verifier for Fixed {
    fn genuine(&self, pid: u32) -> Verdict {
        if self.genuine.contains(&pid) {
            Ok(())
        } else {
            Err(format!("process {pid} is not the app"))
        }
    }

    fn signed(&self) -> bool {
        self.signed
    }
}

/// The key a hub keeps from its stdin: an unsigned hub keeps it; a signed one only when the
/// process that started it (`parent`) is genuine.
pub fn piped_key<K>(key: Option<K>, verifier: &dyn Verifier, parent: Option<u32>) -> Option<K> {
    let key = key?;
    if !verifier.signed() {
        return Some(key);
    }
    parent
        .is_some_and(|p| verifier.genuine(p).is_ok())
        .then_some(key)
}

/// The process that started this one, as the system says it now.
pub fn parent_pid() -> Option<u32> {
    #[cfg(unix)]
    {
        // SAFETY: getppid has no preconditions and cannot fail.
        let p = unsafe { libc::getppid() };
        u32::try_from(p).ok().filter(|&p| p > 1)
    }
    #[cfg(windows)]
    {
        win::parent_pid()
    }
    #[cfg(not(any(unix, windows)))]
    {
        None
    }
}

#[cfg(windows)]
mod win {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
        TH32CS_SNAPPROCESS,
    };

    pub fn parent_pid() -> Option<u32> {
        let me = std::process::id();
        // SAFETY: a snapshot of the processes; closed below.
        let snap = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
        if snap == INVALID_HANDLE_VALUE {
            return None;
        }
        // SAFETY: zero is a valid PROCESSENTRY32W before its size is set.
        let mut e: PROCESSENTRY32W = unsafe { std::mem::zeroed() };
        e.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let mut found = None;
        // SAFETY: `snap` is live and `e` is sized for the call.
        let mut more = unsafe { Process32FirstW(snap, &mut e) } != 0;
        while more {
            if e.th32ProcessID == me {
                found = Some(e.th32ParentProcessID).filter(|&p| p != 0);
                break;
            }
            // SAFETY: as above.
            more = unsafe { Process32NextW(snap, &mut e) } != 0;
        }
        // SAFETY: the snapshot is ours, closed once.
        unsafe { CloseHandle(snap) };
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn this_builds_verifier_takes_no_process_and_counts_the_hub_unsigned() {
        let me = std::process::id();
        for pid in [me, 1, 0, u32::MAX] {
            assert_eq!(Real.genuine(pid), Err(CANNOT_VERIFY.to_string()));
        }
        assert!(!Real.signed());
        // So a piped key is kept, whoever started the hub.
        assert_eq!(piped_key(Some(7), &Real, None), Some(7));
        assert_eq!(piped_key(Some(7), &Real, Some(me)), Some(7));
    }

    #[test]
    fn a_signed_hub_keeps_a_piped_key_only_from_a_genuine_parent() {
        let mut v = Fixed::of([10]);
        assert_eq!(piped_key(Some(7), &v, Some(11)), Some(7), "unsigned: kept");
        v.signed = true;
        assert_eq!(piped_key(Some(7), &v, Some(10)), Some(7));
        assert_eq!(
            piped_key(Some(7), &v, Some(11)),
            None,
            "a parent that is not the app"
        );
        assert_eq!(piped_key(Some(7), &v, None), None, "no parent known");
        assert_eq!(piped_key(None::<u32>, &v, Some(10)), None);
    }

    #[test]
    fn the_parent_is_the_process_that_started_this_one() {
        let parent = parent_pid().expect("a test has a parent");
        assert_ne!(parent, std::process::id());
    }
}
