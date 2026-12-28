//! "Ekip": a chat started with `team: true` gets the hub's MCP server, through which its agent
//! sees the other team chats (`list_chats`, `read_chat`), writes to them (`send_message`) and
//! starts new ones (`start_agent`). The user turns a chat's team on or off (`chat.team`) and
//! stops a team (`team.stop`: a chat and the chats its agents started, down the chain).
//!
//! - **Starting agents:** a started chat works with its starter's account, in its starter's
//!   folder or one inside it, or in a known project (a folder the hub's chats work in) itself,
//!   never Faustian's data, nor the root or the home unless it works there (checked on the real
//!   paths: a link cannot lead out); it is a team chat, says who started it (`startedBy`, a
//!   `started_by` notice), and its first message is the starter's team message (its answer goes
//!   back). A chat starts at most
//!   [`limits::CHILDREN`] open chats, a chain is at most [`limits::DEPTH`] starts deep, the hub
//!   has at most [`limits::busy`] open started chats, and a start counts as a message for the
//!   rate. A chat whose starter is closed or deleted stays open but starts none.
//!
//! - **Transport:** the agent runs `faustiand mcp` as a stdio MCP server (ACP `mcpServers`; the
//!   one kind every agent takes). That process only translates: each tool call goes to the hub
//!   over a second local socket, the team socket (`R/remote/team.sock`, owner-only; on Windows a
//!   named pipe with the hub's own pipe name and `-team`), which answers only the team ops. The
//!   hub's cookie is never given to it: the cookie opens every op (a mode choice among them).
//! - **Identity:** the hub makes a random token (256 bits) for each session of a team chat and
//!   gives it only in that agent's environment ([`TOKEN_ENV`]). The first line on the team
//!   socket is the token; the hub knows the caller from it and checks it again at every call
//!   (compared in constant time). It is kept only in memory: never in a chat's file, the log,
//!   an item, an answer or an error. A chat closed or deleted, a session that ended or a hub
//!   that started again: the token no longer opens anything.
//! - This is not a sandbox: the agent runs as the same user, who can read the cookie in the
//!   data root, or another process's environment (`ps -E`; the token is in the MCP process's).
//!   It limits what the tools offer. ACP gives a stdio server only a command, arguments and an
//!   environment, and the agent (not the hub) starts it, so no other way reaches it cleanly:
//!   arguments show in `ps` even without `-E`, and the agent may start it again.
//! - **Loops:** a message an agent sends counts one more than the message that started its turn
//!   (the user's count 0); past [`limits::hops`] it is refused (`team_hops`) and the chat says
//!   the chain stopped. A turn's answer goes back to who sent its message, but an answer to an
//!   answer does not go by itself. Each chat sends at most [`limits::RATE`] in
//!   [`limits::RATE_SECONDS`] s and has at most [`limits::PENDING`] waiting for an answer.
//!
//! The team socket's lines (JSON, one per line, at most [`LINE_MAX`] bytes): first `{"token"}`,
//! answered `{"ok": true}` or `{"error"}` (then closed); then `{"id", "op", "args"}`, answered
//! `{"id", "result"}` or `{"id", "error": {"code", "args", "message"}}`.

use faustian_link::discover::Address;
use std::path::Path;
use tokio::io::{AsyncBufRead, AsyncBufReadExt};

/// The environment variable that carries the chat's token to `faustiand mcp`.
pub const TOKEN_ENV: &str = "FAUSTIAN_TEAM_TOKEN";
/// The environment variable that carries the team socket's address to `faustiand mcp`.
pub const ADDRESS_ENV: &str = "FAUSTIAN_TEAM_ADDRESS";
/// The longest line either side reads: a message of [`limits::TEXT_MAX`] fits whatever its
/// characters, even with each written as a JSON escape (`\uXXXX`, six bytes for each unit).
pub const LINE_MAX: usize = 1024 * 1024;

