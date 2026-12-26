//! "Ekip": a chat started with `team: true` gets the hub's MCP server, through which its agent
//! sees the other team chats (`list_chats`, `read_chat`).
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
//!   data root. It limits what the tools offer.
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
/// The longest line either side reads.
pub const LINE_MAX: usize = 256 * 1024;

/// The team's limits, in one place.
pub mod limits {
    /// The most items `read_chat` gives.
    pub const READ_TAIL: usize = 50;
    /// The items `read_chat` gives when `tail` is not given.
    pub const READ_DEFAULT: usize = 20;
    /// The most characters of text `read_chat` gives (the oldest items go first).
    pub const READ_CHARS: usize = 20_000;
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
