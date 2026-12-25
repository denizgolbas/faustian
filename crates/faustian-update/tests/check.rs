#![cfg(feature = "net")]
//! `Client::check` and `Client::check_bytes`: bounded fetches (size caps, a silent host, a total
//! deadline), the https-only redirect rule, and the replay floors (saved as soon as a document
//! is verified, remembered across runs, never reset by a corrupt `state.json`, never raised by a
//! feed dated in the future).

mod common;

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant};

use common::*;
use faustian_update::UpdateError;
use faustian_update::client::{CheckLimits, Client};
use faustian_update::download::Options;
use faustian_update::feed::{Channel, Target, UrlPolicy};
use faustian_update::install::InstallKind;
use faustian_update::state::RunDir;
use faustian_update::time;
use semver::Version;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

const HUGE: u64 = 128 * 1024 * 1024;

fn client(base: &str, run: &Path, k: &Keys) -> Client {
    Client {
        roots: vec![k.root.public()],
        min_keys_serial: 1,
        base: base.into(),
        run: RunDir::new(run),
        urls: UrlPolicy {
            allow_loopback_http: true,
        },
        kind: InstallKind::LinuxTar {
            root: "/opt/faustian".into(),
        },
        installed: Version::parse("3.0.0-beta.7").unwrap(),
        target: Target::LinuxX64,
        build_channel: Channel::Preview,
        limits: CheckLimits {
            read: Duration::from_millis(300),
            total: Duration::from_secs(5),
            ..CheckLimits::default()
        },
    }
}

fn opts() -> Options {
    Options {
        urls: UrlPolicy {
            allow_loopback_http: true,
        },
        stall: Duration::from_millis(500),
        ..Options::default()
    }
}

fn preview(generated: &str, seq: u64, k: &faustian_update::sign::SecretKey) -> Vec<u8> {
    let mut f = feed(
        Channel::Preview,
        generated,
        vec![release(
            "3.0.0-beta.8",
            &[(
                Target::LinuxX64,
                artifact("https://example.invalid/a.tar.zst", b"x"),
            )],
        )],
    );
    f.seq = seq;
    signed(f, k)
}

fn ago(s: i64) -> String {
    time::format_rfc3339(time::now() - s)
}

/// What a raw host does after reading a request.
#[derive(Clone, Copy)]
enum Raw {
    /// Read the request and never answer.
    Silent,
    /// Headers with `Content-Length: 128 MiB`, then zeros until the client goes away.
    HugeWithLength,
    /// Headers without a length (read to close), then zeros until the client goes away.
    HugeWithoutLength,
    /// Headers with a length of 1 000, then one byte every 100 ms.
    Trickle,
}

/// A host on 127.0.0.1 that answers every request with `raw`, except `/keys.json` when
/// `keys` is given. Returns its base URL and the body bytes it managed to write.
async fn raw_host(raw: Raw, keys: Option<Vec<u8>>) -> (String, Arc<AtomicU64>) {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", l.local_addr().unwrap());
    let written = Arc::new(AtomicU64::new(0));
    let w = written.clone();
    tokio::spawn(async move {
        loop {
            let (mut sock, _) = l.accept().await.unwrap();
            let keys = keys.clone();
            let w = w.clone();
            tokio::spawn(async move {
                // Serve `/keys.json` (when given) on this connection until another request
                // comes, which gets the raw treatment.
                loop {
                    let mut head = Vec::new();
                    let mut b = [0u8; 1];
                    while !head.ends_with(b"\r\n\r\n") {
                        if sock.read(&mut b).await.unwrap_or(0) == 0 {
                            return;
                        }
                        head.push(b[0]);
                    }
                    let head = String::from_utf8_lossy(&head).to_string();
                    match keys
                        .as_ref()
                        .filter(|_| head.starts_with("GET /keys.json "))
                    {
                        Some(k) => {
                            let h =
                                format!("HTTP/1.1 200 OK\r\ncontent-length: {}\r\n\r\n", k.len());
                            let _ = sock.write_all(h.as_bytes()).await;
                            let _ = sock.write_all(k).await;
                        }
                        None => break,
                    }
                }
                let zeros = vec![0u8; 64 * 1024];
                match raw {
                    Raw::Silent => {
                        // Hold the socket open, send nothing.
                        let mut rest = Vec::new();
                        let _ = sock.read_to_end(&mut rest).await;
                    }
                    Raw::HugeWithLength | Raw::HugeWithoutLength => {
                        let h = if matches!(raw, Raw::HugeWithLength) {
                            format!("HTTP/1.1 200 OK\r\ncontent-length: {HUGE}\r\n\r\n")
                        } else {
                            "HTTP/1.1 200 OK\r\nconnection: close\r\n\r\n".to_string()
                        };
                        if sock.write_all(h.as_bytes()).await.is_err() {
                            return;
                        }
                        let mut n = 0u64;
                        while n < HUGE {
                            if sock.write_all(&zeros).await.is_err() {
                                return;
                            }
                            n += zeros.len() as u64;
                            w.fetch_add(zeros.len() as u64, Relaxed);
                        }
                    }
                    Raw::Trickle => {
                        let h = "HTTP/1.1 200 OK\r\ncontent-length: 1000\r\n\r\n";
                        if sock.write_all(h.as_bytes()).await.is_err() {
                            return;
                        }
                        for _ in 0..1000 {
                            // sleep-ok: the fake server trickles a body one byte per 100 ms on purpose (stall test)
                            tokio::time::sleep(Duration::from_millis(100)).await;
                            if sock.write_all(b" ").await.is_err() {
                                return;
                            }
                        }
                    }
                }
            });
        }
    });
    (base, written)
}

