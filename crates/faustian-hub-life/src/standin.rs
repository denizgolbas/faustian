//! Stand-ins for facts that belong to `faustian-proto` (s0dggk) and `faustian-link` (vmsjzd).
//! Everything the life cycle borrows from the wire is in this one module, so the swap is one
//! `use` per item once those crates land.
//!
//! **[`socket_address`] is replaced by `faustian_link::discover` once PR #164 (vmsjzd) merges.**
//! plan/13 ("Karar: Windows boru adının özeti", 25 Dec 2026) makes `discover` the rule's only
//! owner; this copy follows that decision until then and must not drift from it.
//!
//! - [`PROTOCOL`] → `faustian_proto::PROTOCOL` (plan/11 §5.2).
//! - [`socket_address`] → `faustian_link::discover`.

use crate::paths::Root;
use sha2::{Digest, Sha256};
use std::path::Path;

/// The UI/Link protocol this hub speaks (plan/05 §6.2.4).
pub const PROTOCOL: u32 = 4;

/// Whether this build is the Preview channel (P1–P3). It decides the pipe name's infix.
pub const PREVIEW: bool = true;

/// Where the hub listens (plan/05 §2.2, plan/13 "Windows boru adının özeti"):
/// - Unix: `R/remote/hub.sock`.
/// - Windows: `\\.\pipe\faustian[-preview]-hub-<user>-<hash8>`. `hash8` is v2's `hubSocket()`
///   hash (first 8 hex digits of SHA-256 over the lower-cased absolute path, trailing
///   separators dropped as `path.resolve` does) taken over:
///   - the **home folder** for the default data root (as v2), so the name follows v2's rule;
///   - the **data root** when it was given (`FAUSTIAN_HOME`, `--home`), so two data roots of one
///     user never share a pipe.
pub fn socket_address(root: &Root) -> String {
    if cfg!(windows) {
        pipe_name(root, &user_name())
    } else {
        root.remote_dir().join("hub.sock").display().to_string()
    }
}

fn pipe_name(root: &Root, user: &str) -> String {
    let prefix = if PREVIEW {
        "faustian-preview"
    } else {
        "faustian"
    };
    let hashed = root.default_home().unwrap_or(root.path());
    format!(
        r"\\.\pipe\{prefix}-hub-{}-{}",
        clean_user(user),
        hash8(hashed)
    )
}

/// JavaScript's `/[^\w.-]/g → '_'`; empty becomes `user`.
fn clean_user(user: &str) -> String {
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
    if user.is_empty() { "user".into() } else { user }
}

/// `createHash('sha256').update(path.resolve(p).toLowerCase()).digest('hex').slice(0, 8)`.
fn hash8(path: &Path) -> String {
    let abs = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let abs = abs.to_string_lossy();
    // path.resolve drops trailing separators but keeps a root's (`/`, `C:\`).
    let trimmed = abs.trim_end_matches(['/', '\\']);
    let abs = if trimmed.is_empty() || trimmed.ends_with(':') {
        &abs[..trimmed.len() + 1]
    } else {
        trimmed
    };
    let digest = Sha256::digest(abs.to_lowercase().as_bytes());
    digest[..4].iter().map(|b| format!("{b:02x}")).collect()
}

fn user_name() -> String {
    std::env::var("USERNAME")
        .or_else(|_| std::env::var("USER"))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    // Expected hashes are SHA-256 of the literal path (as Node computes them for v2):
    // printf %s /tmp/h | shasum -a 256 → 1fc60e06…; /tmp/data → c115a113….
    // Absolute Unix paths only mean the same thing on Unix.

    /// Default data root: hashed over the home folder, exactly as v2's `hubSocket(home)`.
    #[cfg(unix)]
    #[test]
    fn default_root_hashes_the_home_folder_like_v2() {
        let root = Root::default_in("/tmp/h");
        assert_eq!(root.path(), Path::new("/tmp/h/.faustian-preview"));
        assert_eq!(
            pipe_name(&root, "deniz g"),
            r"\\.\pipe\faustian-preview-hub-deniz_g-1fc60e06"
        );
        // Trailing separator and case do not change it (path.resolve, toLowerCase).
        assert_eq!(
            pipe_name(&Root::default_in("/TMP/H/"), "deniz g"),
            r"\\.\pipe\faustian-preview-hub-deniz_g-1fc60e06"
        );
        assert_eq!(
            pipe_name(&root, ""),
            r"\\.\pipe\faustian-preview-hub-user-1fc60e06"
        );
    }

    /// A given data root (`FAUSTIAN_HOME`, `--home`): hashed over the data root itself.
    #[cfg(unix)]
    #[test]
    fn given_root_hashes_the_data_root() {
        assert_eq!(
            pipe_name(&Root::new("/tmp/data"), "deniz g"),
            r"\\.\pipe\faustian-preview-hub-deniz_g-c115a113"
        );
        // The same path given explicitly or as a default differ: one hashes itself, the other
        // its home folder.
        assert_ne!(
            pipe_name(&Root::new("/tmp/h/.faustian-preview"), "u"),
            pipe_name(&Root::default_in("/tmp/h"), "u")
        );
        // Two given roots of one user get two pipes.
        assert_ne!(
            pipe_name(&Root::new("/tmp/a"), "u"),
            pipe_name(&Root::new("/tmp/b"), "u")
        );
    }

    /// On Windows: `C:\Users\Runner\x` lower-cased is `c:\users\runner\x`, whose hash is
    /// 3e0eb801 (the vector PR #164 checks against v2).
    #[cfg(windows)]
    #[test]
    fn default_root_hashes_the_home_folder_like_v2() {
        let root = Root::default_in(r"C:\Users\Runner\x");
        assert_eq!(
            pipe_name(&root, "runner"),
            r"\\.\pipe\faustian-preview-hub-runner-3e0eb801"
        );
    }

    #[cfg(windows)]
    #[test]
    fn given_root_hashes_the_data_root() {
        let given = Root::new(r"C:\Users\Runner\x");
        assert_eq!(
            pipe_name(&given, "runner"),
            r"\\.\pipe\faustian-preview-hub-runner-3e0eb801"
        );
        assert_ne!(
            pipe_name(&Root::new(r"C:\Users\Runner\x\.faustian-preview"), "runner"),
            pipe_name(&Root::default_in(r"C:\Users\Runner\x"), "runner")
        );
    }
}
