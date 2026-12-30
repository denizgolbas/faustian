//! A test's hubs end with the test. A test that fails (a panic) never reaches its `stop`, and a
//! hub does not end on its own while an agent is at work in it or a terminal runs: it and its
//! agents would run on after the test, for hours. [`Scratch`] is a test's scratch folder that,
//! as it goes, ends each hub whose data root is in it; [`HubGuard`] ends one root's hub.
#![allow(dead_code)]

use faustian_hub_life::Root;
use faustian_hub_life::liveness::{pid_alive, process_start};
use std::path::Path;
use std::time::Duration;

/// A test's scratch folder (a [`tempfile::TempDir`]): when it goes, as the test ends or panics,
/// each hub whose data root is in it ends first ([`end_hub`]), then the folder.
pub struct Scratch(tempfile::TempDir);

impl Scratch {
    pub fn new(dir: tempfile::TempDir) -> Self {
        Scratch(dir)
    }
}

impl std::ops::Deref for Scratch {
    type Target = tempfile::TempDir;
    fn deref(&self) -> &tempfile::TempDir {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        for hub_json in hub_jsons(self.0.path(), 6) {
            end_hub(&hub_json);
        }
    }
}

/// Ends the hub of `root` should the test end without stopping it ([`end_hub`]).
pub struct HubGuard(pub Root);

impl Drop for HubGuard {
    fn drop(&mut self) {
        end_hub(&self.0.hub_json());
    }
}

/// Every `run/hub.json` under `dir`, at most `depth` folders down; links and `.git` are not
/// followed.
fn hub_jsons(dir: &Path, depth: usize) -> Vec<std::path::PathBuf> {
    let mut found = Vec::new();
    let candidate = dir.join("run").join("hub.json");
    if candidate.is_file() {
        found.push(candidate);
    }
    if depth == 0 {
        return found;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return found;
    };
    for e in entries.flatten() {
        let Ok(kind) = e.file_type() else { continue };
        if kind.is_dir() && e.file_name() != ".git" {
            found.extend(hub_jsons(&e.path(), depth - 1));
        }
    }
    found
}

/// Ends the hub `hub_json` names, only while it is that process (its start time). Asked to stop,
/// the hub ends its agents and terminals itself; if it has not ended in 10 s, its whole process
/// tree is ended, not only the hub: a terminal's program sits in its own session and one that
/// ignores the hang-up outlives a killed hub.
pub fn end_hub(hub_json: &Path) {
    let Ok(Some(hub)) = faustian_hub_life::hub_json::read(hub_json) else {
        return;
    };
    let ours = || {
        pid_alive(hub.pid)
            && hub
                .pid_start
                .is_none_or(|t| process_start(hub.pid) == Some(t))
    };
    if !ours() {
        return;
    }
    end_process(hub.pid, false);
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    while ours() {
        if std::time::Instant::now() > deadline {
            end_tree(hub.pid);
            return;
        }
        // sleep-ok: polling another process's end in a drop, there is no event to wait on
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Ends process `pid` and every process under it, in an order that leaves none: on Unix the hub
/// is stopped first (it starts no more and its children keep it as their parent), then its
/// descendants and their process groups are killed, then the hub. Windows ends the hub at once,
/// and its terminals' job objects (kill on close) end them with it.
pub fn end_tree(pid: u32) {
    #[cfg(unix)]
    {
        // SAFETY: signals to processes this test started; a stale pid gives ESRCH.
        unsafe { libc::kill(pid as libc::pid_t, libc::SIGSTOP) };
        for p in descendants(pid) {
            // SAFETY: as above; a program in a terminal leads its own process group.
            unsafe {
                libc::killpg(p as libc::pid_t, libc::SIGKILL);
                libc::kill(p as libc::pid_t, libc::SIGKILL);
            }
        }
    }
    end_process(pid, true);
}

/// Every process under `pid`, children before their own children (from `ps`).
#[cfg(unix)]
pub fn descendants(pid: u32) -> Vec<u32> {
    let out = std::process::Command::new("ps")
        .args(["-A", "-o", "pid=,ppid="])
        .output()
        .expect("ps");
    let pairs: Vec<(u32, u32)> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| {
            let mut f = l.split_whitespace().map(|n| n.parse::<u32>().ok());
            Some((f.next()??, f.next()??))
        })
        .collect();
    let mut found = vec![pid];
    let mut at = 0;
    while at < found.len() {
        let parent = found[at];
        found.extend(
            pairs
                .iter()
                .filter(|(_, pp)| *pp == parent)
                .map(|(p, _)| *p),
        );
        at += 1;
    }
    found.remove(0);
    found
}

/// Asks process `pid` to end (Unix: `SIGTERM`, or `SIGKILL` when `now`); Windows ends it at once,
/// and its terminals' job objects end them with it.
pub fn end_process(pid: u32, now: bool) {
    #[cfg(unix)]
    // SAFETY: a signal to a process this test started; a stale pid gives ESRCH.
    unsafe {
        libc::kill(
            pid as libc::pid_t,
            if now { libc::SIGKILL } else { libc::SIGTERM },
        );
    }
    #[cfg(windows)]
    {
        let _ = now;
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::{
            OpenProcess, PROCESS_TERMINATE, TerminateProcess,
        };
        // SAFETY: the handle is checked and closed here.
        unsafe {
            let h = OpenProcess(PROCESS_TERMINATE, 0, pid);
            if !h.is_null() {
                TerminateProcess(h, 1);
                CloseHandle(h);
            }
        }
    }
}
