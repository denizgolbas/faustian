//! What a Link call can fail with, and its CLI word and exit (plan/11 §4.4; the words and exits come
//! from `faustian-proto`'s generated tables, never from a second table here).

use faustian_proto::{ClientCode, ErrorCode};
use serde_json::{Map, Value};
use std::fmt;
use std::io;

/// What a connection the hub closed before its welcome says ([`LinkError::NotRunning`]).
pub const CLOSED_BEFORE_WELCOME: &str = "the hub closed the connection before its welcome";

/// Why a Link operation failed.
#[derive(Debug)]
pub enum LinkError {
    /// No hub answers at the address (no socket, no pipe, connection refused, ssh could not reach
    /// a `faustian` on the other side). CLI `not-running`, exit 3.
    NotRunning(String),
    /// The connection went away during a call, or while reconnecting. CLI `disconnected`, exit 3.
    Disconnected(String),
    /// Windows: the pipe's server runs as another user (a squatter). Nothing was written to it.
    /// CLI `wrong-owner`, exit 5.
    WrongOwner(String),
    /// The hub refused the local cookie (`bye UNAUTHENTICATED`), or there is no cookie to answer
    /// its nonce with. CLI `unauthenticated`, exit 5.
    Unauthenticated(String),
    /// The hub's protocol is too old, or it is not a Faustian hub. CLI `protocol`, exit 10.
    Protocol { hub: u64, ours: u32, why: String },
    /// No answer before the deadline. CLI `timeout`, exit 124.
    Timeout(String),
    /// The hub answered `ok: false` (or closed with a `bye` carrying a code). `code` is `None` for
    /// a v2 hub's error without a code (v2's CLI maps those by text; the CLI's compat layer does).
    Hub {
        code: Option<ErrorCode>,
        message: String,
        detail: Option<Map<String, Value>>,
        retry_after_ms: Option<u64>,
    },
    /// Anything else from the operating system (spawning ssh, reading the cookie file).
    Io(io::Error),
}

impl LinkError {
    /// The CLI's exit code (plan/11 §4.4).
    pub fn exit(&self) -> i32 {
        match self {
            LinkError::NotRunning(_) => ClientCode::NotRunning.exit(),
            LinkError::Disconnected(_) => ClientCode::Disconnected.exit(),
            LinkError::WrongOwner(_) => ClientCode::WrongOwner.exit(),
            LinkError::Unauthenticated(_) => ErrorCode::Unauthenticated.exit(),
            LinkError::Protocol { .. } => ErrorCode::Protocol.exit(),
            LinkError::Timeout(_) => ErrorCode::Timeout.exit(),
            LinkError::Hub { code, .. } => code.map_or(ErrorCode::Failed.exit(), |c| c.exit()),
            LinkError::Io(_) => ErrorCode::Failed.exit(),
        }
    }

    /// The CLI's `error.code` word (plan/11 §4.4).
    pub fn word(&self) -> String {
        match self {
            LinkError::NotRunning(_) => ClientCode::NotRunning.word().into(),
            LinkError::Disconnected(_) => ClientCode::Disconnected.word().into(),
            LinkError::WrongOwner(_) => ClientCode::WrongOwner.word().into(),
            LinkError::Unauthenticated(_) => ErrorCode::Unauthenticated.word(None),
            LinkError::Protocol { .. } => ErrorCode::Protocol.word(None),
            LinkError::Timeout(_) => ErrorCode::Timeout.word(None),
            LinkError::Hub { code, detail, .. } => {
                let what = detail
                    .as_ref()
                    .and_then(|d| d.get("what"))
                    .and_then(Value::as_str);
                code.unwrap_or(ErrorCode::Failed).word(what)
            }
            LinkError::Io(_) => ErrorCode::Failed.word(None),
        }
    }

    /// The hub's code, when the hub gave one.
    pub fn code(&self) -> Option<ErrorCode> {
        match self {
            LinkError::Hub { code, .. } => *code,
            LinkError::Unauthenticated(_) => Some(ErrorCode::Unauthenticated),
            LinkError::Protocol { .. } => Some(ErrorCode::Protocol),
            LinkError::Timeout(_) => Some(ErrorCode::Timeout),
            _ => None,
        }
    }

    /// Whether the other side closed the connection before its welcome, however the system says
    /// so: a write or a read on it failed (`disconnected`), the pipe or socket was closed under it
    /// (an I/O error: Windows' "the pipe is being closed", 232, is a broken pipe), or the stream
    /// ended ([`CLOSED_BEFORE_WELCOME`]). A hub that is stopping as it is reached says so; a
    /// moment later the next one answers, or nothing is there.
    pub fn closed_before_welcome(&self) -> bool {
        match self {
            LinkError::Disconnected(_) => true,
            LinkError::NotRunning(why) => why.starts_with(CLOSED_BEFORE_WELCOME),
            LinkError::Io(e) => matches!(
                e.kind(),
                io::ErrorKind::ConnectionReset
                    | io::ErrorKind::ConnectionAborted
                    | io::ErrorKind::BrokenPipe
                    | io::ErrorKind::UnexpectedEof
            ),
            _ => false,
        }
    }

    /// Whether a reconnect may help: the hub went away or is restarting. A refused cookie, a
    /// squatted pipe or a protocol mismatch would only be refused again.
    pub fn may_retry(&self) -> bool {
        match self {
            LinkError::NotRunning(_) | LinkError::Disconnected(_) | LinkError::Timeout(_) => true,
            LinkError::Hub { code, .. } => matches!(
                code,
                Some(ErrorCode::Draining | ErrorCode::TooSlow | ErrorCode::Internal)
            ),
            LinkError::Io(e) => matches!(
                e.kind(),
                io::ErrorKind::ConnectionReset
                    | io::ErrorKind::ConnectionAborted
                    | io::ErrorKind::BrokenPipe
                    | io::ErrorKind::UnexpectedEof
            ),
            _ => false,
        }
    }

