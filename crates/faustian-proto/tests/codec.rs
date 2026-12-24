//! HUB-10: every message round-trips through both codecs, cut anywhere; the limits hold; bad
//! input costs one line or frame, or closes the stream; v2's Link hello is accepted.

use faustian_proto::frame::{self, FRAME_HEAD};
use faustian_proto::*;
use serde_json::{Map, Value, json};

fn samples() -> Vec<Msg> {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../schema/tests/samples.json"
    ))
    .expect("samples.json");
    let v: Value = serde_json::from_str(&text).expect("JSON");
    v["types"]["Msg"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| serde_json::from_value(m.clone()).unwrap_or_else(|e| panic!("{e}: {m}")))
        .collect()
}

/// The wire name of each variant. No `_` arm: a new message fails to compile here until it has a
/// name, and then `every_message_has_a_sample` fails until samples.json has one.
fn t_of(m: &Msg) -> &'static str {
    match m {
        Msg::Hello(_) => "hello",
        Msg::Welcome(_) => "welcome",
        Msg::Auth(_) => "auth",
        Msg::Call(_) => "call",
        Msg::Result(_) => "result",
        Msg::Event(_) => "event",
        Msg::Cancel(_) => "cancel",
        Msg::Ack(_) => "ack",
        Msg::Bye(_) => "bye",
        Msg::Chunk(_) => "chunk",
        Msg::Unknown => "",
    }
}

const ALL: &[&str] = &[
    "hello", "welcome", "auth", "call", "result", "event", "cancel", "ack", "bye", "chunk",
];

#[test]
fn every_message_has_a_sample() {
    let s = samples();
    for t in ALL {
        assert!(s.iter().any(|m| t_of(m) == *t), "no sample of {t}");
    }
    // ALL lists every variant t_of names.
    let schema: Value =
        serde_json::from_str(include_str!("../../../schema/hub/envelope.json")).expect("envelope");
    let union = schema["$defs"]["Msg"]["oneOf"].as_array().unwrap();
    assert_eq!(
        union.len(),
        ALL.len(),
        "Msg in envelope.json and ALL differ"
    );
}

fn ndjson_all(bytes: &[u8], step: usize) -> Vec<Msg> {
    let mut d = NdjsonDecoder::new();
    let mut out = Vec::new();
    for part in bytes.chunks(step.max(1)) {
        d.push(part);
        while let Some(m) = d.next_msg() {
            out.push(m.expect("a message"));
        }
    }
    assert_eq!(d.buffered(), 0);
    out
}

fn frames_all(bytes: &[u8], step: usize) -> Vec<Frame> {
    let mut d = FrameDecoder::new();
    let mut out = Vec::new();
    for part in bytes.chunks(step.max(1)) {
        d.push(part);
        while let Some(f) = d.next_frame() {
            out.push(f.expect("a frame"));
        }
    }
    assert_eq!(d.buffered(), 0);
    out
}

#[test]
fn every_message_round_trips_through_ndjson_cut_anywhere() {
    let msgs = samples();
    let mut wire = Vec::new();
    for m in &msgs {
        ndjson::encode(m, &mut wire).unwrap();
    }
    assert_eq!(wire.iter().filter(|b| **b == b'\n').count(), msgs.len());
    for step in [1, 2, 3, 7, 64, 4096, wire.len()] {
        assert_eq!(ndjson_all(&wire, step), msgs, "step {step}");
    }
}

#[test]
fn every_message_round_trips_through_frames_cut_anywhere() {
    let msgs = samples();
    let mut wire = frame::magic().to_vec();
    let mut want = Vec::new();
    for m in &msgs {
        frame::encode_msg(m, &mut wire).unwrap();
        want.push(Frame::Msg(m.clone()));
    }
    let extra = [
        Frame::Bin {
            header: json!({"t": "chunk", "id": 4, "n": 1, "of": 2})
                .as_object()
                .unwrap()
                .clone(),
            body: (0..=255u8).collect(),
        },
        Frame::Bin {
            header: Map::new(),
            body: Vec::new(),
        },
        Frame::Ping(1_766_600_000_000),
        Frame::Pong(u64::MAX),
    ];
    for f in &extra {
        frame::encode(f, &mut wire).unwrap();
        want.push(f.clone());
    }
    for step in [1, 2, 3, 5, 64, 4096, wire.len()] {
        assert_eq!(frames_all(&wire, step), want, "step {step}");
    }
}

