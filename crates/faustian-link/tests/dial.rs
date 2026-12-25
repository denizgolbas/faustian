//! `dial_stdio` (the far side of an ssh target) without ssh, on every OS: the client's byte stream
//! goes through `dial_stdio` to the test hub on this OS's real local transport, exactly as ssh's
//! stdin/stdout would carry it. The far side answers the cookie, takes the nonce out of the welcome
//! and then copies bytes; both framings work.

mod support;

use faustian_link::dial::{DialOpts, dial_stdio};
use faustian_link::discover::{self, Channel, DataRoot};
use faustian_link::transport::{Dial, DialFuture, Dialed};
use faustian_link::{Backoff, ConnectOpts, Framing, Link, StreamItem, Subscription, Target, auth};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use support::testhub::TestHub;

/// Dials by running `dial_stdio` in a task, as ssh would run it on the other computer.
struct ViaDialStdio(DialOpts);

impl Dial for ViaDialStdio {
    fn dial(&self) -> DialFuture<'_> {
        Box::pin(async move {
            let (client, bridge) = tokio::io::duplex(64 * 1024);
            let (r, w) = tokio::io::split(bridge);
            let opts = self.0.clone();
            tokio::spawn(async move {
                let _ = dial_stdio(&opts, r, w).await;
            });
            Ok(Dialed::plain(Box::new(client)))
        })
    }
}

fn root() -> tempfile::TempDir {
    let base = if cfg!(unix) {
        PathBuf::from("/tmp")
    } else {
        std::env::temp_dir()
    };
    tempfile::Builder::new()
        .prefix("flk-")
        .tempdir_in(base)
        .unwrap()
}

fn serve(root: &std::path::Path) -> (TestHub, tokio::task::JoinHandle<()>, DialOpts) {
    let cookie = auth::write_cookie(&auth::cookie_path(root)).unwrap();
    let hub = TestHub::new().with_cookie(cookie);
    let addr = DataRoot::overridden(root, Channel::Preview).address();
    let task = match &addr {
        #[cfg(unix)]
        discover::Address::Socket(p) => support::testhub::listen_unix(&hub, p),
        #[cfg(windows)]
        discover::Address::Pipe(name) => support::testhub::listen_pipe(&hub, name),
        #[allow(unreachable_patterns)]
        other => panic!("{other:?}"),
    };
    let opts = DialOpts {
        target: Target::from(addr),
        cookie: Some(auth::cookie_path(root)),
    };
    (hub, task, opts)
}

async fn through_dial_stdio(framing: Framing) {
    let dir = root();
    let (hub, _task, dial) = serve(dir.path());
    let mut o = ConnectOpts::new(Target::Custom(Arc::new(ViaDialStdio(dial))), "faustian-cli");
    o.framing = framing;
    o.timeout = Duration::from_secs(20);
    let link = Link::connect(o).await.unwrap();
    assert!(
        link.hub().nonce.is_none(),
        "the far side took the nonce out"
    );
    assert_eq!(
        link.call_raw("echo", json!({"x": "ç"}), None)
            .await
            .unwrap(),
        json!({"x": "ç"})
    );
    let log = hub.log();
    assert_eq!(
        (
            log[0]["t"].as_str(),
            log[1]["t"].as_str(),
            log[2]["op"].as_str()
        ),
        (Some("hello"), Some("auth"), Some("echo")),
        "{log:?}"
    );
    assert_eq!(
        log.iter().filter(|m| m["t"] == "auth").count(),
        1,
        "the client sent no auth of its own"
    );
}

#[tokio::test]
async fn ndjson_through_dial_stdio() {
    through_dial_stdio(Framing::Ndjson).await;
}

#[tokio::test]
async fn framed_through_dial_stdio() {
    through_dial_stdio(Framing::Framed).await;
}

#[tokio::test]
async fn resume_through_dial_stdio() {
    let dir = root();
    let (hub, _task, dial) = serve(dir.path());
    let mut o = ConnectOpts::new(Target::Custom(Arc::new(ViaDialStdio(dial))), "faustian-cli");
    o.timeout = Duration::from_secs(20);
    o.reconnect = Some(Backoff {
        first: Duration::from_millis(20),
        max: Duration::from_millis(200),
        give_up_after: Some(Duration::from_secs(20)),
    });
    let link = Link::connect(o).await.unwrap();
    let (_, mut s) = link.subscribe(Subscription::chat("Recep")).await.unwrap();
    hub.change("Deli Recep", "a");
    assert!(matches!(next(&mut s).await, Some(StreamItem::Event(e)) if e.seq == Some(11)));
    hub.drop_all();
    assert!(matches!(
        next(&mut s).await,
        Some(StreamItem::Disconnected(_))
    ));
    hub.change("Deli Recep", "b");
    assert!(matches!(
        next(&mut s).await,
        Some(StreamItem::Resumed { exact: true, .. })
    ));
    assert!(matches!(next(&mut s).await, Some(StreamItem::Event(e)) if e.seq == Some(12)));
    assert_eq!(
        link.call_raw("hub.status", Value::Null, None)
            .await
            .unwrap()["protocol"],
        4
    );
}

