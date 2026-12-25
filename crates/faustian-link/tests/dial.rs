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
    assert!(matches!(s.next().await, Some(StreamItem::Event(e)) if e.seq == Some(11)));
    hub.drop_all();
    assert!(matches!(s.next().await, Some(StreamItem::Disconnected(_))));
    hub.change("Deli Recep", "b");
    assert!(matches!(
        s.next().await,
        Some(StreamItem::Resumed { exact: true, .. })
    ));
    assert!(matches!(s.next().await, Some(StreamItem::Event(e)) if e.seq == Some(12)));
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
