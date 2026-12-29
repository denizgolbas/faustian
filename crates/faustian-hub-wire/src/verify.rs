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
//! [`Real`] is what a hub uses. The hub is the app's own executable (`faustian-app --hubd`), so
//! a genuine process is one that runs the hub's own executable, as installed; no identity is
//! written in the code.
//!
//! - **Linux** (there is no signature): the hub is signed when its executable and every folder
//!   above it can be written by root alone (an install from a package). A process is genuine
//!   when the hub is signed and the process runs that same executable (`/proc/<pid>/exe`), is
//!   traced by no one (`TracerPid` 0), and has neither `LD_PRELOAD` nor `LD_LIBRARY_PATH` in its
//!   environment. An install in the user's folder (`~/.local`, an AppImage) never verifies: the
//!   key comes on the pipe alone.
//! - **macOS and Windows**: not yet (Team ID and hardened runtime; Authenticode). Every process
//!   is "cannot verify" and the hub counts as unsigned, so no key is given this way and a piped
//!   key is kept as before.
//!
//! [`Fixed`] stands in for them in tests.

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

/// The system's verifier (see the module docs).
#[derive(Debug, Default, Clone, Copy)]
pub struct Real;

/// What [`Real`] says of every process where it cannot verify yet (macOS, Windows).
pub const CANNOT_VERIFY: &str = "this build cannot verify a process";

impl Verifier for Real {
    fn genuine(&self, pid: u32) -> Verdict {
        #[cfg(target_os = "linux")]
        return linux::Installed::of_self()?.genuine(pid);
        #[cfg(not(target_os = "linux"))]
        {
            let _ = pid;
            Err(CANNOT_VERIFY.into())
        }
    }

    fn signed(&self) -> bool {
        #[cfg(target_os = "linux")]
        return linux::Installed::of_self().is_ok_and(|i| i.signed().is_ok());
        #[cfg(not(target_os = "linux"))]
        false
    }
}

/// Linux: the installed executable, the checks on it and on a process (see the module docs).
#[cfg(target_os = "linux")]
pub mod linux {
    use super::Verdict;
    use std::os::unix::fs::MetadataExt;
    use std::path::{Path, PathBuf};

    /// The hub's executable, by the path the system resolved.
    #[derive(Debug, Clone)]
    pub struct Installed {
        pub exe: PathBuf,
    }

    impl Installed {
        /// This process's own executable.
        pub fn of_self() -> Result<Installed, String> {
            let exe = std::fs::read_link("/proc/self/exe")
                .map_err(|e| format!("this hub's executable: {e}"))?;
            Ok(Installed { exe })
        }

        /// Whether this executable and every folder above it can be written by root alone.
        pub fn signed(&self) -> Verdict {
            root_only(&self.exe)
        }

        /// Whether process `pid` is the app (see the module docs).
        pub fn genuine(&self, pid: u32) -> Verdict {
            self.signed()?;
            let exe = std::fs::read_link(format!("/proc/{pid}/exe"))
                .map_err(|e| format!("process {pid}'s executable: {e}"))?;
            if exe != self.exe {
                return Err(format!(
                    "process {pid} runs {}, not {}",
                    exe.display(),
                    self.exe.display()
                ));
            }
            let status = std::fs::read_to_string(format!("/proc/{pid}/status"))
                .map_err(|e| format!("process {pid}'s status: {e}"))?;
            match tracer(&status) {
                Some(0) => {}
                Some(t) => return Err(format!("process {pid} is traced by {t}")),
                None => return Err(format!("process {pid}'s status has no TracerPid")),
            }
            let environ = std::fs::read(format!("/proc/{pid}/environ"))
                .map_err(|e| format!("process {pid}'s environment: {e}"))?;
            // Empty while a process is still being started (or one that was given none): not
            // the app, which always has an environment.
            if environ.is_empty() {
                return Err(format!("process {pid} shows no environment"));
            }
            if let Some(name) = loader_override(&environ) {
                return Err(format!("process {pid} has {name} set"));
            }
            Ok(())
        }
    }

    /// `path` and every folder above it: owned by root, written by no group and no other user.
    pub fn root_only(path: &Path) -> Verdict {
        let mut at = Some(path);
        while let Some(p) = at {
            let m = std::fs::symlink_metadata(p).map_err(|e| format!("{}: {e}", p.display()))?;
            if m.uid() != 0 {
                return Err(format!("{} is not root's (uid {})", p.display(), m.uid()));
            }
            if m.mode() & 0o022 != 0 {
                return Err(format!(
                    "{} can be written by others (mode {:o})",
                    p.display(),
                    m.mode() & 0o7777
                ));
            }
            at = p.parent();
        }
        Ok(())
    }

    /// The `TracerPid` of a `/proc/<pid>/status` text.
    pub fn tracer(status: &str) -> Option<u32> {
        status
            .lines()
            .find_map(|l| l.strip_prefix("TracerPid:"))
            .and_then(|v| v.trim().parse().ok())
    }

