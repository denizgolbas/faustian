//! HUB-13's measured box, in release (`faustian-hub-wire.yml` runs these with `--release
//! --include-ignored`; a debug build is too slow to time):
//!
//! - **A 50 MB line is read in O(n).** One 50 MB line must cost about what 50 lines of 1 MB cost
//!   (the same bytes): at most 3x, where a reader that rescans its buffer per read (v2's old
//!   `hub.js:1030`) is ~50x. Agent stdout ([`LineReader`]) takes the 50 MB line; a client
//!   connection ([`ConnReader`]) stops at 16 MiB by protocol, so it is measured at 16 MiB.
//! - **A 5 MB body never delays an `ask` by more than 50 ms.** A client on the real socket or
//!   pipe reads at 40 MB/s (a FIFO writer would make an ask wait for the whole body, ~130 ms);
//!   while the 5 MB result is going out, the hub sends an `ask` every 5 ms. Every ask's delay
//!   (queued in the hub → read by the client) is measured; the largest must be under 50 ms.

mod support;

use faustian_hub_wire::ServeOpts;
use faustian_hub_wire::reader::{ConnReader, Incoming, LineReader};
use faustian_proto::{Framing, Msg, Role};
use serde_json::json;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use support::*;

const MB: usize = 1000 * 1000;
const READ: usize = 64 * 1024;

/// `count` NDJSON lines of `len` bytes each (an event with padding).
fn data(len: usize, count: usize) -> Vec<u8> {
    let head = b"{\"t\":\"event\",\"event\":\"x\",\"pad\":\"";
    let tail = b"\"}\n";
    let pad = len - head.len() - tail.len();
    let mut v = Vec::with_capacity(len * count);
    for _ in 0..count {
        v.extend_from_slice(head);
        v.resize(v.len() + pad, b'a');
        v.extend_from_slice(tail);
    }
    v
}

/// Reads and parses every line through the agent reader; the best of 3 runs.
async fn agent_time(len: usize, count: usize) -> Duration {
    let bytes = data(len, count);
    let mut best = Duration::MAX;
    for _ in 0..3 {
        let mut r = LineReader::with_max_line(Chunked::new(bytes.clone(), READ), 64 * 1024 * 1024);
        let t = Instant::now();
        let mut n = 0;
        while let Some(line) = r.next_line().await.unwrap() {
            let m: Msg = serde_json::from_slice(&line).unwrap();
            assert!(matches!(m, Msg::Event(_)));
            n += 1;
        }
        best = best.min(t.elapsed());
        assert_eq!(n, count);
    }
    best
}

