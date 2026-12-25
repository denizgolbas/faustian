//! Shared by the integration tests: a local HTTP server and test feeds signed with test keys.
//!
//! The server listens on 127.0.0.1 only. It serves static files (`keys.json`, feeds) and
//! artifacts with `Range`, and can cut, stall, throttle, change its ETag or ignore `Range`.
//! **Every key here is a test key made at run time.**

#![allow(dead_code)]

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use faustian_update::feed::{Artifact, ArtifactKind, Channel, Delta, Feed, Release, Target};
use faustian_update::sign::SecretKey;
use semver::Version;
use serde_json::json;
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

#[derive(Default)]
pub struct Server {
    /// `302 Found` to the given location, by path.
    pub redirects: Mutex<BTreeMap<String, String>>,
    /// Static files by path (no Range).
    pub files: Mutex<BTreeMap<String, Vec<u8>>>,
    /// Ranged files by path.
    pub blobs: Mutex<BTreeMap<String, Vec<u8>>>,
    pub etag: Mutex<String>,
    pub ignore_range: bool,
    /// Body bytes of blobs served.
    pub served: AtomicU64,
    /// Close the connection once, when this many blob bytes have been served.
    pub cut_at: Option<u64>,
    pub cut_done: AtomicBool,
    /// Stop sending (socket open) once at this many bytes, for this long.
    pub stall_at: Option<(u64, Duration)>,
    pub stall_done: AtomicBool,
    /// Never send a blob body byte.
    pub dead: bool,
    /// At this many bytes, swap in new content and a new ETag (for `/artifact.bin`).
    pub swap_at: Option<(u64, Vec<u8>)>,
    pub swap_done: AtomicBool,
    /// Blob bytes per second over all connections (0 = unlimited).
    pub throttle_bps: u64,
    pub requests: Mutex<Vec<String>>,
    pub started: Mutex<Option<std::time::Instant>>,
}

pub fn noise(len: usize, seed: u64) -> Vec<u8> {
    let mut s = seed | 1;
    (0..len)
        .map(|_| {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            (s >> 24) as u8
        })
        .collect()
}

pub fn sha(b: &[u8]) -> String {
    hex::encode(Sha256::digest(b))
}

