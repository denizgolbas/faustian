//! `faustian-proto`'s sans-IO codecs over tokio's `AsyncRead` / `AsyncWrite` (left for this crate by
//! PR #152): [`MsgReader`] and [`MsgWriter`], NDJSON or framed.
//!
//! - **Pre-auth cap.** Until the handshake is over, the reader holds at most [`PRE_AUTH_CAP`] bytes
//!   (a welcome is a few hundred). A peer that is not a hub, or a squatter, cannot make the client
//!   buffer 16 MiB before it has proved anything. [`MsgReader::lift_cap`] goes back to the
//!   protocol's limits.
//! - **Lone surrogates.** An NDJSON line that `serde_json` refuses is read once more after
//!   [`crate::lossy::repair`] (Node writes lone surrogates as escapes); only if that fails too is
//!   the line dropped, as the codec drops any line that is not a message.

use crate::lossy;
use faustian_proto::frame::{self, Frame, FrameDecoder};
use faustian_proto::{CodecError, Framing, Msg, NdjsonDecoder, ndjson};
use serde_json::{Map, Value};
use std::io;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

/// What a reader holds at most before the handshake is over.
pub const PRE_AUTH_CAP: usize = 64 * 1024;

const READ_CHUNK: usize = 64 * 1024;

/// One thing read from the hub.
// As large as a `Msg` (unboxed in the generated types, as `faustian_proto::Frame` is); moved once.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq)]
pub enum Incoming {
    Msg(Msg),
    /// A binary frame (framed only).
    Bin {
        header: Map<String, Value>,
        body: Vec<u8>,
    },
    /// A ping (framed only): answer with a pong carrying the same timestamp.
    Ping(u64),
    Pong(u64),
}

/// Why reading stopped.
#[derive(Debug)]
pub enum ReadError {
    Io(io::Error),
    /// A fatal codec error (too large, bad start): the stream cannot be read further.
    Codec(CodecError),
    /// More than the pre-auth cap held before the handshake was over.
    PreAuthCap {
        held: usize,
        cap: usize,
    },
}

impl std::fmt::Display for ReadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ReadError::Io(e) => write!(f, "{e}"),
            ReadError::Codec(e) => write!(f, "{e}"),
            ReadError::PreAuthCap { held, cap } => {
                write!(
                    f,
                    "{held} bytes before the handshake was over; at most {cap} are read"
                )
            }
        }
    }
}

enum Decoder {
    Ndjson(NdjsonDecoder),
    Framed(FrameDecoder),
}

/// Reads messages from the hub.
pub struct MsgReader<R> {
    inner: R,
    dec: Decoder,
    cap: Option<usize>,
    buf: Box<[u8]>,
    dropped: u64,
    repaired: u64,
    /// The bytes the last item took on the wire.
    last_len: usize,
}

impl<R: AsyncRead + Unpin> MsgReader<R> {
    /// A client's reader (the hub writes no magic), with the pre-auth cap on.
    pub fn new(inner: R, framing: Framing) -> Self {
        let dec = match framing {
            Framing::Ndjson => Decoder::Ndjson(NdjsonDecoder::new()),
            Framing::Framed => Decoder::Framed(FrameDecoder::without_magic()),
        };
        MsgReader {
            inner,
            dec,
            cap: Some(PRE_AUTH_CAP),
            buf: vec![0; READ_CHUNK].into_boxed_slice(),
            dropped: 0,
            repaired: 0,
            last_len: 0,
        }
    }

    /// Another pre-auth cap (`None`: none).
    pub fn with_cap(mut self, cap: Option<usize>) -> Self {
        self.cap = cap;
        self
    }

    /// The handshake is over: the protocol's own limits from now on.
    pub fn lift_cap(&mut self) {
        self.cap = None;
    }

    /// Lines or frames that were not messages and were dropped.
    pub fn dropped(&self) -> u64 {
        self.dropped
    }

    /// The bytes the item [`MsgReader::next`] gave last took on the wire (with any lines or frames
    /// skipped before it).
    pub fn last_len(&self) -> usize {
        self.last_len
    }

