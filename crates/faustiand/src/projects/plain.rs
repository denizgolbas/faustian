//! A project's files are opened without following a link: the hub reads and writes only what is
//! really under its `.faustian/project` (or its personal folder), never a file a link there
//! points to elsewhere, and never a pipe or a device (a read of one would wait for ever).
//!
//! The folders on the way are checked with `symlink_metadata`; the file itself is opened with
//! `O_NOFOLLOW` (on Unix), and what was opened must be a plain file.

use std::fs::{File, OpenOptions};
use std::io::{self, Read as _};
use std::path::Path;

/// `p` is a folder itself, not a link to one.
pub fn is_dir(p: &Path) -> bool {
    std::fs::symlink_metadata(p).is_ok_and(|m| m.is_dir())
}

/// `p` is a plain file itself: not a link, a pipe or a device.
pub fn is_file(p: &Path) -> bool {
    std::fs::symlink_metadata(p).is_ok_and(|m| m.is_file())
}

fn not_plain(p: &Path) -> io::Error {
    io::Error::other(format!(
        "{} is not a plain file (a link, a pipe or a device); it is left alone",
        p.display()
    ))
}

/// Opens `file` with `o` if it is a plain file itself; a link at its name is not followed.
pub fn open(file: &Path, o: &mut OpenOptions) -> io::Result<File> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        // A pipe opens at once (and is then refused) instead of waiting for a writer.
        o.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    #[cfg(not(unix))]
    if std::fs::symlink_metadata(file).is_ok_and(|m| !m.is_file()) {
        return Err(not_plain(file));
    }
    let f = match o.open(file) {
        Ok(f) => f,
        // O_NOFOLLOW's answer to a link.
        #[cfg(unix)]
        Err(e) if e.raw_os_error() == Some(libc::ELOOP) => return Err(not_plain(file)),
        Err(e) => return Err(e),
    };
    if !f.metadata()?.is_file() {
        return Err(not_plain(file));
    }
    Ok(f)
}

/// The bytes of `file`, a plain file itself.
pub fn read(file: &Path) -> io::Result<Vec<u8>> {
    let mut f = open(file, OpenOptions::new().read(true))?;
    let mut out = Vec::new();
    f.read_to_end(&mut out)?;
    Ok(out)
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn a_link_a_pipe_and_a_folder_are_not_read() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        std::fs::write(d.join("real.md"), "x").unwrap();
        std::os::unix::fs::symlink(d.join("real.md"), d.join("link.md")).unwrap();
        std::os::unix::fs::symlink(d, d.join("up")).unwrap();
        let fifo = std::ffi::CString::new(d.join("pipe.md").to_str().unwrap()).unwrap();
        assert_eq!(unsafe { libc::mkfifo(fifo.as_ptr(), 0o600) }, 0);
        assert_eq!(read(&d.join("real.md")).unwrap(), b"x");
        assert!(is_file(&d.join("real.md")) && !is_file(&d.join("link.md")));
        for name in ["link.md", "pipe.md", "up"] {
            let e = read(&d.join(name)).unwrap_err();
            assert!(e.to_string().contains("not a plain file"), "{name}: {e}");
        }
        assert!(is_dir(d) && !is_dir(&d.join("up")));
        // A link to nothing is a link too, not a file that is not there.
        std::os::unix::fs::symlink(d.join("gone.md"), d.join("dangling.md")).unwrap();
        let e = read(&d.join("dangling.md")).unwrap_err();
        assert!(e.to_string().contains("not a plain file"), "{e}");
        assert_eq!(
            read(&d.join("none.md")).unwrap_err().kind(),
            io::ErrorKind::NotFound
        );
        // A link is not written through either.
        let e = open(
            &d.join("link.md"),
            OpenOptions::new().append(true).create(true),
        )
        .unwrap_err();
        assert!(e.to_string().contains("not a plain file"), "{e}");
        assert_eq!(std::fs::read(d.join("real.md")).unwrap(), b"x");
    }
}