async fn handle(mut sock: TcpStream, srv: Arc<Server>) -> std::io::Result<()> {
    loop {
        let mut head = Vec::new();
        let mut byte = [0u8; 1];
        while !head.ends_with(b"\r\n\r\n") {
            if sock.read(&mut byte).await? == 0 {
                return Ok(());
            }
            head.push(byte[0]);
        }
        let head = String::from_utf8_lossy(&head).to_string();
        let path = head.split_whitespace().nth(1).unwrap_or("/").to_string();
        let lower = head.to_ascii_lowercase();
        let header = |name: &str| {
            lower
                .lines()
                .find_map(|l| l.strip_prefix(name))
                .map(|v| v.trim_start_matches(':').trim().to_string())
        };
        let range = header("range");
        let if_range = header("if-range");
        srv.requests
            .lock()
            .unwrap()
            .push(format!("{path} {range:?} {if_range:?}"));

        let to = srv.redirects.lock().unwrap().get(&path).cloned();
        if let Some(to) = to {
            let out = format!("HTTP/1.1 302 Found\r\nlocation: {to}\r\ncontent-length: 0\r\n\r\n");
            sock.write_all(out.as_bytes()).await?;
            continue;
        }
        let file = srv.files.lock().unwrap().get(&path).cloned();
        if let Some(body) = file {
            let out = format!(
                "HTTP/1.1 200 OK\r\ncontent-length: {}\r\ncontent-type: application/json\r\n\r\n",
                body.len()
            );
            sock.write_all(out.as_bytes()).await?;
            sock.write_all(&body).await?;
            continue;
        }
        let Some(data) = srv.blobs.lock().unwrap().get(&path).cloned() else {
            sock.write_all(b"HTTP/1.1 404 Not Found\r\ncontent-length: 0\r\n\r\n")
                .await?;
            continue;
        };
        let etag = srv.etag.lock().unwrap().clone();
        let etag_ok = if_range
            .as_deref()
            .is_none_or(|v| v == etag.to_ascii_lowercase());
        let (status, start, end) = match range.filter(|_| !srv.ignore_range && etag_ok) {
            Some(r) => {
                let (a, b) = r.trim_start_matches("bytes=").split_once('-').unwrap();
                (
                    206,
                    a.parse::<usize>().unwrap(),
                    b.parse::<usize>().unwrap() + 1,
                )
            }
            None => (200, 0, data.len()),
        };
        let mut out = format!(
            "HTTP/1.1 {status} X\r\ncontent-length: {}\r\netag: {etag}\r\n",
            end - start
        );
        if status == 206 {
            out += &format!(
                "content-range: bytes {start}-{}/{}\r\n",
                end - 1,
                data.len()
            );
        }
        sock.write_all((out + "\r\n").as_bytes()).await?;
        if srv.dead {
            // sleep-ok: a dead fake server never answers; the client must time out
            tokio::time::sleep(Duration::from_secs(3600)).await;
        }
        srv.started
            .lock()
            .unwrap()
            .get_or_insert_with(std::time::Instant::now);
        for piece in data[start..end].chunks(4096) {
            let served = srv.served.load(Relaxed);
            if let Some(at) = srv.cut_at
                && served >= at
                && !srv.cut_done.swap(true, Relaxed)
            {
                return Ok(()); // drop the socket mid-body
            }
            if let Some((at, d)) = srv.stall_at
                && served >= at
                && !srv.stall_done.swap(true, Relaxed)
            {
                // sleep-ok: the fake server stalls mid-body for a set time on purpose
                tokio::time::sleep(d).await;
            }
            if let Some((at, new)) = &srv.swap_at
                && served >= *at
                && !srv.swap_done.swap(true, Relaxed)
            {
                srv.blobs.lock().unwrap().insert(path.clone(), new.clone());
                *srv.etag.lock().unwrap() = "\"v2\"".into();
            }
            if srv.throttle_bps > 0 {
                // Global budget: never ahead of throttle_bps since the first body byte.
                let t0 = srv.started.lock().unwrap().unwrap();
                let due = Duration::from_secs_f64(
                    (served + piece.len() as u64) as f64 / srv.throttle_bps as f64,
                );
                let el = t0.elapsed();
                if due > el {
                    // sleep-ok: the fake server throttles its rate to throttle_bps on purpose; it paces real bytes on the wire
                    tokio::time::sleep(due - el).await;
                }
            }
            sock.write_all(piece).await?;
            srv.served.fetch_add(piece.len() as u64, Relaxed);
            tokio::task::yield_now().await;
        }
    }
}

/// Start `srv` on 127.0.0.1; returns it and its base URL (`http://127.0.0.1:PORT`).
pub async fn start(srv: Server) -> (Arc<Server>, String) {
    let srv = Arc::new(srv);
    if srv.etag.lock().unwrap().is_empty() {
        *srv.etag.lock().unwrap() = "\"v1\"".into();
    }
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let s2 = srv.clone();
    tokio::spawn(async move {
        loop {
            let (sock, _) = listener.accept().await.unwrap();
            let s3 = s2.clone();
            tokio::spawn(async move {
                let _ = handle(sock, s3).await;
            });
        }
    });
    (srv, base)
}