    fn held(&self) -> usize {
        match &self.dec {
            Decoder::Ndjson(d) => d.buffered(),
            Decoder::Framed(d) => d.buffered(),
        }
    }

    /// NDJSON lines read only after [`lossy::repair`].
    pub fn repaired(&self) -> u64 {
        self.repaired
    }

    /// The next message, ping or binary frame; `Ok(None)` at the end of the stream.
    pub async fn next(&mut self) -> Result<Option<Incoming>, ReadError> {
        loop {
            let before = self.held();
            if let Some(item) = self.decoded()? {
                self.last_len = before.saturating_sub(self.held());
                return Ok(Some(item));
            }
            let n = self
                .inner
                .read(&mut self.buf)
                .await
                .map_err(ReadError::Io)?;
            if n == 0 {
                return Ok(None);
            }
            match &mut self.dec {
                Decoder::Ndjson(d) => d.push(&self.buf[..n]),
                Decoder::Framed(d) => d.push(&self.buf[..n]),
            }
            if let Some(cap) = self.cap {
                let held = match &self.dec {
                    Decoder::Ndjson(d) => d.buffered(),
                    Decoder::Framed(d) => d.buffered(),
                };
                if held > cap {
                    return Err(ReadError::PreAuthCap { held, cap });
                }
            }
        }
    }

