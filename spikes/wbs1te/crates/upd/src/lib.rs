//! REL-0.4 spike: a resumable updater download (plan/08-platforms-release-deep.md §3.9).
//!
//! - `feed`: a JSON feed with a detached Ed25519 signature; a bad signature refuses everything.
//! - `download`: 8 MiB `Range` chunks (≤ 2 in flight) into a `.part` file with a journal, a
//!   30 s no-byte stall timeout with backoff retries, and progress every 200 ms (≤ 250 ms apart).

pub mod download;
pub mod feed;

use std::fmt;

/// Failures a caller has to tell apart.
#[derive(Debug)]
pub enum UpdateError {
    /// The feed's signature does not verify. Nothing is downloaded.
    BadSignature(String),
    /// Retries ran out. The bytes fetched so far stay on disk for the next run.
    Stalled {
        kept: u64,
        detail: String,
    },
    /// The finished file does not match the feed's sha256. The partial file is removed.
    HashMismatch {
        want: String,
        got: String,
    },
    /// The server's size differs from the feed's.
    SizeMismatch {
        want: u64,
        got: u64,
    },
    Http(String),
    Io(std::io::Error),
    Other(String),
}

impl fmt::Display for UpdateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadSignature(d) => write!(f, "bad-signature: {d}"),
            Self::Stalled { kept, detail } => write!(f, "stalled: {detail} ({kept} bytes kept)"),
            Self::HashMismatch { want, got } => write!(f, "hash-mismatch: want {want}, got {got}"),
            Self::SizeMismatch { want, got } => write!(f, "size-mismatch: feed says {want}, server says {got}"),
            Self::Http(d) => write!(f, "http: {d}"),
            Self::Io(e) => write!(f, "io: {e}"),
            Self::Other(d) => write!(f, "{d}"),
        }
    }
}

impl std::error::Error for UpdateError {}

impl From<std::io::Error> for UpdateError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

impl UpdateError {
    /// The short machine-readable code (`faustian update --json`, plan §4.4).
    pub fn code(&self) -> &'static str {
        match self {
            Self::BadSignature(_) => "bad-signature",
            Self::Stalled { .. } => "stalled",
            Self::HashMismatch { .. } => "hash-mismatch",
            Self::SizeMismatch { .. } => "size-mismatch",
            Self::Http(_) => "http",
            Self::Io(_) => "io",
            Self::Other(_) => "error",
        }
    }
}
