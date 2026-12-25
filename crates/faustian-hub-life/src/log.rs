//! `R/remote/hub.log` with rotation at 10 MB × 3 (plan/05 §2.2).
//!
//! At most three files: `hub.log` (being written), `hub.log.1` (the previous one) and
//! `hub.log.2` (the oldest). None grows past the limit: when the next line would take `hub.log`
//! over it, `hub.log.2` is removed, `.1` becomes `.2`, `hub.log` becomes `.1` and a new
//! `hub.log` starts. A line is never split across files. A single line longer than the limit
//! goes alone into a fresh file (and so is the only line that may exceed it).
//!
//! "10 MB" is 10 MiB (10 485 760 bytes). The file is closed before renaming, which Windows needs.
//! Redaction of secrets (plan/13 "temiz loglar") is the structured log's job (HUB-39), not this
//! writer's.

use crate::paths::ensure_private_dir;
use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

pub const MAX_BYTES: u64 = 10 * 1024 * 1024;
/// Files kept, counting the one being written.
pub const FILES: usize = 3;

#[derive(Debug)]
pub struct RotatingLog {
    path: PathBuf,
    max_bytes: u64,
    files: usize,
    file: Option<File>,
    size: u64,
}

impl RotatingLog {
    /// Opens (or creates) the log with the plan's limits, appending to what is there.
    pub fn open(path: impl Into<PathBuf>) -> io::Result<Self> {
        Self::with_limits(path, MAX_BYTES, FILES)
    }

    /// Opens with other limits (tests use small ones; `files` ≥ 1).
    pub fn with_limits(path: impl Into<PathBuf>, max_bytes: u64, files: usize) -> io::Result<Self> {
        let path = path.into();
        if let Some(dir) = path.parent() {
            ensure_private_dir(dir)?;
        }
        let file = open_append(&path)?;
        let size = file.metadata()?.len();
        Ok(Self {
            path,
            max_bytes: max_bytes.max(1),
            files: files.max(1),
            file: Some(file),
            size,
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The rotated files, newest first: `hub.log.1`, `hub.log.2`, …
    pub fn rotated_path(&self, n: usize) -> PathBuf {
        let mut s = self.path.clone().into_os_string();
        s.push(format!(".{n}"));
        PathBuf::from(s)
    }

    /// Appends one line (a newline is added if missing).
    pub fn write_line(&mut self, line: &str) -> io::Result<()> {
        let mut bytes = line.as_bytes().to_vec();
        if bytes.last() != Some(&b'\n') {
            bytes.push(b'\n');
        }
        let len = bytes.len() as u64;
        if self.size > 0 && self.size + len > self.max_bytes {
            self.rotate()?;
        }
        let file = match self.file.as_mut() {
            Some(f) => f,
            None => self.file.insert(open_append(&self.path)?),
        };
        file.write_all(&bytes)?;
        self.size += len;
        Ok(())
    }

    /// Writes `<ISO time> <what> <json data>`, v2's line shape (`remote/hub.js` `log`).
    pub fn event(
        &mut self,
        wall_ms: u64,
        what: &str,
        data: Option<&serde_json::Value>,
    ) -> io::Result<()> {
        let mut line = format!("{} {what}", iso_time(wall_ms));
        if let Some(d) = data {
            line.push(' ');
            line.push_str(&d.to_string());
        }
        self.write_line(&line)
    }

    pub fn flush(&mut self) -> io::Result<()> {
        match self.file.as_mut() {
            Some(f) => f.flush(),
            None => Ok(()),
        }
    }

    fn rotate(&mut self) -> io::Result<()> {
        self.file = None; // close before renaming (Windows)
        if self.files > 1 {
            let oldest = self.rotated_path(self.files - 1);
            remove_if_there(&oldest)?;
            for n in (1..self.files - 1).rev() {
                rename_if_there(&self.rotated_path(n), &self.rotated_path(n + 1))?;
            }
            rename_if_there(&self.path, &self.rotated_path(1))?;
        } else {
            remove_if_there(&self.path)?;
        }
        self.file = Some(open_append(&self.path)?);
        self.size = 0;
        Ok(())
    }
}

fn open_append(path: &Path) -> io::Result<File> {
    let mut o = OpenOptions::new();
    o.create(true).append(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        o.mode(0o600);
    }
    o.open(path)
}

fn remove_if_there(p: &Path) -> io::Result<()> {
    match std::fs::remove_file(p) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

fn rename_if_there(from: &Path, to: &Path) -> io::Result<()> {
    match std::fs::rename(from, to) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// `2026-12-25T10:04:05.123Z` from epoch milliseconds (proleptic Gregorian, UTC).
pub fn iso_time(ms: u64) -> String {
    let secs = ms / 1000;
    let (h, m, s) = ((secs / 3600) % 24, (secs / 60) % 60, secs % 60);
    let (y, mo, d) = civil_from_days((secs / 86_400) as i64);
    format!(
        "{y:04}-{mo:02}-{d:02}T{h:02}:{m:02}:{s:02}.{:03}Z",
        ms % 1000
    )
}

/// Howard Hinnant's `civil_from_days`.
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iso_time_matches_known_dates() {
        assert_eq!(iso_time(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(iso_time(951_782_400_000), "2000-02-29T00:00:00.000Z");
        assert_eq!(iso_time(1_798_196_645_123), "2026-12-25T11:04:05.123Z");
    }
}