#[test]
fn v2_link_hello_is_accepted() {
    // Byte for byte what v2's link/client.js writes (JSON.stringify, key order as there).
    for (line, token, chat) in [
        (
            r#"{"t":"hello","role":"client","client":{"name":"faustian-cli","version":""}}"#,
            None,
            None,
        ),
        (
            r#"{"t":"hello","role":"client","token":"abc","chat":"w1:c2","client":{"name":"faustian-mcp","version":"2.2.0"}}"#,
            Some("abc"),
            Some("w1:c2"),
        ),
    ] {
        let wire = format!("{line}\n");
        assert_eq!(detect(wire.as_bytes()), Some(Ok(Framing::Ndjson)));
        let got = ndjson_all(wire.as_bytes(), 1);
        let [Msg::Hello(h)] = &got[..] else {
            panic!("{got:?}")
        };
        assert_eq!(h.role, Role::Client);
        assert_eq!(h.protocol, None);
        assert_eq!(h.speaks(), 3);
        assert_eq!(negotiate(h), Ok(3));
        assert_eq!(h.token.as_deref(), token);
        assert_eq!(h.chat.as_deref(), chat);
        assert_eq!(
            validate("Msg", Some(&serde_json::from_str(line).unwrap())),
            ""
        );
    }
    // v2's runner and window hellos carry their own fields: read, with the role kept.
    let v2 = concat!(
        r#"{"t":"hello","role":"runner","label":"⏱ nightly","run":{"run":"r1","job":"j1","pid":42}}"#,
        "\n",
        r#"{"t":"hello","role":"window","label":"proj","strings":{},"languages":["en"]}"#,
        "\n"
    );
    let roles: Vec<Role> = ndjson_all(v2.as_bytes(), 5)
        .into_iter()
        .map(|m| match m {
            Msg::Hello(h) => h.role,
            m => panic!("{m:?}"),
        })
        .collect();
    assert_eq!(roles, [Role::Runner, Role::Window]);
    // And the hub's welcome to it reads in v2's client (t, protocol, features, client).
    let welcome = Msg::Welcome(Welcome {
        protocol: 3,
        features: [
            "mcp", "projects", "devices", "docker", "previews", "jobs", "machines",
        ]
        .map(String::from)
        .to_vec(),
        client: "a1b2c3d4".into(),
        window: None,
        built: None,
        hub: None,
        grants: None,
        limits: None,
        schema: None,
        resume: None,
        nonce: None,
    });
    let mut out = Vec::new();
    ndjson::encode(&welcome, &mut out).unwrap();
    assert_eq!(
        String::from_utf8(out).unwrap(),
        "{\"t\":\"welcome\",\"protocol\":3,\"features\":[\"mcp\",\"projects\",\"devices\",\"docker\",\"previews\",\"jobs\",\"machines\"],\"client\":\"a1b2c3d4\"}\n"
    );
}

#[test]
fn ndjson_lines_crlf_blank_and_bad() {
    let wire = b"\n\r\n  \n{\"t\":\"cancel\",\"id\":1}\r\nnot json\n{\"t\":\"later\",\"x\":1}\n[1]\n{\"id\":2}\n{\"t\":\"cancel\",\"id\":2}";
    let mut d = NdjsonDecoder::new();
    d.push(wire);
    let mut got = Vec::new();
    while let Some(m) = d.next_msg() {
        got.push(m);
    }
    assert!(matches!(got[0], Ok(Msg::Cancel(Cancel { id: 1 }))));
    assert!(matches!(got[1], Err(CodecError::Json(_))));
    assert_eq!(got[2], Ok(Msg::Unknown));
    assert!(matches!(got[3], Err(CodecError::Json(_))));
    assert!(matches!(got[4], Err(CodecError::Json(_))));
    assert_eq!(got.len(), 5);
    assert!(!d.is_closed());
    // The last line has no newline yet.
    assert_eq!(d.buffered(), "{\"t\":\"cancel\",\"id\":2}".len());
    d.push(b"\n");
    assert_eq!(d.next_msg(), Some(Ok(Msg::Cancel(Cancel { id: 2 }))));
}

