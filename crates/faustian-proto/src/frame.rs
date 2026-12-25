//! The framed codec (plan/05-deep §3.1): `u32 BE length | u8 kind | payload`, after the client's
//! magic `FHP\x04`. Protocol 4 clients (app, CLI, faustian-mcp, faustian-term) speak it; it carries
//! binary bodies, which NDJSON cannot. Hand-written; the constants come from `generated::wire`.

use crate::Msg;
use crate::error::CodecError;
use crate::generated::wire::{
    BIN_HEADER_MAX, KIND_BIN, KIND_JSON, KIND_PING, KIND_PONG, MAGIC, MAX_FRAME,
};
use serde_json::{Map, Value};

/// The bytes before a frame's payload: the length (4) and the kind (1).
pub const FRAME_HEAD: usize = 5;

const JSON: u8 = KIND_JSON as u8;
const BIN: u8 = KIND_BIN as u8;
const PING: u8 = KIND_PING as u8;
const PONG: u8 = KIND_PONG as u8;
const _: () = assert!(KIND_JSON < 256 && KIND_BIN < 256 && KIND_PING < 256 && KIND_PONG < 256);
const _: () = assert!(BIN_HEADER_MAX <= u16::MAX as usize && MAX_FRAME <= u32::MAX as usize);

/// One frame.
// A frame is as large as a `Msg` (itself unboxed in the generated types); it is moved once, from
// the decoder to its reader, so boxing would only add an allocation.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq)]
pub enum Frame {
    /// kind 0: a JSON message.
    Msg(Msg),
    /// kind 1: a JSON object header and raw bytes (terminal output and input, device frames,
    /// bodies above `x-wire` binAbove; a chunk's header is `{"t":"chunk","id","n","of"}`).
    Bin {
        header: Map<String, Value>,
        body: Vec<u8>,
    },
    /// kind 2, with a timestamp (ms).
    Ping(u64),
    /// kind 3, with the ping's timestamp.
    Pong(u64),
    /// A kind this build does not know (a newer peer's): readers drop it.
    Unknown { kind: u8 },
}

/// Reads frames from a byte stream.
#[derive(Debug)]
pub struct FrameDecoder {
    buf: Vec<u8>,
    start: usize,
    /// The magic is still to come (the hub's side of a new connection).
    magic: bool,
    max_frame: usize,
    closed: bool,
}

impl FrameDecoder {
    /// The hub's side: the stream starts with the magic, then frames.
    pub fn new() -> Self {
        FrameDecoder {
            buf: Vec::new(),
            start: 0,
            magic: true,
            max_frame: MAX_FRAME,
            closed: false,
        }
    }

    /// The client's side (the hub writes no magic), or a hub that has read the magic already.
    pub fn without_magic() -> Self {
        FrameDecoder {
            magic: false,
            ..Self::new()
        }
    }

    /// Another frame limit (payload bytes).
    pub fn with_max_frame(mut self, max_frame: usize) -> Self {
        self.max_frame = max_frame;
        self
    }

    /// Adds bytes read from the connection. Ignored after a fatal error.
    pub fn push(&mut self, bytes: &[u8]) {
        if self.closed {
            return;
        }
        if self.start > 0 && (self.start == self.buf.len() || self.start >= self.buf.len() / 2) {
            self.buf.drain(..self.start);
            self.start = 0;
        }
        self.buf.extend_from_slice(bytes);
    }

    /// Bytes held that are not yet a whole frame.
    pub fn buffered(&self) -> usize {
        self.buf.len() - self.start
    }

    /// True after a fatal error: nothing more is read.
    pub fn is_closed(&self) -> bool {
        self.closed
    }

    /// The next frame; `None` when more bytes are needed.
    pub fn next_frame(&mut self) -> Option<Result<Frame, CodecError>> {
        if self.closed {
            return None;
        }
        let pending = &self.buf[self.start..];
        if self.magic {
            let n = pending.len().min(MAGIC.len());
            if pending[..n] != MAGIC[..n] {
                return Some(Err(self.close(CodecError::BadStart)));
            }
            if n < MAGIC.len() {
                return None;
            }
            self.start += MAGIC.len();
            self.magic = false;
            return self.next_frame();
        }
        if pending.len() < 4 {
            return None;
        }
        let len = u32::from_be_bytes([pending[0], pending[1], pending[2], pending[3]]) as usize;
        if len > self.max_frame {
            let max = self.max_frame;
            return Some(Err(self.close(CodecError::TooLarge { len, max })));
        }
        if pending.len() < FRAME_HEAD + len {
            return None;
        }
        let kind = pending[4];
        let at = self.start + FRAME_HEAD;
        self.start = at + len;
        Some(parse(kind, &self.buf[at..at + len]))
    }

    fn close(&mut self, e: CodecError) -> CodecError {
        self.closed = true;
        self.buf = Vec::new();
        self.start = 0;
        e
    }
}

