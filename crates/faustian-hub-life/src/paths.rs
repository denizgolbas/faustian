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