#[test]
fn ndjson_line_limit() {
    let line = |n: usize| format!("{{\"t\":\"x\",\"p\":\"{}\"}}", "a".repeat(n - 16));
    let max = 100;
    // Exactly the limit, with LF or CRLF: read.
    for end in ["\n", "\r\n"] {
        let mut d = NdjsonDecoder::with_max_line(max);
        d.push(format!("{}{end}", line(max)).as_bytes());
        assert_eq!(d.next_msg(), Some(Ok(Msg::Unknown)), "{end:?}");
    }
    // One byte over, newline seen: fatal, once.
    let mut d = NdjsonDecoder::with_max_line(max);
    d.push(format!("{}\n{{\"t\":\"cancel\",\"id\":1}}\n", line(max + 1)).as_bytes());
    assert_eq!(
        d.next_msg(),
        Some(Err(CodecError::TooLarge { len: 101, max }))
    );
    assert!(d.is_closed());
    assert_eq!(d.next_msg(), None);
    d.push(b"{\"t\":\"cancel\",\"id\":1}\n");
    assert_eq!(d.next_msg(), None);
    // No newline yet: refused as soon as it is surely over (limit + a possible CR), without
    // waiting for the rest.
    let mut d = NdjsonDecoder::with_max_line(max);
    d.push(&[b'a'; 101]);
    assert_eq!(d.next_msg(), None);
    d.push(b"a");
    let e = d.next_msg().unwrap().unwrap_err();
    assert!(e.is_fatal());
    assert_eq!(e.bye_code(), Some(ErrorCode::TooLarge));
    // The writer refuses what the reader would.
    let big = Msg::Cancel(Cancel { id: 1 });
    let mut out = b"kept".to_vec();
    assert!(matches!(
        ndjson::encode_with_max(&big, &mut out, 5),
        Err(CodecError::TooLarge { .. })
    ));
    assert_eq!(out, b"kept");
    assert!(matches!(
        ndjson::encode(&Msg::Unknown, &mut out),
        Err(CodecError::NotSendable(_))
    ));
}

#[test]
fn ndjson_reads_a_long_line_cut_small_in_linear_time() {
    // 8 MiB in 4 KiB reads: each byte is scanned for a newline once (a quadratic reader scans
    // ~8 GiB here and takes minutes).
    let body = "a".repeat(8 << 20);
    let wire = format!("{{\"t\":\"event\",\"event\":\"x\",\"text\":\"{body}\"}}\n");
    let started = std::time::Instant::now();
    let got = ndjson_all(wire.as_bytes(), 4096);
    assert_eq!(got.len(), 1);
    assert!(started.elapsed().as_secs() < 20, "{:?}", started.elapsed());
}

