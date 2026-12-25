//! Results that come in chunks (`x-wire` chunkBytes): a protocol 4 hub sends a result above
//! 256 KiB as `chunk {id, n, of, data}` messages (NDJSON, `data` in base64) or kind-1 frames
//! (header `{"t":"chunk","id","n","of"}`, raw body), whose bytes joined in order are the JSON of
//! the whole `result`. The link joins them; a wrong chunk fails only its call.
//!
//! The hub here is a tiny scripted one over `tokio::io::duplex`: each test says what it sends
//! for each call, chunk by chunk, so order, gaps and interleaving are exact.

use base64::Engine;
use faustian_link::transport::{Dial, DialFuture, Dialed};
use faustian_link::{ConnectOpts, Framing, Link, LinkError, StreamItem, Subscription, Target};
use faustian_proto::frame::{self, Frame, FrameDecoder};
use faustian_proto::{CallResult, Chunk, ErrorCode, Event, Msg, NdjsonDecoder, Welcome, ndjson};
use serde_json::{Map, Value, json};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::watch;

/// What the hub sends.
#[allow(clippy::large_enum_variant, reason = "a few per call, in a test")]
enum Out {
    Msg(Msg),
    /// A kind-1 frame (framed connections only).
    Bin(Map<String, Value>, Vec<u8>),
}

/// For each call: (call id, op, args) → what to send, in order.
type Script = Box<dyn FnMut(u64, &str, &Map<String, Value>) -> Vec<Out> + Send>;

#[derive(Clone)]
struct Hub {
    framing: Framing,
    script: Arc<Mutex<Script>>,
    /// The ops received so far, to wait on.
    ops: watch::Sender<Vec<String>>,
}

impl Hub {
    fn new(
        framing: Framing,
        script: impl FnMut(u64, &str, &Map<String, Value>) -> Vec<Out> + Send + 'static,
    ) -> Hub {
        Hub {
            framing,
            script: Arc::new(Mutex::new(Box::new(script))),
            ops: watch::channel(Vec::new()).0,
        }
    }

    async fn link(&self, result_max: Option<usize>) -> Link {
        let mut opts = ConnectOpts::new(Target::Custom(Arc::new(self.clone())), "chunks");
        opts.framing = self.framing;
        opts.timeout = Duration::from_secs(10);
        if let Some(m) = result_max {
            opts.result_max = m;
        }
        Link::connect(opts).await.expect("connect")
    }

    async fn saw(&self, op: &str) {
        let mut rx = self.ops.subscribe();
        tokio::time::timeout(
            Duration::from_secs(10),
            rx.wait_for(|ops| ops.iter().any(|o| o == op)),
        )
        .await
        .expect("the hub got the call")
        .unwrap();
    }

    async fn serve(self, io: tokio::io::DuplexStream) {
        let (mut r, mut w) = tokio::io::split(io);
        let mut nd = NdjsonDecoder::new();
        let mut fr = FrameDecoder::new();
        let mut buf = vec![0u8; 64 * 1024];
        let mut welcomed = false;
        loop {
            let n = match r.read(&mut buf).await {
                Ok(0) | Err(_) => return,
                Ok(n) => n,
            };
            match self.framing {
                Framing::Ndjson => nd.push(&buf[..n]),
                Framing::Framed => fr.push(&buf[..n]),
            }
            loop {
                let msg = match self.framing {
                    Framing::Ndjson => match nd.next_msg() {
                        None => break,
                        Some(Ok(m)) => m,
                        Some(Err(_)) => return,
                    },
                    Framing::Framed => match fr.next_frame() {
                        None => break,
                        Some(Ok(Frame::Msg(m))) => m,
                        Some(Ok(_)) => continue,
                        Some(Err(_)) => return,
                    },
                };
                let outs = if !welcomed {
                    welcomed = true;
                    vec![Out::Msg(Msg::Welcome(Welcome {
                        protocol: faustian_proto::PROTOCOL as u64,
                        features: vec!["page".into()],
                        client: "c1".into(),
                        window: None,
                        built: None,
                        hub: None,
                        grants: None,
                        limits: None,
                        schema: None,
                        resume: None,
                        nonce: None,
                    }))]
                } else if let Msg::Call(c) = msg {
                    let args = c.args.unwrap_or_default();
                    let outs = (self.script.lock().unwrap())(c.id, &c.op, &args);
                    self.ops.send_modify(|o| o.push(c.op.clone()));
                    outs
                } else {
                    Vec::new()
                };
                let mut bytes = Vec::new();
                for o in outs {
                    match (o, self.framing) {
                        (Out::Msg(m), Framing::Ndjson) => ndjson::encode(&m, &mut bytes).unwrap(),
                        (Out::Msg(m), Framing::Framed) => {
                            frame::encode_msg(&m, &mut bytes).unwrap()
                        }
                        (Out::Bin(header, body), Framing::Framed) => {
                            frame::encode(&Frame::Bin { header, body }, &mut bytes).unwrap()
                        }
                        (Out::Bin(..), Framing::Ndjson) => panic!("no binary frames in NDJSON"),
                    }
                }
                if w.write_all(&bytes).await.is_err() {
                    return;
                }
            }
        }
    }
}

