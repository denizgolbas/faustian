//! The fake hub answers faustian-link's real client with its recorded frames, over both framings.

use faustian_fakehub::{FakeHub, Script, temp_address};
use faustian_link::{ConnectOpts, Link, LinkError, Target};
use faustian_proto::{ErrorCode, Framing};
use serde_json::{Value, json};

const SCRIPT: &str = r#"
// A comment, then the frames.
{"call": {"op": "hub.status"}, "result": {"ok": true, "data": {"protocol": 4, "state": "ready"}}}
{"call": {"op": "chat.read", "args": {"chat": "nope"}}, "result": {"ok": false, "code": "NOT_FOUND", "error": "no chat named nope", "detail": {"what": "chat"}}}
{"call": {"op": "chat.read"}, "result": {"ok": true, "data": {"chat": "w1:c1"}}}
{"call": {"op": "limits.set"}, "result": {"ok": false, "code": "RATE_LIMITED", "error": "slow down", "retryAfterMs": 250}}
{"call": {"op": "test.drain"}, "bye": {"code": "DRAINING", "error": "upgrading"}}
"#;

fn opts(hub: &FakeHub, framing: Framing) -> ConnectOpts {
    let target = if cfg!(windows) {
        Target::Pipe(hub.address().to_string())
    } else {
        Target::Socket(hub.address().into())
    };
    let mut o = ConnectOpts::new(target, "fakehub-test");
    o.framing = framing;
    o
}

#[test]
fn it_replays_results_errors_and_byes() {
    let dir = tempfile::tempdir().unwrap();
    let hub = FakeHub::start(Script::parse(SCRIPT).unwrap(), temp_address(dir.path())).unwrap();
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    for framing in [Framing::Ndjson, Framing::Framed] {
        rt.block_on(async {
            let link = Link::connect(opts(&hub, framing)).await.unwrap();
            let d = link.call_raw("hub.status", json!({}), None).await.unwrap();
            assert_eq!(d, json!({"protocol": 4, "state": "ready"}));
            // The first line whose args are in the call.
            let d = link
                .call_raw("chat.read", json!({"chat": "w1:c1", "last": 3}), None)
                .await
                .unwrap();
            assert_eq!(d["chat"], "w1:c1");
            let e = link
                .call_raw("chat.read", json!({"chat": "nope"}), None)
                .await
                .unwrap_err();
            assert_eq!(
                (e.code(), e.word().as_str(), e.exit()),
                (Some(ErrorCode::NotFound), "no-chat", 4)
            );
            let e = link
                .call_raw("limits.set", json!({}), None)
                .await
                .unwrap_err();
            assert!(
                matches!(
                    e,
                    LinkError::Hub {
                        retry_after_ms: Some(250),
                        ..
                    }
                ),
                "{e:?}"
            );
            // A call no line answers: UNKNOWN_OP, not a hang.
            let e = link.call_raw("nope.op", json!({}), None).await.unwrap_err();
            assert_eq!(e.code(), Some(ErrorCode::UnknownOp));
            // A recorded bye ends the connection.
            let e = link
                .call_raw("test.drain", json!({}), None)
                .await
                .unwrap_err();
            assert_eq!(e.exit(), 3, "{e:?}");
        });
    }
    let ops: Vec<String> = hub
        .calls()
        .iter()
        .map(|c| c["op"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(ops.iter().filter(|o| *o == "hub.status").count(), 2);
    assert_eq!(hub.calls()[1]["args"], json!({"chat": "w1:c1", "last": 3}));
    // Each client's hello, as it sent it: in the log beside the calls, but not one of them.
    let hellos = hub.hellos();
    assert_eq!(hellos.len(), 2, "{hellos:?}");
    for h in &hellos {
        assert_eq!(h["client"]["name"], "fakehub-test", "{h}");
        assert!(h.get("token").is_none_or(Value::is_null), "{h}");
    }
    assert!(hub.calls().iter().all(|c| c.get("hello").is_none()));
}

/// A client's token is in its hello as it gave it (`hellos`), for a test that asks what a
/// client said of itself (`FAUSTIAN_TOKEN`, CLI-1.13).
#[test]
fn it_keeps_each_hello_with_its_token() {
    let dir = tempfile::tempdir().unwrap();
    let hub = FakeHub::start(Script::parse(SCRIPT).unwrap(), temp_address(dir.path())).unwrap();
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    rt.block_on(async {
        let mut o = opts(&hub, Framing::Ndjson);
        o.token = Some("fmcp_given".into());
        let link = Link::connect(o).await.unwrap();
        link.call_raw("hub.status", json!({}), None).await.unwrap();
    });
    let hellos = hub.hellos();
    assert_eq!(hellos.len(), 1, "{hellos:?}");
    assert_eq!(hellos[0]["token"], "fmcp_given");
    assert_eq!(hub.calls().len(), 1);
}

#[test]
fn a_script_must_be_frames_the_protocol_reads() {
    for bad in [
        r#"{"call": {"op": "x"}}"#,
        r#"{"call": {"op": "x"}, "result": {"ok": "yes"}}"#,
        r#"{"call": {"op": "x"}, "result": {"ok": false, "code": 5}}"#,
        r#"{"call": {"op": "x"}, "bye": {"code": "DRAINING"}, "result": {"ok": true}}"#,
        r#"{"call": {"op": "x", "argz": {}}, "result": {"ok": true}}"#,
        "not json",
    ] {
        assert!(Script::parse(bad).is_err(), "{bad}");
    }
}

/// `Script::v2`: greeted as v2's hub greets. A `client` gets protocol 3 and its calls answered; a
/// `cli` (a v3 role v2 does not know) is taken for a window, and its welcome is not one the link
/// reads. Each hello is recorded with its role.
#[test]
fn as_v2_only_a_client_is_a_client() {
    let dir = tempfile::tempdir().unwrap();
    let script = Script::parse(SCRIPT).unwrap().v2();
    let hub = FakeHub::start(script, temp_address(dir.path())).unwrap();
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    rt.block_on(async {
        let link = Link::connect(opts(&hub, Framing::Ndjson)).await.unwrap();
        let d = link.call_raw("hub.status", json!({}), None).await.unwrap();
        assert_eq!(d["state"], "ready");
        link.close().await;

        let mut cli = opts(&hub, Framing::Ndjson);
        cli.role = faustian_proto::Role::Cli;
        let Err(e) = Link::connect(cli).await else {
            panic!("a window's welcome was read as a client's");
        };
        assert!(
            matches!(&e, LinkError::Protocol { why, .. } if why.contains("not a welcome")),
            "{e:?}"
        );
    });
    let said: Vec<(Value, Value)> = hub
        .hellos()
        .iter()
        .map(|h| (h["role"].clone(), h["client"]["name"].clone()))
        .collect();
    assert_eq!(
        said,
        [
            (json!("client"), json!("fakehub-test")),
            (json!("cli"), json!("fakehub-test"))
        ]
    );
    assert_eq!(hub.calls().len(), 1, "a window's messages are not calls");
}
