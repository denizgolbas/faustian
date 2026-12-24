//! Every v2 test file runs in its own scratch home: `HOME`, `USERPROFILE`, the temp folder and the
//! per-user config folders all point into a fresh folder. The oracle refuses to run a file when
//! that would not hold. The scratch home protects data (the real `~/.faustian`), not the screen:
//! macOS `open -b …` ignores `HOME`. What keeps the app from opening is the launch stub below
//! (for `run`) and discover's exclusion list (testing/oracle/discover-exclude.json).
//!
//! Known exception, read only: v2's `devices/env.js` `realHome()` reads the account database
//! (`os.userInfo().homedir`) for the Android SDK and `~/.expo`, and `shellEnv()` runs the login
//! shell. No path to the real `~/.faustian` was found.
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

    /// Points the command's home, temp and per-user folders into the sandbox, and makes launching
    /// Faustian fail loudly: `FAUSTIAN_LAUNCH_COMMAND` is set to `launch_command` (the oracle stub,
    /// see `launch_command`), which v2's CLI runs instead of `open -b …` or the editor. A test that
    /// sets its own `FAUSTIAN_LAUNCH_COMMAND` for its child overrides it. `FAUSTIAN_EDITOR` (the
    /// Linux launcher) is removed.
    ///
    /// The caller's Faustian session does not reach the test: every `FAUSTIAN_*` variable of the
    /// oracle's own environment (chat, chat token, MCP token, machine, job, run, hub knobs) is
    /// removed, except the oracle's own `FAUSTIAN_ORACLE_*`, and so is `ANDROID_AVD_HOME`. Strip,
    /// not allow-list: everything else (PATH, the toolchain) passes.
    pub fn apply(&self, cmd: &mut Command, launch_command: &str) {
        for (k, _) in std::env::vars_os() {
            let k = k.to_string_lossy();
            if (k.starts_with("FAUSTIAN_") && !k.starts_with("FAUSTIAN_ORACLE_"))
                || k == "ANDROID_AVD_HOME"
            {
                cmd.env_remove(k.as_ref());
            }
        }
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
            .env("FAUSTIAN_LAUNCH_COMMAND", launch_command)
            .env_remove("FAUSTIAN_EDITOR")
            .env_remove("XDG_RUNTIME_DIR");
    }

    pub fn remove(&self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// The scratch folder name of the `i`th file: its index (so two files sharing a prefix never share
/// a folder) and the first 16 characters of its name.
pub fn tag(i: usize, file: &str) -> String {
    let name = file.rsplit(['/', '\\']).next().unwrap_or(file);
    let short: String = name.trim_end_matches(".test.js").chars().take(16).collect();
    format!("{i}-{short}")
}

/// The shell command line of the launch stub: `"<node>" "<stub>" "<log>"`. v2's CLI runs it with
/// `/bin/sh -c` (Unix) or `cmd /d /s /c` (Windows) and appends its own arguments.
pub fn launch_command(node: &str, stub: &Path, log: &Path) -> String {
    let fwd = |p: &Path| {
        std::path::absolute(p)
            .unwrap_or_else(|_| p.to_path_buf())
            .to_string_lossy()
            .replace('\\', "/")
    };
    format!("\"{}\" \"{}\" \"{}\"", node, fwd(stub), fwd(log))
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
    fn files_sharing_a_prefix_get_their_own_folder() {
        let a = tag(0, "test/machines-agents-long-a.test.js");
        let b = tag(1, "test/machines-agents-long-b.test.js");
        assert_ne!(a, b);
        assert_eq!(a, "0-machines-agents-");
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
