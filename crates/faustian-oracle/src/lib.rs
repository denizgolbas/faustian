//! The hub oracle (w0mzyq, plan/13 'Karar: hub dili'): a language-neutral acceptance harness that
//! measures both hubs with the same tests. v2's black-box hub tests run unchanged against the
//! Node SEA hub (`--hub=node`, must be green) and the Rust hub (`--hub=rust`, failures are listed
//! as "in transit"). See `testing/oracle/README.md`.

pub mod baseline;
pub mod exclude;
pub mod local;
pub mod manifest;
pub mod parity;
pub mod pinned;
pub mod report;
pub mod run;
pub mod rusthub;
pub mod sandbox;

use std::path::PathBuf;

/// The repo root this crate was built in (`crates/faustian-oracle/../..`).
pub fn repo_root() -> PathBuf {
    abs(&PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join(".."))
}

/// An absolute path for handing to Node. Not `canonicalize` on Windows: its `\\?\` form breaks
/// `NODE_OPTIONS=--require` and v2's path handling.
pub fn abs(p: &std::path::Path) -> PathBuf {
    if cfg!(windows) {
        std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf())
    } else {
        std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf())
    }
}

pub fn platform() -> String {
    format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH)
}
