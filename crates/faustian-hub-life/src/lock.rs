//! The single-instance lock: `R/run/faustiand.lock`, an empty file held with an exclusive lock for
//! the hub's whole life (plan/05 §2.2–2.3).
//!
//! `std::fs::File::try_lock` is `flock(LOCK_EX | LOCK_NB)` on Unix and
//! `LockFileEx(LOCKFILE_EXCLUSIVE_LOCK | LOCKFILE_FAIL_IMMEDIATELY)` on Windows. Both are released
//! by the OS when the process dies, however it dies, so "held" means "a live process holds it".
//! Both conflict between two handles of the same process too, which the tests rely on.
//!
//! Not an abstract Unix socket (the nbhdjh spike's Linux lock): those have no owner and no
//! permissions, so another local user could take the name first (nbhdjh RAPOR §5.2).

use crate::paths::{Root, ensure_private_dir};
use std::fs::{File, OpenOptions, TryLockError};
use std::io;
use std::path::PathBuf;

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
        ensure_private_dir(&root.run_dir())?;
        let path = root.lock_file();
        let file = open_lock_file(&path)?;
        match file.try_lock() {
            Ok(()) => Ok(LockAttempt::Acquired(HubLock { file, path })),
            Err(TryLockError::WouldBlock) => Ok(LockAttempt::Busy),
            Err(TryLockError::Error(e)) => Err(e),
        }
    }

    pub fn path(&self) -> &std::path::Path {
        &self.path
    }

    /// Releases the lock now (dropping does the same).
    pub fn release(self) {
        let _ = self.file.unlock();
    }
}

fn open_lock_file(path: &std::path::Path) -> io::Result<File> {
    let mut o = OpenOptions::new();
    o.read(true).write(true).create(true).truncate(false);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        o.mode(0o600);
    }
    o.open(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn second_handle_is_busy_until_the_first_lets_go() {
        let dir = tempfile::tempdir().unwrap();
        let root = Root::new(dir.path().join("R"));
        let LockAttempt::Acquired(first) = HubLock::try_acquire(&root).unwrap() else {
            panic!("first try must win");
        };
        assert!(matches!(
            HubLock::try_acquire(&root).unwrap(),
            LockAttempt::Busy
        ));
        drop(first);
        assert!(matches!(
            HubLock::try_acquire(&root).unwrap(),
            LockAttempt::Acquired(_)
        ));
    }
}
