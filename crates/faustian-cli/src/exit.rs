//! The one exit-code table (plan/11 §4.4). Its rows come from `schema/` through faustian-proto
//! (`ErrorCode::exit`/`word`, `ClientCode`), so the hub's codes, the words and the exits cannot
//! drift from the schema; this module adds the CLI's own states (usage, not-available, broken
//! pipe) and turns a [`LinkError`] into a [`CliError`].

use faustian_link::LinkError;
use faustian_proto::{ClientCode, ErrorCode};
use serde_json::{Map, Value};

/// The exit codes, by name (plan/11 §4.4).
pub mod code {
    pub const OK: i32 = 0;
    pub const FAILED: i32 = 1;
    pub const USAGE: i32 = 2;
    pub const NOT_RUNNING: i32 = 3;
    pub const NOT_FOUND: i32 = 4;
    pub const NOT_ALLOWED: i32 = 5;
    pub const PERMISSION: i32 = 6;
    pub const SKIPPED: i32 = 7;
    pub const OFFLINE: i32 = 8;
    pub const NO_WINDOW: i32 = 9;
    pub const PROTOCOL: i32 = 10;
    pub const CONFLICT: i32 = 11;
    pub const LIMIT: i32 = 12;
    pub const AUTH: i32 = 13;
    pub const TIMEOUT: i32 = 124;
    pub const INTERRUPTED: i32 = 130;
}

/// plan/11 §4.4's table: each exit code, its `error.code` words, and what it means. The words
/// of the hub's codes and the client states come from faustian-proto; a test checks that each
/// of those is in the row of its exit.
pub const EXITS: &[(i32, &[&str], &str)] = &[
    (code::OK, &[], "done"),
    (
        code::FAILED,
        &[
            "failed",
            "not-available",
            "gone",
            "io",
            "unknown-op",
            "rate-limited",
            "too-large",
            "internal",
            "stalled",
            "bad-signature",
            "no-space",
        ],
        "failed: the hub, a window or an agent reported an error",
    ),
    (code::USAGE, &["usage"], "wrong usage"),
    (
        code::NOT_RUNNING,
        &["not-running", "disconnected", "draining"],
        "Faustian is not running, went away, or is upgrading",
    ),
    (
        code::NOT_FOUND,
        &[
            "not-found",
            "no-chat",
            "no-account",
            "no-folder",
            "no-job",
            "no-run",
            "no-device",
            "no-container",
            "no-machine",
            "no-card",
            "no-option",
            "no-choice",
            "no-file",
            "no-item",
            "no-hunk",
            "no-term",
            "no-pane",
            "no-action",
            "ambiguous",
        ],
        "not found, or more than one match",
    ),
    (
        code::NOT_ALLOWED,
        &[
            "not-allowed",
            "needs-confirmation",
            "refused",
            "unauthenticated",
            "needs-terminal-there",
            "managed",
            "fs-denied",
            "ledger-newer",
            "no-before-blob",
            "wrong-owner",
        ],
        "not allowed, or not confirmed",
    ),
    (
        code::PERMISSION,
        &["permission"],
        "a permission card is waiting",
    ),
    (code::SKIPPED, &["skipped"], "the job run was skipped"),
    (code::OFFLINE, &["offline"], "the other computer is offline"),
    (
        code::NO_WINDOW,
        &["no-window"],
        "the command needs the Faustian app open",
    ),
    (
        code::PROTOCOL,
        &["protocol", "v3-owns"],
        "the CLI and the hub cannot talk (versions)",
    ),
    (code::CONFLICT, &["conflict"], "someone else acted first"),
    (code::LIMIT, &["limit"], "the account hit its usage limit"),
    (code::AUTH, &["auth"], "the account must sign in again"),
    (code::TIMEOUT, &["timeout"], "timed out"),
    (
        code::INTERRUPTED,
        &["interrupted"],
        "interrupted (Ctrl+C) during a wait",
    ),
];

/// A command that did not do what it was asked: its `error.code` word, exit, message, and what
/// the hub added (`detail`: candidates, the entity not found, `resetsAt`, …).
#[derive(Debug, Clone, PartialEq)]
pub struct CliError {
    pub code: String,
    pub exit: i32,
    pub message: String,
    /// (Boxed: a `Result<_, CliError>` stays small.)
    pub detail: Option<Box<Map<String, Value>>>,
}

impl CliError {
    pub fn new(code: impl Into<String>, exit: i32, message: impl Into<String>) -> Self {
        CliError {
            code: code.into(),
            exit,
            message: message.into(),
            detail: None,
        }
    }

    /// Wrong usage (exit 2).
    pub fn usage(message: impl Into<String>) -> Self {
        Self::new("usage", code::USAGE, message)
    }

    /// A command this build does not run yet, or a hub without the feature (exit 1, v2's word).
    pub fn not_available(message: impl Into<String>) -> Self {
        Self::new("not-available", code::FAILED, message)
    }

    /// Something failed here (exit 1).
    pub fn failed(message: impl Into<String>) -> Self {
        Self::new("failed", code::FAILED, message)
    }

    /// An error from the hub, by its code (plan/11 §4.4; `NOT_FOUND`'s word names `detail.what`:
    /// `no-chat`).
    pub fn hub(
        code: ErrorCode,
        message: impl Into<String>,
        detail: Option<Map<String, Value>>,
    ) -> Self {
        let what = detail
            .as_ref()
            .and_then(|d| d.get("what"))
            .and_then(Value::as_str)
            .map(str::to_string);
        CliError {
            code: code.word(what.as_deref()),
            exit: code.exit(),
            message: message.into(),
            detail: detail.map(Box::new),
        }
    }

    /// A state no hub sent (not running, disconnected, a pipe of another user, Ctrl+C).
    pub fn client(code: ClientCode, message: impl Into<String>) -> Self {
        Self::new(code.word(), code.exit(), message)
    }
}

impl From<LinkError> for CliError {
    fn from(e: LinkError) -> Self {
        let message = e.to_string();
        match e {
            LinkError::Hub {
                code: Some(code),
                message,
                detail,
                retry_after_ms,
            } => {
                let mut err = CliError::hub(code, message, detail);
                if let Some(ms) = retry_after_ms {
                    err.detail
                        .get_or_insert_with(Box::default)
                        .insert("retryAfterMs".into(), ms.into());
                }
                err
            }
            other => CliError {
                code: other.word(),
                exit: other.exit(),
                message,
                detail: None,
            },
        }
    }
}

impl std::fmt::Display for CliError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for CliError {}
