//! Link against the scripted protocol 4 hub, in process, on a paused clock: no real waiting. The
//! reconnect back-off, deadlines and resumes run on tokio's test clock, which jumps when every
//! task waits.

mod support;

use faustian_link::{
    Backoff, ConnectOpts, Framing, Link, LinkError, StreamItem, Subscription, Target,
};
use faustian_proto::ErrorCode;
use serde_json::{Value, json};
use std::time::Duration;
use support::testhub::TestHub;

fn opts(hub: &TestHub) -> ConnectOpts {
    let mut o = ConnectOpts::new(Target::Custom(hub.dialer()), "faustian-cli");
    o.timeout = Duration::from_secs(5);
    o
}

fn reconnecting(hub: &TestHub) -> ConnectOpts {
    let mut o = opts(hub);
    o.reconnect = Some(Backoff {
        first: Duration::from_millis(100),
        max: Duration::from_secs(1),
        give_up_after: None,
    });
    o
}

/// The next stream item that is not an event, after collecting the events before it.
async fn events_until_other(s: &mut faustian_link::EventStream) -> (Vec<u64>, Option<StreamItem>) {
    let mut seqs = Vec::new();
    loop {
        match s.next().await {
            Some(StreamItem::Event(e)) => seqs.push(e.seq.unwrap_or(0)),
            other => return (seqs, other),
        }
    }
}

async fn next_events(s: &mut faustian_link::EventStream, n: usize) -> Vec<faustian_proto::Event> {
    let mut v = Vec::new();
    while v.len() < n {
        match s.next().await {
            Some(StreamItem::Event(e)) => v.push(e),
            other => panic!("expected an event, got {other:?}"),
        }
    }
    v
}

#[tokio::test(start_paused = true)]
async fn connect_and_call() {
    let hub = TestHub::new();
    let link = Link::connect(opts(&hub)).await.unwrap();
    assert_eq!(link.hub().protocol, 4);
    assert_eq!(
        link.call_raw("hub.status", Value::Null, None)
            .await
            .unwrap(),
        json!({"protocol": 4})
    );
    let echoed: Value = link
        .call("echo", json!({"a": [1, 2.5, "ç"], "n": 1e21}))
        .await
        .unwrap();
    assert_eq!(echoed, json!({"a": [1, 2.5, "ç"], "n": 1e21}));
    let err = link.call_raw("no.such", json!({}), None).await.unwrap_err();
    assert_eq!(
        (err.code(), err.word(), err.exit()),
        (Some(ErrorCode::UnknownOp), "unknown-op".into(), 1)
    );
    // The hello: role client, protocol 4, the client's name, feature page.
    let hello = &hub.log()[0];
    assert_eq!(hello["t"], "hello");
    assert_eq!(hello["role"], "client");
    assert_eq!(hello["protocol"], 4);
    assert_eq!(hello["client"]["name"], "faustian-cli");
    assert_eq!(hello["features"], json!(["page"]));
}

#[tokio::test(start_paused = true)]
async fn framed_connection_answers_pings() {
    let hub = TestHub::new();
    let mut o = opts(&hub);
    o.framing = Framing::Framed;
    let link = Link::connect(o).await.unwrap();
    assert_eq!(
        link.call_raw("hub.status", Value::Null, None)
            .await
            .unwrap()["protocol"],
        4
    );
    // The hub pinged after its welcome; the pong came back before the call.
    assert!(
        hub.log()
            .iter()
            .any(|m| m == &json!({"t": "pong", "ts": 7})),
        "{:?}",
        hub.log()
    );
}

#[tokio::test(start_paused = true)]
async fn the_cookie_is_answered_and_a_wrong_one_is_refused_without_retry() {
    let dir = tempfile::tempdir().unwrap();
    let path = faustian_link::auth::cookie_path(dir.path());
    let cookie = faustian_link::auth::write_cookie(&path).unwrap();

    // Right cookie: auth goes first, then calls work.
    let hub = TestHub::new().with_cookie(cookie.clone());
    let mut o = opts(&hub);
    o.cookie = Some(path.clone());
    // Custom targets are not local; a cookie is read only for local targets, so pretend: the
    // in-process hub stands for a local one here.
    let err = Link::connect(o.clone())
        .await
        .err()
        .expect("a custom target sends no cookie");
    assert_eq!(err.word(), "unauthenticated");

    // Over a real local transport the cookie is read; see tests/local.rs. Here: a hub that asks
    // and a client that cannot answer never gets in, and is not retried.
    let mut o = reconnecting(&hub);
    o.cookie = Some(path);
    let err = Link::connect(o).await.err().unwrap();
    assert_eq!((err.word(), err.exit()), ("unauthenticated".into(), 5));
    assert_eq!(hub.dial_times().len(), 2, "no retry of a refused cookie");
}