impl Dial for Hub {
    fn dial(&self) -> DialFuture<'_> {
        Box::pin(async move {
            let (a, b) = tokio::io::duplex(1 << 20);
            tokio::spawn(self.clone().serve(b));
            Ok(Dialed::plain(Box::new(a)))
        })
    }
}

fn ok(id: u64, data: Value) -> Msg {
    Msg::Result(CallResult {
        id,
        ok: true,
        data: Some(data),
        error: None,
        code: None,
        retry_after_ms: None,
        detail: None,
    })
}

/// A result large enough to be chunked (about 600 KB).
fn big_data() -> Value {
    json!({ "text": "x".repeat(600_000), "tail": "end" })
}

/// The bytes of `msg` cut into `of` pieces, as (n, of, bytes).
fn pieces(msg: &Msg, of: usize) -> Vec<(u64, u64, Vec<u8>)> {
    let bytes = serde_json::to_vec(msg).unwrap();
    let size = bytes.len().div_ceil(of);
    bytes
        .chunks(size)
        .enumerate()
        .map(|(n, b)| (n as u64, of as u64, b.to_vec()))
        .collect()
}

/// One chunk, in the shape the framing uses.
fn chunk(framing: Framing, id: u64, (n, of, bytes): &(u64, u64, Vec<u8>)) -> Out {
    match framing {
        Framing::Ndjson => Out::Msg(Msg::Chunk(Chunk {
            id,
            n: *n,
            of: *of,
            data: base64::engine::general_purpose::STANDARD.encode(bytes),
        })),
        Framing::Framed => {
            let header = json!({"t": "chunk", "id": id, "n": n, "of": of});
            Out::Bin(header.as_object().unwrap().clone(), bytes.clone())
        }
    }
}

fn code(e: &LinkError) -> Option<ErrorCode> {
    match e {
        LinkError::Hub { code, .. } => *code,
        _ => None,
    }
}

/// `big` answers in chunks in order; `echo` answers at once.
fn in_order(framing: Framing) -> Hub {
    Hub::new(framing, move |id, op, args| match op {
        "big" => pieces(&ok(id, big_data()), 3)
            .iter()
            .map(|p| chunk(framing, id, p))
            .collect(),
        _ => vec![Out::Msg(ok(id, Value::Object(args.clone())))],
    })
}

async fn joins_in_order(framing: Framing) {
    let hub = in_order(framing);
    let link = hub.link(None).await;
    let got = link.call_raw("big", json!({}), None).await.unwrap();
    assert_eq!(got, big_data());
    let echo = link.call_raw("echo", json!({"a": 1}), None);
    assert_eq!(echo.await.unwrap(), json!({"a": 1}));
    assert_eq!(link.stats().dropped, 0);
    link.close().await;
}

#[tokio::test]
async fn ndjson_chunks_join_in_order() {
    joins_in_order(Framing::Ndjson).await;
}

#[tokio::test]
async fn framed_chunks_join_in_order() {
    joins_in_order(Framing::Framed).await;
}

