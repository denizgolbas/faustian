//! Link against the scripted protocol 4 hub, in process, on a paused clock: no real waiting. The
//! reconnect back-off, deadlines and resumes run on tokio's test clock, which jumps when every
//! task waits.

mod support;

use faustian_link::{
    Backoff, ConnectOpts, Framing, Link, LinkError, StreamItem, Subscription, Target,
};
use faustian_proto::ErrorCode;
use serde_json::{Value, json};
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker};
use std::time::Duration;
use support::testhub::TestHub;
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};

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

/// The next stream item, or a failing test after a minute of the test clock: a regression fails
/// here instead of hanging until the job's timeout (the paused clock jumps to the deadline).
async fn next(s: &mut faustian_link::EventStream) -> Option<StreamItem> {
    tokio::time::timeout(Duration::from_secs(60), s.next())
        .await
        .expect("a stream item within a minute (test clock)")
}

/// The next stream item that is not an event, after collecting the events before it.
async fn events_until_other(s: &mut faustian_link::EventStream) -> (Vec<u64>, Option<StreamItem>) {
    let mut seqs = Vec::new();
    loop {
        match next(s).await {
            Some(StreamItem::Event(e)) => seqs.push(e.seq.unwrap_or(0)),
            other => return (seqs, other),
        }
    }
}

