//! The single-instance lock: `R/run/faustiand.lock`, an empty file held with an exclusive lock for
//! the hub's whole life (plan/05 §2.2–2.3).
//!
//! `std::fs::File::try_lock` is `flock(LOCK_EX | LOCK_NB)` on Unix and
//! `LockFileEx(LOCKFILE_EXCLUSIVE_LOCK | LOCKFILE_FAIL_IMMEDIATELY)` on Windows. Both are released
//! by the OS when the process dies, however it dies, so "held" means "a live process holds it".
//! Both conflict between two handles of the same process too, which the tests rely on.
//!
//! The descriptor is close-on-exec on Unix and not inheritable on Windows (std opens files that
//! way; tests check it). On Unix that is not enough alone: between `fork` and `exec` a child that
//! is being spawned holds a copy of the descriptor, and an `flock` lasts while any copy of the
//! open file description is open. So [`HubLock`] unlocks explicitly when dropped, which releases
//! the lock for every copy at once.
//!
//! The lock file must be a regular file: a symbolic link there is refused (`O_NOFOLLOW` on Unix,
//! a reparse-point check on Windows), and `run/` must be owner-only (see
//! [`crate::paths::check_private_dir`]).
//!
//! Not an abstract Unix socket (the nbhdjh spike's Linux lock): those have no owner and no
//! permissions, so another local user could take the name first (nbhdjh RAPOR §5.2).

use crate::paths::{Root, check_private_dir, ensure_private_dir};
use std::fs::{File, OpenOptions, TryLockError};
use std::io;
use std::path::{Path, PathBuf};

/// The held lock. Dropping it releases the lock.
#[derive(Debug)]
pub struct HubLock {
    file: File,
    path: PathBuf,
}

#[derive(Debug)]
pub enum LockAttempt {
    Acquired(HubLock),
    /// Another handle (another process, or another handle in this one) holds it.
    Busy,
}

impl HubLock {
    /// One non-blocking try.
    pub fn try_acquire(root: &Root) -> io::Result<LockAttempt> {
        let run = root.run_dir();
        ensure_private_dir(&run)?;
        check_private_dir(&run, true)?;
        let path = root.lock_file();
        let file = open_lock_file(&path)?;
        match file.try_lock() {
            Ok(()) => Ok(LockAttempt::Acquired(HubLock { file, path })),
            Err(TryLockError::WouldBlock) => Ok(LockAttempt::Busy),
            Err(TryLockError::Error(e)) => Err(e),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Releases the lock now (dropping does the same).
    pub fn release(self) {}

    #[cfg(test)]
    fn file(&self) -> &File {
        &self.file
    }
}

impl Drop for HubLock {
    fn drop(&mut self) {
        let _ = self.file.unlock();
    }
}

fn open_lock_file(path: &Path) -> io::Result<File> {
    let mut o = OpenOptions::new();
    o.read(true).write(true).create(true).truncate(false);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        o.mode(0o600).custom_flags(libc::O_NOFOLLOW);
    }
    #[cfg(windows)]
    {
        if std::fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink()) {
            return Err(symlink_error(path));
        }
    }
    match o.open(path) {
        #[cfg(unix)]
        Err(e) if e.raw_os_error() == Some(libc::ELOOP) => Err(symlink_error(path)),
        r => r,
    }
}

fn symlink_error(path: &Path) -> io::Error {
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        format!(
            "{} is a symbolic link; the hub's lock must be a plain file. Remove the link and start again.",
            path.display()
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn acquire(root: &Root) -> HubLock {
        match HubLock::try_acquire(root).unwrap() {
            LockAttempt::Acquired(l) => l,
            LockAttempt::Busy => panic!("busy"),
        }
    }

    #[test]
    fn second_handle_is_busy_until_the_first_lets_go() {
        let dir = tempfile::tempdir().unwrap();
        let root = Root::new(dir.path().join("R"));
        let first = acquire(&root);
        assert!(matches!(
            HubLock::try_acquire(&root).unwrap(),
            LockAttempt::Busy
        ));
        drop(first);
        acquire(&root);
    }

    /// The deterministic form of the race the review found: a child holds a copy of the lock's
    /// open file description (as a child mid-spawn does until its exec). Dropping the lock must
    /// still free it at once.
    #[cfg(unix)]
    #[test]
    fn dropping_frees_the_lock_while_a_child_holds_an_inherited_copy() {
        use std::os::fd::AsRawFd;
        let dir = tempfile::tempdir().unwrap();
        let root = Root::new(dir.path().join("R"));
        let lock = acquire(&root);
        // SAFETY: dup of a valid descriptor; the copy has no close-on-exec flag, so the child
        // inherits it, sharing the open file description (and so the flock).
        let copy = unsafe { libc::dup(lock.file().as_raw_fd()) };
        assert!(copy >= 0);
        let mut child = std::process::Command::new("cat")
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        // SAFETY: our own copy, closed once; the child keeps its inherited one.
        unsafe { libc::close(copy) };

        drop(lock);
        let again = HubLock::try_acquire(&root).unwrap();
        child.kill().unwrap();
        child.wait().unwrap();
        assert!(
            matches!(again, LockAttempt::Acquired(_)),
            "the lock stayed held by the child's copy"
        );
    }

    #[cfg(unix)]
    #[test]
    fn the_descriptor_is_close_on_exec_and_the_file_owner_only() {
        use std::os::fd::AsRawFd;
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let root = Root::new(dir.path().join("R"));
        let lock = acquire(&root);
        // SAFETY: F_GETFD on a valid descriptor.
        let flags = unsafe { libc::fcntl(lock.file().as_raw_fd(), libc::F_GETFD) };
        assert!(flags & libc::FD_CLOEXEC != 0);
        let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(lock.path()), 0o600);
        assert_eq!(mode(&root.run_dir()), 0o700);
        assert_eq!(mode(root.path()), 0o700);
    }

    #[cfg(windows)]
    #[test]
    fn the_handle_is_not_inheritable() {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::Foundation::{GetHandleInformation, HANDLE_FLAG_INHERIT};
        let dir = tempfile::tempdir().unwrap();
        let root = Root::new(dir.path().join("R"));
        let lock = acquire(&root);
        let mut flags = 0u32;
        // SAFETY: a valid handle and an out pointer.
        let ok = unsafe { GetHandleInformation(lock.file().as_raw_handle(), &mut flags) };
        assert_ne!(ok, 0);
        assert_eq!(flags & HANDLE_FLAG_INHERIT, 0);
    }

    #[cfg(unix)]
    #[test]
    fn a_symlink_at_the_lock_path_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let root = Root::new(dir.path().join("R"));
        ensure_private_dir(&root.run_dir()).unwrap();
        let target = dir.path().join("elsewhere");
        std::os::unix::fs::symlink(&target, root.lock_file()).unwrap();
        let e = HubLock::try_acquire(&root).unwrap_err();
        assert!(e.to_string().contains("symbolic link"), "{e}");
        assert!(!target.exists(), "the link's target was not created");
    }

    #[cfg(unix)]
    #[test]
    fn a_run_folder_others_can_write_is_refused() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let root = Root::new(dir.path().join("R"));
        ensure_private_dir(&root.run_dir()).unwrap();
        std::fs::set_permissions(root.run_dir(), std::fs::Permissions::from_mode(0o777)).unwrap();
        let e = HubLock::try_acquire(&root).unwrap_err();
        assert!(e.to_string().contains("chmod go-w"), "{e}");
        assert!(!root.lock_file().exists());
    }
}