#[test]
fn frames_refuse_bad_starts_large_frames_and_bad_payloads() {
    // Not the magic: fatal at the first wrong byte.
    let mut d = FrameDecoder::new();
    d.push(b"FX");
    assert_eq!(d.next_frame(), Some(Err(CodecError::BadStart)));
    assert_eq!(d.next_frame(), None);
    // A future magic (FHP\x05) is not ours either.
    let mut d = FrameDecoder::new();
    d.push(b"FHP\x05");
    assert_eq!(d.next_frame(), Some(Err(CodecError::BadStart)));
    // A frame over the limit is refused from its head alone.
    let mut d = FrameDecoder::without_magic().with_max_frame(10);
    d.push(&[0, 0, 0, 11, 0]);
    assert_eq!(
        d.next_frame(),
        Some(Err(CodecError::TooLarge { len: 11, max: 10 }))
    );
    assert!(d.is_closed());
    // Bad payloads cost one frame each; the stream stays in step.
    let mut wire = Vec::new();
    let mut raw = |kind: u8, p: &[u8]| {
        wire.extend_from_slice(&(p.len() as u32).to_be_bytes());
        wire.push(kind);
        wire.extend_from_slice(p);
    };
    raw(0, b"{nope");
    raw(0, b"[1,2]");
    raw(1, b"\x00");
    raw(1, b"\x00\x09{}");
    raw(1, b"\x00\x02[]");
    raw(2, b"1234567");
    raw(3, b"123456789");
    raw(9, b"from the future");
    raw(0, br#"{"t":"cancel","id":5}"#);
    let mut d = FrameDecoder::without_magic();
    d.push(&wire);
    let got: Vec<_> = std::iter::from_fn(|| d.next_frame()).collect();
    assert!(matches!(got[0], Err(CodecError::Json(_))));
    assert!(matches!(got[1], Err(CodecError::Json(_))));
    assert!(matches!(got[2], Err(CodecError::BadFrame(_))));
    assert!(matches!(got[3], Err(CodecError::BadFrame(_))));
    assert!(matches!(got[4], Err(CodecError::Json(_))));
    assert!(matches!(got[5], Err(CodecError::BadFrame(_))));
    assert!(matches!(got[6], Err(CodecError::BadFrame(_))));
    assert_eq!(got[7], Ok(Frame::Unknown { kind: 9 }));
    assert_eq!(got[8], Ok(Frame::Msg(Msg::Cancel(Cancel { id: 5 }))));
    assert_eq!(got.len(), 9);
    // The writer: limits, and nothing half-written.
    let mut out = b"kept".to_vec();
    let big = Frame::Bin {
        header: Map::new(),
        body: vec![0; 100],
    };
    assert!(matches!(
        frame::encode_with_max(&big, &mut out, 50),
        Err(CodecError::TooLarge { .. })
    ));
    let mut header = Map::new();
    header.insert("x".into(), Value::String("h".repeat(wire::BIN_HEADER_MAX)));
    let fat = Frame::Bin {
        header,
        body: Vec::new(),
    };
    assert!(matches!(
        frame::encode(&fat, &mut out),
        Err(CodecError::TooLarge { .. })
    ));
    assert!(frame::encode(&Frame::Unknown { kind: 9 }, &mut out).is_err());
    assert!(frame::encode_msg(&Msg::Unknown, &mut out).is_err());
    assert_eq!(out, b"kept");
}

#[test]
fn frame_layout_is_the_plans() {
    let mut out = Vec::new();
    frame::encode(&Frame::Ping(0x0102_0304_0506_0708), &mut out).unwrap();
    assert_eq!(out, [0, 0, 0, 8, 2, 1, 2, 3, 4, 5, 6, 7, 8]);
    out.clear();
    let mut header = Map::new();
    header.insert("t".into(), json!("term"));
    frame::encode(
        &Frame::Bin {
            header,
            body: b"hi".to_vec(),
        },
        &mut out,
    )
    .unwrap();
    // length 2 + 12 + 2 = 16, kind 1, header length 12, {"t":"term"}, raw bytes.
    assert_eq!(&out[..FRAME_HEAD], &[0, 0, 0, 16, 1]);
    assert_eq!(&out[FRAME_HEAD..FRAME_HEAD + 2], &[0, 12]);
    assert_eq!(&out[FRAME_HEAD + 2..], b"{\"t\":\"term\"}hi");
    assert_eq!(frame::magic(), b"FHP\x04");
}

#[test]
fn detect_tells_the_framings_apart() {
    assert_eq!(detect(b""), None);
    assert_eq!(detect(b" \r\n"), None);
    assert_eq!(detect(b"{"), Some(Ok(Framing::Ndjson)));
    assert_eq!(detect(b"\n {\"t\""), Some(Ok(Framing::Ndjson)));
    assert_eq!(detect(b"F"), None);
    assert_eq!(detect(b"FHP"), None);
    assert_eq!(detect(b"FHP\x04"), Some(Ok(Framing::Framed)));
    assert_eq!(detect(b"FHP\x04\x00\x00"), Some(Ok(Framing::Framed)));
    assert_eq!(detect(b"FHP\x03"), Some(Err(CodecError::BadStart)));
    assert_eq!(detect(b"GET / HTTP/1.1"), Some(Err(CodecError::BadStart)));
    assert_eq!(detect(b" FHP\x04"), Some(Err(CodecError::BadStart)));
}

#[test]
fn protocol_agreement() {
    let hello = |p: Option<u64>| Hello {
        role: Role::Cli,
        protocol: p,
        client: None,
        features: None,
        token: None,
        chat: None,
        resume: None,
    };
    assert_eq!(negotiate(&hello(None)), Ok(3));
    assert_eq!(negotiate(&hello(Some(3))), Ok(3));
    assert_eq!(negotiate(&hello(Some(4))), Ok(4));
    assert_eq!(negotiate(&hello(Some(9))), Ok(PROTOCOL));
    assert_eq!(negotiate(&hello(Some(2))), Err(ErrorCode::Protocol));
    assert_eq!(ErrorCode::Protocol.exit(), 10);
    let welcome = |p| Welcome {
        protocol: p,
        features: vec![],
        client: "c".into(),
        window: None,
        built: None,
        hub: None,
        grants: None,
        limits: None,
        schema: None,
        resume: None,
        nonce: None,
    };
    assert_eq!(check_welcome(&welcome(3)), Ok(3));
    assert_eq!(check_welcome(&welcome(4)), Ok(4));
    assert_eq!(check_welcome(&welcome(1)), Err(ErrorCode::Protocol));
    let ours = ["page", "bin", "credits"].map(String::from);
    let theirs = ["credits", "mcp", "page"].map(String::from);
    assert_eq!(common_features(&ours, Some(&theirs)), ["page", "credits"]);
    assert!(common_features(&ours, None).is_empty());
}

#[test]
fn the_codes_nf7db4_named_are_in_the_schema() {
    // REFUSED keeps v2's CLI word (the v2 corpus and the parity check use it).
    assert_eq!(ErrorCode::Refused.word(None), "not-allowed");
    assert_eq!(ErrorCode::Refused.exit(), 5);
    // A failed cookie MAC is bye NOT_CONNECTED: word unauthenticated, exit 5.
    assert!(BYE_CODES.contains(&ErrorCode::NotConnected));
    assert_eq!(ErrorCode::NotConnected.word(None), "unauthenticated");
    // Client states with no hub error.
    assert_eq!(ClientCode::NotRunning.word(), "not-running");
    assert_eq!(ClientCode::NotRunning.exit(), 3);
    assert_eq!(ClientCode::WrongOwner.exit(), 5);
    assert_eq!(ClientCode::Disconnected.exit(), ErrorCode::TooSlow.exit());
    assert_eq!(CLIENT_CODES.len(), 4);
    for c in BYE_CODES {
        assert_ne!(*c, ErrorCode::Unknown);
    }
    // welcome.nonce and auth{mac}.
    let m: Msg = serde_json::from_str(&format!(
        r#"{{"t":"welcome","protocol":3,"features":[],"client":"x","nonce":"{}"}}"#,
        "ab".repeat(32)
    ))
    .unwrap();
    let Msg::Welcome(w) = m else { panic!() };
    assert_eq!(w.nonce.as_deref().map(str::len), Some(64));
    let a = json!({"t": "auth", "mac": "ab".repeat(32)});
    assert_eq!(validate("Msg", Some(&a)), "");
    let long = json!({"t": "auth", "mac": "ab".repeat(33)});
    assert_ne!(validate("Msg", Some(&long)), "");
    assert_ne!(validate("Msg", Some(&json!({"t": "auth"}))), "");
}
