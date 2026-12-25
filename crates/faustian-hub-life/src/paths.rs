//! The data root `R` and the life-cycle files under it (plan/05 §2.2).

use std::path::{Path, PathBuf};

/// The environment variable that overrides the data root (tests, CI).
pub const HOME_ENV: &str = "FAUSTIAN_HOME";

/// The data root's folder name under the user's home in P1–P3 (Preview beside v2, plan/08 §2).
/// From P4 it becomes `.faustian`.
pub const DEFAULT_DIR: &str = ".faustian-preview";

/// A data root, and whether it is the default one under a home folder or was given
/// (`FAUSTIAN_HOME`, `--home`). The Windows pipe name depends on which (plan/13, "Windows boru
/// adının özeti").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Root(PathBuf, Option<PathBuf>);

impl Root {
    /// A data root given explicitly (`FAUSTIAN_HOME`, `--home`, tests).
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self(path.into(), None)
    }

    /// The default data root of a home folder: `<home>/.faustian-preview`.
    pub fn default_in(home: impl Into<PathBuf>) -> Self {
        let home = home.into();
        Self(home.join(DEFAULT_DIR), Some(home))
    }

    /// `FAUSTIAN_HOME` if set and not empty, else `~/.faustian-preview`. `None` when neither the
    /// variable nor a home folder is known.
    pub fn from_env() -> Option<Self> {
        if let Some(v) = std::env::var_os(HOME_ENV).filter(|v| !v.is_empty()) {
            return Some(Self::new(PathBuf::from(v)));
        }
        home_dir().map(Self::default_in)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    /// The home folder when this is the default data root; `None` when the root was given.
    pub fn default_home(&self) -> Option<&Path> {
        self.1.as_deref()
    }

    /// `R/run`
    pub fn run_dir(&self) -> PathBuf {
        self.0.join("run")
    }

    /// `R/remote`
    pub fn remote_dir(&self) -> PathBuf {
        self.0.join("remote")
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

fn home_dir() -> Option<PathBuf> {
    let var = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    std::env::var_os(var)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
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
