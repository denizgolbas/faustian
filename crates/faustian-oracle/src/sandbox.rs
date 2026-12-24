//! Every v2 test file runs in its own scratch home: `HOME`, `USERPROFILE`, the temp folder and the
//! per-user config folders all point into a fresh folder, never at the user's real ones. The
//! oracle refuses to run a file when that would not hold.
//!
//! The base is short on Unix (`/tmp/fo-<pid>`): v2's tests put Unix sockets under the temp folder
//! and macOS allows 104 bytes for a socket path.

use std::path::{Path, PathBuf};
use std::process::Command;

/// The user's real home, as the oracle was started with it.
pub fn real_home() -> Option<PathBuf> {
    let v = if cfg!(windows) {
        std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"))
    } else {
        std::env::var_os("HOME")
    }?;
    let p = PathBuf::from(v);
    Some(std::fs::canonicalize(&p).unwrap_or(p))
}

/// Where scratch homes go.
pub fn base() -> PathBuf {
    let tmp = Path::new("/tmp");
    let root = if cfg!(unix) && tmp.is_dir() {
        tmp.to_path_buf()
    } else {
        std::env::temp_dir()
    };
    root.join(format!("fo-{}", std::process::id()))
}

/// Refuses a scratch home that is, contains or is the parent of the real home.
pub fn check(home: &Path, real: Option<&Path>) -> Result<(), String> {
    let home = std::fs::canonicalize(home).unwrap_or_else(|_| home.to_path_buf());
    let Some(real) = real else {
        return Ok(());
    };
    if home == real || real.starts_with(&home) || home.as_os_str().is_empty() {
        return Err(format!(
            "refusing to run: the test HOME {} would be (or contain) the real home {}",
            home.display(),
            real.display()
        ));
    }
    Ok(())
}

pub struct Sandbox {
    pub root: PathBuf,
    pub home: PathBuf,
    pub tmp: PathBuf,
}

impl Sandbox {
    /// A fresh scratch home under `base` for one file.
    pub fn new(base: &Path, tag: &str) -> Result<Self, String> {
        let root = base.join(tag);
        let _ = std::fs::remove_dir_all(&root);
        let home = root.join("h");
        let tmp = root.join("t");
        for d in [&home, &tmp] {
            std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o700));
        }
        check(&home, real_home().as_deref())?;
        Ok(Sandbox { root, home, tmp })
    }

    /// Points the command's home, temp and per-user folders into the sandbox, and switches off
    /// launching Faustian (as acceptance/tools/v2-pass-names.mjs does).
    pub fn apply(&self, cmd: &mut Command) {
        let h = &self.home;
        cmd.env("HOME", h)
            .env("USERPROFILE", h)
            .env("TMPDIR", &self.tmp)
            .env("TEMP", &self.tmp)
            .env("TMP", &self.tmp)
            .env("XDG_CONFIG_HOME", h.join(".config"))
            .env("XDG_DATA_HOME", h.join(".local/share"))
            .env("XDG_CACHE_HOME", h.join(".cache"))
            .env("XDG_STATE_HOME", h.join(".local/state"))
            .env("APPDATA", h.join("AppData").join("Roaming"))
            .env("LOCALAPPDATA", h.join("AppData").join("Local"))
            .env("FAUSTIAN_LAUNCH", "")
            .env_remove("FAUSTIAN_LAUNCH_COMMAND")
            .env_remove("XDG_RUNTIME_DIR");
    }

    pub fn remove(&self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_real_home_or_its_parent_is_refused() {
        let real = PathBuf::from("/Users/someone");
        assert!(check(&real, Some(&real)).is_err());
        assert!(check(Path::new("/Users"), Some(&real)).is_err());
        assert!(check(Path::new("/tmp/fo-1/0-x/h"), Some(&real)).is_ok());
    }

    #[test]
    fn a_sandbox_is_fresh_and_not_the_real_home() {
        let b = base();
        let s = Sandbox::new(&b, "unit").unwrap();
        assert!(s.home.is_dir() && s.tmp.is_dir());
        assert_ne!(Some(s.home.clone()), real_home());
        s.remove();
        let _ = std::fs::remove_dir(b);
    }
}
