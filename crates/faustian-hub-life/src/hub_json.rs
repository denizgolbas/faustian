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
}

impl HubState {
    pub fn as_str(self) -> &'static str {
        match self {
            HubState::Starting => "starting",
            HubState::Ready => "ready",
            HubState::Draining => "draining",
            HubState::Stopping => "stopping",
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
    pub http_port: Option<u16>,
    pub mcp_port: Option<u16>,
    pub started: u64,
    pub state: HubState,
    #[serde(default)]
    pub crashes: Vec<u64>,
}

/// Reads `hub.json`. `Ok(None)` if there is none, or if it cannot be parsed (a file from a newer
/// or broken writer is treated as absent; the lock, not this file, says who the hub is).
pub fn read(path: &Path) -> io::Result<Option<HubJson>> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes).ok()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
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
        let mut o = OpenOptions::new();
        o.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            o.mode(0o600);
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
                "build", "crashes", "httpPort", "mcpPort", "pid", "protocol", "socket", "started",
                "state", "v", "version"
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
    fn a_broken_file_reads_as_absent() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("hub.json");
        std::fs::write(&p, b"{\"v\":1,").unwrap();
        assert_eq!(read(&p).unwrap(), None);
    }
}