/// The team's limits, in one place.
pub mod limits {
    /// The most items `read_chat` gives (`limit`, v2's).
    pub const READ_LIMIT: usize = 100;
    /// The items `read_chat` gives when `limit` is not given.
    pub const READ_DEFAULT: usize = 20;
    /// The longest text `read_chat` keeps of an item when `maxChars` is not given, and the
    /// least and most it takes (v2's).
    pub const READ_ITEM_CHARS: usize = 2000;
    pub const READ_ITEM_MIN: usize = 100;
    pub const READ_ITEM_MAX: usize = 20_000;
    /// The longest a tool call's title is kept (v2's).
    pub const READ_TITLE_CHARS: usize = 300;
    /// The most characters of text a page of `read_chat` gives in all, so it fits the team's
    /// line ([`super::LINE_MAX`]): the oldest of the page go first, and `nextBefore` says where
    /// the rest is.
    pub const READ_CHARS: usize = 60_000;
    /// The longest message `send_message` takes, and `start_agent`'s first message: v2's
    /// (`maxLength` of `chat.send`'s text and `agent.start`'s prompt), counted as v2 counted a
    /// string's length (UTF-16 units).
    pub const TEXT_MAX: usize = 100_000;
    /// The most messages a chat sends in [`RATE_SECONDS`].
    pub const RATE: usize = 10;
    pub const RATE_SECONDS: u64 = 60;
    /// The most messages of a chat waiting for their answer.
    pub const PENDING: usize = 5;
    /// How long `send_message` with `wait` waits when not told (s), and at most.
    pub const WAIT_DEFAULT: u64 = 45;
    pub const WAIT_MAX: u64 = 600;
    /// The most open chats one chat's agent started.
    pub const CHILDREN: usize = 3;
    /// The deepest a chain of starts goes (the user's chat 0, a chat its agent started 1, …).
    pub const DEPTH: u32 = 2;
    /// The most open chats agents started, in the hub: 8, or `FAUSTIAN_TEAM_BUSY` (a test sets
    /// it short).
    pub fn busy() -> usize {
        std::env::var("FAUSTIAN_TEAM_BUSY")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(8)
    }
    /// The longest chain of agents' messages: 8, or `FAUSTIAN_TEAM_HOPS` (a test sets it short).
    pub fn hops() -> u32 {
        std::env::var("FAUSTIAN_TEAM_HOPS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(8)
    }
}

/// Whether a chat that sent at `sent` (oldest first) may send at `now`: then `now` is counted.
/// Times older than [`limits::RATE_SECONDS`] are forgotten.
pub fn may_send(
    sent: &mut std::collections::VecDeque<std::time::Instant>,
    now: std::time::Instant,
) -> bool {
    let window = std::time::Duration::from_secs(limits::RATE_SECONDS);
    while sent
        .front()
        .is_some_and(|t| now.saturating_duration_since(*t) >= window)
    {
        sent.pop_front();
    }
    if sent.len() >= limits::RATE {
        return false;
    }
    sent.push_back(now);
    true
}

/// The team socket of the hub whose main address is `main` and data root `root`.
pub fn address(root: &Path, main: &Address) -> Address {
    match main {
        Address::Pipe(name) => Address::Pipe(format!("{name}-team")),
        Address::Socket(_) => Address::Socket(root.join("remote").join("team.sock")),
    }
}

/// The address as [`ADDRESS_ENV`] carries it.
pub fn address_text(a: &Address) -> String {
    match a {
        Address::Pipe(name) => name.clone(),
        Address::Socket(p) => p.to_string_lossy().into_owned(),
    }
}

/// [`address_text`] read back: a pipe name starts with `\\.\pipe\`.
pub fn address_from(text: &str) -> Address {
    if text.starts_with(r"\\.\pipe\") {
        Address::Pipe(text.to_string())
    } else {
        Address::Socket(text.into())
    }
}

/// The next line (without its end), none at the end of the stream; a longer one than `max`
/// is an error.
pub async fn read_line<R: AsyncBufRead + Unpin>(
    r: &mut R,
    max: usize,
) -> std::io::Result<Option<String>> {
    let mut line = Vec::new();
    loop {
        let buf = r.fill_buf().await?;
        if buf.is_empty() {
            return Ok((!line.is_empty()).then(|| String::from_utf8_lossy(&line).into_owned()));
        }
        let (take, done) = match buf.iter().position(|&b| b == b'\n') {
            Some(i) => (i + 1, true),
            None => (buf.len(), false),
        };
        line.extend_from_slice(&buf[..take]);
        r.consume(take);
        if line.len() > max + 1 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "a line too long",
            ));
        }
        if done {
            line.pop();
            if line.last() == Some(&b'\r') {
                line.pop();
            }
            return Ok(Some(String::from_utf8_lossy(&line).into_owned()));
        }
    }
}

/// Whether two tokens are the same, in a time that does not say where they differ.
pub fn same_token(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |d, (x, y)| d | (x ^ y)) == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_team_socket_sits_beside_the_hubs_own() {
        let root = Path::new("/r");
        assert_eq!(
            address(root, &Address::Socket("/r/remote/hub.sock".into())),
            Address::Socket("/r/remote/team.sock".into())
        );
        let pipe = address(root, &Address::Pipe(r"\\.\pipe\faustian-x".into()));
        assert_eq!(pipe, Address::Pipe(r"\\.\pipe\faustian-x-team".into()));
        for a in [pipe, Address::Socket("/r/remote/team.sock".into())] {
            assert_eq!(address_from(&address_text(&a)), a);
        }
    }

    #[test]
    fn a_chat_sends_at_most_so_many_a_minute() {
        let mut sent = std::collections::VecDeque::new();
        let t0 = std::time::Instant::now();
        for _ in 0..limits::RATE {
            assert!(may_send(&mut sent, t0));
        }
        assert!(!may_send(&mut sent, t0), "one too many");
        assert_eq!(sent.len(), limits::RATE, "a refused one is not counted");
        let later = t0 + std::time::Duration::from_secs(limits::RATE_SECONDS);
        assert!(may_send(&mut sent, later), "a minute on");
        assert_eq!(sent.len(), 1);
    }

    #[test]
    fn tokens_are_compared_whole() {
        assert!(same_token("ab12", "ab12"));
        assert!(!same_token("ab12", "ab13"));
        assert!(!same_token("ab12", "ab1"));
        assert!(!same_token("", "a"));
    }

    #[tokio::test]
    async fn lines_are_read_one_at_a_time_and_a_long_one_is_refused() {
        let mut r = tokio::io::BufReader::new(&b"one\r\ntwo\nlast"[..]);
        assert_eq!(read_line(&mut r, 10).await.unwrap().as_deref(), Some("one"));
        assert_eq!(read_line(&mut r, 10).await.unwrap().as_deref(), Some("two"));
        assert_eq!(
            read_line(&mut r, 10).await.unwrap().as_deref(),
            Some("last")
        );
        assert_eq!(read_line(&mut r, 10).await.unwrap(), None);
        let mut long = tokio::io::BufReader::with_capacity(4, &b"0123456789abc\n"[..]);
        assert!(read_line(&mut long, 10).await.is_err());
    }
}
