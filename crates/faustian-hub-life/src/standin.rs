//! Stand-ins for facts that belong to `faustian-proto` (s0dggk) and `faustian-link` (vmsjzd).
//! Everything the life cycle borrows from the wire is in this one module, so the swap is one
//! `use` per item once those crates land.
//!
//! - [`PROTOCOL`] → `faustian_proto::PROTOCOL` (plan/11 §5.2).
//! - [`socket_address`] → `faustian_link::discover` (plan/11 §5.2; the v2 rule is
//!   `extension/platform.js` `hubSocket`, with the `-preview` infix of plan/05 §2.2).

use crate::paths::Root;
use sha2::{Digest, Sha256};

/// The UI/Link protocol this hub speaks (plan/05 §6.2.4).
pub const PROTOCOL: u32 = 4;

/// Whether this build is the Preview channel (P1–P3). It decides the pipe name's infix.
pub const PREVIEW: bool = true;

/// Where the hub listens: `R/remote/hub.sock` on Unix; on Windows the pipe
/// `\\.\pipe\faustian[-preview]-hub-<user>-<hash8>`, where `hash8` is the first 8 hex digits of
/// SHA-256 over the lower-cased data root, so every data root (a test, another HOME) has its own.
pub fn socket_address(root: &Root) -> String {
    if cfg!(windows) {
        pipe_name(root, &user_name())
    } else {
        root.remote_dir().join("hub.sock").display().to_string()
    }
}

fn pipe_name(root: &Root, user: &str) -> String {
    let user: String = user
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '.' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let user = if user.is_empty() { "user".into() } else { user };
    let path = std::path::absolute(root.path()).unwrap_or_else(|_| root.path().to_path_buf());
    let digest = Sha256::digest(path.display().to_string().to_lowercase().as_bytes());
    let hash: String = digest[..4].iter().map(|b| format!("{b:02x}")).collect();
    let infix = if PREVIEW { "-preview" } else { "" };
    format!(r"\\.\pipe\faustian{infix}-hub-{user}-{hash}")
}

fn user_name() -> String {
    std::env::var("USERNAME")
        .or_else(|_| std::env::var("USER"))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pipe_name_has_user_and_root_hash() {
        let a = pipe_name(&Root::new("/tmp/a"), "deniz g");
        let b = pipe_name(&Root::new("/tmp/b"), "deniz g");
        assert!(
            a.starts_with(r"\\.\pipe\faustian-preview-hub-deniz_g-"),
            "{a}"
        );
        assert_eq!(a.len(), b.len());
        assert_ne!(a, b, "two data roots get two pipes");
        assert_eq!(a, pipe_name(&Root::new("/TMP/A"), "deniz g"), "case-folded");
    }
}
