//! Link against v2's Node hub (`FAUSTIAN_V2` = v2's extension folder at the pinned commit), each
//! test in its own scratch home: on the Unix socket (macOS, Linux) or the named pipe (Windows).
//!
//! - calls give the same values as v2's own `link/client.js` (parsed values compared, not bytes:
//!   PR #152's review note 2);
//! - `follow` gets the hub's update rounds and ends when the chat closes;
//! - after the hub dies and comes back, the link reconnects and the follow resumes (by handle,
//!   as the restarted hub gives the window a new id; v2 has no `seq`, so not exact);
//! - a lone surrogate the hub writes (its 50 000-character cut splits an emoji) is read;
//! - `chat.subscribe` is not in v2's hub (protocol 3): the hub says so.

mod support;

use faustian_link::{Backoff, ConnectOpts, Link, StreamItem, Subscription};
use serde_json::{Value, json};
use std::time::Duration;
use support::nodehub::{FakeWindow, NodeHub, WinChat, scratch_home, v2_client_calls, v2_extension};

fn opts(hub: &NodeHub) -> ConnectOpts {
    let mut o = ConnectOpts::v2_home(&hub.home, "faustian-cli");
    o.timeout = Duration::from_secs(20);
    o
}

async fn next_event(s: &mut faustian_link::EventStream) -> faustian_proto::Event {
    match tokio::time::timeout(Duration::from_secs(20), s.next())
        .await
        .expect("an event in time")
    {
        Some(StreamItem::Event(e)) => e,
        other => panic!("expected an event, got {other:?}"),
    }
}

async fn next_item(s: &mut faustian_link::EventStream) -> Option<StreamItem> {
    tokio::time::timeout(Duration::from_secs(30), s.next())
        .await
        .expect("an item in time")
}