#[tokio::test]
async fn without_the_cookie_the_far_side_cannot_get_in() {
    let dir = root();
    let (_hub, _task, mut dial) = serve(dir.path());
    dial.cookie = Some(dir.path().join("no-such-cookie"));
    let o = ConnectOpts::new(Target::Custom(Arc::new(ViaDialStdio(dial))), "faustian-cli");
    let link = Link::connect(o).await.unwrap();
    let err = link
        .call_raw("hub.status", Value::Null, None)
        .await
        .unwrap_err();
    assert_eq!((err.word(), err.exit()), ("unauthenticated".into(), 5));
}

/// The next stream item, or a failing test after 20 s (not a hang until the job's timeout).
async fn next(s: &mut faustian_link::EventStream) -> Option<StreamItem> {
    tokio::time::timeout(Duration::from_secs(20), s.next())
        .await
        .expect("a stream item within 20 s")
}

/// Mutation gap: the far side holds at most the pre-auth cap of a client that never finishes
/// its hello (NDJSON without a newline, or a framed hello that claims a huge length).
#[tokio::test]
async fn a_hello_flood_is_refused_before_dialling() {
    let nowhere = DialOpts {
        target: Target::Socket(PathBuf::from("/nonexistent/hub.sock")),
        cookie: None,
    };
    let mut flood = b"{\"t\":\"hello\",\"x\":\"".to_vec();
    flood.extend(std::iter::repeat_n(b'x', 1024 * 1024));
    let mut out = Vec::new();
    let err = dial_stdio(&nowhere, &flood[..], &mut out)
        .await
        .unwrap_err();
    assert_eq!(err.word(), "protocol", "{err}");
    assert!(err.to_string().contains("before the handshake"), "{err}");

    let mut framed = faustian_proto::wire::MAGIC.to_vec();
    framed.extend_from_slice(&(10_000_000u32).to_be_bytes());
    framed.push(0);
    let err = dial_stdio(&nowhere, &framed[..], &mut out)
        .await
        .unwrap_err();
    assert_eq!(err.word(), "protocol", "{err}");
    assert!(
        err.to_string().contains("a first frame of 10000000 bytes"),
        "{err}"
    );
    assert!(out.is_empty(), "nothing was written back");
}

/// A hub whose welcome carries a nonce and fields this build does not know.
struct NewerHub;

impl Dial for NewerHub {
    fn dial(&self) -> DialFuture<'_> {
        Box::pin(async move {
            let (ours, theirs) = tokio::io::duplex(64 * 1024);
            tokio::spawn(async move {
                use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
                let (r, mut w) = tokio::io::split(theirs);
                let mut lines = BufReader::new(r).lines();
                let _hello = lines.next_line().await;
                let nonce = "ab".repeat(32);
                let welcome = format!(
                    "{{\"t\":\"welcome\",\"protocol\":4,\"features\":[],\"client\":\"c1\",\
                     \"nonce\":\"{nonce}\",\"newField\":[1,2.50,1e3],\"hub\":{{\"version\":\"9\",\"extra\":true}},\
                     \"odd\":\"\\ud83d\"}}\n"
                );
                w.write_all(welcome.as_bytes()).await.unwrap();
                let _auth = lines.next_line().await;
                // Hold the connection until the far side goes.
                while let Ok(Some(_)) = lines.next_line().await {}
            });
            Ok(Dialed::plain(Box::new(ours)))
        })
    }
}

/// Review note 6: the far side takes only the nonce out of the welcome; every other field,
/// known or not, reaches the client as the hub wrote it.
#[tokio::test]
async fn the_welcome_keeps_fields_this_build_does_not_know() {
    let dir = root();
    let cookie = auth::cookie_path(dir.path());
    auth::write_cookie(&cookie).unwrap();
    let opts = DialOpts {
        target: Target::Custom(Arc::new(NewerHub)),
        cookie: Some(cookie),
    };
    let (client, bridge) = tokio::io::duplex(64 * 1024);
    let (r, w) = tokio::io::split(bridge);
    let far = tokio::spawn(async move { dial_stdio(&opts, r, w).await });
    let (cr, mut cw) = tokio::io::split(client);
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
    cw.write_all(b"{\"t\":\"hello\",\"role\":\"client\",\"protocol\":4,\"client\":{\"name\":\"faustian-cli\",\"version\":\"1\"}}\n")
        .await
        .unwrap();
    let line = tokio::time::timeout(
        Duration::from_secs(20),
        BufReader::new(cr).lines().next_line(),
    )
    .await
    .expect("a welcome in time")
    .unwrap()
    .unwrap();
    // Byte for byte, less the nonce: number spellings and a lone surrogate escape included.
    assert_eq!(
        line,
        r#"{"t":"welcome","protocol":4,"features":[],"client":"c1","newField":[1,2.50,1e3],"hub":{"version":"9","extra":true},"odd":"\ud83d"}"#
    );
    drop(cw);
    far.abort();
}