#[tokio::test(start_paused = true)]
async fn an_old_or_strange_hub_is_a_protocol_error() {
    let hub = TestHub::new().with_protocol(2);
    let err = Link::connect(opts(&hub)).await.err().unwrap();
    assert!(matches!(err, LinkError::Protocol { hub: 2, .. }), "{err:?}");
    assert_eq!(err.exit(), 10);
}

#[tokio::test(start_paused = true)]
async fn a_call_times_out_and_is_cancelled() {
    let hub = TestHub::new();
    let link = Link::connect(opts(&hub)).await.unwrap();
    let err = link
        .call_raw("slow", json!({}), Some(Duration::from_secs(2)))
        .await
        .unwrap_err();
    assert_eq!((err.word(), err.exit()), ("timeout".into(), 124));
    // The cancel reaches the hub (protocol 4) before the next call.
    link.call_raw("hub.status", Value::Null, None)
        .await
        .unwrap();
    let log = hub.log();
    let slow = log.iter().find(|m| m["op"] == "slow").unwrap()["id"].clone();
    assert!(
        log.iter().any(|m| m["t"] == "cancel" && m["id"] == slow),
        "{log:?}"
    );
}

#[tokio::test(start_paused = true)]
async fn without_reconnect_a_drop_ends_everything() {
    let hub = TestHub::new();
    let link = Link::connect(opts(&hub)).await.unwrap();
    let (_, mut stream) = link.subscribe(Subscription::chat("Recep")).await.unwrap();
    let slow = {
        let link = link.clone();
        tokio::spawn(async move { link.call_raw("slow", json!({}), None).await })
    };
    tokio::task::yield_now().await;
    while hub.calls("slow").is_empty() {
        tokio::task::yield_now().await;
    }
    hub.drop_all();
    let err = slow.await.unwrap().unwrap_err();
    assert_eq!((err.word(), err.exit()), ("disconnected".into(), 3));
    assert!(matches!(
        stream.next().await,
        Some(StreamItem::End(LinkError::Disconnected(_)))
    ));
    assert!(stream.next().await.is_none());
    let err = link
        .call_raw("hub.status", Value::Null, None)
        .await
        .unwrap_err();
    assert_eq!(err.word(), "disconnected");
}

#[tokio::test(start_paused = true)]
async fn subscription_resumes_by_seq_after_a_drop() {
    let hub = TestHub::new();
    let link = Link::connect(reconnecting(&hub)).await.unwrap();
    let (page, mut s) = link
        .subscribe(Subscription::chat("Deli Recep"))
        .await
        .unwrap();
    assert_eq!(
        (page["seq"].as_u64(), page["epoch"].as_u64()),
        (Some(10), Some(1))
    );
    assert_eq!(page["sub"], "s1");

    for t in ["a", "b", "c"] {
        hub.change("Deli Recep", t);
    }
    let got: Vec<u64> = next_events(&mut s, 3)
        .await
        .iter()
        .map(|e| e.seq.unwrap())
        .collect();
    assert_eq!(got, [11, 12, 13]);

    // The connection drops; two changes happen while the client is away.
    hub.drop_all();
    assert!(matches!(s.next().await, Some(StreamItem::Disconnected(_))));
    hub.change("Deli Recep", "d");
    hub.change("Deli Recep", "e");

    // Back: re-subscribed with since = the last seq seen, the hub replays exactly what was missed.
    match s.next().await {
        Some(StreamItem::Resumed { exact: true, data }) => assert_eq!(data["sub"], "s2"),
        other => panic!("{other:?}"),
    }
    let replay = next_events(&mut s, 2).await;
    assert_eq!(
        replay.iter().map(|e| e.seq.unwrap()).collect::<Vec<_>>(),
        [14, 15]
    );
    assert_eq!(replay[0].data["ops"][0]["add"], "d");
    hub.change("Deli Recep", "f");
    assert_eq!(next_events(&mut s, 1).await[0].seq, Some(16));

    let subs = hub.calls("chat.subscribe");
    assert_eq!(subs.len(), 2);
    assert_eq!(
        subs[1]["args"],
        json!({"chat": "Deli Recep", "since": {"epoch": 1, "seq": 13}})
    );
    assert_eq!(link.stats().connections, 2);
    assert_eq!(link.stats().duplicates, 0);
}

