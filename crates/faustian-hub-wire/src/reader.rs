//! Reading (plan/05-deep §3.1, §3.8.1 rule 8): the hub's side of a connection, and agent stdout.
//!
//! Both are **cursor readers**: bytes go into `faustian-proto`'s sans-IO decoders as they arrive,
//! and each decoder remembers how far it has looked for the next newline (or frame end), so a line
//! of n bytes costs O(n) however it is cut. v2's old reader (`buffer += chunk` and `indexOf('\n')`
//! from position 0 on every chunk, `hub.js:1030-1036`) rescanned the whole line per 64 KiB read:
//! 0.73 / 4.9 / 5.9 s for one big line in plan/05-deep's measurement, against 0.01 / 0.11 / 0.18 s.
//! `tests/acceptance.rs` measures this reader on a 50 MB line.
//!
//! - [`ConnReader`]: a client connection. It tells NDJSON from framed by the first bytes
//!   ([`faustian_proto::detect`]), holds at most [`PRE_AUTH_CAP`] bytes until the handshake is
//!   over, then the protocol's limits (16 MiB line or frame, then `bye TOO_LARGE`).
//! - [`LineReader`]: an agent's stdout (ACP, one JSON object per line). Agents are never blocked
//!   (rule 4), so a line over the limit is skipped, not fatal: the reader drops bytes up to the next
//!   newline and goes on.

use faustian_proto::frame::{Frame, FrameDecoder};
use faustian_proto::{CodecError, ErrorCode, Framing, Msg, NdjsonDecoder, detect};
use serde_json::{Map, Value};
use std::io;
use tokio::io::{AsyncRead, AsyncReadExt};

/// What a connection may make the hub hold before its handshake is over (a hello is a few
/// hundred bytes): the same cap the client keeps for the welcome (`faustian_link::codec`).
pub const PRE_AUTH_CAP: usize = faustian_link::codec::PRE_AUTH_CAP;

/// One read from the OS.
pub const READ_CHUNK: usize = 64 * 1024;

/// One thing a client sent.
#[allow(clippy::large_enum_variant)] // as faustian_proto::Frame: moved once
#[derive(Debug, Clone, PartialEq)]
pub enum Incoming {
    Msg(Msg),
    /// A binary frame (framed only).
    Bin {
        header: Map<String, Value>,
        body: Vec<u8>,
    },
    Ping(u64),
    Pong(u64),
}

/// Why reading a connection stopped.
#[derive(Debug)]
pub enum ReadEnd {
    /// The client closed.
    Eof,
    Io(io::Error),
    /// The stream cannot be read further. `bye` is the code to close with, when the client can
    /// still be told (`TOO_LARGE`); `None` for a stream that is not Faustian at all.
    Fatal {
        bye: Option<ErrorCode>,
        why: String,
    },
}

impl std::fmt::Display for ReadEnd {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ReadEnd::Eof => f.write_str("closed by the client"),
            ReadEnd::Io(e) => write!(f, "{e}"),
            ReadEnd::Fatal { why, .. } => f.write_str(why),
        }
    }
}

enum Dec {
    Detecting(Vec<u8>),
    Ndjson(NdjsonDecoder),
    Framed(FrameDecoder),
}

/// The hub's reader of one client connection.
pub struct ConnReader<R> {
    inner: R,
    dec: Dec,
    cap: Option<usize>,
    buf: Box<[u8]>,
    bytes_in: u64,
    dropped: u64,
    repaired: u64,
}

impl<R: AsyncRead + Unpin> ConnReader<R> {
    /// A new connection: framing unknown, pre-auth cap on.
    pub fn new(inner: R) -> Self {
        ConnReader {
            inner,
            dec: Dec::Detecting(Vec::new()),
            cap: Some(PRE_AUTH_CAP),
            buf: vec![0; READ_CHUNK].into_boxed_slice(),
            bytes_in: 0,
            dropped: 0,
            repaired: 0,
        }
    }

    /// Another pre-auth cap (`None`: none).
    pub fn with_cap(mut self, cap: Option<usize>) -> Self {
        self.cap = cap;
        self
    }

