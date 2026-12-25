//! Link over `ssh … dial-stdio` to a local sshd started by the test (Linux CI; see
//! `support/sshd.rs`), with this crate's `faustian-link-dial` as the far side's command:
//!
//! - to v2's Node hub: calls, follow, and a reconnect after the hub restarts (a new ssh each time);
//! - to the protocol 4 test hub that asks for the cookie: the far side answers it, the client sees
//!   no nonce and reads no cookie, and the subscription resumes by `seq` across a drop;
//! - no `faustian` on the far side (exit 127) and no sshd: `not-running`, exit 3, with ssh's reason.

#![cfg(unix)]

mod support;

use faustian_link::{Backoff, ConnectOpts, Link, StreamItem, Subscription, Target, auth};
use serde_json::{Value, json};
use std::time::Duration;
use support::nodehub::{FakeWindow, NodeHub, WinChat, scratch_home, v2_extension};
use support::sshd::{self, Sshd, dial_bin};

fn s(v: &str) -> String {
    v.to_string()
}

async fn next_item(st: &mut faustian_link::EventStream) -> Option<StreamItem> {
    tokio::time::timeout(Duration::from_secs(30), st.next())
        .await
        .expect("an item in time")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn node_hub_over_ssh() {
    if !sshd::enabled() {
        return;
    }
    let Some(ext) = v2_extension() else { return };
    let sshd = Sshd::start().await;
    let home = scratch_home();
    let mut hub = NodeHub::start(&ext, home.path()).await;
    let w = FakeWindow::join(
        &hub.target(),
        vec![WinChat::new("c1", "Deli Recep", "idle", 3)],
    )
    .await;

    let target = sshd.target(vec![
        dial_bin().display().to_string(),
        s("--v2-home"),
        home.path().display().to_string(),
    ]);
    let mut o = ConnectOpts::new(Target::Ssh(target), "faustian-cli");
    o.timeout = Duration::from_secs(30);
    o.reconnect = Some(Backoff {
        first: Duration::from_millis(100),
        max: Duration::from_secs(1),
        give_up_after: Some(Duration::from_secs(60)),
    });
    let link = Link::connect(o)
        .await
        .unwrap_or_else(|e| panic!("{e}\nsshd log:\n{}", sshd.log()));
    assert_eq!(link.hub().protocol, 3);

    // The same answers as a local link.
    let local = Link::connect(ConnectOpts::v2_home(home.path(), "faustian-cli"))
        .await
        .unwrap();
    for (op, args) in [
        ("chats.list", json!({})),
        ("chat.read", json!({"chat": "Recep", "limit": 2})),
        ("hub.status", json!({})),
    ] {
        assert_eq!(
            link.call_raw(op, args.clone(), None).await.unwrap(),
            local.call_raw(op, args, None).await.unwrap(),
            "{op}"
        );
    }

    let (_, mut st) = link.follow("Recep").await.unwrap();
    assert!(matches!(
        next_item(&mut st).await,
        Some(StreamItem::Event(_))
    ));
    w.add("c1", "agent", "over ssh");
    match next_item(&mut st).await {
        Some(StreamItem::Event(e)) => assert_eq!(e.data["items"][0]["text"], "over ssh"),
        other => panic!("{other:?}"),
    }

    // The hub restarts: the ssh session ends with it, and a new one is made.
    hub.kill().await;
    drop(w);
    assert!(matches!(
        next_item(&mut st).await,
        Some(StreamItem::Disconnected(_))
    ));
    hub.restart().await;
    let w = FakeWindow::join(
        &hub.target(),
        vec![WinChat::new("c1", "Deli Recep", "idle", 3)],
    )
    .await;
    assert!(matches!(
        next_item(&mut st).await,
        Some(StreamItem::Resumed { exact: false, .. })
    ));
    assert!(matches!(
        next_item(&mut st).await,
        Some(StreamItem::Event(_))
    ));
    w.add("c1", "agent", "after the restart");
    match next_item(&mut st).await {
        Some(StreamItem::Event(e)) => assert_eq!(e.data["items"][0]["text"], "after the restart"),
        other => panic!("{other:?}"),
    }
    assert!(link.stats().connections >= 2);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_far_side_answers_the_cookie_and_resume_works_over_ssh() {
    if !sshd::enabled() {
        return;
    }
    let sshd = Sshd::start().await;
    let root = tempfile::Builder::new()
        .prefix("flk-")
        .tempdir_in("/tmp")
        .unwrap();
    let cookie = auth::write_cookie(&auth::cookie_path(root.path())).unwrap();
    let hub = support::testhub::TestHub::new().with_cookie(cookie);
    let sock = root.path().join("remote").join("hub.sock");
    let _task = support::testhub::listen_unix(&hub, &sock);

    let target = sshd.target(vec![
        dial_bin().display().to_string(),
        s("--root"),
        root.path().display().to_string(),
    ]);
    let mut o = ConnectOpts::new(Target::Ssh(target), "faustian-cli");
    o.timeout = Duration::from_secs(30);
    o.reconnect = Some(Backoff {
        first: Duration::from_millis(100),
        max: Duration::from_secs(1),
        give_up_after: Some(Duration::from_secs(60)),
    });
    assert_eq!(o.cookie, None, "an ssh target has no cookie here");
    let link = Link::connect(o)
        .await
        .unwrap_or_else(|e| panic!("{e}\nsshd log:\n{}", sshd.log()));
    assert!(
        link.hub().nonce.is_none(),
        "the far side took the nonce out"
    );
    assert_eq!(
        link.call_raw("hub.status", Value::Null, None)
            .await
            .unwrap()["protocol"],
        4
    );
    let log = hub.log();
    assert_eq!(
        (log[0]["t"].as_str(), log[1]["t"].as_str()),
        (Some("hello"), Some("auth")),
        "{log:?}"
    );
    assert_eq!(
        log[0]["client"]["name"], "faustian-cli",
        "the MAC is bound to the client's own name"
    );

    let (_, mut st) = link.subscribe(Subscription::chat("Recep")).await.unwrap();
    hub.change("Deli Recep", "a");
    assert!(matches!(next_item(&mut st).await, Some(StreamItem::Event(e)) if e.seq == Some(11)));
    hub.drop_all();
    assert!(matches!(
        next_item(&mut st).await,
        Some(StreamItem::Disconnected(_))
    ));
    hub.change("Deli Recep", "b");
    assert!(matches!(
        next_item(&mut st).await,
        Some(StreamItem::Resumed { exact: true, .. })
    ));
    assert!(matches!(next_item(&mut st).await, Some(StreamItem::Event(e)) if e.seq == Some(12)));
    assert_eq!(
        hub.calls("chat.subscribe")[1]["args"]["since"],
        json!({"epoch": 1, "seq": 11})
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn no_faustian_on_the_far_side_or_no_sshd_is_not_running() {
    if !sshd::enabled() {
        return;
    }
    let sshd = Sshd::start().await;
    let mut o = ConnectOpts::new(
        Target::Ssh(sshd.target(vec![
            s("/nonexistent/faustian"),
            s("daemon"),
            s("dial-stdio"),
        ])),
        "faustian-cli",
    );
    o.timeout = Duration::from_secs(30);
    let err = Link::connect(o).await.err().unwrap();
    assert_eq!((err.word(), err.exit()), (s("not-running"), 3));
    assert!(
        err.to_string().contains("install faustian on 127.0.0.1"),
        "{err}"
    );

    let mut t = sshd.target(vec![
        dial_bin().display().to_string(),
        s("--root"),
        s("/nonexistent"),
    ]);
    drop(sshd);
    t.options.extend([s("-o"), s("ConnectTimeout=5")]);
    let mut o = ConnectOpts::new(Target::Ssh(t), "faustian-cli");
    o.timeout = Duration::from_secs(30);
    let err = Link::connect(o).await.err().unwrap();
    assert_eq!(err.exit(), 3);
    assert!(
        err.to_string().contains("ssh could not reach 127.0.0.1"),
        "{err}"
    );
}
