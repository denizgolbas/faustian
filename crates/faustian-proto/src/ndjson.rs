//! The NDJSON codec (plan/05-deep §3.1): one JSON object per line. v2 Link clients (protocol 3)
//! and quick scripts (`socat`) speak it. Hand-written; the limits come from `generated::wire`.
//!
//! The decoder takes bytes as they arrive ([`NdjsonDecoder::push`]) and keeps a cursor, so each
//! byte is scanned for a newline once however the line is cut: reading a line of n bytes is O(n),
//! not O(n²). (v2's hub reads the same way since `remote/lines.js`; plan/05-deep §3.1 still cites
//! the older `hub.js:1030` scan.)

use crate::Msg;
use crate::error::CodecError;
use crate::generated::wire::MAX_LINE;

/// Reads messages from an NDJSON byte stream.
#[derive(Debug)]
pub struct NdjsonDecoder {
    buf: Vec<u8>,
    /// Where the next line starts in `buf`.
    start: usize,
    /// How far from `start` there is surely no newline.
    scanned: usize,
    max_line: usize,
    closed: bool,
}

impl Default for NdjsonDecoder {
    fn default() -> Self {
        Self::new()
    }
}

impl NdjsonDecoder {
    /// A decoder with the protocol's line limit (`x-wire` maxLine, 16 MiB).
    pub fn new() -> Self {
        Self::with_max_line(MAX_LINE)
    }

    /// A decoder with another line limit (in bytes, without the newline).
    pub fn with_max_line(max_line: usize) -> Self {
        NdjsonDecoder {
            buf: Vec::new(),
            start: 0,
            scanned: 0,
            max_line,
            closed: false,
        }
    }

    /// Adds bytes read from the connection. Ignored after a fatal error.
    pub fn push(&mut self, bytes: &[u8]) {
        if self.closed {
            return;
        }
        // Drop what was read before growing, so the buffer holds at most about one line.
        if self.start > 0 && (self.start == self.buf.len() || self.start >= self.buf.len() / 2) {
            self.buf.drain(..self.start);
            self.start = 0;
        }
        self.buf.extend_from_slice(bytes);
    }

    /// Bytes held that are not yet a whole line.
    pub fn buffered(&self) -> usize {
        self.buf.len() - self.start
    }

    /// True after a fatal error: nothing more is read.
    pub fn is_closed(&self) -> bool {
        self.closed
    }

    /// The next whole line, without its newline and a trailing CR; empty lines are skipped.
    /// `None` when more bytes are needed.
    pub fn next_line(&mut self) -> Option<Result<&[u8], CodecError>> {
        loop {
            if self.closed {
                return None;
            }
            let pending = self.buf.len() - self.start;
            let found = memchr(b'\n', &self.buf[self.start + self.scanned..]);
            let Some(at) = found.map(|i| self.scanned + i) else {
                self.scanned = pending;
                // One byte more than the limit may be the CR of a line that is just within it.
                if pending > self.max_line.saturating_add(1) {
                    return Some(Err(self.close(pending)));
                }
                return None;
            };
            let line_start = self.start;
            self.start += at + 1;
            self.scanned = 0;
            let mut line = &self.buf[line_start..line_start + at];
            if let [rest @ .., b'\r'] = line {
                line = rest;
            }
            if line.len() > self.max_line {
                return Some(Err(self.close(line.len())));
            }
            if line.iter().all(u8::is_ascii_whitespace) {
                continue;
            }
            let line = &self.buf[line_start..line_start + line.len()];
            return Some(Ok(line));
        }
    }

    /// The next message. A line that is not a message gives `Err(CodecError::Json)` and reading
    /// goes on; an unknown `t` reads as `Msg::Unknown` (to be dropped). `None` when more bytes
    /// are needed.
    pub fn next_msg(&mut self) -> Option<Result<Msg, CodecError>> {
        Some(match self.next_line()? {
            Ok(line) => serde_json::from_slice(line).map_err(|e| CodecError::Json(e.to_string())),
            Err(e) => Err(e),
        })
    }

    fn close(&mut self, len: usize) -> CodecError {
        self.closed = true;
        self.buf = Vec::new();
        self.start = 0;
        self.scanned = 0;
        CodecError::TooLarge {
            len,
            max: self.max_line,
        }
    }
}

/// Why a message the types read cannot be written: the only serialisation error the generated
/// types have is an `Unknown` tag or enum value (a newer peer's word, kept as `Unknown`).
pub(crate) const UNKNOWN_VALUE: &str = "an unknown type or enum value (a newer peer's word)";

/// Appends `msg` as one line (compact JSON and `\n`) to `out`. Refuses `Msg::Unknown`, a value
/// read as `Unknown` anywhere in it (a role, a code, …: it would go out as the word `Unknown`) and
/// a line over the protocol's limit; `out` is unchanged then.
pub fn encode(msg: &Msg, out: &mut Vec<u8>) -> Result<(), CodecError> {
    encode_with_max(msg, out, MAX_LINE)
}

/// [`encode`] with another line limit.
pub fn encode_with_max(msg: &Msg, out: &mut Vec<u8>, max_line: usize) -> Result<(), CodecError> {
    if matches!(msg, Msg::Unknown) {
        return Err(CodecError::NotSendable("a message of unknown type"));
    }
    let from = out.len();
    // serde_json escapes control characters, so the line has no raw newline in it.
    if serde_json::to_writer(&mut *out, msg).is_err() {
        out.truncate(from);
        return Err(CodecError::NotSendable(UNKNOWN_VALUE));
    }
    let len = out.len() - from;
    if len > max_line {
        out.truncate(from);
        return Err(CodecError::TooLarge { len, max: max_line });
    }
    out.push(b'\n');
    Ok(())
}

/// The position of the first `needle` in `hay` (a plain loop; the compiler vectorises it well
/// enough for lines, and it keeps the crate free of dependencies).
fn memchr(needle: u8, hay: &[u8]) -> Option<usize> {
    hay.iter().position(|&b| b == needle)
}