/// While `big`'s chunks arrive, events of a subscription and another call's result arrive between
/// them: each reaches its own reader, in order, and the big result is still whole.
async fn interleaves(framing: Framing) {
    let held = Arc::new(Mutex::new(None::<u64>));
    let h = held.clone();
    let hub = Hub::new(framing, move |id, op, _| {
        let event = |seq: u64| {
            Out::Msg(Msg::Event(Event {
                event: "test.tick".into(),
                sub: Some("s1".into()),
                seq: Some(seq),
                data: json!({"n": seq}).as_object().unwrap().clone(),
            }))
        };
        match op {
            "events.subscribe" => vec![Out::Msg(ok(id, json!({"sub": "s1", "seq": 0})))],
            "small" => {
                *h.lock().unwrap() = Some(id);
                Vec::new()
            }
            "big" => {
                let small = h.lock().unwrap().take().expect("small first");
                let p = pieces(&ok(id, big_data()), 3);
                vec![
                    chunk(framing, id, &p[0]),
                    event(1),
                    Out::Msg(ok(small, json!("small"))),
                    chunk(framing, id, &p[1]),
                    event(2),
                    chunk(framing, id, &p[2]),
                    event(3),
                ]
            }
            _ => Vec::new(),
        }
    });
    let link = hub.link(None).await;
    let (_, mut events) = link
        .subscribe(Subscription::events(Map::new()))
        .await
        .unwrap();
    let small = tokio::spawn({
        let link = link.clone();
        async move { link.call_raw("small", json!({}), None).await }
    });
    hub.saw("small").await;
    let big = link.call_raw("big", json!({}), None).await.unwrap();
    assert_eq!(big, big_data());
    assert_eq!(small.await.unwrap().unwrap(), json!("small"));
    for want in 1..=3u64 {
        match tokio::time::timeout(Duration::from_secs(10), events.next()).await {
            Ok(Some(StreamItem::Event(e))) => assert_eq!(e.seq, Some(want)),
            other => panic!("event {want}: {other:?}"),
        }
    }
    assert_eq!(link.stats().dropped, 0);
    drop(held);
    link.close().await;
}

#[tokio::test]
async fn ndjson_chunks_interleave_with_events_and_other_results() {
    interleaves(Framing::Ndjson).await;
}

#[tokio::test]
async fn framed_chunks_interleave_with_events_and_other_results() {
    interleaves(Framing::Framed).await;
}

/// `big` sends its chunks in the order given (indexes into its 3 pieces); `echo` answers.
fn sends(framing: Framing, order: &'static [usize]) -> Hub {
    Hub::new(framing, move |id, op, args| match op {
        "big" => {
            let p = pieces(&ok(id, big_data()), 3);
            order.iter().map(|&i| chunk(framing, id, &p[i])).collect()
        }
        _ => vec![Out::Msg(ok(id, Value::Object(args.clone())))],
    })
}

/// A missing chunk fails that call with PROTOCOL; the chunks after it are dropped, and the link
/// goes on.
async fn a_missing_chunk_fails_only_its_call(framing: Framing) {
    let hub = sends(framing, &[0, 2, 1]);
    let link = hub.link(None).await;
    let e = link.call_raw("big", json!({}), None).await.unwrap_err();
    assert_eq!(code(&e), Some(ErrorCode::Protocol), "{e}");
    assert!(e.to_string().contains("expected chunk 1 of 3"), "{e}");
    // Chunk 1 came after the call had failed: nobody waits for it.
    let echo = link.call_raw("echo", json!({"b": 2}), None);
    assert_eq!(echo.await.unwrap(), json!({"b": 2}));
    assert_eq!(link.stats().dropped, 1);
    link.close().await;
}

#[tokio::test]
async fn ndjson_a_missing_chunk_fails_only_its_call() {
    a_missing_chunk_fails_only_its_call(Framing::Ndjson).await;
}

#[tokio::test]
async fn framed_a_missing_chunk_fails_only_its_call() {
    a_missing_chunk_fails_only_its_call(Framing::Framed).await;
}

#[tokio::test]
async fn chunks_out_of_order_fail_the_call() {
    let hub = sends(Framing::Framed, &[1, 0, 2]);
    let link = hub.link(None).await;
    let e = link.call_raw("big", json!({}), None).await.unwrap_err();
    assert_eq!(code(&e), Some(ErrorCode::Protocol), "{e}");
    assert!(e.to_string().contains("expected chunk 0 of"), "{e}");
    let echo = link.call_raw("echo", json!({}), None).await;
    assert_eq!(echo.unwrap(), json!({}));
    assert_eq!(link.stats().dropped, 2);
    link.close().await;
}

