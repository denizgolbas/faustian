//! Link over the real local transport of this OS (a Unix socket, or a named pipe with its owner
//! check) to the scripted protocol 4 hub that asks for the cookie: the right cookie gets in, a
//! wrong or missing one is refused (`unauthenticated`, exit 5), and a subscription resumes by
//! `seq` across a dropped connection. Every test has its own data root (and so its own socket or
//! pipe and cookie); nothing touches the user's `~/.faustian`.

mod support;

use faustian_link::discover::{self, Channel, DataRoot};
use faustian_link::{Backoff, ConnectOpts, Link, StreamItem, Subscription, Target, auth};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::time::Duration;
use support::testhub::TestHub;

/// A data root with a short path (a Unix socket path must stay under ~100 bytes).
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

/// Starts the test hub on this OS's local address for `root`, with a fresh cookie there.
fn serve(root: &std::path::Path) -> (TestHub, tokio::task::JoinHandle<()>) {
    let cookie = auth::write_cookie(&auth::cookie_path(root)).unwrap();
    let hub = TestHub::new().with_cookie(cookie);
    let task = match DataRoot::overridden(root, Channel::Preview).address() {
        #[cfg(unix)]
        discover::Address::Socket(p) => support::testhub::listen_unix(&hub, &p),
        #[cfg(windows)]
        discover::Address::Pipe(name) => support::testhub::listen_pipe(&hub, &name),
        #[allow(unreachable_patterns)]
        other => panic!("unexpected address {other:?}"),
    };
    (hub, task)
}

#[tokio::test]
async fn the_right_cookie_gets_in() {
    let dir = root();
    let (hub, _task) = serve(dir.path());
    let o = ConnectOpts::local(
        &DataRoot::overridden(dir.path(), Channel::Preview),
        "faustian-cli",
    );
    assert!(o.target.is_local());
    let link = Link::connect(o).await.unwrap();
    assert!(link.hub().nonce.is_some(), "the welcome carried a nonce");
    assert_eq!(
        link.call_raw("hub.status", Value::Null, None)
            .await
            .unwrap()["protocol"],
        4
    );
    let log = hub.log();
    assert_eq!(
        log[1]["t"], "auth",
        "auth goes right after the hello: {log:?}"
    );
    assert_eq!(log[1]["mac"].as_str().unwrap().len(), 64);
}

#[tokio::test]
async fn a_wrong_or_missing_cookie_is_refused() {
    let dir = root();
    let (_hub, _task) = serve(dir.path());

    let other = root();
    let mut o = ConnectOpts::local(
        &DataRoot::overridden(dir.path(), Channel::Preview),
        "faustian-cli",
    );
    o.cookie = Some(auth::cookie_path(other.path()));
    auth::write_cookie(o.cookie.as_ref().unwrap()).unwrap(); // a cookie, but not this hub's
    let link = Link::connect(o.clone()).await.unwrap();
    let err = link
        .call_raw("hub.status", Value::Null, None)
        .await
        .unwrap_err();
    assert_eq!(
        (err.word(), err.exit()),
        ("unauthenticated".into(), 5),
        "{err}"
    );

    std::fs::remove_file(o.cookie.as_ref().unwrap()).unwrap();
    let err = Link::connect(o).await.err().unwrap();
    assert_eq!(
        (err.word(), err.exit()),
        ("unauthenticated".into(), 5),
        "{err}"
    );
}

#[tokio::test]
async fn nothing_listening_is_not_running() {
    let dir = root();
    let mut o = ConnectOpts::local(
        &DataRoot::overridden(dir.path(), Channel::Preview),
        "faustian-cli",
    );
    o.timeout = Duration::from_secs(5);
    let err = Link::connect(o).await.err().unwrap();
    assert_eq!((err.word(), err.exit()), ("not-running".into(), 3), "{err}");
}

#[tokio::test]
async fn a_subscription_resumes_over_the_real_transport() {
    let dir = root();
    let (hub, _task) = serve(dir.path());
    let mut o = ConnectOpts::local(
        &DataRoot::overridden(dir.path(), Channel::Preview),
        "faustian-cli",
    );
    o.reconnect = Some(Backoff {
        first: Duration::from_millis(20),
        max: Duration::from_millis(200),
        give_up_after: Some(Duration::from_secs(20)),
    });
    let link = Link::connect(o).await.unwrap();
    let (page, mut s) = link.subscribe(Subscription::chat("Recep")).await.unwrap();
    assert_eq!(page["seq"], 10);
    hub.change("Deli Recep", "a");
    let Some(StreamItem::Event(e)) = next(&mut s).await else {
        panic!()
    };
    assert_eq!(e.seq, Some(11));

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
    let Some(StreamItem::Event(e)) = next(&mut s).await else {
        panic!()
    };
    assert_eq!(
        (e.seq, e.data["ops"][0]["add"].clone()),
        (Some(12), json!("b"))
    );
    assert_eq!(
        hub.calls("chat.subscribe")[1]["args"]["since"],
        json!({"epoch": 1, "seq": 11})
    );
    // Both connections answered the cookie.
    assert_eq!(hub.log().iter().filter(|m| m["t"] == "auth").count(), 2);
}

