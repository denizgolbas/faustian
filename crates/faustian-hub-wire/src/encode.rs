//! A message as the pieces the writer sends (plan/05-deep §3.1, §3.8.1 rule 3).
//!
//! **Chunks** (`x-wire` chunkBytes, 256 KiB): a `result` whose JSON is larger is sent as
//! `of` pieces `n = 0 … of-1`, all with `id` = the call's id. Their bytes, joined in order, are
//! exactly the JSON of the whole result message, which the client then reads as one message:
//! - framed: binary frames (kind 1) with the header `{"t":"chunk","id","n","of"}` and the raw
//!   bytes (no base64);
//! - NDJSON: `chunk` messages whose `data` is the bytes in base64.
//!
//! Only clients that speak protocol 4 get chunks. A v2 Link client (protocol 3) has no `chunk`
//! and gets the result whole; the lanes still put control messages before it, but not before the
//! part already being written.
//!
//! Only results are chunked: `chunk.id` names a call. Events are bounded where they are made
//! (a page is at most its page size, plan/05-deep §3.8.1 rule 8).

use base64::Engine;
use faustian_proto::frame::{self, FRAME_HEAD, Frame};
use faustian_proto::wire::{CHUNK_BYTES, KIND_JSON, MAX_FRAME, MAX_LINE};
use faustian_proto::{Chunk, CodecError, Framing, Msg};
use serde_json::{Map, Value};
use std::collections::HashMap;

/// How one connection's messages are written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Encoder {
    pub framing: Framing,
    /// The client speaks protocol 4: large results go as chunks.
    pub chunks: bool,
    /// The chunk size (`x-wire` chunkBytes unless a test says otherwise).
    pub chunk_bytes: usize,
}

/// A message, encoded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Encoded {
    /// Whole frames or lines, in order.
    pub pieces: Vec<Vec<u8>>,
    /// The message's JSON length (what [`crate::lanes::classify`] looks at).
    pub json_len: usize,
    pub chunked: bool,
}

impl Encoded {
    pub fn wire_len(&self) -> usize {
        self.pieces.iter().map(Vec::len).sum()
    }
}

impl Encoder {
    pub fn new(framing: Framing, protocol: u32) -> Self {
        Encoder {
            framing,
            chunks: protocol >= 4,
            chunk_bytes: CHUNK_BYTES,
        }
    }

    pub fn with_chunk_bytes(mut self, n: usize) -> Self {
        self.chunk_bytes = n.max(1);
        self
    }

    /// Encodes `msg`. Refuses what the codecs refuse (`Msg::Unknown`, an `Unknown` value) and a
    /// message that is too large for one frame or line and cannot be chunked.
    pub fn encode(&self, msg: &Msg) -> Result<Encoded, CodecError> {
        if matches!(msg, Msg::Unknown) {
            return Err(CodecError::NotSendable("a message of unknown type"));
        }
        let json = serde_json::to_vec(msg).map_err(|_| {
            CodecError::NotSendable("an unknown type or enum value (a newer peer's word)")
        })?;
        let json_len = json.len();
        if let (true, Msg::Result(r)) = (self.chunks, msg)
            && json_len > self.chunk_bytes
        {
            return Ok(Encoded {
                pieces: self.chunk(r.id, &json)?,
                json_len,
                chunked: true,
            });
        }
        let piece = match self.framing {
            Framing::Ndjson => {
                if json_len > MAX_LINE {
                    return Err(CodecError::TooLarge {
                        len: json_len,
                        max: MAX_LINE,
                    });
                }
                let mut v = json;
                v.push(b'\n');
                v
            }
            Framing::Framed => {
                if json_len > MAX_FRAME {
                    return Err(CodecError::TooLarge {
                        len: json_len,
                        max: MAX_FRAME,
                    });
                }
                // The JSON is already made: write the frame head in front of it rather than
                // serialise the message a second time (frame::encode_msg would).
                let mut v = Vec::with_capacity(FRAME_HEAD + json_len);
                v.extend_from_slice(&(json_len as u32).to_be_bytes());
                v.push(KIND_JSON as u8);
                v.extend_from_slice(&json);
                v
            }
        };
        Ok(Encoded {
            pieces: vec![piece],
            json_len,
            chunked: false,
        })
    }