fn chats() -> Vec<WinChat> {
    vec![
        WinChat::new("c1", "Deli Recep", "idle", 30),
        WinChat::new("c2", "Varyemez Temel", "running", 3),
    ]
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn calls_match_v2s_own_client() {
    let Some(ext) = v2_extension() else { return };
    let home = scratch_home();
    let hub = NodeHub::start(&ext, home.path()).await;
    let _w = FakeWindow::join(&hub.target(), chats()).await;
    let link = Link::connect(opts(&hub)).await.unwrap();
    let welcome = link.hub();
    assert_eq!(welcome.protocol, 3, "v2's hub");
    assert!(welcome.nonce.is_none(), "v2's hub asks for no cookie");
    for f in [
        "mcp", "projects", "devices", "docker", "previews", "jobs", "machines",
    ] {
        assert!(welcome.features.iter().any(|x| x == f), "feature {f}");
    }

    let calls: Vec<(&str, Value)> = vec![
        ("hub.status", json!({})),
        ("chats.list", json!({})),
        ("chats.list", json!({"state": "running"})),
        ("chat.read", json!({"chat": "Deli Recep", "limit": 5})),
        (
            "chat.read",
            json!({"chat": "Recep", "before": 10, "limit": 3}),
        ),
        ("accounts.list", json!({})),
        ("chat.read", json!({"chat": "Nobody"})),
        ("chat.read", json!({"chat": "Deli Recep", "limit": 1000})),
        ("chat.delete", json!({})),
    ];
    let mut ours = Vec::new();
    for (op, args) in &calls {
        ours.push(match link.call_raw(op, args.clone(), None).await {
            Ok(d) => json!({"ok": d}),
            // v2's client gives a missing code as REFUSED.
            Err(faustian_link::LinkError::Hub { code, message, .. }) => {
                json!({"err": {"code": code.map(|c| c.as_str()).unwrap_or("REFUSED"), "message": message}})
            }
            Err(e) => panic!("{op}: {e}"),
        });
    }
    let theirs = v2_client_calls(&ext, home.path(), &hub.target(), &calls).await;
    assert_eq!(ours.len(), theirs.len());
    for ((call, a), b) in calls.iter().zip(&ours).zip(&theirs) {
        assert_eq!(a, b, "{} {}: ours vs v2's client", call.0, call.1);
    }
    // Sanity: the values are real ones, not two empty answers.
    assert_eq!(ours[1]["ok"].as_array().unwrap().len(), 2);
    assert_eq!(ours[3]["ok"]["items"][4]["text"], "line 29");
    assert!(
        ours[6]["err"]["message"]
            .as_str()
            .unwrap()
            .contains("no chat named")
    );

    // whoami differs only by the connection id.
    let mut me = link.call_raw("whoami", json!({}), None).await.unwrap();
    let mut them = v2_client_calls(&ext, home.path(), &hub.target(), &[("whoami", json!({}))])
        .await
        .remove(0)["ok"]
        .take();
    me.as_object_mut().unwrap().remove("client");
    them.as_object_mut().unwrap().remove("client");
    assert_eq!(me, them);
    assert_eq!(me["role"], "terminal");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn follow_gets_update_rounds_and_ends_when_the_chat_closes() {
    let Some(ext) = v2_extension() else { return };
    let home = scratch_home();
    let hub = NodeHub::start(&ext, home.path()).await;
    let w = FakeWindow::join(&hub.target(), chats()).await;
    let link = Link::connect(opts(&hub)).await.unwrap();
    let (first, mut s) = link.follow("Recep").await.unwrap();
    assert_eq!(
        first,
        json!({"chat": w.key("c1"), "nickname": "Deli Recep", "state": "idle"})
    );

    // The window's whole round when the hub starts following, then a new item.
    let e = next_event(&mut s).await;
    assert_eq!(
        (
            e.event.as_str(),
            e.data["full"].as_bool(),
            e.data["total"].as_u64()
        ),
        ("chat.update", Some(true), Some(30))
    );
    w.add("c1", "agent", "a new answer");
    let e = next_event(&mut s).await;
    assert_eq!(
        e.data["items"],
        json!([{"at": 30, "kind": "agent", "text": "a new answer"}])
    );
    assert_eq!(e.data["chat"], w.key("c1"));

    w.close_chat("c1");
    assert_eq!(next_event(&mut s).await.event, "chat.gone");
    match next_item(&mut s).await {
        Some(StreamItem::End(e)) => assert_eq!(e.exit(), 4),
        other => panic!("{other:?}"),
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn subscribe_is_not_in_v2s_hub() {
    let Some(ext) = v2_extension() else { return };
    let home = scratch_home();
    let hub = NodeHub::start(&ext, home.path()).await;
    let _w = FakeWindow::join(&hub.target(), chats()).await;
    let link = Link::connect(opts(&hub)).await.unwrap();
    let err = link
        .subscribe(Subscription::chat("Recep"))
        .await
        .err()
        .unwrap();
    assert_eq!(err.to_string(), "unknown operation: chat.subscribe");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_lone_surrogate_from_node_is_read() {
    let Some(ext) = v2_extension() else { return };
    let home = scratch_home();
    let hub = NodeHub::start(&ext, home.path()).await;
    let w = FakeWindow::join(&hub.target(), chats()).await;
    let link = Link::connect(opts(&hub)).await.unwrap();
    let (_, mut s) = link.follow("Temel").await.unwrap();
    next_event(&mut s).await; // the whole round
    // v2 cuts follow texts at 50 000 UTF-16 units with String.slice: this one ends inside 😀.
    let text = format!("{}\u{1F600}tail", "x".repeat(49_999));
    w.add("c2", "agent", &text);
    let e = next_event(&mut s).await;
    let got = e.data["items"][0]["text"].as_str().unwrap();
    assert_eq!(
        got,
        format!("{}\u{FFFD}… [5 more characters]", "x".repeat(49_999))
    );
    assert_eq!(
        link.stats().repaired,
        1,
        "the line was read after repair, not dropped"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn reconnect_after_the_hub_restarts() {
    let Some(ext) = v2_extension() else { return };
    let home = scratch_home();
    let mut hub = NodeHub::start(&ext, home.path()).await;
    let w = FakeWindow::join(&hub.target(), chats()).await;
    let mut o = opts(&hub);
    o.reconnect = Some(Backoff {
        first: Duration::from_millis(50),
        max: Duration::from_millis(500),
        give_up_after: Some(Duration::from_secs(60)),
    });
    let link = Link::connect(o).await.unwrap();
    let (first, mut s) = link.follow("Deli Recep").await.unwrap();
    let old_key = first["chat"].as_str().unwrap().to_string();
    next_event(&mut s).await;

    // The hub dies; the window goes with it (it is a client of the hub too).
    hub.kill().await;
    drop(w);
    assert!(matches!(
        next_item(&mut s).await,
        Some(StreamItem::Disconnected(_))
    ));
    hub.restart().await;
    let w = FakeWindow::join(&hub.target(), chats()).await;
    assert_ne!(
        w.key("c1"),
        old_key,
        "a restarted v2 hub gives the window a new id"
    );

    match next_item(&mut s).await {
        Some(StreamItem::Resumed { exact: false, data }) => assert_eq!(data["chat"], w.key("c1")),
        other => panic!("{other:?}"),
    }
    let e = next_event(&mut s).await;
    assert_eq!(
        (e.data["chat"].as_str(), e.data["full"].as_bool()),
        (Some(w.key("c1").as_str()), Some(true))
    );
    w.add("c1", "user", "after the restart");
    assert_eq!(
        next_event(&mut s).await.data["items"][0]["text"],
        "after the restart"
    );
    assert_eq!(
        link.call_raw("chats.list", json!({}), None)
            .await
            .unwrap()
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert_eq!(link.stats().connections, 2);
}
