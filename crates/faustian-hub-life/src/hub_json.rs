//! `R/run/hub.json` (plan/05 §2.2):
//! `{v:1, pid, version, build, protocol, socket, httpPort, mcpPort, started, state, crashes:[ts…]}`.
//!
//! Written by temp file + rename, so a reader sees the old file or the new one, never half of
//! one. Owner-only on Unix (0600). `started` and `crashes` are wall-clock epoch milliseconds.

use serde::{Deserialize, Serialize};
use std::fs::OpenOptions;
use std::io::{self, Write};
use std::path::Path;

/// The file format version.
pub const VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HubState {
    Starting,
    Ready,
    Draining,
    Stopping,
    /// The start failed with a handled error after this file was written (the caller dropped
    /// the hub, or stopped it, before it was ever `ready`). Not a crash; the crash journal is
    /// carried. Not in plan/05 §2.2's list; added in review of #155.
    Failed,
}

impl HubState {
    pub fn as_str(self) -> &'static str {
        match self {
            HubState::Starting => "starting",
            HubState::Ready => "ready",
            HubState::Draining => "draining",
            HubState::Stopping => "stopping",
            HubState::Failed => "failed",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HubJson {
    pub v: u32,
    pub pid: u32,
    pub version: String,
    pub build: String,
    pub protocol: u32,
    pub socket: String,
    /// When the process `pid` started ([`crate::liveness::process_start`]), so a reused pid is
    /// not taken for the hub. Not in plan/05 §2.2's list; added for pid reuse (review of #155).
    #[serde(default)]
    pub pid_start: Option<u64>,
    pub http_port: Option<u16>,
    pub mcp_port: Option<u16>,
    pub started: u64,
    pub state: HubState,
    #[serde(default)]
    pub crashes: Vec<u64>,
}

/// Reads `hub.json`. `Ok(None)` if there is none, or if it cannot be parsed or has another `v`
/// (a file from a newer or broken writer is treated as absent; the lock, not this file, says who
/// the hub is). A symbolic link there is an error: the file is never followed elsewhere.
pub fn read(path: &Path) -> io::Result<Option<HubJson>> {
    match std::fs::symlink_metadata(path) {
        Ok(m) if m.file_type().is_symlink() => return Err(symlink_error(path)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        _ => {}
    }
    let mut o = OpenOptions::new();
    o.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        o.custom_flags(libc::O_NOFOLLOW);
    }
    let bytes = match o.open(path) {
        Ok(mut f) => {
            let mut b = Vec::new();
            std::io::Read::read_to_end(&mut f, &mut b)?;
            b
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        #[cfg(unix)]
        Err(e) if e.raw_os_error() == Some(libc::ELOOP) => return Err(symlink_error(path)),
        Err(e) => return Err(e),
    };
    Ok(serde_json::from_slice::<HubJson>(&bytes)
        .ok()
        .filter(|j| j.v == VERSION))
}

fn symlink_error(path: &Path) -> io::Error {
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        format!(
            "{} is a symbolic link; hub.json must be a plain file. Remove the link and start again.",
            path.display()
        ),
    )
}

/// Removes `hub.json.<pid>.tmp` files a writer killed mid-write left behind. Call only while
/// holding the lock (no other writer runs then).
pub fn remove_orphan_temps(path: &Path) -> io::Result<()> {
    let (Some(dir), Some(name)) = (path.parent(), path.file_name()) else {
        return Ok(());
    };
    let prefix = format!("{}.", name.to_string_lossy());
    for e in std::fs::read_dir(dir)? {
        let e = e?;
        let n = e.file_name().to_string_lossy().into_owned();
        if n.starts_with(&prefix) && n.ends_with(".tmp") {
            std::fs::remove_file(e.path())?;
        }
    }
    Ok(())
}

/// Writes `hub.json` through `hub.json.<pid>.tmp` and a rename.
pub fn write(path: &Path, value: &HubJson) -> io::Result<()> {
    let dir = path
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "hub.json has no folder"))?;
    let name = path
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "hub.json has no name"))?;
    let tmp = dir.join(format!(
        "{}.{}.tmp",
        name.to_string_lossy(),
        std::process::id()
    ));
    let mut body = serde_json::to_vec_pretty(value).map_err(io::Error::other)?;
    body.push(b'\n');
    {
        // A fresh file: never through whatever (a link) a dead writer left at this name.
        match std::fs::remove_file(&tmp) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
        let mut o = OpenOptions::new();
        o.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            o.mode(0o600).custom_flags(libc::O_NOFOLLOW);
        }
        let mut f = o.open(&tmp)?;
        f.write_all(&body)?;
        f.sync_all()?;
    }
    rename_replacing(&tmp, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

/// `rename` replaces the target on Unix and on Windows (`MoveFileExW` with
/// `MOVEFILE_REPLACE_EXISTING`). On Windows it can still fail for a moment while another process
/// has the target open without delete sharing (a virus scanner); retry a few times.
fn rename_replacing(from: &Path, to: &Path) -> io::Result<()> {
    let mut tries = 0;
    loop {
        match std::fs::rename(from, to) {
            Ok(()) => return Ok(()),
            Err(e)
                if cfg!(windows) && e.kind() == io::ErrorKind::PermissionDenied && tries < 20 =>
            {
                tries += 1;
                std::thread::sleep(std::time::Duration::from_millis(25));
            }
            Err(e) => return Err(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> HubJson {
        HubJson {
            v: VERSION,
            pid: 42,
            version: "3.0.0-preview.1".into(),
            build: "test".into(),
            protocol: 4,
            socket: "/R/remote/hub.sock".into(),
            pid_start: Some(7),
            http_port: None,
            mcp_port: Some(5),
            started: 1_798_000_000_000,
            state: HubState::Starting,
            crashes: vec![1, 2],
        }
    }

    #[test]
    fn field_names_follow_the_plan() {
        let v = serde_json::to_value(sample()).unwrap();
        let mut keys: Vec<_> = v.as_object().unwrap().keys().cloned().collect();
        keys.sort();
        assert_eq!(
            keys,
            [
                "build", "crashes", "httpPort", "mcpPort", "pid", "pidStart", "protocol", "socket",
                "started", "state", "v", "version"
            ]
        );
        assert_eq!(v["state"], "starting");
        assert_eq!(v["httpPort"], serde_json::Value::Null);
    }

    #[test]
    fn write_then_read_round_trips_and_leaves_no_temp_file() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("hub.json");
        assert_eq!(read(&p).unwrap(), None);
        write(&p, &sample()).unwrap();
        let mut next = sample();
        next.state = HubState::Ready;
        write(&p, &next).unwrap();
        assert_eq!(read(&p).unwrap(), Some(next));
        let names: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        assert_eq!(names, ["hub.json"]);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&p).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }
    }

    #[test]
    fn another_version_reads_as_absent_and_a_file_without_pid_start_still_reads() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("hub.json");
        let mut v = serde_json::to_value(sample()).unwrap();
        v["v"] = 2.into();
        std::fs::write(&p, v.to_string()).unwrap();
        assert_eq!(read(&p).unwrap(), None);
        v["v"] = 1.into();
        v.as_object_mut().unwrap().remove("pidStart");
        std::fs::write(&p, v.to_string()).unwrap();
        assert_eq!(read(&p).unwrap().unwrap().pid_start, None);
    }

    #[cfg(unix)]
    #[test]
    fn a_symlink_is_refused_not_followed() {
        let dir = tempfile::tempdir().unwrap();
        let real = dir.path().join("real.json");
        write(&real, &sample()).unwrap();
        let p = dir.path().join("hub.json");
        std::os::unix::fs::symlink(&real, &p).unwrap();
        let e = read(&p).unwrap_err();
        assert!(e.to_string().contains("symbolic link"), "{e}");
    }

    /// A link left at the temp file's name (a dead writer of this pid, or someone else) is
    /// replaced, never written through.
    #[cfg(unix)]
    #[test]
    fn a_link_at_the_temp_name_is_not_written_through() {
        let dir = tempfile::tempdir().unwrap();
        let victim = dir.path().join("victim");
        std::fs::write(&victim, b"keep").unwrap();
        let p = dir.path().join("hub.json");
        let tmp = dir
            .path()
            .join(format!("hub.json.{}.tmp", std::process::id()));
        std::os::unix::fs::symlink(&victim, &tmp).unwrap();
        write(&p, &sample()).unwrap();
        assert_eq!(std::fs::read(&victim).unwrap(), b"keep");
        assert!(std::fs::symlink_metadata(&p).unwrap().file_type().is_file());
        assert_eq!(read(&p).unwrap(), Some(sample()));
        assert!(!tmp.exists() && std::fs::symlink_metadata(&tmp).is_err());
    }

    #[test]
    fn orphan_temp_files_are_removed() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("hub.json");
        write(&p, &sample()).unwrap();
        std::fs::write(dir.path().join("hub.json.999999.tmp"), b"{\"v\":").unwrap();
        std::fs::write(dir.path().join("other.tmp"), b"x").unwrap();
        remove_orphan_temps(&p).unwrap();
        let mut names: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        assert_eq!(names, ["hub.json", "other.tmp"]);
    }

    /// A reader never sees a half-written file: while one thread rewrites `hub.json` many times,
    /// another reads it in a loop and every read parses. A truncate-and-write would show an
    /// empty or partial file.
    #[test]
    fn readers_never_see_a_partial_file() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("hub.json");
        let mut big = sample();
        big.crashes = (0..4000).collect(); // tens of KB, so a write takes several syscalls
        write(&p, &big).unwrap();
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let reader = {
            let (p, stop) = (p.clone(), stop.clone());
            std::thread::spawn(move || {
                let mut reads = 0u32;
                while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                    let bytes = match std::fs::read(&p) {
                        Ok(b) => b,
                        // Windows may refuse an open for an instant while the rename replaces
                        // the file; that is not a partial read.
                        Err(e)
                            if cfg!(windows)
                                && e.kind() == std::io::ErrorKind::PermissionDenied =>
                        {
                            continue;
                        }
                        Err(e) => panic!("{e}"),
                    };
                    let j: HubJson = serde_json::from_slice(&bytes)
                        .unwrap_or_else(|e| panic!("partial file ({} bytes): {e}", bytes.len()));
                    assert_eq!(j.crashes.len(), 4000);
                    reads += 1;
                }
                reads
            })
        };
        for i in 0..300 {
            big.pid = i;
            write(&p, &big).unwrap();
        }
        stop.store(true, std::sync::atomic::Ordering::Relaxed);
        assert!(reader.join().unwrap() > 0);
    }

    #[test]
    fn a_broken_file_reads_as_absent() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("hub.json");
        std::fs::write(&p, b"{\"v\":1,").unwrap();
        assert_eq!(read(&p).unwrap(), None);
    }
}