async fn timed(c: &Client) -> (Result<(), UpdateError>, Duration) {
    let t0 = Instant::now();
    let r = c.check(None, &opts()).await.map(|_| ());
    (r, t0.elapsed())
}

#[tokio::test(flavor = "multi_thread")]
async fn a_128_mib_keys_json_is_refused_by_its_length() {
    let k = keys();
    let (base, written) = raw_host(Raw::HugeWithLength, None).await;
    let (r, took) = timed(&client(&base, &tmp("check-huge-len"), &k)).await;
    let e = r.unwrap_err();
    assert!(
        matches!(&e, UpdateError::BadFeed(m) if m.contains("keys.json") && m.contains("at most 65536")),
        "{e}"
    );
    assert!(took < Duration::from_secs(3), "{took:?}");
    assert!(
        written.load(Relaxed) < 32 * 1024 * 1024,
        "{} bytes went out",
        written.load(Relaxed)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_128_mib_feed_without_a_length_is_cut_at_the_cap() {
    let k = keys();
    let (base, written) = raw_host(Raw::HugeWithoutLength, Some(k.keys_json.clone())).await;
    let (r, took) = timed(&client(&base, &tmp("check-huge-stream"), &k)).await;
    let e = r.unwrap_err();
    assert!(
        matches!(&e, UpdateError::BadFeed(m) if m.starts_with("feed:") && m.contains("at most 1048576")),
        "{e}"
    );
    assert!(took < Duration::from_secs(3), "{took:?}");
    assert!(
        written.load(Relaxed) < 32 * 1024 * 1024,
        "{} bytes went out",
        written.load(Relaxed)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_silent_host_is_an_error_not_a_hang() {
    let k = keys();
    let (base, _) = raw_host(Raw::Silent, None).await;
    let (r, took) = timed(&client(&base, &tmp("check-silent"), &k)).await;
    let e = r.unwrap_err();
    assert!(
        matches!(&e, UpdateError::Http(m) if m.contains("no answer")),
        "{e}"
    );
    assert!(took < Duration::from_secs(3), "{took:?}");
    // The feed host silent after a good keys.json: the same.
    let (base, _) = raw_host(Raw::Silent, Some(k.keys_json.clone())).await;
    let (r, took) = timed(&client(&base, &tmp("check-silent-feed"), &k)).await;
    assert!(matches!(r, Err(UpdateError::Http(_))), "{r:?}");
    assert!(took < Duration::from_secs(3), "{took:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_trickling_host_hits_the_total_deadline() {
    let k = keys();
    let (base, _) = raw_host(Raw::Trickle, None).await;
    let mut c = client(&base, &tmp("check-trickle"), &k);
    c.limits.total = Duration::from_secs(1);
    let (r, took) = timed(&c).await;
    let e = r.unwrap_err();
    assert!(
        matches!(&e, UpdateError::Http(m) if m.contains("did not finish")),
        "{e}"
    );
    assert!(
        took >= Duration::from_secs(1) && took < Duration::from_secs(3),
        "{took:?}"
    );
}

/// Redirects are followed only to URLs the policy allows (https, or loopback http in tests).
#[tokio::test(flavor = "multi_thread")]
async fn redirects_are_followed_to_allowed_urls_only() {
    let k = keys();
    let srv = Server::default();
    let (srv, base) = start(srv).await;
    srv.redirects
        .lock()
        .unwrap()
        .insert("/keys.json".into(), format!("{base}/real/keys.json"));
    {
        let mut files = srv.files.lock().unwrap();
        files.insert("/real/keys.json".into(), k.keys_json.clone());
        files.insert("/feed/v1/preview.json".into(), preview(&ago(60), 1, &k.rel));
    }
    // The client's own URL is allowed (loopback http), but the redirect target is checked
    // against the https-only policy: refused, and never requested.
    let c = client(&base, &tmp("check-redirect"), &k);
    let https_only = Options {
        urls: UrlPolicy::default(),
        ..opts()
    };
    let e = c.check(None, &https_only).await.unwrap_err();
    assert!(matches!(&e, UpdateError::Http(_)), "{e}");
    assert!(
        !srv.requests
            .lock()
            .unwrap()
            .iter()
            .any(|r| r.starts_with("/real/")),
        "the redirect was followed"
    );
    // With loopback allowed the same redirect is followed and the check succeeds.
    c.check(None, &opts()).await.unwrap();
    assert!(
        srv.requests
            .lock()
            .unwrap()
            .iter()
            .any(|r| r.starts_with("/real/keys.json"))
    );
}

#[test]
fn the_client_remembers_the_keys_json_serial() {
    let k = keys();
    let run = tmp("check-serial");
    let c = client("http://127.0.0.1:9", &run, &k);
    let now = time::now();
    let kj2 = keys_json(&k.root, 2, &[(&k.rel, "2099-12-31")], &[]);
    c.check_bytes(&kj2, &preview(&ago(60), 1, &k.rel), None, now)
        .unwrap();
    assert_eq!(c.run.load().unwrap().keys_serial, 2);
    // A later run is handed the older keys.json (serial 1): a replay.
    let e = c
        .check_bytes(&k.keys_json, &preview(&ago(30), 2, &k.rel), None, now)
        .unwrap_err();
    assert!(
        matches!(&e, UpdateError::Stale(m) if m.contains("serial")),
        "{e}"
    );
}

#[test]
fn floors_are_saved_as_soon_as_the_feed_is_verified() {
    let k = keys();
    let run = tmp("check-floor-early");
    let c = client("http://127.0.0.1:9", &run, &k);
    let now = time::now();
    // The decision fails (a pinned version that is not in the feed)...
    let e = c
        .check_bytes(
            &k.keys_json,
            &preview(&ago(60), 7, &k.rel),
            Some(Version::parse("9.9.9").unwrap()),
            now,
        )
        .unwrap_err();
    assert_eq!(e.code(), "not-available");
    // ...but the feed was verified, so its floor is kept.
    let st = c.run.load().unwrap();
    assert_eq!(st.keys_serial, 1);
    let floor = st.floor(Channel::Preview).unwrap();
    assert_eq!(floor.seq, 7);
    let e = c
        .check_bytes(&k.keys_json, &preview(&ago(30), 6, &k.rel), None, now)
        .unwrap_err();
    assert!(matches!(e, UpdateError::Stale(_)), "{e}");
}

#[test]
fn a_corrupt_state_file_stops_the_check_and_is_left_alone() {
    let k = keys();
    let run = tmp("check-corrupt");
    let c = client("http://127.0.0.1:9", &run, &k);
    let now = time::now();
    c.check_bytes(&k.keys_json, &preview(&ago(60), 3, &k.rel), None, now)
        .unwrap();
    let p = run.join("update/state.json");
    let junk = b"{\"keysSerial\": 1, \"feeds\": {\"preview\": ";
    std::fs::write(&p, junk).unwrap();
    // An older feed must not slip through a reset floor: the check stops instead.
    let e = c
        .check_bytes(&k.keys_json, &preview(&ago(120), 1, &k.rel), None, now)
        .unwrap_err();
    assert!(matches!(&e, UpdateError::BadState(_)), "{e}");
    assert_eq!(e.code(), "bad-state");
    assert_eq!(std::fs::read(&p).unwrap(), junk);
}

#[test]
fn a_feed_dated_in_the_future_cannot_raise_the_floor() {
    let k = keys();
    let run = tmp("check-future");
    let c = client("http://127.0.0.1:9", &run, &k);
    let now = time::now();
    let e = c
        .check_bytes(
            &k.keys_json,
            &preview("2090-01-01T00:00:00Z", 1_000, &k.rel),
            None,
            now,
        )
        .unwrap_err();
    assert!(
        matches!(&e, UpdateError::BadFeed(m) if m.contains("clock")),
        "{e}"
    );
    assert_eq!(c.run.load().unwrap().floor(Channel::Preview), None);
    // The next honest feed is accepted.
    c.check_bytes(&k.keys_json, &preview(&ago(60), 1, &k.rel), None, now)
        .unwrap();
}