#[tokio::test]
async fn a_repeated_chunk_fails_the_call() {
    let hub = sends(Framing::Ndjson, &[0, 0, 1, 2]);
    let link = hub.link(None).await;
    let e = link.call_raw("big", json!({}), None).await.unwrap_err();
    assert_eq!(code(&e), Some(ErrorCode::Protocol), "{e}");
    link.call_raw("echo", json!({}), None).await.unwrap();
    assert_eq!(link.stats().dropped, 2);
    link.close().await;
}

/// A chunk for a call nobody made is dropped and counted; the call it came with is untouched.
async fn a_chunk_for_an_unknown_call_is_dropped(framing: Framing) {
    let hub = Hub::new(framing, move |id, op, args| {
        let answer = Out::Msg(ok(id, Value::Object(args.clone())));
        if op != "echo" {
            return vec![answer];
        }
        let stray = pieces(&ok(999, json!("stray")), 2);
        vec![
            chunk(framing, 999, &stray[0]),
            answer,
            chunk(framing, 999, &stray[1]),
        ]
    });
    let link = hub.link(None).await;
    let echo = link.call_raw("echo", json!({"c": 3}), None);
    assert_eq!(echo.await.unwrap(), json!({"c": 3}));
    // The stray's last chunk follows the echo's result on the same stream: a second call's
    // result comes after it.
    link.call_raw("plain", json!({}), None).await.unwrap();
    assert_eq!(link.stats().dropped, 2);
    link.close().await;
}

#[tokio::test]
async fn ndjson_a_chunk_for_an_unknown_call_is_dropped() {
    a_chunk_for_an_unknown_call_is_dropped(Framing::Ndjson).await;
}

#[tokio::test]
async fn framed_a_chunk_for_an_unknown_call_is_dropped() {
    a_chunk_for_an_unknown_call_is_dropped(Framing::Framed).await;
}

/// The joined size is capped by `result_max`: past it the call fails with TOO_LARGE and its
/// remaining chunks are dropped; the link goes on.
async fn the_total_size_is_capped(framing: Framing) {
    let hub = in_order(framing);
    let one = pieces(&ok(1, big_data()), 3)[0].2.len();
    // The first chunk fits, the second does not.
    let link = hub.link(Some(one + one / 2)).await;
    let e = link.call_raw("big", json!({}), None).await.unwrap_err();
    assert_eq!(code(&e), Some(ErrorCode::TooLarge), "{e}");
    assert!(e.to_string().contains("result_max"), "{e}");
    let echo = link.call_raw("echo", json!({"d": 4}), None);
    assert_eq!(echo.await.unwrap(), json!({"d": 4}));
    assert_eq!(link.stats().dropped, 1);
    link.close().await;
}

#[tokio::test]
async fn ndjson_the_total_size_is_capped() {
    the_total_size_is_capped(Framing::Ndjson).await;
}

#[tokio::test]
async fn framed_the_total_size_is_capped() {
    the_total_size_is_capped(Framing::Framed).await;
}

#[tokio::test]
async fn the_default_cap_takes_a_large_result() {
    // 64 MiB by default: a 600 KB result is far below it.
    assert_eq!(faustian_link::RESULT_MAX, 64 * 1024 * 1024);
    joins_in_order(Framing::Ndjson).await;
}

#[tokio::test]
async fn a_chunked_error_reaches_the_caller_as_the_hubs_error() {
    let framing = Framing::Framed;
    let hub = Hub::new(framing, move |id, _, _| {
        let failed = Msg::Result(CallResult {
            id,
            ok: false,
            data: None,
            error: Some(format!("no such chat {}", "y".repeat(400_000))),
            code: Some(ErrorCode::NotFound),
            retry_after_ms: None,
            detail: None,
        });
        pieces(&failed, 2)
            .iter()
            .map(|p| chunk(framing, id, p))
            .collect()
    });
    let link = hub.link(None).await;
    let e = link
        .call_raw("chat.read", json!({}), None)
        .await
        .unwrap_err();
    assert_eq!(code(&e), Some(ErrorCode::NotFound), "{e}");
    link.close().await;
}