impl Default for FrameDecoder {
    fn default() -> Self {
        Self::new()
    }
}

fn parse(kind: u8, payload: &[u8]) -> Result<Frame, CodecError> {
    let json = |e: serde_json::Error| CodecError::Json(e.to_string());
    match kind {
        JSON => serde_json::from_slice(payload)
            .map(Frame::Msg)
            .map_err(json),
        BIN => {
            let [a, b, rest @ ..] = payload else {
                return Err(CodecError::BadFrame(
                    "a binary frame without its header length",
                ));
            };
            let n = u16::from_be_bytes([*a, *b]) as usize;
            if n > rest.len() {
                return Err(CodecError::BadFrame(
                    "a binary header longer than the frame",
                ));
            }
            let header = serde_json::from_slice::<Map<String, Value>>(&rest[..n]).map_err(json)?;
            Ok(Frame::Bin {
                header,
                body: rest[n..].to_vec(),
            })
        }
        PING | PONG => {
            let stamp: [u8; 8] = payload
                .try_into()
                .map_err(|_| CodecError::BadFrame("a ping or pong is 8 bytes"))?;
            let t = u64::from_be_bytes(stamp);
            Ok(if kind == PING {
                Frame::Ping(t)
            } else {
                Frame::Pong(t)
            })
        }
        kind => Ok(Frame::Unknown { kind }),
    }
}

/// The bytes a client writes once, before its first frame.
pub fn magic() -> &'static [u8] {
    MAGIC
}

/// Appends `frame` to `out`. Refuses `Msg::Unknown` (and a message with an `Unknown` value in
/// it), `Frame::Unknown`, a binary header over 65535 bytes and a payload over the protocol's frame
/// limit; `out` is unchanged then.
pub fn encode(frame: &Frame, out: &mut Vec<u8>) -> Result<(), CodecError> {
    encode_with_max(frame, out, MAX_FRAME)
}

/// [`encode`] with another frame limit.
pub fn encode_with_max(
    frame: &Frame,
    out: &mut Vec<u8>,
    max_frame: usize,
) -> Result<(), CodecError> {
    let from = out.len();
    let r = write(frame, out, max_frame);
    if r.is_err() {
        out.truncate(from);
    }
    r
}

/// A message as a kind 0 frame: shorthand for `encode(&Frame::Msg(msg.clone()), out)` without
/// the clone.
pub fn encode_msg(msg: &Msg, out: &mut Vec<u8>) -> Result<(), CodecError> {
    let from = out.len();
    let r = write_msg(msg, out, MAX_FRAME);
    if r.is_err() {
        out.truncate(from);
    }
    r
}

fn write(frame: &Frame, out: &mut Vec<u8>, max: usize) -> Result<(), CodecError> {
    match frame {
        Frame::Msg(m) => write_msg(m, out, max),
        Frame::Bin { header, body } => {
            let at = head(out, BIN);
            out.extend_from_slice(&[0, 0]);
            let h = out.len();
            serde_json::to_writer(&mut *out, header)
                .map_err(|_| CodecError::NotSendable("a binary header that is not JSON"))?;
            let n = out.len() - h;
            if n > BIN_HEADER_MAX {
                return Err(CodecError::TooLarge {
                    len: n,
                    max: BIN_HEADER_MAX,
                });
            }
            out[h - 2..h].copy_from_slice(&(n as u16).to_be_bytes());
            out.extend_from_slice(body);
            finish(out, at, max)
        }
        Frame::Ping(t) | Frame::Pong(t) => {
            let at = head(
                out,
                if matches!(frame, Frame::Ping(_)) {
                    PING
                } else {
                    PONG
                },
            );
            out.extend_from_slice(&t.to_be_bytes());
            finish(out, at, max)
        }
        Frame::Unknown { .. } => Err(CodecError::NotSendable("a frame of unknown kind")),
    }
}

fn write_msg(msg: &Msg, out: &mut Vec<u8>, max: usize) -> Result<(), CodecError> {
    if matches!(msg, Msg::Unknown) {
        return Err(CodecError::NotSendable("a message of unknown type"));
    }
    let at = head(out, JSON);
    serde_json::to_writer(&mut *out, msg)
        .map_err(|_| CodecError::NotSendable(crate::ndjson::UNKNOWN_VALUE))?;
    finish(out, at, max)
}

/// Writes a frame head with a length to fill in; returns where the payload starts.
fn head(out: &mut Vec<u8>, kind: u8) -> usize {
    out.extend_from_slice(&[0, 0, 0, 0, kind]);
    out.len()
}

fn finish(out: &mut [u8], at: usize, max: usize) -> Result<(), CodecError> {
    let len = out.len() - at;
    if len > max {
        return Err(CodecError::TooLarge { len, max });
    }
    out[at - FRAME_HEAD..at - 1].copy_from_slice(&(len as u32).to_be_bytes());
    Ok(())
}