#[cfg(windows)]
#[tokio::test]
async fn the_pipe_owner_check_accepts_our_own_hub() {
    // The squatter case (another user owns the pipe) needs a second user: see the CI workflow.
    let dir = root();
    let (_hub, _task) = serve(dir.path());
    let Target::Pipe(name) =
        Target::from(DataRoot::overridden(dir.path(), Channel::Preview).address())
    else {
        panic!()
    };
    faustian_link::transport::npipe::connect(&name)
        .await
        .unwrap();
}

#[cfg(unix)]
#[tokio::test]
async fn the_socket_owner_check_accepts_our_own_hub() {
    let dir = root();
    let (_hub, _task) = serve(dir.path());
    let Target::Socket(p) =
        Target::from(DataRoot::overridden(dir.path(), Channel::Preview).address())
    else {
        panic!()
    };
    faustian_link::transport::unix::connect(&p).await.unwrap();
}

/// The next stream item, or a failing test after 20 s (not a hang until the job's timeout).
async fn next(s: &mut faustian_link::EventStream) -> Option<StreamItem> {
    tokio::time::timeout(Duration::from_secs(20), s.next())
        .await
        .expect("a stream item within 20 s")
}

/// Review finding 2, over a real socket or pipe: the hub refuses the cookie and closes before
/// the first call is written. The call's write fails, but the bye read before it decides:
/// `unauthenticated`, exit 5, and no second connection, with or without reconnect.
#[tokio::test]
async fn a_refusal_that_arrives_before_the_first_call_is_unauthenticated() {
    for round in 0..40 {
        let dir = root();
        let (hub, _task) = serve(dir.path());
        let other = root();
        let mut o = ConnectOpts::local(
            &DataRoot::overridden(dir.path(), Channel::Preview),
            "faustian-cli",
        );
        o.cookie = Some(auth::cookie_path(other.path()));
        auth::write_cookie(o.cookie.as_ref().unwrap()).unwrap();
        if round % 2 == 0 {
            o.reconnect = Some(Backoff::default());
        }
        let link = Link::connect(o).await.unwrap();
        // The hub has sent its bye and closed: the race the review found.
        while hub.connections() > 0 {
            tokio::task::yield_now().await;
        }
        let err = link
            .call_raw("hub.status", Value::Null, None)
            .await
            .unwrap_err();
        assert_eq!(
            (err.word(), err.exit()),
            ("unauthenticated".into(), 5),
            "round {round}: {err}"
        );
        // Give a wrong reconnect the chance to show: one more call, then count.
        let _ = link.call_raw("hub.status", Value::Null, None).await;
        assert_eq!(hub.served(), 1, "round {round}: connected again");
    }
}

/// Delta review, blocking, over a real socket or pipe: the link holds 400 subscriptions, the
/// cookie file changes and the connection drops. The re-dialled connection is refused after its
/// welcome while the link writes the re-opens: every stream ends `unauthenticated`, and the hub
/// serves exactly one more connection (it served about 130 in 3 s before the fix).
#[tokio::test]
async fn a_refused_redial_with_many_streams_ends_them_all_once() {
    let dir = root();
    let (hub, _task) = serve(dir.path());
    let mut o = ConnectOpts::local(
        &DataRoot::overridden(dir.path(), Channel::Preview),
        "faustian-cli",
    );
    o.reconnect = Some(Backoff {
        first: Duration::from_millis(20),
        max: Duration::from_millis(200),
        give_up_after: None,
    });
    let cookie = o.cookie.clone().unwrap();
    let link = Link::connect(o).await.unwrap();
    let mut streams = Vec::new();
    for _ in 0..400 {
        streams.push(link.subscribe(Subscription::chat("Recep")).await.unwrap().1);
    }
    auth::write_cookie(&cookie).unwrap(); // the hub keeps its own: ours is wrong now
    hub.drop_all();
    for (i, s) in streams.iter_mut().enumerate() {
        let end = loop {
            match next(s).await {
                Some(StreamItem::End(e)) => break e,
                Some(StreamItem::Disconnected(_)) => {}
                other => panic!("stream {i}: {other:?}"),
            }
        };
        assert_eq!(
            (end.word(), end.exit()),
            ("unauthenticated".into(), 5),
            "stream {i}: {end}"
        );
    }
    assert_eq!(hub.served(), 2, "one re-dial, then no more");
}