/// The same through a client connection's reader.
async fn conn_time(len: usize, count: usize) -> Duration {
    let bytes = data(len, count);
    let mut best = Duration::MAX;
    for _ in 0..3 {
        let mut r = ConnReader::new(Chunked::new(bytes.clone(), READ)).with_cap(None);
        let t = Instant::now();
        for _ in 0..count {
            assert!(matches!(
                r.next().await.unwrap(),
                Incoming::Msg(Msg::Event(_))
            ));
        }
        best = best.min(t.elapsed());
    }
    best
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

#[tokio::test]
#[ignore = "timing: run in release by faustian-hub-wire.yml"]
async fn a_50_mb_line_is_read_in_linear_time() {
    let big = agent_time(50 * MB, 1).await;
    let small = agent_time(MB, 50).await;
    let ratio = big.as_secs_f64() / small.as_secs_f64();
    eprintln!(
        "MEASURE agent stdout: one 50 MB line {:.1} ms ({:.0} MB/s); 50 lines of 1 MB {:.1} ms; ratio {ratio:.2}",
        ms(big),
        50.0 / big.as_secs_f64(),
        ms(small)
    );
    assert!(
        ratio <= 3.0,
        "one 50 MB line took {ratio:.1}x as long as 50 lines of 1 MB: not linear"
    );
    assert!(big < Duration::from_secs(2), "one 50 MB line took {big:?}");

    let line = 16 * 1024 * 1024 - 1;
    let big = conn_time(line, 1).await;
    let small = conn_time(line / 16, 16).await;
    let ratio = big.as_secs_f64() / small.as_secs_f64();
    eprintln!(
        "MEASURE client connection: one 16 MiB line {:.1} ms; 16 lines of 1 MiB {:.1} ms; ratio {ratio:.2}",
        ms(big),
        ms(small)
    );
    assert!(ratio <= 3.0, "connection reader: {ratio:.1}x, not linear");
}

async fn ask_delays(framing: Framing) -> (Vec<Duration>, Duration) {
    let dir = scratch();
    let root = root_in(dir.path());
    let hub = TestHub::start(&root, ServeOpts::new(hub_info())).await;
    let mut c = Raw::open(&hub.target(), framing).await;
    let name = format!("asks-{framing:?}");
    c.hello(Role::Ui, Some(4), &name, None).await;
    let conn = hub.conn(&name).await;

    c.pace = Some(Pace {
        bytes_per_s: 40.0 * MB as f64,
    });
    c.call(1, "body", json!({"bytes": 5 * MB})).await;
    wait_for("the body to be queued", Duration::from_secs(10), || {
        conn.queued() >= MB
    })
    .await;
    let body_queued = Instant::now();
    let sent: Arc<Mutex<Vec<Instant>>> = Arc::default();
    let done = Arc::new(AtomicBool::new(false));
    let asker = {
        let (sent, done, conn) = (sent.clone(), done.clone(), conn.clone());
        tokio::spawn(async move {
            // One ask every 5 ms (the load, not a wait for something).
            let mut every = tokio::time::interval(Duration::from_millis(5));
            let mut n = 0u64;
            while !done.load(Ordering::Relaxed) && n < 1000 {
                every.tick().await;
                sent.lock().unwrap().push(Instant::now());
                conn.send(&event("ask", json!({"n": n}))).unwrap();
                n += 1;
            }
        })
    };
    let mut arrived: Vec<(u64, Instant)> = Vec::new();
    let body_done = loop {
        match c.next().await.unwrap() {
            Msg::Event(e) if e.event == "ask" => {
                arrived.push((e.data["n"].as_u64().unwrap(), Instant::now()))
            }
            Msg::Result(r) => {
                assert_eq!(r.data.unwrap().as_str().unwrap().len(), 5 * MB);
                break Instant::now();
            }
            _ => {}
        }
    };
    done.store(true, Ordering::Relaxed);
    asker.await.unwrap();
    c.pace = None;
    // Asks still queued when the body finished arrive right after it.
    let sent = sent.lock().unwrap().clone();
    while arrived.len() < sent.len() {
        if let Msg::Event(e) = c.next().await.unwrap() {
            arrived.push((e.data["n"].as_u64().unwrap(), Instant::now()));
        }
    }
    hub.stop();
    // Only asks queued while the body was going out.
    let delays = arrived
        .iter()
        .filter(|(n, _)| sent[*n as usize] < body_done && sent[*n as usize] >= body_queued)
        .map(|(n, at)| at.saturating_duration_since(sent[*n as usize]))
        .collect();
    (delays, body_done - body_queued)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "timing: run in release by faustian-hub-wire.yml"]
async fn a_5_mb_body_never_delays_an_ask_by_more_than_50_ms() {
    for framing in [Framing::Framed, Framing::Ndjson] {
        let (mut d, body) = ask_delays(framing).await;
        d.sort();
        let max = *d.last().expect("asks were sent while the body went out");
        eprintln!(
            "MEASURE {framing:?}: body 5 MB in {:.0} ms at 40 MB/s; {} asks during it; delay median {:.1} ms, max {:.1} ms",
            ms(body),
            d.len(),
            ms(d[d.len() / 2]),
            ms(max)
        );
        assert!(
            d.len() >= 5,
            "{framing:?}: only {} asks overlapped the body",
            d.len()
        );
        assert!(
            max < Duration::from_millis(50),
            "{framing:?}: an ask waited {max:?} behind the body"
        );
    }
}