    /// The first of `LD_PRELOAD` and `LD_LIBRARY_PATH` set in a `/proc/<pid>/environ`.
    pub fn loader_override(environ: &[u8]) -> Option<&'static str> {
        environ.split(|b| *b == 0).find_map(|var| {
            ["LD_PRELOAD", "LD_LIBRARY_PATH"].into_iter().find(|name| {
                var.strip_prefix(name.as_bytes())
                    .is_some_and(|r| r.first() == Some(&b'='))
            })
        })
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
        // A test runs from the build's folder, the user's: on Linux not a root-only install, so
        // unsigned and verifying no one; elsewhere nothing verifies yet.
        let me = std::process::id();
        for pid in [me, 1, 0, u32::MAX] {
            let v = Real.genuine(pid);
            #[cfg(target_os = "linux")]
            assert!(
                v.as_ref()
                    .is_err_and(|e| e.contains("root's") || e.contains("others")),
                "{v:?}"
            );
            #[cfg(not(target_os = "linux"))]
            assert_eq!(v, Err(CANNOT_VERIFY.to_string()));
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

    /// Linux: a root-only install (`sleep` from the system's package) is signed; a process that
    /// runs it, with a clean environment, is genuine. Another program, `LD_PRELOAD` or
    /// `LD_LIBRARY_PATH`, a tracer, or a folder others can write: not.
    #[cfg(target_os = "linux")]
    #[test]
    fn on_linux_only_the_installed_app_untraced_and_with_no_loader_override_is_genuine() {
        use super::linux::{Installed, loader_override, root_only, tracer};
        let sleep = Installed {
            exe: std::fs::canonicalize("/usr/bin/sleep").unwrap(),
        };
        assert_eq!(sleep.signed(), Ok(()), "{}", sleep.exe.display());
        let run = |env: &[(&str, &str)]| {
            let mut c = std::process::Command::new(&sleep.exe);
            c.arg("30").env_clear();
            for (k, v) in env {
                c.env(k, v);
            }
            c.spawn().unwrap()
        };
        let mut clean = run(&[("PATH", "/usr/bin")]);
        let mut preload = run(&[("LD_PRELOAD", "")]);
        let mut libs = run(&[("LD_LIBRARY_PATH", "/usr/lib")]);
        // Read once each has started: /proc/<pid>/exe is the new program after exec, and its
        // environment is in place (during the exec it reads empty).
        let started = |pid: u32| {
            for _ in 0..200 {
                if std::fs::read_link(format!("/proc/{pid}/exe")).ok().as_ref() == Some(&sleep.exe)
                    && std::fs::read(format!("/proc/{pid}/environ")).is_ok_and(|e| !e.is_empty())
                {
                    return;
                }
                // sleep-ok: polling another process's exec, there is no event to wait on
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            panic!("process {pid} did not start {}", sleep.exe.display());
        };
        for c in [&clean, &preload, &libs] {
            started(c.id());
        }
        let clean_v = sleep.genuine(clean.id());
        let preload_v = sleep.genuine(preload.id());
        let libs_v = sleep.genuine(libs.id());
        let other_v = sleep.genuine(std::process::id());
        for c in [&mut clean, &mut preload, &mut libs] {
            let _ = c.kill();
            let _ = c.wait();
        }
        assert_eq!(clean_v, Ok(()));
        assert!(
            preload_v.as_ref().is_err_and(|e| e.contains("LD_PRELOAD")),
            "{preload_v:?}"
        );
        assert!(
            libs_v
                .as_ref()
                .is_err_and(|e| e.contains("LD_LIBRARY_PATH")),
            "{libs_v:?}"
        );
        assert!(
            other_v.as_ref().is_err_and(|e| e.contains("runs")),
            "{other_v:?}"
        );

        // A folder others can write (/tmp), and a file of the user's: not root-only.
        assert!(root_only(std::path::Path::new("/tmp")).is_err_and(|e| e.contains("others")));
        let mine = std::env::temp_dir().join(format!("fa-verify-{}", std::process::id()));
        std::fs::write(&mine, b"").unwrap();
        let v = root_only(&mine);
        std::fs::remove_file(&mine).unwrap();
        assert!(v.is_err());

        assert_eq!(tracer("Name:\tx\nTracerPid:\t0\nUid:\t1\n"), Some(0));
        assert_eq!(tracer("TracerPid:\t4242\n"), Some(4242));
        assert_eq!(tracer("Name:\tx\n"), None);
        assert_eq!(
            loader_override(b"A=1\0LD_PRELOAD=/x.so\0"),
            Some("LD_PRELOAD")
        );
        assert_eq!(
            loader_override(b"LD_PRELOADX=1\0LD_LIBRARY_PATHS=1\0"),
            None
        );
        assert_eq!(loader_override(b""), None);
    }

    #[test]
    fn the_parent_is_the_process_that_started_this_one() {
        let parent = parent_pid().expect("a test has a parent");
        assert_ne!(parent, std::process::id());
    }
}