pub fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("fu-it-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// A root key, a release key and a signed `keys.json` (all test keys).
pub struct Keys {
    pub root: SecretKey,
    pub rel: SecretKey,
    pub keys_json: Vec<u8>,
}

/// `keys.json` made at `made` and valid for 365 days, each key bound to the channels given.
pub fn keys_json_at(
    made: i64,
    root: &SecretKey,
    serial: u64,
    entries: &[(&SecretKey, &str, &[&str])],
    revoked: &[&str],
) -> Vec<u8> {
    use faustian_update::time::format_rfc3339;
    let mut d = json!({
        "v": 1,
        "serial": serial,
        "generated": format_rfc3339(made),
        "expires": format_rfc3339(made + 365 * 86_400),
        "keys": entries.iter().map(|(k, na, ch)| json!({"id": k.id, "ed25519": k.public().to_b64(), "notAfter": na, "channels": ch})).collect::<Vec<_>>(),
        "revoked": revoked,
    });
    root.sign_doc(&mut d).unwrap();
    serde_json::to_vec_pretty(&d).unwrap()
}

/// When the helpers below make `keys.json`: a day before the real clock, for the tests that
/// check against the real clock. Tests on a fixed clock use [`keys_json_at`] and [`keys_at`].
pub fn made_now() -> i64 {
    faustian_update::time::now() - 86_400
}

/// `keys.json` with each key bound to the channels given.
pub fn keys_json_ch(
    root: &SecretKey,
    serial: u64,
    entries: &[(&SecretKey, &str, &[&str])],
    revoked: &[&str],
) -> Vec<u8> {
    keys_json_at(made_now(), root, serial, entries, revoked)
}

/// Each key bound to `preview` and `nightly` (the channels these tests use).
pub fn preview_keys<'a>(
    entries: &[(&'a SecretKey, &'a str)],
) -> Vec<(&'a SecretKey, &'a str, &'static [&'static str])> {
    entries
        .iter()
        .map(|(k, na)| (*k, *na, &["preview", "nightly"][..]))
        .collect()
}

/// `keys.json` with each key bound to `preview` and `nightly`.
pub fn keys_json(
    root: &SecretKey,
    serial: u64,
    entries: &[(&SecretKey, &str)],
    revoked: &[&str],
) -> Vec<u8> {
    keys_json_ch(root, serial, &preview_keys(entries), revoked)
}

/// A root key, a release key and a `keys.json` made at `made` (all test keys).
pub fn keys_at(made: i64) -> Keys {
    let root = SecretKey::generate_test("root-test").unwrap();
    let rel = SecretKey::generate_test("rel-test-2027").unwrap();
    let keys_json = keys_json_at(made, &root, 1, &preview_keys(&[(&rel, "2099-12-31")]), &[]);
    Keys {
        root,
        rel,
        keys_json,
    }
}

pub fn keys() -> Keys {
    keys_at(made_now())
}

pub fn artifact(url: &str, data: &[u8]) -> Artifact {
    Artifact {
        kind: ArtifactKind::AppTar,
        url: url.into(),
        mirrors: vec![],
        size: data.len() as u64,
        sha256: sha(data),
        files: None,
        deltas: vec![],
        mac_team: None,
    }
}

pub fn release(v: &str, targets: &[(Target, Artifact)]) -> Release {
    Release {
        version: Version::parse(v).unwrap(),
        published: "2027-01-01T00:00:00Z".into(),
        notes_url: "https://example.invalid/notes".into(),
        rollout: 1.0,
        pulled: false,
        critical: false,
        min_from: None,
        major_gate: false,
        targets: targets.iter().cloned().collect(),
    }
}

/// A feed with `seq` 1, valid for 30 days from `generated`.
pub fn feed(channel: Channel, generated: &str, releases: Vec<Release>) -> Feed {
    let g = faustian_update::time::parse_rfc3339(generated).expect("generated");
    Feed {
        v: 1,
        channel,
        seq: 1,
        generated: generated.into(),
        expires: faustian_update::time::format_rfc3339(g + faustian_update::time::FEED_VALIDITY),
        releases,
        sig: None,
    }
}

pub fn signed(mut f: Feed, key: &SecretKey) -> Vec<u8> {
    f.sign(key).unwrap();
    serde_json::to_vec_pretty(&f).unwrap()
}

pub fn delta(from: &str, url: &str, data: &[u8]) -> Delta {
    Delta {
        from: Version::parse(from).unwrap(),
        url: url.into(),
        size: data.len() as u64,
        sha256: sha(data),
    }
}