    /// A `bye` from the hub, as an error.
    pub(crate) fn from_bye(code: ErrorCode, error: Option<String>) -> LinkError {
        let message =
            error.unwrap_or_else(|| format!("the hub closed the connection ({})", code.as_str()));
        match code {
            ErrorCode::Unauthenticated => LinkError::Unauthenticated(message),
            ErrorCode::Protocol => LinkError::Protocol {
                hub: 0,
                ours: faustian_proto::PROTOCOL,
                why: message,
            },
            code => LinkError::Hub {
                code: Some(code),
                message,
                detail: None,
                retry_after_ms: None,
            },
        }
    }
}

impl fmt::Display for LinkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LinkError::NotRunning(why) => write!(f, "Faustian is not running ({why})"),
            LinkError::Disconnected(why) => write!(f, "disconnected from Faustian ({why})"),
            LinkError::WrongOwner(why) => write!(f, "not connecting: {why}"),
            LinkError::Unauthenticated(why) => write!(f, "unauthenticated: {why}"),
            LinkError::Protocol { hub, ours, why } => {
                write!(
                    f,
                    "this Faustian speaks protocol {hub}, this client {ours}: {why}"
                )
            }
            LinkError::Timeout(why) => write!(f, "timed out: {why}"),
            LinkError::Hub { message, .. } => f.write_str(message),
            LinkError::Io(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for LinkError {}

impl From<io::Error> for LinkError {
    fn from(e: io::Error) -> Self {
        LinkError::Io(e)
    }
}

impl Clone for LinkError {
    fn clone(&self) -> Self {
        match self {
            LinkError::NotRunning(s) => LinkError::NotRunning(s.clone()),
            LinkError::Disconnected(s) => LinkError::Disconnected(s.clone()),
            LinkError::WrongOwner(s) => LinkError::WrongOwner(s.clone()),
            LinkError::Unauthenticated(s) => LinkError::Unauthenticated(s.clone()),
            LinkError::Protocol { hub, ours, why } => LinkError::Protocol {
                hub: *hub,
                ours: *ours,
                why: why.clone(),
            },
            LinkError::Timeout(s) => LinkError::Timeout(s.clone()),
            LinkError::Hub {
                code,
                message,
                detail,
                retry_after_ms,
            } => LinkError::Hub {
                code: *code,
                message: message.clone(),
                detail: detail.clone(),
                retry_after_ms: *retry_after_ms,
            },
            LinkError::Io(e) => LinkError::Io(io::Error::new(e.kind(), e.to_string())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_connection_closed_before_its_welcome_is_known_however_the_system_says_it() {
        for closed in [
            LinkError::Disconnected("Broken pipe (os error 32)".into()),
            LinkError::Io(io::Error::new(
                io::ErrorKind::BrokenPipe,
                "The pipe is being closed. (os error 232)",
            )),
            LinkError::Io(io::Error::new(io::ErrorKind::ConnectionReset, "reset")),
            LinkError::NotRunning(CLOSED_BEFORE_WELCOME.into()),
        ] {
            assert!(closed.closed_before_welcome(), "{closed:?}");
        }
        for other in [
            LinkError::NotRunning("no hub at /r/remote/hub.sock".into()),
            LinkError::WrongOwner("not ours".into()),
            LinkError::Unauthenticated("cookie".into()),
            LinkError::Timeout("no welcome".into()),
            LinkError::Io(io::Error::new(io::ErrorKind::PermissionDenied, "denied")),
        ] {
            assert!(!other.closed_before_welcome(), "{other:?}");
        }
    }

    #[test]
    fn words_and_exits_come_from_the_generated_tables() {
        assert_eq!(
            (
                LinkError::NotRunning("x".into()).word(),
                LinkError::NotRunning("x".into()).exit()
            ),
            ("not-running".into(), 3)
        );
        assert_eq!(LinkError::Disconnected("x".into()).exit(), 3);
        assert_eq!(
            (
                LinkError::WrongOwner("x".into()).word(),
                LinkError::WrongOwner("x".into()).exit()
            ),
            ("wrong-owner".into(), 5)
        );
        let bye = LinkError::from_bye(ErrorCode::Unauthenticated, None);
        assert_eq!((bye.word(), bye.exit()), ("unauthenticated".into(), 5));
        assert!(!bye.may_retry(), "a refused cookie is refused again");
        let proto = LinkError::from_bye(ErrorCode::Protocol, Some("old".into()));
        assert_eq!(proto.exit(), 10);
        // A v2 window met the v3 hub (HUB-15): no dialling again, it would hear the same.
        let owns = LinkError::from_bye(ErrorCode::V3Owns, Some("managed by Faustian 3".into()));
        assert!(!owns.may_retry());
        assert_eq!((owns.word(), owns.exit()), ("v3-owns".into(), 10));
        let mut detail = Map::new();
        detail.insert("what".into(), "chat".into());
        let nf = LinkError::Hub {
            code: Some(ErrorCode::NotFound),
            message: "no chat".into(),
            detail: Some(detail),
            retry_after_ms: None,
        };
        assert_eq!((nf.word(), nf.exit()), ("no-chat".into(), 4));
        let v2 = LinkError::Hub {
            code: None,
            message: "no chat named x".into(),
            detail: None,
            retry_after_ms: None,
        };
        assert_eq!((v2.word(), v2.exit()), ("failed".into(), 1));
        let draining = LinkError::from_bye(ErrorCode::Draining, None);
        assert!(draining.may_retry());
        assert_eq!(draining.exit(), 3);
    }
}
