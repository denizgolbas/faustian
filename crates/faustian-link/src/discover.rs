//! Where a hub listens (plan/11 §5.2 `discover`). **This module owns the rule**: the hub side
//! (`faustian-hub-life`) calls [`DataRoot::address`] rather than keeping its own copy
//! (plan/13, "Windows boru adının özeti", 25 Dec 2026).
//!
//! The data root `R` (plan/05 §2.2) is `~/.faustian` (Stable) or `~/.faustian-preview` (Preview,
//! P1–P3), unless `FAUSTIAN_HOME` overrides it. The hub listens on:
//!
//! - Unix: `R/remote/hub.sock`.
//! - Windows: `\\.\pipe\faustian[-preview]-hub-<user>-<hash8>`, where `hash8` is the first 8 hex
//!   digits of SHA-256 over a lower-cased absolute path:
//!   - **default root**: the path is the **home** folder. The Stable name is then byte for byte
//!     v2's `platform.hubSocket(home)` (`extension/platform.js:23-29` at the pinned v2 commit), so
//!     v2 clients keep finding the hub; Preview adds its `-preview` infix and nothing else.
//!   - **root overridden by `FAUSTIAN_HOME`**: the path is the **data root**, so two data roots of
//!     one user (tests, CI) never share a pipe. An override that names the default root itself
//!     counts as the default.
//!
//! v2 has no `FAUSTIAN_HOME`: its root is always `<home>/.faustian`, and overriding the home
//! (`HOME`/`USERPROFILE`) moves both, so v2 always hashes the home. v3 differs only for an
//! overridden root, which v2 cannot express.
//!
//! The cookie sits beside the socket: `R/remote/local.cookie` ([`crate::auth::cookie_path`]).

use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

/// The environment variable that overrides the data root (tests, CI).
pub const HOME_ENV: &str = "FAUSTIAN_HOME";

/// A local hub address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Address {
    /// A Unix domain socket.
    Socket(PathBuf),
    /// A Windows named pipe (`\\.\pipe\…`).
    Pipe(String),
}

/// Which build's hub (plan/08 §2: Preview lives beside v2 until P4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    Stable,
    Preview,
}

impl Channel {
    /// The data root's folder name under the home: `.faustian` or `.faustian-preview`.
    pub fn dir_name(self) -> &'static str {
        match self {
            Channel::Stable => ".faustian",
            Channel::Preview => ".faustian-preview",
        }
    }

    fn pipe_prefix(self) -> &'static str {
        match self {
            Channel::Stable => "faustian",
            Channel::Preview => "faustian-preview",
        }
    }
}

/// A data root, and whether it is the default one under a home (which decides the pipe name).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataRoot {
    path: PathBuf,
    /// The home this root is the default of; `None` when `FAUSTIAN_HOME` moved it elsewhere.
    home: Option<PathBuf>,
    channel: Channel,
}

impl DataRoot {
    /// The default root under `home`: `<home>/.faustian[-preview]`.
    pub fn default_in(home: &Path, channel: Channel) -> Self {
        Self {
            path: home.join(channel.dir_name()),
            home: Some(home.to_path_buf()),
            channel,
        }
    }

    /// A root given explicitly (`FAUSTIAN_HOME`, `--root`, a test's temp folder).
    pub fn overridden(path: &Path, channel: Channel) -> Self {
        Self {
            path: path.to_path_buf(),
            home: None,
            channel,
        }
    }

    /// The pure rule behind [`DataRoot::from_env`]: a non-empty override wins, unless it names
    /// the default root under `home`; otherwise the default under `home`. `None` when neither is
    /// known.
    pub fn resolve(
        override_root: Option<&Path>,
        home: Option<&Path>,
        channel: Channel,
    ) -> Option<Self> {
        let home = home.filter(|h| !h.as_os_str().is_empty());
        match override_root.filter(|r| !r.as_os_str().is_empty()) {
            Some(root) => Some(match home {
                Some(h) if same_path(root, &h.join(channel.dir_name())) => {
                    Self::default_in(h, channel)
                }
                _ => Self::overridden(root, channel),
            }),
            None => home.map(|h| Self::default_in(h, channel)),
        }
    }

