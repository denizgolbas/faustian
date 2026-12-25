//! The data root `R` and the life-cycle files under it (plan/05 §2.2).

use faustian_link::discover::{Address, Channel, DataRoot};
use std::path::{Path, PathBuf};

pub use faustian_link::discover::HOME_ENV;

/// The channel this build serves: Preview in P1–P3 (beside v2, plan/08 §2). It picks the default
/// folder (`.faustian-preview`) and the pipe name's infix.
pub const CHANNEL: Channel = Channel::Preview;

/// A data root. Where its hub listens is `faustian_link::discover`'s rule, never a copy here
/// (plan/13, "Windows boru adının özeti").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Root(DataRoot);

impl Root {
    /// A data root given explicitly (a test's temp folder): it is never the default root, so its
    /// pipe name hashes the root itself.
    pub fn new(path: impl AsRef<Path>) -> Self {
        Self(DataRoot::overridden(path.as_ref(), CHANNEL))
    }

    /// The default data root of a home folder: `<home>/.faustian-preview`.
    pub fn default_in(home: impl AsRef<Path>) -> Self {
        Self(DataRoot::default_in(home.as_ref(), CHANNEL))
    }

    /// `FAUSTIAN_HOME` if set and not empty, else `~/.faustian-preview` (`DataRoot::from_env`).
    /// `None` when neither the variable nor a home folder is known.
    pub fn from_env() -> Option<Self> {
        DataRoot::from_env(CHANNEL).map(Self)
    }

    /// A root named on the command line (`--home DIR`): like `FAUSTIAN_HOME`, so naming the
    /// default root itself still counts as the default.
    pub fn from_flag(path: impl AsRef<Path>) -> Self {
        let home = faustian_link::discover::home_from_env();
        DataRoot::resolve(Some(path.as_ref()), home.as_deref(), CHANNEL)
            .map(Self)
            .unwrap_or_else(|| Self::new(path))
    }

    pub fn data_root(&self) -> &DataRoot {
        &self.0
    }

    pub fn path(&self) -> &Path {
        self.0.path()
    }

    /// Where this root's hub listens.
    pub fn address(&self) -> Address {
        self.0.address()
    }

    /// [`Root::address`] as `hub.json.socket` writes it: the socket path or the pipe name.
    pub fn address_text(&self) -> String {
        match self.address() {
            Address::Socket(p) => p.display().to_string(),
            Address::Pipe(name) => name,
        }
    }

    /// `R/run`
    pub fn run_dir(&self) -> PathBuf {
        self.path().join("run")
    }

    /// `R/remote`
    pub fn remote_dir(&self) -> PathBuf {
        self.path().join("remote")
    }

    /// `R/run/faustiand.lock`
    pub fn lock_file(&self) -> PathBuf {
        self.run_dir().join("faustiand.lock")
    }

    /// `R/run/hub.json`
    pub fn hub_json(&self) -> PathBuf {
        self.run_dir().join("hub.json")
    }

    /// `R/remote/hub.log`
    pub fn log_file(&self) -> PathBuf {
        self.remote_dir().join("hub.log")
    }
}

/// Creates a folder (and its parents) that only the owner can enter, on Unix. The data root holds
/// the socket and the lock, so other local users must not reach them.
pub fn ensure_private_dir(dir: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)
    }
    #[cfg(not(unix))]
    {
        std::fs::create_dir_all(dir)
    }
}

/// Refuses a life-cycle folder that another local user could change: on Unix one owned by
/// someone else or writable by group or others, and (with `no_symlink`) one that is itself a
/// symbolic link. It never changes the mode itself; the error says how to fix it.
///
/// Windows: only "not a symbolic link (reparse point)" is checked. Folder ACLs are not read; the
/// data root under the user profile inherits the profile's owner-only ACL.
pub fn check_private_dir(dir: &Path, no_symlink: bool) -> std::io::Result<()> {
    use std::io::{Error, ErrorKind};
    let link = std::fs::symlink_metadata(dir)?;
    if no_symlink && link.file_type().is_symlink() {
        return Err(Error::new(
            ErrorKind::PermissionDenied,
            format!(
                "{} is a symbolic link; Faustian keeps its lock and hub.json only in a real folder. Remove the link and start again.",
                dir.display()
            ),
        ));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let meta = std::fs::metadata(dir)?;
        // SAFETY: geteuid has no preconditions.
        let me = unsafe { libc::geteuid() };
        if meta.uid() != me {
            return Err(Error::new(
                ErrorKind::PermissionDenied,
                format!(
                    "{} belongs to another user (uid {}); Faustian's data must be yours.",
                    dir.display(),
                    meta.uid()
                ),
            ));
        }
        if meta.mode() & 0o022 != 0 {
            return Err(Error::new(
                ErrorKind::PermissionDenied,
                format!(
                    "{} can be changed by other users (mode {:o}). Run: chmod go-w '{}'",
                    dir.display(),
                    meta.mode() & 0o7777,
                    dir.display()
                ),
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_sit_where_the_plan_says() {
        let r = Root::new("/data");
        assert_eq!(r.lock_file(), Path::new("/data/run/faustiand.lock"));
        assert_eq!(r.hub_json(), Path::new("/data/run/hub.json"));
        assert_eq!(r.log_file(), Path::new("/data/remote/hub.log"));
    }
}

#[cfg(all(test, unix))]
mod unix_tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn new_folders_are_owner_only_and_pass() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path().join("a").join("run");
        ensure_private_dir(&d).unwrap();
        for p in [d.as_path(), d.parent().unwrap()] {
            assert_eq!(
                std::fs::metadata(p).unwrap().permissions().mode() & 0o777,
                0o700
            );
        }
        check_private_dir(&d, true).unwrap();
    }

    #[test]
    fn a_folder_others_can_write_is_refused_and_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        for mode in [0o777, 0o770, 0o702] {
            let d = dir.path().join(format!("m{mode:o}"));
            std::fs::create_dir(&d).unwrap();
            std::fs::set_permissions(&d, std::fs::Permissions::from_mode(mode)).unwrap();
            let e = check_private_dir(&d, true).unwrap_err();
            assert_eq!(e.kind(), std::io::ErrorKind::PermissionDenied);
            assert!(e.to_string().contains("chmod go-w"), "{e}");
            assert_eq!(
                std::fs::metadata(&d).unwrap().permissions().mode() & 0o777,
                mode,
                "not changed silently"
            );
        }
    }

    #[test]
    fn a_symlinked_folder_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let real = dir.path().join("real");
        ensure_private_dir(&real).unwrap();
        let link = dir.path().join("link");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        assert!(
            check_private_dir(&link, true)
                .unwrap_err()
                .to_string()
                .contains("symbolic link")
        );
        check_private_dir(&link, false).unwrap();
    }
}