#[tokio::test]
async fn chunks_that_join_into_another_calls_result_fail_the_call() {
    let framing = Framing::Ndjson;
    let hub = Hub::new(framing, move |id, op, _| match op {
        // The joined JSON names call 999, not this one.
        "big" => pieces(&ok(999, big_data()), 2)
            .iter()
            .map(|p| chunk(framing, id, p))
            .collect(),
        // Not base64.
        _ => vec![Out::Msg(Msg::Chunk(Chunk {
            id,
            n: 0,
            of: 1,
            data: "%%%".into(),
        }))],
    });
    let link = hub.link(None).await;
    let e = link.call_raw("big", json!({}), None).await.unwrap_err();
    assert_eq!(code(&e), Some(ErrorCode::Protocol), "{e}");
    let e = link.call_raw("bad", json!({}), None).await.unwrap_err();
    assert_eq!(code(&e), Some(ErrorCode::Protocol), "{e}");
    assert!(e.to_string().contains("base64"), "{e}");
    link.close().await;
}

/// The hub's writer may serve events before a large result (zzweap's lanes: a result over 64 KiB
/// is a body, events are chat). Deltas that overtake their subscription's chunked page are kept
/// until the page is in, then delivered in seq order.
async fn deltas_that_overtake_a_chunked_page_are_kept(framing: Framing) {
    let hub = Hub::new(framing, move |id, op, _| {
        let event = |seq: u64| {
            Out::Msg(Msg::Event(Event {
                event: "chat.delta".into(),
                sub: Some("s1".into()),
                seq: Some(seq),
                data: json!({"n": seq}).as_object().unwrap().clone(),
            }))
        };
        match op {
            "events.subscribe" => {
                let page = ok(id, json!({"sub": "s1", "seq": 0, "items": big_data()}));
                let mut out = vec![event(1), event(2)];
                out.extend(pieces(&page, 3).iter().map(|p| chunk(framing, id, p)));
                out.push(event(3));
                out
            }
            _ => Vec::new(),
        }
    });
    let link = hub.link(None).await;
    let (page, mut events) = link
        .subscribe(Subscription::events(Map::new()))
        .await
        .unwrap();
    assert_eq!(page["items"], big_data());
    for want in 1..=3u64 {
        match tokio::time::timeout(Duration::from_secs(10), events.next()).await {
            Ok(Some(StreamItem::Event(e))) => assert_eq!(e.seq, Some(want)),
            other => panic!("event {want}: {other:?}"),
        }
    }
    link.close().await;
}

#[tokio::test]
async fn ndjson_deltas_that_overtake_a_chunked_page_are_kept() {
    deltas_that_overtake_a_chunked_page_are_kept(Framing::Ndjson).await;
}

#[tokio::test]
async fn framed_deltas_that_overtake_a_chunked_page_are_kept() {
    deltas_that_overtake_a_chunked_page_are_kept(Framing::Framed).await;
}

/// Two chunked results can alternate on the wire (zzweap's writer switches lanes between pieces:
/// a page in the chat lane, a body in the bodies lane). Each call's chunks are joined on their
/// own.
async fn two_chunked_results_can_alternate(framing: Framing) {
    let held = Arc::new(Mutex::new(None::<u64>));
    let h = held.clone();
    let hub = Hub::new(framing, move |id, op, _| match op {
        "first" => {
            *h.lock().unwrap() = Some(id);
            Vec::new()
        }
        "second" => {
            let first = h.lock().unwrap().take().expect("first came first");
            let a = pieces(&ok(first, json!({"which": "first", "big": big_data()})), 3);
            let b = pieces(&ok(id, json!({"which": "second", "big": big_data()})), 2);
            vec![
                chunk(framing, first, &a[0]),
                chunk(framing, id, &b[0]),
                chunk(framing, first, &a[1]),
                chunk(framing, id, &b[1]),
                chunk(framing, first, &a[2]),
            ]
        }
        _ => Vec::new(),
    });
    let link = hub.link(None).await;
    let first = tokio::spawn({
        let link = link.clone();
        async move { link.call_raw("first", json!({}), None).await }
    });
    hub.saw("first").await;
    let second = link.call_raw("second", json!({}), None).await.unwrap();
    assert_eq!(second, json!({"which": "second", "big": big_data()}));
    let first = first.await.unwrap().unwrap();
    assert_eq!(first, json!({"which": "first", "big": big_data()}));
    assert_eq!(link.stats().dropped, 0);
    drop(held);
    link.close().await;
}

#[tokio::test]
async fn ndjson_two_chunked_results_can_alternate() {
    two_chunked_results_can_alternate(Framing::Ndjson).await;
}

#[tokio::test]
async fn framed_two_chunked_results_can_alternate() {
    two_chunked_results_can_alternate(Framing::Framed).await;
}