    /// The handshake is over: the protocol's limits from now on.
    pub fn lift_cap(&mut self) {
        self.cap = None;
    }

    /// The framing, once the first bytes told it.
    pub fn framing(&self) -> Option<Framing> {
        match self.dec {
            Dec::Detecting(_) => None,
            Dec::Ndjson(_) => Some(Framing::Ndjson),
            Dec::Framed(_) => Some(Framing::Framed),
        }
    }

    /// Bytes read from the OS so far.
    pub fn bytes_in(&self) -> u64 {
        self.bytes_in
    }

    /// Lines or frames that were not messages, or frames of an unknown kind, dropped.
    pub fn dropped(&self) -> u64 {
        self.dropped
    }

    /// NDJSON lines read only after repairing Node's lone surrogates.
    pub fn repaired(&self) -> u64 {
        self.repaired
    }

    /// Bytes held that are not yet a whole message.
    pub fn held(&self) -> usize {
        match &self.dec {
            Dec::Detecting(b) => b.len(),
            Dec::Ndjson(d) => d.buffered(),
            Dec::Framed(d) => d.buffered(),
        }
    }

    /// The next message, ping or binary frame.
    pub async fn next(&mut self) -> Result<Incoming, ReadEnd> {
        loop {
            if let Some(item) = self.decoded()? {
                return Ok(item);
            }
            let n = self.inner.read(&mut self.buf).await.map_err(ReadEnd::Io)?;
            if n == 0 {
                return Err(ReadEnd::Eof);
            }
            self.bytes_in += n as u64;
            let bytes = &self.buf[..n];
            match &mut self.dec {
                Dec::Detecting(first) => {
                    first.extend_from_slice(bytes);
                    match detect(first) {
                        None => {}
                        Some(Err(e)) => {
                            return Err(ReadEnd::Fatal {
                                bye: None,
                                why: e.to_string(),
                            });
                        }
                        Some(Ok(f)) => {
                            let first = std::mem::take(first);
                            self.dec = match f {
                                Framing::Ndjson => {
                                    let mut d = NdjsonDecoder::new();
                                    d.push(&first);
                                    Dec::Ndjson(d)
                                }
                                Framing::Framed => {
                                    let mut d = FrameDecoder::new();
                                    d.push(&first);
                                    Dec::Framed(d)
                                }
                            };
                        }
                    }
                }
                Dec::Ndjson(d) => d.push(bytes),
                Dec::Framed(d) => d.push(bytes),
            }
            if let Some(cap) = self.cap
                && self.held() > cap
            {
                return Err(ReadEnd::Fatal {
                    bye: Some(ErrorCode::TooLarge),
                    why: format!(
                        "{} bytes before the handshake was over; at most {cap} are read",
                        self.held()
                    ),
                });
            }
        }
    }

    fn decoded(&mut self) -> Result<Option<Incoming>, ReadEnd> {
        let fatal = |e: CodecError| ReadEnd::Fatal {
            bye: e.bye_code(),
            why: e.to_string(),
        };
        loop {
            match &mut self.dec {
                Dec::Detecting(_) => return Ok(None),
                Dec::Ndjson(d) => {
                    let line = match d.next_line() {
                        None => return Ok(None),
                        Some(Err(e)) => return Err(fatal(e)),
                        Some(Ok(line)) => line,
                    };
                    match serde_json::from_slice::<Msg>(line) {
                        Ok(m) => return Ok(Some(Incoming::Msg(m))),
                        Err(_) => {
                            // v2 clients run on Node, which writes lone surrogates as escapes.
                            let fixed = faustian_link::lossy::repair(line)
                                .and_then(|l| serde_json::from_slice::<Msg>(&l).ok());
                            match fixed {
                                Some(m) => {
                                    self.repaired += 1;
                                    return Ok(Some(Incoming::Msg(m)));
                                }
                                None => self.dropped += 1,
                            }
                        }
                    }
                }
                Dec::Framed(d) => match d.next_frame() {
                    None => return Ok(None),
                    Some(Err(e)) if e.is_fatal() => return Err(fatal(e)),
                    Some(Err(_)) | Some(Ok(Frame::Unknown { .. })) => self.dropped += 1,
                    Some(Ok(Frame::Msg(m))) => return Ok(Some(Incoming::Msg(m))),
                    Some(Ok(Frame::Bin { header, body })) => {
                        return Ok(Some(Incoming::Bin { header, body }));
                    }
                    Some(Ok(Frame::Ping(t))) => return Ok(Some(Incoming::Ping(t))),
                    Some(Ok(Frame::Pong(t))) => return Ok(Some(Incoming::Pong(t))),
                },
            }
        }
    }
}