    fn chunk(&self, id: u64, json: &[u8]) -> Result<Vec<Vec<u8>>, CodecError> {
        let of = json.len().div_ceil(self.chunk_bytes) as u64;
        let mut pieces = Vec::with_capacity(of as usize);
        for (n, part) in json.chunks(self.chunk_bytes).enumerate() {
            let mut out = Vec::new();
            match self.framing {
                Framing::Framed => {
                    let mut header = Map::new();
                    header.insert("t".into(), Value::from("chunk"));
                    header.insert("id".into(), Value::from(id));
                    header.insert("n".into(), Value::from(n as u64));
                    header.insert("of".into(), Value::from(of));
                    frame::encode(
                        &Frame::Bin {
                            header,
                            body: part.to_vec(),
                        },
                        &mut out,
                    )?;
                }
                Framing::Ndjson => {
                    let data = base64::engine::general_purpose::STANDARD.encode(part);
                    faustian_proto::ndjson::encode(
                        &Msg::Chunk(Chunk {
                            id,
                            n: n as u64,
                            of,
                            data,
                        }),
                        &mut out,
                    )?;
                }
            }
            pieces.push(out);
        }
        Ok(pieces)
    }

    /// A binary frame (framed connections only): terminal and device data, file bodies.
    pub fn encode_bin(
        &self,
        header: Map<String, Value>,
        body: Vec<u8>,
    ) -> Result<Vec<u8>, CodecError> {
        if self.framing != Framing::Framed {
            return Err(CodecError::NotSendable(
                "binary frames need the framed codec",
            ));
        }
        let mut out = Vec::new();
        frame::encode(&Frame::Bin { header, body }, &mut out)?;
        Ok(out)
    }

    /// A pong (framed only).
    pub fn encode_pong(&self, t: u64) -> Option<Vec<u8>> {
        (self.framing == Framing::Framed).then(|| {
            let mut out = Vec::new();
            frame::encode(&Frame::Pong(t), &mut out).expect("a pong always encodes");
            out
        })
    }
}

/// Joins chunks back into the message (what a client does; the tests use it).
///
/// One state per call id: the chunks of one result come in order, but two chunked results
/// can interleave (a body in the bodies lane, a large page answered in the chat lane).
#[derive(Debug, Default)]
pub struct Rejoin {
    open: HashMap<u64, Part>,
}

#[derive(Debug)]
struct Part {
    of: u64,
    next: u64,
    bytes: Vec<u8>,
}

impl Rejoin {
    /// Adds chunk `n` of `of` for call `id`; gives the message when the last one is in. A gap,
    /// a repeated `n` or a changed `of` fails that call only (its state is dropped).
    pub fn add(&mut self, id: u64, n: u64, of: u64, data: &[u8]) -> Result<Option<Msg>, String> {
        if n == 0 {
            self.open.insert(
                id,
                Part {
                    of,
                    next: 0,
                    bytes: Vec::new(),
                },
            );
        }
        let Some(part) = self.open.get_mut(&id) else {
            return Err(format!("chunk {n}/{of} of {id}: no chunk 0 seen"));
        };
        if n != part.next || of != part.of {
            let want = (part.next, part.of);
            self.open.remove(&id);
            return Err(format!(
                "chunk {n}/{of} of {id} out of order (want {}/{})",
                want.0, want.1
            ));
        }
        part.bytes.extend_from_slice(data);
        part.next += 1;
        if part.next < of {
            return Ok(None);
        }
        let part = self.open.remove(&id).expect("present");
        serde_json::from_slice(&part.bytes)
            .map(Some)
            .map_err(|e| e.to_string())
    }

    /// Calls with chunks still to come.
    pub fn pending(&self) -> usize {
        self.open.len()
    }