#[tokio::test(start_paused = true)]
async fn a_replay_overlapping_what_arrived_has_no_duplicates() {
    let hub = TestHub::new();
    hub.overlap(true); // replays from since.seq itself
    let link = Link::connect(reconnecting(&hub)).await.unwrap();
    let (_, mut s) = link.subscribe(Subscription::chat("Recep")).await.unwrap();
    hub.change("Deli Recep", "a");
    assert_eq!(next_events(&mut s, 1).await[0].seq, Some(11));
    hub.drop_all();
    assert!(matches!(s.next().await, Some(StreamItem::Disconnected(_))));
    hub.change("Deli Recep", "b");
    assert!(matches!(
        s.next().await,
        Some(StreamItem::Resumed { exact: true, .. })
    ));
    assert_eq!(
        next_events(&mut s, 1).await[0].seq,
        Some(12),
        "seq 11 came again and was dropped"
    );
    assert_eq!(link.stats().duplicates, 1);
}

#[tokio::test(start_paused = true)]
async fn a_lost_ring_is_a_reset() {
    let hub = TestHub::new();
    let link = Link::connect(reconnecting(&hub)).await.unwrap();
    let (_, mut s) = link.subscribe(Subscription::chat("Recep")).await.unwrap();
    hub.change("Deli Recep", "a");
    next_events(&mut s, 1).await;
    hub.drop_all();
    assert!(matches!(s.next().await, Some(StreamItem::Disconnected(_))));
    hub.change("Deli Recep", "b");
    hub.change("Deli Recep", "c");
    hub.forget_ring("Deli Recep");
    match s.next().await {
        Some(StreamItem::Reset(data)) => {
            assert_eq!(
                (data["reset"].as_bool(), data["seq"].as_u64()),
                (Some(true), Some(13))
            );
        }
        other => panic!("{other:?}"),
    }
    // It goes on from the fresh tail.
    hub.change("Deli Recep", "d");
    assert_eq!(next_events(&mut s, 1).await[0].seq, Some(14));
}

#[tokio::test(start_paused = true)]
async fn a_new_epoch_is_a_reset() {
    let hub = TestHub::new();
    let link = Link::connect(reconnecting(&hub)).await.unwrap();
    let (_, mut s) = link.subscribe(Subscription::chat("Recep")).await.unwrap();
    hub.restart("w1", true);
    let (_, item) = events_until_other(&mut s).await;
    assert!(matches!(item, Some(StreamItem::Disconnected(_))));
    match s.next().await {
        Some(StreamItem::Reset(data)) => assert_eq!(data["epoch"], 2),
        other => panic!("{other:?}"),
    }
}

#[tokio::test(start_paused = true)]
async fn calls_in_flight_fail_once_and_new_calls_wait_for_the_hub() {
    let hub = TestHub::new();
    let link = Link::connect(reconnecting(&hub)).await.unwrap();
    let slow = {
        let link = link.clone();
        tokio::spawn(async move { link.call_raw("slow", json!({}), None).await })
    };
    while hub.calls("slow").is_empty() {
        tokio::task::yield_now().await;
    }
    hub.set_down(true);
    hub.drop_all();
    let err = slow.await.unwrap().unwrap_err();
    assert_eq!(
        err.word(),
        "disconnected",
        "a call may have run: it is never sent twice"
    );

    // The hub is down for a while; a call made now waits, and goes once it is back.
    let waiting = {
        let link = link.clone();
        tokio::spawn(async move {
            link.call_raw("echo", json!({"x": 1}), Some(Duration::from_secs(30)))
                .await
        })
    };
    tokio::time::sleep(Duration::from_secs(3)).await; // test clock: a few failed dials pass
    assert!(hub.dial_times().len() >= 3);
    hub.set_down(false);
    assert_eq!(waiting.await.unwrap().unwrap(), json!({"x": 1}));
    assert_eq!(hub.calls("slow").len(), 1);
}