/// The longest line read from an agent's stdout (ACP). Tool results can be large (a whole file
/// read back); a longer line is skipped and counted, the agent goes on.
pub const AGENT_MAX_LINE: usize = 64 * 1024 * 1024;

/// Reads an agent's stdout line by line, at full speed, with a cursor.
pub struct LineReader<R> {
    inner: R,
    dec: NdjsonDecoder,
    max_line: usize,
    buf: Box<[u8]>,
    /// Bytes read but not yet given to the decoder (the rest of a chunk after a newline).
    rest: Vec<u8>,
    rest_at: usize,
    /// Dropping bytes up to the next newline (after a line over the limit).
    skipping: bool,
    /// The last push to the decoder ended with a newline.
    last_push_ended_a_line: bool,
    skipped: u64,
    bytes_in: u64,
}

impl<R: AsyncRead + Unpin> LineReader<R> {
    pub fn new(inner: R) -> Self {
        Self::with_max_line(inner, AGENT_MAX_LINE)
    }

    pub fn with_max_line(inner: R, max_line: usize) -> Self {
        LineReader {
            inner,
            dec: NdjsonDecoder::with_max_line(max_line),
            max_line,
            buf: vec![0; READ_CHUNK].into_boxed_slice(),
            rest: Vec::new(),
            rest_at: 0,
            skipping: false,
            last_push_ended_a_line: false,
            skipped: 0,
            bytes_in: 0,
        }
    }

    /// Lines over the limit that were skipped.
    pub fn skipped(&self) -> u64 {
        self.skipped
    }

    pub fn bytes_in(&self) -> u64 {
        self.bytes_in
    }

    /// The next line (without its newline and a trailing CR; blank lines are skipped). `None` at
    /// the end of the stream; a last line without a newline is not given (ACP ends every
    /// message with one).
    pub async fn next_line(&mut self) -> io::Result<Option<Vec<u8>>> {
        loop {
            match self.dec.next_line() {
                Some(Ok(line)) => return Ok(Some(line.to_vec())),
                Some(Err(_)) => {
                    // Over the limit. The decoder is closed; start a new one past this line.
                    self.skipped += 1;
                    self.dec = NdjsonDecoder::with_max_line(self.max_line);
                    // A line refused at its newline is over: what follows is the next line. One
                    // refused before its newline still has bytes to come.
                    self.skipping = !self.last_push_ended_a_line;
                }
                None => {}
            }
            // Feed the decoder up to and including the next newline, so a line refused at its
            // newline never takes the lines after it in the same read with it.
            if self.rest_at == self.rest.len() {
                let n = self.inner.read(&mut self.buf).await?;
                if n == 0 {
                    return Ok(None);
                }
                self.bytes_in += n as u64;
                self.rest.clear();
                self.rest.extend_from_slice(&self.buf[..n]);
                self.rest_at = 0;
            }
            let pending = &self.rest[self.rest_at..];
            let (take, ends_line) = match pending.iter().position(|&b| b == b'\n') {
                Some(i) => (i + 1, true),
                None => (pending.len(), false),
            };
            if self.skipping {
                if ends_line {
                    self.skipping = false;
                }
            } else {
                self.dec.push(&pending[..take]);
            }
            self.last_push_ended_a_line = ends_line;
            self.rest_at += take;
        }
    }
}