    /// The NDJSON form: `data` in base64.
    pub fn add_msg(&mut self, c: &Chunk) -> Result<Option<Msg>, String> {
        let data = base64::engine::general_purpose::STANDARD
            .decode(&c.data)
            .map_err(|e| e.to_string())?;
        self.add(c.id, c.n, c.of, &data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use faustian_proto::frame::FrameDecoder;
    use faustian_proto::{CallResult, NdjsonDecoder};

    fn big_result(id: u64, n: usize) -> Msg {
        Msg::Result(CallResult {
            id,
            ok: true,
            data: Some(Value::from("x".repeat(n))),
            error: None,
            code: None,
            retry_after_ms: None,
            detail: None,
        })
    }

    #[test]
    fn a_large_result_is_chunked_and_joins_back_framed() {
        let e = Encoder::new(Framing::Framed, 4).with_chunk_bytes(1000);
        let msg = big_result(7, 5000);
        let enc = e.encode(&msg).unwrap();
        assert!(enc.chunked);
        assert_eq!(enc.pieces.len(), enc.json_len.div_ceil(1000));
        let mut dec = FrameDecoder::without_magic();
        let mut j = Rejoin::default();
        let mut got = None;
        for p in &enc.pieces {
            dec.push(p);
            let Some(Ok(Frame::Bin { header, body })) = dec.next_frame() else {
                panic!()
            };
            assert_eq!(header["t"], "chunk");
            assert!(body.len() <= 1000, "raw bytes, no base64");
            got = j
                .add(
                    header["id"].as_u64().unwrap(),
                    header["n"].as_u64().unwrap(),
                    header["of"].as_u64().unwrap(),
                    &body,
                )
                .unwrap();
        }
        assert_eq!(got, Some(msg));
    }

    #[test]
    fn a_large_result_is_chunked_and_joins_back_ndjson() {
        let e = Encoder::new(Framing::Ndjson, 4).with_chunk_bytes(1000);
        let msg = big_result(9, 3500);
        let enc = e.encode(&msg).unwrap();
        let mut dec = NdjsonDecoder::new();
        let mut j = Rejoin::default();
        let mut got = None;
        for p in &enc.pieces {
            dec.push(p);
            let Some(Ok(Msg::Chunk(c))) = dec.next_msg() else {
                panic!()
            };
            got = j.add_msg(&c).unwrap();
        }
        assert_eq!(got, Some(msg));
    }

    #[test]
    fn protocol_3_and_small_results_and_events_are_not_chunked() {
        let msg = big_result(1, 5000);
        let v2 = Encoder::new(Framing::Ndjson, 3).with_chunk_bytes(1000);
        let enc = v2.encode(&msg).unwrap();
        assert!(!enc.chunked);
        assert_eq!(enc.pieces.len(), 1);
        let mut dec = NdjsonDecoder::new();
        dec.push(&enc.pieces[0]);
        assert_eq!(dec.next_msg().unwrap().unwrap(), msg);

        let e = Encoder::new(Framing::Framed, 4).with_chunk_bytes(1000);
        assert!(!e.encode(&big_result(1, 10)).unwrap().chunked);
        let ev: Msg = serde_json::from_value(serde_json::json!({
            "t": "event", "event": "chat.delta", "pad": "y".repeat(5000)
        }))
        .unwrap();
        assert!(!e.encode(&ev).unwrap().chunked);
    }

    #[test]
    fn the_frame_head_written_by_hand_matches_the_codec() {
        let e = Encoder::new(Framing::Framed, 4);
        let msg = big_result(3, 100);
        let mut want = Vec::new();
        frame::encode_msg(&msg, &mut want).unwrap();
        assert_eq!(e.encode(&msg).unwrap().pieces, vec![want]);
    }

    #[test]
    fn out_of_order_chunks_are_refused() {
        let mut j = Rejoin::default();
        assert!(j.add(1, 0, 3, b"{").unwrap().is_none());
        assert!(j.add(1, 2, 3, b"}").is_err());
        assert_eq!(j.pending(), 0, "the failed call is forgotten");
        assert!(j.add(2, 1, 2, b"}").is_err(), "no chunk 0");
    }

    #[test]
    fn interleaved_chunked_results_join_back_by_id() {
        let e = Encoder::new(Framing::Framed, 4).with_chunk_bytes(1000);
        let (a, b) = (big_result(7, 4000), big_result(9, 2500));
        let (ea, eb) = (e.encode(&a).unwrap(), e.encode(&b).unwrap());
        let mut dec = FrameDecoder::without_magic();
        let mut j = Rejoin::default();
        let mut got = Vec::new();
        let (mut ia, mut ib) = (ea.pieces.iter(), eb.pieces.iter());
        loop {
            let pair = [ia.next(), ib.next()];
            if pair.iter().all(Option::is_none) {
                break;
            }
            for p in pair.into_iter().flatten() {
                dec.push(p);
                let Some(Ok(Frame::Bin { header, body })) = dec.next_frame() else {
                    panic!()
                };
                let n = |k: &str| header[k].as_u64().unwrap();
                if let Some(m) = j.add(n("id"), n("n"), n("of"), &body).unwrap() {
                    got.push(m);
                }
            }
        }
        assert_eq!(got, vec![b, a], "the shorter one ends first");
        assert_eq!(j.pending(), 0);
    }
}