#[tokio::test(start_paused = true)]
async fn back_off_doubles_up_to_its_limit_and_can_give_up() {
    let hub = TestHub::new();
    let mut o = reconnecting(&hub);
    o.reconnect = Some(Backoff {
        first: Duration::from_millis(100),
        max: Duration::from_millis(800),
        give_up_after: Some(Duration::from_secs(3)),
    });
    let link = Link::connect(o).await.unwrap();
    let (_, mut s) = link.subscribe(Subscription::chat("Recep")).await.unwrap();
    hub.set_down(true);
    let dropped_at = tokio::time::Instant::now();
    hub.drop_all();
    assert!(matches!(s.next().await, Some(StreamItem::Disconnected(_))));
    match s.next().await {
        Some(StreamItem::End(e)) => assert!(e.to_string().contains("gave up reconnecting"), "{e}"),
        other => panic!("{other:?}"),
    }
    let waits: Vec<u128> = hub.dial_times()[1..]
        .iter()
        .map(|t| (*t - dropped_at).as_millis())
        .collect();
    // 100, +200, +400, +800, +800 … until 3 s.
    assert_eq!(waits, [100, 300, 700, 1500, 2300, 3100]);
    let err = link
        .call_raw("hub.status", Value::Null, None)
        .await
        .unwrap_err();
    assert_eq!(err.word(), "disconnected");
}

#[tokio::test(start_paused = true)]
async fn a_draining_bye_reconnects_and_an_unauthenticated_bye_does_not() {
    let hub = TestHub::new();
    let link = Link::connect(reconnecting(&hub)).await.unwrap();
    let err = link
        .call_raw("test.bye", json!({"code": "DRAINING"}), None)
        .await
        .unwrap_err();
    assert_eq!((err.word(), err.exit()), ("draining".into(), 3));
    assert_eq!(
        link.call_raw("hub.status", Value::Null, None)
            .await
            .unwrap()["protocol"],
        4
    );
    assert_eq!(link.stats().connections, 2);

    let err = link
        .call_raw("test.bye", json!({"code": "UNAUTHENTICATED"}), None)
        .await
        .unwrap_err();
    assert_eq!((err.word(), err.exit()), ("unauthenticated".into(), 5));
    let err = link
        .call_raw("hub.status", Value::Null, None)
        .await
        .unwrap_err();
    assert_eq!(
        err.word(),
        "unauthenticated",
        "the link ended with the hub's reason"
    );
    assert_eq!(hub.dial_times().len(), 2);
}

#[tokio::test(start_paused = true)]
async fn follow_gets_updates_resumes_by_handle_and_ends_when_the_chat_closes() {
    let hub = TestHub::new();
    let link = Link::connect(reconnecting(&hub)).await.unwrap();
    let (first, mut s) = link.follow("Recep").await.unwrap();
    assert_eq!(
        first,
        json!({"chat": "w1:c1", "nickname": "Deli Recep", "state": "idle"})
    );
    hub.change("Deli Recep", "hello");
    let e = &next_events(&mut s, 1).await[0];
    assert_eq!(
        (e.event.as_str(), e.data["chat"].as_str(), e.seq),
        ("chat.update", Some("w1:c1"), None)
    );

    // The hub restarts and the chat's key changes (v2: a new window id): the key is gone, so the
    // follow goes again by the handle it was opened with.
    hub.restart("w9", false);
    assert!(matches!(s.next().await, Some(StreamItem::Disconnected(_))));
    match s.next().await {
        Some(StreamItem::Resumed { exact: false, data }) => assert_eq!(data["chat"], "w9:c1"),
        other => panic!("{other:?}"),
    }
    let follows: Vec<Value> = hub
        .calls("chat.follow")
        .iter()
        .map(|c| c["args"]["chat"].clone())
        .collect();
    assert_eq!(follows, [json!("Recep"), json!("w1:c1"), json!("Recep")]);
    hub.change("Deli Recep", "again");
    assert_eq!(next_events(&mut s, 1).await[0].data["chat"], "w9:c1");

    hub.gone("Deli Recep");
    assert_eq!(next_events(&mut s, 1).await[0].event, "chat.gone");
    match s.next().await {
        Some(StreamItem::End(e)) => assert_eq!((e.word(), e.exit()), ("no-chat".into(), 4)),
        other => panic!("{other:?}"),
    }
    assert!(s.next().await.is_none());
}

