//! A hub of a few lines on the crate's codecs, for `tests/v2-link.test.js`: v2's own Link client
//! (`link/client.js`) connects to it, so "the NDJSON v2 Link hello is accepted" is checked
//! against the real client, not a copy of its bytes.
//!
//! Listens on 127.0.0.1 (v2's client hands its `socket` option to `net.connect`, which takes
//! `{host, port}` too, so the test runs the same on Linux, macOS and Windows), prints
//! `READY <port>`, serves one connection and exits. Each message it reads is printed as
//! `GOT <json>`, and a hello as `HELLO role=<r> speaks=<n> agreed=<n> valid=<yes|why>`.
//!
//! Ops: `hub.status` answers; `test.bye` closes with `bye NOT_CONNECTED` (a failed cookie);
//! anything else is `UNKNOWN_OP` with v2's text.

use faustian_proto::frame::{self, FrameDecoder};
use faustian_proto::ndjson::{self, NdjsonDecoder};
use faustian_proto::*;
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};

fn main() -> std::io::Result<()> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    println!("READY {}", listener.local_addr()?.port());
    let (conn, _) = listener.accept()?;
    serve(conn)
}

enum Reader {
    Unknown(Vec<u8>),
    Lines(NdjsonDecoder),
    Frames(FrameDecoder),
}

fn serve(mut conn: TcpStream) -> std::io::Result<()> {
    let mut reader = Reader::Unknown(Vec::new());
    let mut buf = [0u8; 4096];
    loop {
        let n = conn.read(&mut buf)?;
        if n == 0 {
            println!("CLOSED");
            return Ok(());
        }
        if let Reader::Unknown(first) = &mut reader {
            first.extend_from_slice(&buf[..n]);
            match detect(first) {
                None => continue,
                Some(Err(e)) => {
                    println!("REFUSED {e}");
                    return Ok(());
                }
                Some(Ok(Framing::Ndjson)) => {
                    let mut d = NdjsonDecoder::new();
                    d.push(first);
                    reader = Reader::Lines(d);
                }
                Some(Ok(Framing::Framed)) => {
                    let mut d = FrameDecoder::new();
                    d.push(first);
                    reader = Reader::Frames(d);
                }
            }
        } else {
            match &mut reader {
                Reader::Lines(d) => d.push(&buf[..n]),
                Reader::Frames(d) => d.push(&buf[..n]),
                Reader::Unknown(_) => unreachable!(),
            }
        }
        loop {
            let (msg, framed) = match &mut reader {
                Reader::Lines(d) => (d.next_msg(), false),
                Reader::Frames(d) => (
                    d.next_frame().map(|f| {
                        f.map(|f| match f {
                            Frame::Msg(m) => m,
                            _ => Msg::Unknown,
                        })
                    }),
                    true,
                ),
                Reader::Unknown(_) => unreachable!(),
            };
            let Some(msg) = msg else { break };
            let msg = match msg {
                Ok(m) => m,
                Err(e) if e.is_fatal() => {
                    println!("FATAL {e}");
                    return Ok(());
                }
                Err(e) => {
                    println!("SKIPPED {e}");
                    continue;
                }
            };
            println!("GOT {}", serde_json::to_string(&msg).unwrap_or_default());
            let mut out = Vec::new();
            let mut send = |m: Msg| {
                if framed {
                    frame::encode_msg(&m, &mut out)
                } else {
                    ndjson::encode(&m, &mut out)
                }
                .expect("encode");
            };
            let mut bye = false;
            match msg {
                Msg::Hello(h) => {
                    let raw = serde_json::to_value(Msg::Hello(h.clone())).unwrap_or(Value::Null);
                    let why = validate("Msg", Some(&raw));
                    let agreed = negotiate(&h);
                    println!(
                        "HELLO role={} speaks={} agreed={} valid={}",
                        h.role.as_str(),
                        h.speaks(),
                        agreed
                            .map(|p| p.to_string())
                            .unwrap_or_else(|c| c.as_str().into()),
                        if why.is_empty() { "yes" } else { &why }
                    );
                    match agreed {
                        Ok(p) => send(Msg::Welcome(Welcome {
                            protocol: p as u64,
                            features: [
                                "mcp", "projects", "devices", "docker", "previews", "jobs",
                                "machines",
                            ]
                            .map(String::from)
                            .to_vec(),
                            client: "c0ffee01".into(),
                            window: None,
                            built: None,
                            hub: None,
                            grants: None,
                            limits: None,
                            schema: Some(SCHEMA_HASH.into()),
                            resume: None,
                            nonce: None,
                        })),
                        Err(code) => {
                            send(Msg::Bye(Bye {
                                code,
                                error: Some("protocol too old".into()),
                            }));
                            bye = true;
                        }
                    }
                }
                Msg::Call(c) => match c.op.as_str() {
                    "hub.status" => send(Msg::Result(CallResult {
                        id: c.id,
                        ok: true,
                        data: Some(json!({"protocol": PROTOCOL, "phone": false, "windows": []})),
                        error: None,
                        code: None,
                        retry_after_ms: None,
                        detail: None,
                    })),
                    "test.bye" => {
                        send(Msg::Bye(Bye {
                            code: ErrorCode::NotConnected,
                            error: Some("unauthenticated: the local cookie did not match".into()),
                        }));
                        bye = true;
                    }
                    op => send(Msg::Result(CallResult {
                        id: c.id,
                        ok: false,
                        data: None,
                        error: Some(format!("unknown operation: {op}")),
                        code: Some(ErrorCode::UnknownOp),
                        retry_after_ms: None,
                        detail: None,
                    })),
                },
                _ => {}
            }
            conn.write_all(&out)?;
            if bye {
                println!("BYE");
                return Ok(());
            }
        }
    }
}
