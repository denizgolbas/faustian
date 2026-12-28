//! A file only the user reads, written whole or not at all: the hub's small settings files
//! (`accounts.json`, `reach.json`). The chats' own files are written by
//! [`crate::store`], which also clears what a killed hub left behind.

use std::io::{self, Write as _};
use std::path::Path;

/// Writes `path` as a 0600 file in a private folder (made if it is not there): through
/// `<name>.<pid>.tmp`, made new, written, synced, then renamed over `path`. A rename that fails
/// takes the temporary file away.
pub(crate) fn write_private(path: &Path, body: &[u8]) -> io::Result<()> {
    write_private_as(path, body, 0o600)
}

/// [`write_private`] with the file's `mode` on Unix (0700: a command only the user runs).
pub(crate) fn write_private_as(path: &Path, body: &[u8], mode: u32) -> io::Result<()> {
    let (Some(dir), Some(name)) = (path.parent(), path.file_name()) else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("{} is not a file's path", path.display()),
        ));
    };
    faustian_hub_life::paths::ensure_private_dir(dir)?;
    let tmp = dir.join(format!(
        "{}.{}.tmp",
        name.to_string_lossy(),
        std::process::id()
    ));
    match std::fs::remove_file(&tmp) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    {
        let mut o = std::fs::OpenOptions::new();
        o.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            o.mode(mode);
        }
        let mut f = o.open(&tmp)?;
        #[cfg(not(unix))]
        let _ = mode;
        f.write_all(body)?;
        f.sync_all()?;
    }
    std::fs::rename(&tmp, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_private_file_is_written_whole_and_the_users_only() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("root").join("x.json");
        write_private(&path, b"one").unwrap();
        write_private(&path, b"two").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"two");
        let left: Vec<_> = std::fs::read_dir(path.parent().unwrap())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(left, ["x.json"], "no temporary file is left");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode(&path), 0o600);
            assert_eq!(mode(path.parent().unwrap()), 0o700);
        }
        // A rename that cannot be done (a folder where the file goes) leaves no temporary file.
        let blocked = dir.path().join("root").join("d");
        std::fs::create_dir_all(blocked.join("in")).unwrap();
        assert!(write_private(&blocked, b"x").is_err());
        let left = std::fs::read_dir(path.parent().unwrap()).unwrap().count();
        assert_eq!(left, 2, "x.json and d only");
    }
}