    /// `FAUSTIAN_HOME`, else the home (`USERPROFILE` on Windows, `HOME` elsewhere: what Node's
    /// `os.homedir()` reads first).
    pub fn from_env(channel: Channel) -> Option<Self> {
        let root = std::env::var_os(HOME_ENV);
        Self::resolve(
            root.as_deref().map(Path::new),
            home_from_env().as_deref(),
            channel,
        )
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn channel(&self) -> Channel {
        self.channel
    }

    /// Whether `FAUSTIAN_HOME` (or an explicit root) moved the root off its default.
    pub fn is_overridden(&self) -> bool {
        self.home.is_none()
    }

    /// Where this root's hub listens: see the module docs.
    pub fn address(&self) -> Address {
        if cfg!(windows) {
            Address::Pipe(self.pipe_name(&user_name()))
        } else {
            Address::Socket(self.path.join("remote").join("hub.sock"))
        }
    }

    /// The Windows pipe name for a given user (what [`DataRoot::address`] uses on Windows).
    /// Public so tests on every OS can compare it with v2's.
    pub fn pipe_name(&self, user: &str) -> String {
        let hashed = self.home.as_deref().unwrap_or(&self.path);
        pipe_name(self.channel.pipe_prefix(), user, hashed)
    }

    /// `R/remote/local.cookie`.
    pub fn cookie(&self) -> PathBuf {
        crate::auth::cookie_path(&self.path)
    }
}

/// The home folder as Node's `os.homedir()` reads it first: `USERPROFILE` on Windows, `HOME`
/// elsewhere.
pub fn home_from_env() -> Option<PathBuf> {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

/// v2's address for a home (the Node hub's): the Stable default root's.
pub fn v2_address(home: &Path) -> Address {
    DataRoot::default_in(home, Channel::Stable).address()
}

/// The data root v2's hub uses under a home: `<home>/.faustian`.
pub fn v2_root(home: &Path) -> PathBuf {
    home.join(Channel::Stable.dir_name())
}

/// Two paths name the same folder: as `path.resolve` gives them, and ignoring letter case only on
/// Windows (elsewhere `/tmp/H` and `/tmp/h` are two folders).
fn same_path(a: &Path, b: &Path) -> bool {
    if cfg!(windows) {
        hash_input(a) == hash_input(b)
    } else {
        resolved(a) == resolved(b)
    }
}

/// Node's `path.resolve(p).toLowerCase()`. The lower-casing is Rust's Unicode tables, not Node's:
/// they differ for about 20 scalar values (review of PR #164), so a home folder name holding one
/// of them gets another pipe than v2 gives it. Matching that would mean carrying Node's tables.
fn hash_input(path: &Path) -> String {
    resolved(path).to_lowercase()
}

/// Node's `path.resolve(p)`.
fn resolved(path: &Path) -> String {
    // On Windows std::path::absolute is GetFullPathNameW, which resolve imitates (no short-name
    // expansion, separators normalised).
    let abs = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let abs = abs.to_string_lossy();
    // path.resolve drops trailing separators, but keeps a root's: `C:\`, `/`, and a UNC share's
    // `\\server\share\`.
    let trimmed = abs.trim_end_matches(['/', '\\']);
    let keep = trimmed.is_empty() || trimmed.ends_with(':') || is_unc_share_root(trimmed);
    if keep && trimmed.len() < abs.len() {
        abs[..trimmed.len() + 1].to_string()
    } else {
        trimmed.to_string()
    }
}

/// `\\server\share` with nothing after it (Windows only).
fn is_unc_share_root(p: &str) -> bool {
    if !cfg!(windows) {
        return false;
    }
    let Some(rest) = p.strip_prefix(r"\\").or_else(|| p.strip_prefix("//")) else {
        return false;
    };
    let parts: Vec<&str> = rest.split(['/', '\\']).collect();
    parts.len() == 2 && parts.iter().all(|s| !s.is_empty()) && !matches!(parts[0], "." | "?")
}

/// `\\.\pipe\<prefix>-hub-<user>-<hash8>`; `user` keeps `[A-Za-z0-9_.-]` and turns the rest into
/// `_` (JavaScript's `/[^\w.-]/g`), `hash8` is over the lower-cased absolute path.
fn pipe_name(prefix: &str, user: &str, path: &Path) -> String {
    // JavaScript replaces per UTF-16 unit: a character outside the BMP becomes two `_`.
    let user: String = user
        .chars()
        .flat_map(|c| {
            let keep = c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-');
            let n = if keep { 1 } else { c.len_utf16() };
            std::iter::repeat_n(if keep { c } else { '_' }, n)
        })
        .collect();
    let user = if user.is_empty() {
        "user".to_string()
    } else {
        user
    };
    let digest = Sha256::digest(hash_input(path).as_bytes());
    let hash = crate::auth::hex(&digest[..4]);
    format!(r"\\.\pipe\{prefix}-hub-{user}-{hash}")
}

/// The user name as Node's `os.userInfo().username` gives it (libuv: `GetUserNameW` on Windows).
fn user_name() -> String {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::WindowsProgramming::GetUserNameW;
        let mut buf = [0u16; 257];
        let mut len = buf.len() as u32;
        // SAFETY: `buf` has `len` writable u16s; on success `len` counts the NUL.
        if unsafe { GetUserNameW(buf.as_mut_ptr(), &mut len) } != 0 && len > 0 {
            return String::from_utf16_lossy(&buf[..len as usize - 1]);
        }
        std::env::var("USERNAME").unwrap_or_default()
    }
    #[cfg(not(windows))]
    {
        std::env::var("USER").unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // The hashes are Node's: require('crypto').createHash('sha256').update(p).digest('hex').slice(0, 8)
    #[cfg(unix)]
    #[test]
    fn pipe_names_follow_v2() {
        let want = "1fc60e06"; // p = '/tmp/h'
        assert_eq!(
            pipe_name("faustian", "test user", Path::new("/tmp/h")),
            format!(r"\\.\pipe\faustian-hub-test_user-{want}")
        );
        assert_eq!(
            pipe_name("faustian", "", Path::new("/tmp/h")),
            format!(r"\\.\pipe\faustian-hub-user-{want}")
        );
        assert_eq!(
            pipe_name("faustian", "ç", Path::new("/TMP/H")),
            format!(r"\\.\pipe\faustian-hub-_-{want}"),
            "case-folded path, non-word user characters become _"
        );
        assert_eq!(
            pipe_name("faustian", "a\u{20BB7}b", Path::new("/tmp/h")),
            format!(r"\\.\pipe\faustian-hub-a__b-{want}"),
            "outside the BMP: two UTF-16 units, two _ (as JavaScript's replace)"
        );
    }

    #[cfg(windows)]
    #[test]
    fn pipe_names_follow_v2() {
        let want = "3e0eb801"; // p = 'c:\\users\\runner\\x' (path.resolve(home).toLowerCase())
        assert_eq!(
            pipe_name("faustian", "runner", Path::new(r"C:\Users\Runner\x")),
            format!(r"\\.\pipe\faustian-hub-runner-{want}")
        );
        assert_eq!(
            pipe_name("faustian", "runner", Path::new(r"C:/Users/Runner/x/")),
            format!(r"\\.\pipe\faustian-hub-runner-{want}"),
            "separators as path.resolve gives them"
        );
    }

    /// v2's platform test (testing/oracle/units.json), the hub's address: another home is another
    /// pipe; on macOS and Linux two paths that differ in case only are two folders, and a
    /// trailing separator does not matter.
    #[test]
    fn another_home_is_another_pipe() {
        let (a, b) = if cfg!(windows) {
            (r"C:\Users\Ada", r"C:\Users\Ada\scratch")
        } else {
            ("/home/ada", "/home/ada/scratch")
        };
        assert_ne!(
            pipe_name("faustian", "ada", Path::new(a)),
            pipe_name("faustian", "ada", Path::new(b))
        );
    }

    #[cfg(unix)]
    #[test]
    fn posix_paths_are_compared_with_their_case() {
        assert!(same_path(Path::new("/a/b"), Path::new("/a/b/")));
        assert!(!same_path(
            Path::new("/Users/ada/Proj"),
            Path::new("/users/ada/proj")
        ));
    }

    #[cfg(windows)]
    #[test]
    fn windows_paths_resolve_as_node_does() {
        assert_eq!(resolved(Path::new(r"\\server\share\")), r"\\server\share\");
        assert_eq!(
            resolved(Path::new(r"\\server\share\dir\")),
            r"\\server\share\dir"
        );
        assert_eq!(resolved(Path::new(r"C:\")), r"C:\");
        assert!(same_path(
            Path::new(r"C:\Users\X"),
            Path::new(r"c:\users\x\")
        ));
    }

    #[cfg(unix)]
    #[test]
    fn unix_sockets_sit_in_remote() {
        assert_eq!(
            v2_address(Path::new("/h")),
            Address::Socket("/h/.faustian/remote/hub.sock".into())
        );
        assert_eq!(
            DataRoot::overridden(Path::new("/r"), Channel::Preview).address(),
            Address::Socket("/r/remote/hub.sock".into())
        );
        assert_eq!(
            DataRoot::default_in(Path::new("/h"), Channel::Preview).address(),
            Address::Socket("/h/.faustian-preview/remote/hub.sock".into())
        );
    }

    #[cfg(unix)]
    #[test]
    fn the_root_and_what_the_pipe_hashes() {
        let h = Path::new("/tmp/h");
        let r = |o: Option<&str>, home: Option<&Path>| {
            DataRoot::resolve(o.map(Path::new), home, Channel::Preview)
        };
        let d = r(None, Some(h)).unwrap();
        assert_eq!(d, DataRoot::default_in(h, Channel::Preview));
        assert_eq!(d.path(), Path::new("/tmp/h/.faustian-preview"));
        assert!(!d.is_overridden());
        assert_eq!(r(Some(""), Some(h)).unwrap(), d, "empty override is none");
        assert_eq!(
            r(Some("/tmp/h/.faustian-preview/"), Some(h)).unwrap(),
            d,
            "an override naming the default root is the default"
        );
        assert!(
            r(Some("/tmp/H/.faustian-preview"), Some(h))
                .unwrap()
                .is_overridden(),
            "another letter case is another folder off Windows"
        );
        let o = r(Some("/tmp/other"), Some(h)).unwrap();
        assert!(o.is_overridden());
        assert_eq!(r(Some("/tmp/other"), None).unwrap(), o);
        assert_eq!(r(None, None), None);

        // Default: the home is hashed (v2's rule, '/tmp/h' -> 1fc60e06); Preview only adds its
        // infix. Overridden: the root is hashed, so two roots never share a pipe.
        assert_eq!(
            DataRoot::default_in(h, Channel::Stable).pipe_name("u"),
            r"\\.\pipe\faustian-hub-u-1fc60e06"
        );
        assert_eq!(
            d.pipe_name("u"),
            r"\\.\pipe\faustian-preview-hub-u-1fc60e06"
        );
        assert_eq!(
            DataRoot::overridden(h, Channel::Preview).pipe_name("u"),
            r"\\.\pipe\faustian-preview-hub-u-1fc60e06",
            "an overridden root is hashed itself"
        );
        assert_ne!(
            o.pipe_name("u"),
            DataRoot::overridden(Path::new("/tmp/other2"), Channel::Preview).pipe_name("u")
        );
    }
}