    /// What the decoder holds already, skipping what is not a message.
    fn decoded(&mut self) -> Result<Option<Incoming>, ReadError> {
        loop {
            match &mut self.dec {
                Decoder::Ndjson(d) => {
                    let line = match d.next_line() {
                        None => return Ok(None),
                        Some(Err(e)) => return Err(ReadError::Codec(e)),
                        Some(Ok(line)) => line,
                    };
                    match serde_json::from_slice::<Msg>(line) {
                        Ok(m) => return Ok(Some(Incoming::Msg(m))),
                        Err(_) => {
                            let fixed = lossy::repair(line)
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
                Decoder::Framed(d) => match d.next_frame() {
                    None => return Ok(None),
                    Some(Err(e)) if e.is_fatal() => return Err(ReadError::Codec(e)),
                    Some(Err(_)) => self.dropped += 1,
                    Some(Ok(Frame::Msg(m))) => return Ok(Some(Incoming::Msg(m))),
                    Some(Ok(Frame::Bin { header, body })) => {
                        return Ok(Some(Incoming::Bin { header, body }));
                    }
                    Some(Ok(Frame::Ping(t))) => return Ok(Some(Incoming::Ping(t))),
                    Some(Ok(Frame::Pong(t))) => return Ok(Some(Incoming::Pong(t))),
                    Some(Ok(Frame::Unknown { .. })) => self.dropped += 1,
                },
            }
        }
    }
}

/// Writes messages to the hub.
pub struct MsgWriter<W> {
    inner: W,
    framing: Framing,
    buf: Vec<u8>,
}

impl<W: AsyncWrite + Unpin> MsgWriter<W> {
    /// A client's writer. For the framed codec, [`MsgWriter::start`] writes the magic.
    pub fn new(inner: W, framing: Framing) -> Self {
        MsgWriter {
            inner,
            framing,
            buf: Vec::new(),
        }
    }

    /// Writes what a client writes once before its first message (the framed magic).
    pub async fn start(&mut self) -> io::Result<()> {
        if self.framing == Framing::Framed {
            self.inner.write_all(frame::magic()).await?;
        }
        Ok(())
    }

    /// Sends one message.
    pub async fn send(&mut self, msg: &Msg) -> Result<(), WriteError> {
        self.buf.clear();
        match self.framing {
            Framing::Ndjson => ndjson::encode(msg, &mut self.buf),
            Framing::Framed => frame::encode_msg(msg, &mut self.buf),
        }
        .map_err(WriteError::Codec)?;
        self.inner
            .write_all(&self.buf)
            .await
            .map_err(WriteError::Io)?;
        self.inner.flush().await.map_err(WriteError::Io)
    }

    /// Sends a frame (framed only: a pong, a binary body).
    pub async fn send_frame(&mut self, f: &Frame) -> Result<(), WriteError> {
        if self.framing != Framing::Framed {
            return Err(WriteError::Codec(CodecError::NotSendable(
                "frames need the framed codec",
            )));
        }
        self.buf.clear();
        frame::encode(f, &mut self.buf).map_err(WriteError::Codec)?;
        self.inner
            .write_all(&self.buf)
            .await
            .map_err(WriteError::Io)?;
        self.inner.flush().await.map_err(WriteError::Io)
    }

    /// Closes the writing side.
    pub async fn shutdown(&mut self) -> io::Result<()> {
        self.inner.shutdown().await
    }
}

/// Why a message was not sent.
#[derive(Debug)]
pub enum WriteError {
    Io(io::Error),
    /// The message cannot be written (too large, an `Unknown` value): nothing was sent.
    Codec(CodecError),
}

impl std::fmt::Display for WriteError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WriteError::Io(e) => write!(f, "{e}"),
            WriteError::Codec(e) => write!(f, "{e}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use faustian_proto::{Call, Event};

    fn call(id: u64) -> Msg {
        Msg::Call(Call {
            id,
            op: "hub.status".into(),
            args: None,
        })
    }

    async fn round_trip(framing: Framing) {
        let (a, b) = tokio::io::duplex(7); // tiny buffer: every message is cut
        let mut w = MsgWriter::new(a, framing);
        let mut r = MsgReader::new(b, framing);
        let sent: Vec<Msg> = (1..=50).map(call).collect();
        let writer = {
            let sent = sent.clone();
            tokio::spawn(async move {
                for m in &sent {
                    w.send(m).await.unwrap();
                }
                w.send_frame(&Frame::Ping(42)).await.ok();
            })
        };
        let mut got = Vec::new();
        for _ in 0..50 {
            match r.next().await.unwrap().unwrap() {
                Incoming::Msg(m) => got.push(m),
                other => panic!("{other:?}"),
            }
        }
        if framing == Framing::Framed {
            assert_eq!(r.next().await.unwrap(), Some(Incoming::Ping(42)));
        }
        writer.await.unwrap();
        assert_eq!(r.next().await.unwrap(), None, "end of stream");
        assert_eq!(got, sent);
    }

    #[tokio::test]
    async fn ndjson_round_trip_cut_anywhere() {
        round_trip(Framing::Ndjson).await;
    }

    #[tokio::test]
    async fn framed_round_trip_cut_anywhere() {
        round_trip(Framing::Framed).await;
    }

    #[tokio::test]
    async fn pre_auth_cap_then_lifted() {
        let big = format!(
            "{{\"t\":\"event\",\"event\":\"x\",\"pad\":\"{}\"}}\n",
            "a".repeat(PRE_AUTH_CAP)
        );
        let mut r = MsgReader::new(big.as_bytes(), Framing::Ndjson);
        assert!(matches!(r.next().await, Err(ReadError::PreAuthCap { .. })));
        let mut r = MsgReader::new(big.as_bytes(), Framing::Ndjson);
        r.lift_cap();
        assert!(matches!(
            r.next().await.unwrap(),
            Some(Incoming::Msg(Msg::Event(_)))
        ));
    }

    #[tokio::test]
    async fn a_node_line_with_a_lone_surrogate_is_read_and_a_bad_line_is_skipped() {
        let bytes =
            b"not json\n{\"t\":\"event\",\"event\":\"chat.update\",\"text\":\"ok \\ud83d\"}\n";
        let mut r = MsgReader::new(&bytes[..], Framing::Ndjson);
        let Some(Incoming::Msg(Msg::Event(Event { data, .. }))) = r.next().await.unwrap() else {
            panic!()
        };
        assert_eq!(data["text"], "ok \u{fffd}");
        assert_eq!((r.dropped(), r.repaired()), (1, 1));
    }
}
