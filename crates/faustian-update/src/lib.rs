//! Faustian v3 updater (plan/08-platforms-release-deep.md §3.5, §3.8, §3.9; items REL-1.4..1.6).
//!
//! - [`canon`]: strict JSON reading (duplicate keys refused) and the canonical form (RFC 8785)
//!   that every signature covers.
//! - [`keys`]: `keys.json`, signed by the offline root key, lists the release keys. A feed is
//!   accepted only when signed by a listed, unexpired, unrevoked release key.
//! - [`feed`]: `feed/v1/<channel>.json`, its types and its verification.
//! - [`policy`]: what to offer: channel moves, the rollout bucket, pulled versions, the major
//!   gate, `min_from` stepping stones, never a silent downgrade.
//! - [`install`]: install kinds; Store, snap, apt, Homebrew and winget stand down (`managed`).
//! - [`download`]: 8 MiB `Range` chunks, a journal that survives a quit, 30 s stall retries,
//!   pause/resume/cancel, metered networks, the disk check.
//! - [`progress`]: the JSONL lines of `faustian update apply --json` and the notice text.
//! - [`staging`]: writing into a staging tree without ever following a symlink.
//! - [`state`]: the client's local state (install id, replay floors, bad versions).
//! - [`client`]: `check` (managed stand-down, keys chain, feed, floors, decision) and the job.
//!
//! The CLI and the app do not exist yet. They will call this crate; `faustian-update-test` is a
//! small binary that does what `faustian update apply --json` will do, for tests.

pub mod canon;
#[cfg(feature = "net")]
pub mod client;
#[cfg(feature = "net")]
pub mod download;
pub mod feed;
pub mod install;
pub mod keys;
pub mod policy;
#[cfg(feature = "net")]
pub mod progress;
pub mod sign;
pub mod staging;
pub mod state;
pub mod time;

use std::fmt;

/// Failures a caller has to tell apart. [`UpdateError::code`] is the word the CLI prints and
/// [`UpdateError::exit`] its exit code (plan/11-cli-deep.md §4.4; plan/08-deep §4.4).
#[derive(Debug)]
pub enum UpdateError {
    /// A signature does not verify, or the signing key is unknown, expired or revoked. Nothing is
    /// downloaded and nothing unsigned is ever used instead.
    BadSignature(String),
    /// `keys.json` or the feed is older than one this client already accepted (replay).
    Stale(String),
    /// The feed's validity ended (plan/13 decision 39: an expired feed only means "no update").
    Expired(String),
    /// The feed or keys file does not have the expected shape, or is dated in the future.
    BadFeed(String),
    /// `state.json` cannot be read. Nothing is checked until it is repaired: the replay floors
    /// are never silently reset.
    BadState(String),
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
    /// Not enough free space in the staging folder.
    NoSpace {
        need: u64,
        free: u64,
    },
    /// A path from the feed or a delta would leave the staging tree or go through a symlink.
    UnsafePath(String),
    /// A package manager or store owns this install; it updates it.
    Managed {
        manager: install::Manager,
    },
    /// The offer needs the user's consent (a new major, a downgrade) and it was not given.
    NeedsConfirmation(String),
    /// The user (or a client) cancelled the download.
    Cancelled,
    /// The requested version is not in the feed for this target.
    NotFound(String),
    Http(String),
    Io(std::io::Error),
    Other(String),
}

impl fmt::Display for UpdateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadSignature(d) => write!(f, "bad-signature: {d}"),
            Self::Stale(d) => write!(f, "stale: {d}"),
            Self::Expired(d) => write!(f, "expired: {d}"),
            Self::BadFeed(d) => write!(f, "bad-feed: {d}"),
            Self::BadState(d) => write!(f, "bad-state: {d}"),
            Self::Stalled { kept, detail } => write!(f, "stalled: {detail} ({kept} bytes kept)"),
            Self::HashMismatch { want, got } => write!(f, "hash-mismatch: want {want}, got {got}"),
            Self::SizeMismatch { want, got } => {
                write!(f, "size-mismatch: feed says {want}, server says {got}")
            }
            Self::NoSpace { need, free } => {
                write!(f, "no-space: need {need} bytes free, have {free}")
            }
            Self::UnsafePath(d) => write!(f, "unsafe-path: {d}"),
            Self::Managed { manager } => {
                write!(f, "managed: updates come from {}", manager.hint())
            }
            Self::NeedsConfirmation(d) => write!(f, "needs-confirmation: {d}"),
            Self::Cancelled => write!(f, "interrupted: cancelled"),
            Self::NotFound(d) => write!(f, "not-available: {d}"),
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
    /// The short machine-readable word (`update.error` `code`).
    pub fn code(&self) -> &'static str {
        match self {
            Self::BadSignature(_) => "bad-signature",
            Self::Stale(_) => "stale",
            Self::Expired(_) => "expired",
            Self::BadFeed(_) => "bad-feed",
            Self::BadState(_) => "bad-state",
            Self::Stalled { .. } => "stalled",
            Self::HashMismatch { .. } => "hash-mismatch",
            Self::SizeMismatch { .. } => "size-mismatch",
            Self::NoSpace { .. } => "no-space",
            Self::UnsafePath(_) => "unsafe-path",
            Self::Managed { .. } => "managed",
            Self::NeedsConfirmation(_) => "needs-confirmation",
            Self::Cancelled => "interrupted",
            Self::NotFound(_) => "not-available",
            Self::Http(_) => "http",
            Self::Io(_) => "io",
            Self::Other(_) => "error",
        }
    }

    /// The CLI exit code from plan/11-cli-deep.md §4.4: 5 `managed` and `needs-confirmation`,
    /// 130 `interrupted`, else 1.
    /// `stale`, `expired`, `bad-feed`, `bad-state`, `hash-mismatch`, `size-mismatch` and `unsafe-path` are new words for
    /// that table (exit 1, like `bad-signature`).
    pub fn exit(&self) -> u8 {
        match self {
            Self::Managed { .. } | Self::NeedsConfirmation(_) => 5,
            Self::Cancelled => 130,
            _ => 1,
        }
    }
}
