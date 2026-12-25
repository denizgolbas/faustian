//! Where a hub listens (plan/11 §5.2 `discover`).
//!
//! **Stand-in.** The v3 rule belongs to the hub's life cycle (`faustian-hub-life`, item vymb19,
//! PR #155, not merged), whose `standin::socket_address` names this module as its future home.
//! Until one of them owns it, both rules are here, in this one module:
//!
//! - [`v2_address`]: v2's `platform.hubSocket(home)` (`extension/platform.js` at the pinned v2
//!   commit). The Node hub listens there, so every test against it uses this rule. Unix:
//!   `<home>/.faustian/remote/hub.sock`. Windows: `\\.\pipe\faustian-hub-<user>-<hash8>`, `hash8` =
//!   the first 8 hex digits of SHA-256 over `path.resolve(home).toLowerCase()`.
//! - [`address`]: the v3 rule as PR #155 has it: `<root>/remote/hub.sock`, or
//!   `\\.\pipe\faustian[-preview]-hub-<user>-<hash8>` with the hash over the **data root** (not the
//!   home, as v2). The two hashes differ on purpose or by accident; whoever merges second must
//!   make them agree (noted in the PR).
//!
//! The cookie sits beside the socket: `<root>/remote/local.cookie` ([`crate::auth::cookie_path`]).

use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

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

/// v2's rule (the Node hub's): see the module docs.
pub fn v2_address(home: &Path) -> Address {
    if cfg!(windows) {
        Address::Pipe(pipe_name("faustian", &user_name(), home))
    } else {
        Address::Socket(home.join(".faustian").join("remote").join("hub.sock"))
    }
}

/// The data root v2's hub uses under a home: `<home>/.faustian` (its cookie would be
/// `<home>/.faustian/remote/local.cookie`).
pub fn v2_root(home: &Path) -> PathBuf {
    home.join(".faustian")
}

/// The v3 rule (PR #155's stand-in): see the module docs.
pub fn address(root: &Path, channel: Channel) -> Address {
    if cfg!(windows) {
        let prefix = match channel {
            Channel::Stable => "faustian",
            Channel::Preview => "faustian-preview",
        };
        Address::Pipe(pipe_name(prefix, &user_name(), root))
    } else {
        Address::Socket(root.join("remote").join("hub.sock"))
    }
}

/// `\\.\pipe\<prefix>-hub-<user>-<hash8>`; `user` keeps `[A-Za-z0-9_.-]` and turns the rest into
/// `_` (JavaScript's `/[^\w.-]/g`), `hash8` is over the lower-cased absolute path.
fn pipe_name(prefix: &str, user: &str, path: &Path) -> String {
    let user: String = user
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let user = if user.is_empty() {
        "user".to_string()
    } else {
        user
    };
    // Node's path.resolve; on Windows std::path::absolute is GetFullPathNameW, which resolve
    // imitates (no short-name expansion, separators normalised).
    let abs = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let abs = abs.to_string_lossy();
    // path.resolve drops trailing separators (but keeps a root's: `C:\`, `/`).
    let trimmed = abs.trim_end_matches(['/', '\\']);
    let abs = if trimmed.is_empty() || trimmed.ends_with(':') {
        &abs[..trimmed.len() + 1]
    } else {
        trimmed
    };
    let digest = Sha256::digest(abs.to_lowercase().as_bytes());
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
            pipe_name("faustian", "deniz g", Path::new("/tmp/h")),
            format!(r"\\.\pipe\faustian-hub-deniz_g-{want}")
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

    #[cfg(unix)]
    #[test]
    fn unix_sockets_sit_in_remote() {
        assert_eq!(
            v2_address(Path::new("/h")),
            Address::Socket("/h/.faustian/remote/hub.sock".into())
        );
        assert_eq!(
            address(Path::new("/r"), Channel::Preview),
            Address::Socket("/r/remote/hub.sock".into())
        );
    }
}