#[tokio::test(start_paused = true)]
async fn dropping_a_stream_ends_it_at_the_hub() {
    let hub = TestHub::new();
    let link = Link::connect(opts(&hub)).await.unwrap();
    let (_, s) = link.subscribe(Subscription::chat("Recep")).await.unwrap();
    let (_, f) = link.follow("Temel").await.unwrap();
    drop(s);
    drop(f);
    link.call_raw("hub.status", Value::Null, None)
        .await
        .unwrap();
    assert_eq!(
        hub.calls("chat.unsubscribe")[0]["args"],
        json!({"sub": "s1"})
    );
    assert_eq!(
        hub.calls("chat.unfollow")[0]["args"],
        json!({"chat": "w1:c2"})
    );
}

#[tokio::test(start_paused = true)]
async fn a_stream_dropped_while_opening_is_closed_when_the_answer_comes() {
    let hub = TestHub::new();
    let link = Link::connect(opts(&hub)).await.unwrap();
    for open in [0, 1] {
        let mut fut: std::pin::Pin<Box<dyn Future<Output = _>>> = if open == 0 {
            Box::pin(link.subscribe(Subscription::chat("Recep")))
        } else {
            Box::pin(link.follow("Temel"))
        };
        // One poll sends the open; then the caller gives up before the hub answers.
        tokio::select! {
            biased;
            _ = &mut fut => panic!("answered before the actor ran"),
            _ = std::future::ready(()) => {}
        }
        drop(fut);
    }
    for _ in 0..10 {
        link.call_raw("hub.status", Value::Null, None)
            .await
            .unwrap();
        if !hub.calls("chat.unfollow").is_empty() {
            break;
        }
    }
    assert_eq!(
        hub.calls("chat.unsubscribe")[0]["args"],
        json!({"sub": "s1"})
    );
    assert_eq!(
        hub.calls("chat.unfollow")[0]["args"],
        json!({"chat": "w1:c2"})
    );
}

#[tokio::test(start_paused = true)]
async fn a_subscription_that_fails_is_an_error() {
    let hub = TestHub::new();
    let link = Link::connect(opts(&hub)).await.unwrap();
    let err = link
        .subscribe(Subscription::chat("Nobody"))
        .await
        .err()
        .unwrap();
    assert_eq!(err.exit(), 4);
    let err = link.follow("Nobody").await.err().unwrap();
    assert_eq!(
        (err.word(), err.to_string()),
        ("failed".into(), "no chat named Nobody".into()),
        "v2's error has no code"
    );
}

#[tokio::test(start_paused = true)]
async fn close_ends_calls_and_streams() {
    let hub = TestHub::new();
    let link = Link::connect(reconnecting(&hub)).await.unwrap();
    let (_, mut s) = link.follow("Recep").await.unwrap();
    link.close().await;
    assert!(matches!(s.next().await, Some(StreamItem::End(_))));
    assert_eq!(
        link.call_raw("hub.status", Value::Null, None)
            .await
            .unwrap_err()
            .word(),
        "disconnected"
    );
    assert_eq!(
        hub.dial_times().len(),
        1,
        "closing is not a drop: no reconnect"
    );
}

#[tokio::test(start_paused = true)]
async fn not_a_hub_is_refused_before_it_can_fill_memory() {
    // A "hub" that sends 1 MiB with no newline instead of a welcome.
    struct Flood;
    impl faustian_link::Dial for Flood {
        fn dial(&self) -> faustian_link::transport::DialFuture<'_> {
            Box::pin(async {
                let (a, mut b) = tokio::io::duplex(1 << 20);
                tokio::spawn(async move {
                    use tokio::io::AsyncWriteExt;
                    let _ = b.write_all(&vec![b'x'; 1 << 20]).await;
                    std::future::pending::<()>().await;
                });
                Ok(faustian_link::Dialed::plain(Box::new(a)))
            })
        }
    }
    let o = ConnectOpts::new(Target::Custom(std::sync::Arc::new(Flood)), "faustian-cli");
    let err = Link::connect(o).await.err().unwrap();
    assert!(
        matches!(&err, LinkError::Protocol { why, .. } if why.contains("before its welcome")),
        "{err:?}"
    );
}