async fn next_events(s: &mut faustian_link::EventStream, n: usize) -> Vec<faustian_proto::Event> {
    let mut v = Vec::new();
    while v.len() < n {
        match next(s).await {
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
async fn a_cookie_is_never_sent_to_a_custom_target_and_is_not_retried() {
    let dir = tempfile::tempdir().unwrap();
    let path = faustian_link::auth::cookie_path(dir.path());
    let cookie = faustian_link::auth::write_cookie(&path).unwrap();

    // The hub asks for the cookie, but a custom target is not local: the link does not answer.
    let hub = TestHub::new().with_cookie(cookie.clone());
    let mut o = opts(&hub);
    o.cookie = Some(path.clone());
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
        next(&mut stream).await,
        Some(StreamItem::End(LinkError::Disconnected(_)))
    ));
    assert!(next(&mut stream).await.is_none());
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
    assert!(matches!(
        next(&mut s).await,
        Some(StreamItem::Disconnected(_))
    ));
    hub.change("Deli Recep", "d");
    hub.change("Deli Recep", "e");

    // Back: re-subscribed with since = the last seq seen, the hub replays exactly what was missed.
    match next(&mut s).await {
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
    assert!(matches!(
        next(&mut s).await,
        Some(StreamItem::Disconnected(_))
    ));
    hub.change("Deli Recep", "b");
    assert!(matches!(
        next(&mut s).await,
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
    assert!(matches!(
        next(&mut s).await,
        Some(StreamItem::Disconnected(_))
    ));
    hub.change("Deli Recep", "b");
    hub.change("Deli Recep", "c");
    hub.forget_ring("Deli Recep");
    match next(&mut s).await {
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
    match next(&mut s).await {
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
    assert!(matches!(
        next(&mut s).await,
        Some(StreamItem::Disconnected(_))
    ));
    // On the test clock: a link that never gives up fails here, not at the job's timeout.
    match tokio::time::timeout(Duration::from_secs(60), s.next())
        .await
        .expect("gave up within a minute")
    {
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
    assert!(matches!(
        next(&mut s).await,
        Some(StreamItem::Disconnected(_))
    ));
    match next(&mut s).await {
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
    match next(&mut s).await {
        Some(StreamItem::End(e)) => assert_eq!((e.word(), e.exit()), ("no-chat".into(), 4)),
        other => panic!("{other:?}"),
    }
    assert!(next(&mut s).await.is_none());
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
    assert!(matches!(next(&mut s).await, Some(StreamItem::End(_))));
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

// ---------------------------------------------------------------- review fixes (PR #164)

/// A hub connection that answers the hello with a welcome, then closes with `bye` as the client
/// writes its first call: the bye is readable only once that write has failed. So the write's
/// failure and the bye are both there when the link decides what happened, every time.
struct ByeThenBrokenPipe {
    st: Arc<Mutex<ByeState>>,
}

struct ByeState {
    welcome: Vec<u8>,
    bye: Vec<u8>,
    welcomed: bool,
    released: bool,
    waker: Option<Waker>,
}

impl AsyncRead for ByeThenBrokenPipe {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<std::io::Result<()>> {
        let mut st = self.st.lock().unwrap();
        if !st.welcomed {
            st.welcomed = true;
            let w = std::mem::take(&mut st.welcome);
            buf.put_slice(&w);
            return Poll::Ready(Ok(()));
        }
        if !st.released {
            st.waker = Some(cx.waker().clone());
            return Poll::Pending;
        }
        let b = std::mem::take(&mut st.bye);
        buf.put_slice(&b); // then the end of the stream
        Poll::Ready(Ok(()))
    }
}

impl AsyncWrite for ByeThenBrokenPipe {
    fn poll_write(
        self: Pin<&mut Self>,
        _: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<std::io::Result<usize>> {
        let mut st = self.st.lock().unwrap();
        if !st.welcomed {
            return Poll::Ready(Ok(buf.len())); // the hello
        }
        st.released = true;
        if let Some(w) = st.waker.take() {
            w.wake();
        }
        Poll::Ready(Err(std::io::ErrorKind::BrokenPipe.into()))
    }
    fn poll_flush(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Poll::Ready(Ok(()))
    }
    fn poll_shutdown(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Poll::Ready(Ok(()))
    }
}

struct ByeDialer {
    code: ErrorCode,
    dials: Mutex<usize>,
}

fn ndjson_line(m: &faustian_proto::Msg) -> Vec<u8> {
    let mut v = Vec::new();
    faustian_proto::ndjson::encode(m, &mut v).unwrap();
    v
}

fn welcome_line() -> Vec<u8> {
    ndjson_line(&faustian_proto::Msg::Welcome(
        serde_json::from_value(json!({"protocol": 4, "features": [], "client": "c1"})).unwrap(),
    ))
}

fn bye_line(code: ErrorCode) -> Vec<u8> {
    ndjson_line(&faustian_proto::Msg::Bye(faustian_proto::Bye {
        code,
        error: Some("refused".into()),
    }))
}

/// A welcome, then `bye{code}` readable only once a write has failed.
fn bye_on_write(code: ErrorCode) -> faustian_link::transport::DialFuture<'static> {
    let io = ByeThenBrokenPipe {
        st: Arc::new(Mutex::new(ByeState {
            welcome: welcome_line(),
            bye: bye_line(code),
            welcomed: false,
            released: false,
            waker: None,
        })),
    };
    Box::pin(async move { Ok(faustian_link::Dialed::plain(Box::new(io))) })
}

impl faustian_link::Dial for ByeDialer {
    fn dial(&self) -> faustian_link::transport::DialFuture<'_> {
        *self.dials.lock().unwrap() += 1;
        bye_on_write(self.code)
    }
}

/// Review finding 2: the hub's `bye` decides the error even when the next write fails first,
/// and an UNAUTHENTICATED or PROTOCOL close is never dialled again.
#[tokio::test(start_paused = true)]
async fn a_bye_before_a_failed_write_decides_the_error_and_is_not_retried() {
    for round in 0..40 {
        let (code, word, exit) = if round % 2 == 0 {
            (ErrorCode::Unauthenticated, "unauthenticated", 5)
        } else {
            (ErrorCode::Protocol, "protocol", 10)
        };
        let dialer = Arc::new(ByeDialer {
            code,
            dials: Mutex::new(0),
        });
        let mut o = ConnectOpts::new(Target::Custom(dialer.clone()), "faustian-cli");
        if round % 4 < 2 {
            o.reconnect = Some(Backoff::default());
        }
        let link = Link::connect(o).await.unwrap();
        let err = link
            .call_raw("hub.status", Value::Null, None)
            .await
            .unwrap_err();
        assert_eq!(
            (err.word(), err.exit()),
            (word.into(), exit),
            "round {round}: {err}"
        );
        let err = link
            .call_raw("hub.status", Value::Null, None)
            .await
            .unwrap_err();
        assert_eq!(err.word(), word, "round {round}: the link stays ended");
        assert_eq!(
            *dialer.dials.lock().unwrap(),
            1,
            "round {round}: dialled again"
        );
    }
}

/// Review finding 3: a stream opened and dropped while the link is offline never reaches the hub.
#[tokio::test(start_paused = true)]
async fn a_stream_given_up_while_offline_is_never_opened() {
    let hub = TestHub::new();
    let link = Link::connect(reconnecting(&hub)).await.unwrap();
    hub.set_down(true);
    hub.drop_all();
    // On the test clock: the link sees the drop and goes offline.
    tokio::time::sleep(Duration::from_millis(50)).await;
    for open in [0, 1] {
        let fut: Pin<Box<dyn Future<Output = _>>> = if open == 0 {
            Box::pin(link.subscribe(Subscription::chat("Recep")))
        } else {
            Box::pin(link.follow("Temel"))
        };
        assert!(
            tokio::time::timeout(Duration::from_millis(300), fut)
                .await
                .is_err(),
            "offline: no answer"
        );
    }
    hub.set_down(false);
    for _ in 0..3 {
        link.call_raw("hub.status", Value::Null, None)
            .await
            .unwrap();
    }
    for op in [
        "chat.subscribe",
        "chat.unsubscribe",
        "chat.follow",
        "chat.unfollow",
    ] {
        assert_eq!(hub.calls(op).len(), 0, "{op}: {:?}", hub.log());
    }
}

/// Review note 1: a reader that falls `stream_queue` items behind gets `too-slow`, and the
/// subscription is closed at the hub; nothing grows without bound.
#[tokio::test(start_paused = true)]
async fn a_slow_reader_gets_too_slow_and_the_stream_is_closed() {
    let hub = TestHub::new();
    let mut o = opts(&hub);
    o.stream_queue = 4;
    let link = Link::connect(o).await.unwrap();
    let (_, mut s) = link.subscribe(Subscription::chat("Recep")).await.unwrap();
    for i in 0..10 {
        hub.change("Deli Recep", &format!("text {i}"));
    }
    link.call_raw("hub.status", Value::Null, None)
        .await
        .unwrap();
    let (seqs, end) = events_until_other(&mut s).await;
    assert_eq!(seqs, [11, 12, 13, 14]);
    match end {
        Some(StreamItem::End(e)) => {
            // TOO_SLOW is `disconnected`, exit 3, in the CLI's table (schema/ops.json).
            assert_eq!(e.code(), Some(ErrorCode::TooSlow), "{e}");
            assert_eq!((e.word(), e.exit()), ("disconnected".into(), 3));
            assert!(e.to_string().contains("4 unread items"), "{e}");
            assert!(e.to_string().contains("cap of 4 items"), "{e}");
        }
        other => panic!("{other:?}"),
    }
    assert!(next(&mut s).await.is_none());
    link.call_raw("hub.status", Value::Null, None)
        .await
        .unwrap();
    assert_eq!(
        hub.calls("chat.unsubscribe")[0]["args"],
        json!({"sub": "s1"})
    );
}

/// Review note 2: a call whose future is dropped is cancelled at the hub.
#[tokio::test(start_paused = true)]
async fn a_dropped_call_is_cancelled() {
    let hub = TestHub::new();
    let link = Link::connect(opts(&hub)).await.unwrap();
    let slow = link.call_raw("slow", Value::Null, None);
    assert!(
        tokio::time::timeout(Duration::from_millis(10), slow)
            .await
            .is_err()
    );
    link.call_raw("hub.status", Value::Null, None)
        .await
        .unwrap();
    let id = hub.calls("slow")[0]["id"].clone();
    assert!(
        hub.log().contains(&json!({"t": "cancel", "id": id})),
        "{:?}",
        hub.log()
    );
}

/// Review note 3: `close()` does not wait for a reconnect stuck in its handshake.
#[tokio::test(start_paused = true)]
async fn close_does_not_wait_for_a_stuck_reconnect() {
    let hub = TestHub::new();
    let mut o = reconnecting(&hub);
    o.timeout = Duration::from_secs(60);
    let link = Link::connect(o).await.unwrap();
    hub.mute(true);
    hub.drop_all();
    // Let it dial and hang in the handshake.
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(hub.dial_times().len(), 2);
    let at = tokio::time::Instant::now();
    link.close().await;
    assert!(
        at.elapsed() < Duration::from_millis(100),
        "{:?}",
        at.elapsed()
    );
}

/// Mutation gap: a ping before the welcome is skipped.
#[tokio::test(start_paused = true)]
async fn a_ping_before_the_welcome_is_skipped() {
    let hub = TestHub::new();
    hub.ping_first(true);
    let mut o = opts(&hub);
    o.framing = Framing::Framed;
    let link = Link::connect(o).await.unwrap();
    assert_eq!(link.hub().protocol, 4);
    link.call_raw("hub.status", Value::Null, None)
        .await
        .unwrap();
    assert!(hub.log().contains(&json!({"t": "pong", "ts": 7})));
}

/// Mutation gap: after the handshake the pre-auth cap is lifted, so a large answer is read.
#[tokio::test(start_paused = true)]
async fn an_answer_larger_than_the_pre_auth_cap_is_read() {
    for framing in [Framing::Ndjson, Framing::Framed] {
        let hub = TestHub::new();
        let mut o = opts(&hub);
        o.framing = framing;
        let link = Link::connect(o).await.unwrap();
        let blob = "x".repeat(300 * 1024);
        let got = link
            .call_raw("echo", json!({ "blob": blob }), None)
            .await
            .unwrap();
        assert_eq!(got["blob"].as_str().map(str::len), Some(blob.len()));
    }
}

/// Mutation gap: a reconnect that meets a hub it cannot talk to stops dialling.
#[tokio::test(start_paused = true)]
async fn a_reconnect_that_meets_an_old_hub_stops() {
    let hub = TestHub::new();
    let link = Link::connect(reconnecting(&hub)).await.unwrap();
    let (_, mut s) = link.subscribe(Subscription::chat("Recep")).await.unwrap();
    hub.set_protocol(2);
    hub.drop_all();
    assert!(matches!(
        next(&mut s).await,
        Some(StreamItem::Disconnected(_))
    ));
    match tokio::time::timeout(Duration::from_secs(60), s.next())
        .await
        .expect("ended")
    {
        Some(StreamItem::End(e)) => assert_eq!((e.word(), e.exit()), ("protocol".into(), 10)),
        other => panic!("{other:?}"),
    }
    tokio::time::sleep(Duration::from_secs(60)).await;
    assert_eq!(
        hub.dial_times().len(),
        2,
        "no dialling after a protocol refusal"
    );
}

/// A connection that sends a welcome, takes the hello and `ok_writes` more writes, then fails
/// every write (and never says more).
struct BreaksAfter {
    welcome: Option<Vec<u8>>,
    writes: usize,
    ok_writes: usize,
}

impl AsyncRead for BreaksAfter {
    fn poll_read(
        mut self: Pin<&mut Self>,
        _: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<std::io::Result<()>> {
        match self.welcome.take() {
            Some(w) => {
                buf.put_slice(&w);
                Poll::Ready(Ok(()))
            }
            None => Poll::Pending,
        }
    }
}

impl AsyncWrite for BreaksAfter {
    fn poll_write(
        mut self: Pin<&mut Self>,
        _: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<std::io::Result<usize>> {
        self.writes += 1;
        if self.writes > 1 + self.ok_writes {
            return Poll::Ready(Err(std::io::ErrorKind::BrokenPipe.into()));
        }
        Poll::Ready(Ok(buf.len()))
    }
    fn poll_flush(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Poll::Ready(Ok(()))
    }
    fn poll_shutdown(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Poll::Ready(Ok(()))
    }
}

/// The test hub, except that its second connection breaks after one call is written.
struct SecondBreaks {
    hub: TestHub,
    dials: Mutex<usize>,
}

impl faustian_link::Dial for SecondBreaks {
    fn dial(&self) -> faustian_link::transport::DialFuture<'_> {
        let n = {
            let mut d = self.dials.lock().unwrap();
            *d += 1;
            *d
        };
        if n != 2 {
            return faustian_link::Dial::dial(&self.hub);
        }
        let mut welcome = Vec::new();
        faustian_proto::ndjson::encode(
            &faustian_proto::Msg::Welcome(
                serde_json::from_value(json!({"protocol": 4, "features": [], "client": "c9"}))
                    .unwrap(),
            ),
            &mut welcome,
        )
        .unwrap();
        let io = BreaksAfter {
            welcome: Some(welcome),
            writes: 0,
            ok_writes: 1,
        };
        Box::pin(async move { Ok(faustian_link::Dialed::plain(Box::new(io))) })
    }
}

/// Review note 12: when the reconnected connection breaks while the queued calls go out, the
/// calls never written stay queued for the next connection instead of failing.
#[tokio::test(start_paused = true)]
async fn calls_never_written_wait_for_the_next_connection() {
    let hub = TestHub::new();
    let dialer = Arc::new(SecondBreaks {
        hub: hub.clone(),
        dials: Mutex::new(0),
    });
    let mut o = ConnectOpts::new(Target::Custom(dialer.clone()), "faustian-cli");
    o.reconnect = Some(Backoff {
        first: Duration::from_millis(100),
        max: Duration::from_secs(1),
        give_up_after: None,
    });
    o.timeout = Duration::from_secs(30);
    let link = Link::connect(o).await.unwrap();
    hub.drop_all();
    tokio::time::sleep(Duration::from_millis(10)).await; // the link is offline now
    let (a, b, c) = tokio::join!(
        link.call_raw("echo", json!({"n": 1}), None),
        link.call_raw("echo", json!({"n": 2}), None),
        link.call_raw("echo", json!({"n": 3}), None),
    );
    // On the broken connection: the first went out and the second's write failed, so both
    // fail with it (they may have reached the hub). The third was never written: it is
    // answered on the next connection.
    assert_eq!(a.unwrap_err().word(), "disconnected");
    assert_eq!(b.unwrap_err().word(), "disconnected");
    assert_eq!(c.unwrap(), json!({"n": 3}));
    assert_eq!(*dialer.dials.lock().unwrap(), 3);
}

// ---------------------------------------------------------------- delta review (PR #164)

/// A welcome and then `bye{code}`, both readable at once; then the end. Writes succeed.
struct WelcomeThenBye {
    data: Vec<u8>,
    at: usize,
}

impl AsyncRead for WelcomeThenBye {
    fn poll_read(
        mut self: Pin<&mut Self>,
        _: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<std::io::Result<()>> {
        let n = (self.data.len() - self.at).min(buf.remaining());
        let at = self.at;
        buf.put_slice(&self.data[at..at + n]);
        self.at += n;
        Poll::Ready(Ok(()))
    }
}

impl AsyncWrite for WelcomeThenBye {
    fn poll_write(
        self: Pin<&mut Self>,
        _: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<std::io::Result<usize>> {
        Poll::Ready(Ok(buf.len()))
    }
    fn poll_flush(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Poll::Ready(Ok(()))
    }
    fn poll_shutdown(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Poll::Ready(Ok(()))
    }
}

/// The test hub's first connection; every later dial is taken and refused.
struct ThenRefuse {
    hub: TestHub,
    code: ErrorCode,
    /// The bye is readable at once (a flapping hub) instead of after a failed write.
    at_once: bool,
    dials: Mutex<Vec<tokio::time::Instant>>,
}

impl faustian_link::Dial for ThenRefuse {
    fn dial(&self) -> faustian_link::transport::DialFuture<'_> {
        let n = {
            let mut d = self.dials.lock().unwrap();
            d.push(tokio::time::Instant::now());
            d.len()
        };
        if n == 1 {
            return faustian_link::Dial::dial(&self.hub);
        }
        if !self.at_once {
            return bye_on_write(self.code);
        }
        let mut data = welcome_line();
        data.extend(bye_line(self.code));
        let io = WelcomeThenBye { data, at: 0 };
        Box::pin(async move { Ok(faustian_link::Dialed::plain(Box::new(io))) })
    }
}

fn then_refuse(hub: &TestHub, code: ErrorCode, at_once: bool) -> Arc<ThenRefuse> {
    Arc::new(ThenRefuse {
        hub: hub.clone(),
        code,
        at_once,
        dials: Mutex::new(Vec::new()),
    })
}

/// Delta review, blocking: the re-dialled connection's first write (400 re-opens) fails, and
/// the hub's bye still decides: every stream gets `End` with its word, and there is no third
/// dial.
#[tokio::test(start_paused = true)]
async fn a_refusal_on_a_redialled_connection_ends_every_stream_without_more_dials() {
    for (code, word, exit) in [
        (ErrorCode::Unauthenticated, "unauthenticated", 5),
        (ErrorCode::Protocol, "protocol", 10),
    ] {
        let hub = TestHub::new();
        let dialer = then_refuse(&hub, code, false);
        let mut o = ConnectOpts::new(Target::Custom(dialer.clone()), "faustian-cli");
        o.reconnect = Some(Backoff {
            first: Duration::from_millis(100),
            max: Duration::from_secs(1),
            give_up_after: Some(Duration::from_secs(20)),
        });
        let link = Link::connect(o).await.unwrap();
        let mut streams = Vec::new();
        for _ in 0..400 {
            streams.push(link.subscribe(Subscription::chat("Recep")).await.unwrap().1);
        }
        hub.drop_all();
        for s in &mut streams {
            assert!(matches!(next(s).await, Some(StreamItem::Disconnected(_))));
            match next(s).await {
                Some(StreamItem::End(e)) => {
                    assert_eq!((e.word(), e.exit()), (word.into(), exit), "{e}")
                }
                other => panic!("{word}: {other:?}"),
            }
        }
        tokio::time::sleep(Duration::from_secs(60)).await;
        assert_eq!(
            dialer.dials.lock().unwrap().len(),
            2,
            "{word}: dialled again"
        );
        let err = link
            .call_raw("hub.status", Value::Null, None)
            .await
            .unwrap_err();
        assert_eq!(err.word(), word);
    }
}

/// Delta review, blocking: a call made while offline gets the refusal's word, not
/// `disconnected`, when its write is what fails.
#[tokio::test(start_paused = true)]
async fn a_queued_call_gets_the_refusal_of_the_redialled_connection() {
    let hub = TestHub::new();
    let dialer = then_refuse(&hub, ErrorCode::Unauthenticated, false);
    let mut o = ConnectOpts::new(Target::Custom(dialer.clone()), "faustian-cli");
    o.reconnect = Some(Backoff::default());
    let link = Link::connect(o).await.unwrap();
    hub.drop_all();
    tokio::time::sleep(Duration::from_millis(10)).await; // offline now
    let err = link
        .call_raw("hub.status", Value::Null, None)
        .await
        .unwrap_err();
    assert_eq!(
        (err.word(), err.exit()),
        ("unauthenticated".into(), 5),
        "{err}"
    );
    assert_eq!(dialer.dials.lock().unwrap().len(), 2);
}

/// Delta review, the floor: a hub that takes every dial and drops it at once (a retryable
/// DRAINING bye) is dialled ever more slowly, not in a loop.
#[tokio::test(start_paused = true)]
async fn a_flapping_hub_is_dialled_with_back_off() {
    let hub = TestHub::new();
    let dialer = then_refuse(&hub, ErrorCode::Draining, true);
    let mut o = ConnectOpts::new(Target::Custom(dialer.clone()), "faustian-cli");
    o.reconnect = Some(Backoff {
        first: Duration::from_millis(100),
        max: Duration::from_secs(1),
        give_up_after: None,
    });
    let _link = Link::connect(o).await.unwrap();
    let start = tokio::time::Instant::now();
    hub.drop_all();
    tokio::time::sleep(Duration::from_secs(60)).await;
    let dials = dialer.dials.lock().unwrap().len();
    // 100, 200, 400, 800 ms, then 1 s each: about 60 in 60 s (it was one per 100 ms).
    assert!(
        (50..=70).contains(&dials),
        "{dials} dials in 60 s: {:?}",
        dialer
            .dials
            .lock()
            .unwrap()
            .iter()
            .map(|t| (*t - start).as_millis())
            .collect::<Vec<_>>()
    );
}

/// Second delta review, point 3: `give_up_after` counts time without a completed handshake.
/// Connections that work but are cut every 5 s keep the link alive well past it, each re-dial
/// within the back-off's `max`.
#[tokio::test(start_paused = true)]
async fn connections_cut_every_five_seconds_keep_the_link_alive() {
    let hub = TestHub::new();
    let mut o = opts(&hub);
    o.reconnect = Some(Backoff {
        first: Duration::from_millis(100),
        max: Duration::from_secs(1),
        give_up_after: Some(Duration::from_secs(20)),
    });
    let link = Link::connect(o).await.unwrap();
    let (_, mut s) = link.subscribe(Subscription::chat("Recep")).await.unwrap();
    let mut cuts = Vec::new();
    for _ in 0..12 {
        tokio::time::sleep(Duration::from_secs(5)).await;
        cuts.push(tokio::time::Instant::now());
        hub.drop_all();
    }
    tokio::time::sleep(Duration::from_secs(2)).await;
    let mut resumed = 0;
    while let Some(item) = s.try_next() {
        match item {
            StreamItem::Resumed { .. } | StreamItem::Reset(_) => resumed += 1,
            StreamItem::End(e) => panic!("ended after {resumed} resumes: {e}"),
            _ => {}
        }
    }
    assert_eq!(resumed, 12);
    let dials = hub.dial_times();
    assert_eq!(dials.len(), 13);
    for (cut, dial) in cuts.iter().zip(&dials[1..]) {
        assert!(*dial - *cut <= Duration::from_secs(1), "{:?}", *dial - *cut);
    }
    link.call_raw("hub.status", Value::Null, None)
        .await
        .unwrap();
}

/// Second delta review, point 3: a hub that never completes a handshake is given up on at
/// `give_up_after`.
#[tokio::test(start_paused = true)]
async fn a_hub_that_never_completes_a_handshake_is_given_up_on() {
    let hub = TestHub::new();
    let mut o = opts(&hub);
    o.timeout = Duration::from_secs(1);
    o.reconnect = Some(Backoff {
        first: Duration::from_millis(100),
        max: Duration::from_secs(1),
        give_up_after: Some(Duration::from_secs(10)),
    });
    let link = Link::connect(o).await.unwrap();
    let (_, mut s) = link.subscribe(Subscription::chat("Recep")).await.unwrap();
    hub.mute(true);
    let cut = tokio::time::Instant::now();
    hub.drop_all();
    let end = loop {
        match next(&mut s).await {
            Some(StreamItem::End(e)) => break e,
            Some(StreamItem::Disconnected(_)) => {}
            other => panic!("{other:?}"),
        }
    };
    assert!(end.to_string().contains("gave up reconnecting"), "{end}");
    let after = cut.elapsed();
    assert!(
        after >= Duration::from_secs(10) && after <= Duration::from_secs(13),
        "{after:?}"
    );
}

/// Second delta review, mutation: a connection that lasted 10 s starts the back-off afresh.
#[tokio::test(start_paused = true)]
async fn a_stable_connection_starts_the_back_off_afresh() {
    let hub = TestHub::new();
    let link = Link::connect(reconnecting(&hub)).await.unwrap();
    // Four connections cut at once: the wait grows to the back-off's max (1 s).
    for _ in 0..4 {
        hub.drop_all();
        link.call_raw("hub.status", Value::Null, None).await.ok();
        link.call_raw("hub.status", Value::Null, None)
            .await
            .unwrap();
    }
    // This one lasts 15 s: the next drop is dialled after `first` (100 ms) again.
    tokio::time::sleep(Duration::from_secs(15)).await;
    let cut = tokio::time::Instant::now();
    hub.drop_all();
    link.call_raw("hub.status", Value::Null, None).await.ok();
    link.call_raw("hub.status", Value::Null, None)
        .await
        .unwrap();
    let last = *hub.dial_times().last().unwrap();
    assert_eq!((last - cut).as_millis(), 100);
}

/// Delta review note 1: the stream cap holds in bytes too. Events of 1 MiB against the default
/// 8 MiB: the reader that does not read gets fewer than 8 of them, then `End(TOO_SLOW)`.
#[tokio::test(start_paused = true)]
async fn large_events_meet_the_byte_cap() {
    let hub = TestHub::new();
    let link = Link::connect(opts(&hub)).await.unwrap();
    let (_, mut s) = link.subscribe(Subscription::chat("Recep")).await.unwrap();
    let big = "y".repeat(1024 * 1024);
    for _ in 0..12 {
        hub.change("Deli Recep", &big);
    }
    link.call_raw("hub.status", Value::Null, None)
        .await
        .unwrap();
    let (seqs, end) = events_until_other(&mut s).await;
    assert!(
        (1..8).contains(&seqs.len()),
        "{} events of 1 MiB held",
        seqs.len()
    );
    match end {
        Some(StreamItem::End(e)) => {
            assert_eq!(e.code(), Some(ErrorCode::TooSlow), "{e}");
            assert!(e.to_string().contains("8388608 bytes"), "{e}");
        }
        other => panic!("{other:?}"),
    }
    link.call_raw("hub.status", Value::Null, None)
        .await
        .unwrap();
    assert_eq!(hub.calls("chat.unsubscribe").len(), 1);
}

/// Delta review note 2: a hostile target set on the public field is refused before ssh starts
/// (the program here does not exist: starting it would be `not-running`).
#[tokio::test]
async fn an_ssh_target_is_checked_before_ssh_starts() {
    let mut t = faustian_link::SshTarget::new("-oProxyCommand=evil");
    t.program = "/nonexistent/ssh-must-not-start".into();
    let err = Link::connect(ConnectOpts::new(Target::Ssh(t), "faustian-cli"))
        .await
        .err()
        .unwrap();
    assert_eq!(err.code(), Some(ErrorCode::BadArgs), "{err}");
    assert_eq!(err.exit(), 2, "{err}");
}

// ---------------------------------------------------------------- second delta review (PR #164)

/// Point 1: the byte cap is on a backlog. One event larger than `stream_bytes` reaches a reader
/// that keeps up.
#[tokio::test(start_paused = true)]
async fn one_event_larger_than_the_byte_cap_reaches_a_reader_that_keeps_up() {
    let hub = TestHub::new();
    let link = Link::connect(opts(&hub)).await.unwrap();
    let (_, mut s) = link.follow("Recep").await.unwrap();
    for size in [1, 9, 12] {
        hub.change("Deli Recep", &"x".repeat(size * 1024 * 1024));
        match next(&mut s).await {
            Some(StreamItem::Event(e)) => {
                let text = serde_json::to_string(&e.data).unwrap();
                assert!(text.len() > size * 1024 * 1024, "{size} MiB");
            }
            other => panic!("{size} MiB: {other:?}"),
        }
    }
}

/// Point 1: a large event behind an unread one meets the cap, and the message states the real
/// backlog.
#[tokio::test(start_paused = true)]
async fn a_large_event_behind_an_unread_one_meets_the_byte_cap() {
    let hub = TestHub::new();
    let link = Link::connect(opts(&hub)).await.unwrap();
    let (_, mut s) = link.subscribe(Subscription::chat("Recep")).await.unwrap();
    hub.change("Deli Recep", &"a".repeat(5 * 1024 * 1024));
    hub.change("Deli Recep", &"b".repeat(5 * 1024 * 1024));
    link.call_raw("hub.status", Value::Null, None)
        .await
        .unwrap();
    let (seqs, end) = events_until_other(&mut s).await;
    assert_eq!(seqs.len(), 1);
    match end {
        Some(StreamItem::End(e)) => {
            assert_eq!(e.code(), Some(ErrorCode::TooSlow), "{e}");
            let text = e.to_string();
            assert!(text.contains("1 unread items of 52"), "{text}");
            assert!(text.contains("and the next (52"), "{text}");
        }
        other => panic!("{other:?}"),
    }
}

/// Mutation: bytes are given back as the reader takes events, so a reader that keeps up passes
/// many times `stream_bytes`.
#[tokio::test(start_paused = true)]
async fn a_reader_that_keeps_up_passes_many_times_the_byte_cap() {
    let hub = TestHub::new();
    let mut o = opts(&hub);
    o.stream_bytes = 64 * 1024;
    let link = Link::connect(o).await.unwrap();
    let (_, mut s) = link.subscribe(Subscription::chat("Recep")).await.unwrap();
    // Two at a time, so the second always lands behind an unread one (an empty queue takes
    // any event): 40 rounds of 40 kB pass a cap of 64 KiB only if taken bytes are given back.
    for i in 0..40 {
        hub.change("Deli Recep", &"z".repeat(20 * 1024));
        hub.change("Deli Recep", &"z".repeat(20 * 1024));
        for _ in 0..2 {
            match next(&mut s).await {
                Some(StreamItem::Event(_)) => {}
                other => panic!("round {i}: {other:?}"),
            }
        }
    }
}

/// Point 2: 400 calls queued while offline, then a hub that writes its answers inline (and so
/// stops reading while its write is blocked): every call is answered, because the link keeps
/// reading while it writes.
#[tokio::test(start_paused = true)]
async fn queued_calls_after_a_reconnect_do_not_lock_against_the_hub() {
    let hub = TestHub::new();
    let mut o = reconnecting(&hub);
    o.timeout = Duration::from_secs(8);
    let link = Link::connect(o).await.unwrap();
    hub.set_down(true);
    hub.drop_all();
    tokio::time::sleep(Duration::from_millis(10)).await;
    let mut calls = tokio::task::JoinSet::new();
    for n in 0..400 {
        let link = link.clone();
        calls.spawn(async move {
            link.call_raw("echo", json!({"n": n, "pad": "p".repeat(2048)}), None)
                .await
        });
    }
    tokio::time::sleep(Duration::from_millis(10)).await;
    hub.set_down(false);
    let mut answered = 0;
    while let Some(r) = calls.join_next().await {
        r.unwrap().unwrap();
        answered += 1;
    }
    assert_eq!(answered, 400);
    let at = tokio::time::Instant::now();
    link.close().await;
    assert!(at.elapsed() < Duration::from_secs(1));
}

/// A hub that sends its welcome and then never reads.
struct NeverReads {
    held: Mutex<Vec<tokio::io::DuplexStream>>,
}

impl faustian_link::Dial for NeverReads {
    fn dial(&self) -> faustian_link::transport::DialFuture<'_> {
        Box::pin(async move {
            let (ours, mut theirs) = tokio::io::duplex(4096);
            use tokio::io::AsyncWriteExt;
            theirs.write_all(&welcome_line()).await.unwrap();
            self.held.lock().unwrap().push(theirs);
            Ok(faustian_link::Dialed::plain(Box::new(ours)))
        })
    }
}

/// Point 2: `close()` returns at once even while a write waits on a hub that reads nothing,
/// and the call in that write fails.
#[tokio::test(start_paused = true)]
async fn close_returns_while_a_write_waits_on_a_hub_that_reads_nothing() {
    let dialer = Arc::new(NeverReads {
        held: Mutex::new(Vec::new()),
    });
    let mut o = ConnectOpts::new(Target::Custom(dialer.clone()), "faustian-cli");
    o.timeout = Duration::from_secs(30);
    let link = Link::connect(o).await.unwrap();
    let caller = link.clone();
    let call = tokio::spawn(async move {
        caller
            .call_raw("echo", json!({"pad": "q".repeat(1024 * 1024)}), None)
            .await
    });
    tokio::time::sleep(Duration::from_millis(100)).await; // the write is stuck now
    let at = tokio::time::Instant::now();
    link.close().await;
    assert!(at.elapsed() < Duration::from_secs(1), "{:?}", at.elapsed());
    let err = call.await.unwrap().unwrap_err();
    assert_eq!(err.word(), "disconnected", "{err}");
}

/// ehv13x: `redial` leaves the connection and dials again at once, as after a drop: the stream
/// says so and resumes from the last seq, the hub sees a second hello, and calls go on. One dial
/// for one redial; none more.
#[tokio::test(start_paused = true)]
async fn redial_leaves_the_connection_and_resumes_on_a_new_one() {
    let hub = TestHub::new();
    let link = Link::connect(reconnecting(&hub)).await.unwrap();
    let (_, mut s) = link
        .subscribe(Subscription::chat("Deli Recep"))
        .await
        .unwrap();
    hub.change("Deli Recep", "a");
    assert_eq!(next_events(&mut s, 1).await[0].seq, Some(11));

    let before = tokio::time::Instant::now();
    link.redial();
    assert!(matches!(
        next(&mut s).await,
        Some(StreamItem::Disconnected(_))
    ));
    match next(&mut s).await {
        Some(StreamItem::Resumed { exact: true, .. }) => {}
        other => panic!("{other:?}"),
    }
    // At once, not after the back-off's first wait (100 ms).
    let dials = hub.dial_times();
    assert_eq!(dials.len(), 2, "{dials:?}");
    assert!(dials[1] - before < Duration::from_millis(100), "{dials:?}");
    assert_eq!(
        hub.calls("chat.subscribe")[1]["args"]["since"]["seq"],
        json!(11)
    );
    assert!(link.call_raw("echo", json!({"x": 1}), None).await.is_ok());

    // Nothing more: no other dial comes by itself.
    tokio::time::sleep(Duration::from_secs(30)).await;
    assert_eq!(hub.dial_times().len(), 2);
    assert_eq!(link.stats().connections, 2);
}
