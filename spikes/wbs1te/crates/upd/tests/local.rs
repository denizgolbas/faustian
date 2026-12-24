//! The download against a local HTTP server that can cut, stall, change its ETag or ignore Range.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc::unbounded_channel;
use wbs_upd::UpdateError;
use wbs_upd::download::{Event, Job, Options, Phase, download};

const SIZE: usize = 1024 * 1024;
const CHUNK: u64 = 64 * 1024;

#[derive(Default)]
struct Server {
    data: Mutex<Vec<u8>>,
    etag: Mutex<String>,
    ignore_range: bool,
    served: AtomicU64,
    /// Close the connection once, when this many body bytes have been served.
    cut_at: Option<u64>,
    cut_done: AtomicBool,
    /// Stop sending (socket open) once at this many bytes, for this long.
    stall_at: Option<(u64, Duration)>,
    stall_done: AtomicBool,
    /// Never send a body byte.
    dead: bool,
    /// At this many bytes, swap in new content and a new ETag.
    swap_at: Option<u64>,
    swap_done: AtomicBool,
    requests: Mutex<Vec<String>>,
}

fn noise(len: usize, seed: u64) -> Vec<u8> {
    let mut s = seed;
    (0..len)
        .map(|_| {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            (s >> 24) as u8
        })
        .collect()
}

fn sha(b: &[u8]) -> String {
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
        let head = String::from_utf8_lossy(&head).to_ascii_lowercase();
        let header = |name: &str| {
            head.lines()
                .find_map(|l| l.strip_prefix(name))
                .map(|v| v.trim_start_matches(':').trim().to_string())
        };
        let range = header("range");
        let if_range = header("if-range");
        srv.requests.lock().unwrap().push(format!("{range:?} {if_range:?}"));
        let etag = srv.etag.lock().unwrap().clone();
        let data = srv.data.lock().unwrap().clone();
        let etag_ok = if_range.as_deref().is_none_or(|v| v == etag);
        let (status, start, end) = match range.filter(|_| !srv.ignore_range && etag_ok) {
            Some(r) => {
                let (a, b) = r.trim_start_matches("bytes=").split_once('-').unwrap();
                (206, a.parse::<usize>().unwrap(), b.parse::<usize>().unwrap() + 1)
            }
            None => (200, 0, data.len()),
        };
        let mut out = format!(
            "HTTP/1.1 {status} X\r\ncontent-length: {}\r\netag: {etag}\r\n",
            end - start
        );
        if status == 206 {
            out += &format!("content-range: bytes {start}-{}/{}\r\n", end - 1, data.len());
        }
        sock.write_all((out + "\r\n").as_bytes()).await?;
        if srv.dead {
            tokio::time::sleep(Duration::from_secs(3600)).await;
        }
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
                tokio::time::sleep(d).await;
            }
            if let Some(at) = srv.swap_at
                && served >= at
                && !srv.swap_done.swap(true, Relaxed)
            {
                *srv.data.lock().unwrap() = noise(SIZE, 99);
                *srv.etag.lock().unwrap() = "\"v2\"".into();
            }
            sock.write_all(piece).await?;
            srv.served.fetch_add(piece.len() as u64, Relaxed);
            tokio::task::yield_now().await;
        }
    }
}

async fn start(srv: Server) -> (Arc<Server>, String) {
    let srv = Arc::new(srv);
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/artifact.bin", listener.local_addr().unwrap());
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
    (srv, url)
}

fn server() -> Server {
    Server {
        data: Mutex::new(noise(SIZE, 1)),
        etag: Mutex::new("\"v1\"".into()),
        ..Default::default()
    }
}

fn opts() -> Options {
    Options {
        chunk: CHUNK,
        stall: Duration::from_millis(300),
        backoff_base: Duration::from_millis(10),
        backoff_max: Duration::from_millis(50),
        tick: Duration::from_millis(20),
        journal_every: Duration::from_millis(20),
        ..Options::default()
    }
}

fn dest(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("wbs-upd-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d.join("artifact.bin")
}

struct Run {
    result: Result<PathBuf, UpdateError>,
    events: Vec<Event>,
}

impl Run {
    fn last(&self) -> &wbs_upd::download::Progress {
        self.events
            .iter()
            .rev()
            .find_map(|e| if let Event::Progress(p) = e { Some(p) } else { None })
            .expect("a progress event")
    }
    fn retries(&self) -> Vec<String> {
        self.events
            .iter()
            .filter_map(|e| {
                if let Event::Retry { reason, .. } = e {
                    Some(reason.clone())
                } else {
                    None
                }
            })
            .collect()
    }
}

async fn run(url: &str, sha256: String, dest: PathBuf, opts: Options) -> Run {
    let (tx, mut rx) = unbounded_channel();
    let job = Job {
        url: url.into(),
        size: SIZE as u64,
        sha256,
        dest,
    };
    let result = download(job, opts, tx).await;
    let mut events = Vec::new();
    while let Ok(e) = rx.try_recv() {
        events.push(e);
    }
    Run { result, events }
}

#[tokio::test]
async fn plain_download() {
    let (srv, url) = start(server()).await;
    let want = srv.data.lock().unwrap().clone();
    let d = dest("plain");
    let r = run(&url, sha(&want), d.clone(), opts()).await;
    assert_eq!(std::fs::read(r.result.as_ref().unwrap()).unwrap(), want);
    assert_eq!(r.last().phase, Phase::Staged);
    assert_eq!(r.last().received, SIZE as u64);
    assert!(!d.with_extension("bin.part").exists() && !d.with_extension("bin.part.json").exists());
    // Every request was a Range request, and all but the first ones carried If-Range.
    let reqs = srv.requests.lock().unwrap();
    assert_eq!(reqs.len(), 16);
    assert!(reqs.iter().all(|r| r.contains("bytes=")));
    assert!(
        reqs.iter().filter(|r| r.contains("\\\"v1\\\"")).count() >= 14,
        "{reqs:?}"
    );
}

#[tokio::test]
async fn cut_connection_resumes_inside_the_chunk() {
    let (srv, url) = start(Server {
        cut_at: Some(500 * 1024),
        ..server()
    })
    .await;
    let want = srv.data.lock().unwrap().clone();
    let r = run(&url, sha(&want), dest("cut"), opts()).await;
    assert_eq!(std::fs::read(r.result.as_ref().unwrap()).unwrap(), want);
    assert!(!r.retries().is_empty());
    // Lost bytes: what was received beyond the file's size. The bound is one chunk.
    let lost = r.last().received - SIZE as u64;
    assert!(lost <= CHUNK, "lost {lost}");
}

#[tokio::test]
async fn stall_triggers_a_retry() {
    let stall = Some((300 * 1024, Duration::from_secs(5)));
    let (srv, url) = start(Server {
        stall_at: stall,
        ..server()
    })
    .await;
    let want = srv.data.lock().unwrap().clone();
    let t = std::time::Instant::now();
    let r = run(&url, sha(&want), dest("stall"), opts()).await;
    assert_eq!(std::fs::read(r.result.as_ref().unwrap()).unwrap(), want);
    assert!(r.retries().iter().any(|x| x.starts_with("stall")), "{:?}", r.retries());
    // The retry came from the 300 ms stall timer, not from waiting out the 5 s pause.
    assert!(t.elapsed() < Duration::from_secs(4), "{:?}", t.elapsed());
}

#[tokio::test]
async fn dead_link_fails_and_keeps_the_bytes() {
    let (_srv, url) = start(Server { dead: true, ..server() }).await;
    let d = dest("dead");
    let r = run(
        &url,
        "00".repeat(32),
        d.clone(),
        Options {
            max_retries: 2,
            ..opts()
        },
    )
    .await;
    assert!(matches!(r.result, Err(UpdateError::Stalled { .. })), "{:?}", r.result);
    assert_eq!(r.last().phase, Phase::Failed);
    assert!(d.with_extension("bin.part").exists());
}

#[tokio::test]
async fn killed_run_resumes_from_the_journal() {
    // A slow server (a stall per connection is not needed: the first run is simply aborted).
    let (srv, url) = start(Server {
        stall_at: Some((520 * 1024, Duration::from_secs(30))),
        ..server()
    })
    .await;
    let want = srv.data.lock().unwrap().clone();
    let d = dest("resume");
    let o = Options {
        stall: Duration::from_secs(60),
        ..opts()
    };
    let (tx, mut rx) = unbounded_channel();
    let job = Job {
        url: url.clone(),
        size: SIZE as u64,
        sha256: sha(&want),
        dest: d.clone(),
    };
    let first = tokio::spawn(download(job, o.clone(), tx));
    // Wait until about half is on disk, give the journal a moment, then kill the task.
    let mut received_first = 0;
    while let Some(e) = rx.recv().await {
        if let Event::Progress(p) = e {
            received_first = p.received;
            if p.done >= SIZE as u64 / 2 {
                break;
            }
        }
    }
    tokio::time::sleep(Duration::from_millis(100)).await;
    first.abort();
    let _ = first.await;
    while let Ok(Event::Progress(p)) = rx.try_recv() {
        received_first = p.received;
    }
    assert!(d.with_extension("bin.part.json").exists());

    let r = run(&url, sha(&want), d, o).await;
    let resumed = r.events.iter().find_map(|e| {
        if let Event::Start { resumed, .. } = e {
            Some(*resumed)
        } else {
            None
        }
    });
    assert_eq!(std::fs::read(r.result.as_ref().unwrap()).unwrap(), want);
    let resumed = resumed.unwrap();
    assert!(resumed >= SIZE as u64 / 2 - 2 * CHUNK, "resumed {resumed}");
    // Across both runs, at most the chunks in flight were fetched twice.
    let lost = received_first + r.last().received - SIZE as u64;
    assert!(lost <= 2 * CHUNK, "lost {lost}");
}

#[tokio::test]
async fn changed_etag_restarts_the_file() {
    let (srv, url) = start(Server {
        swap_at: Some(400 * 1024),
        ..server()
    })
    .await;
    let want = noise(SIZE, 99); // the content after the swap
    let r = run(&url, sha(&want), dest("etag"), opts()).await;
    assert_eq!(std::fs::read(r.result.as_ref().unwrap()).unwrap(), want);
    assert!(r.events.iter().any(|e| matches!(e, Event::Restart { .. })));
    assert_eq!(*srv.etag.lock().unwrap(), "\"v2\"");
}

#[tokio::test]
async fn server_without_range_falls_back_to_one_stream() {
    let (srv, url) = start(Server {
        ignore_range: true,
        ..server()
    })
    .await;
    let want = srv.data.lock().unwrap().clone();
    let r = run(&url, sha(&want), dest("norange"), opts()).await;
    assert_eq!(std::fs::read(r.result.as_ref().unwrap()).unwrap(), want);
    assert!(r.events.iter().any(|e| matches!(e, Event::SingleStream)));
}

#[tokio::test]
async fn wrong_hash_is_refused_and_cleaned_up() {
    let (_srv, url) = start(server()).await;
    let d = dest("hash");
    let r = run(&url, "00".repeat(32), d.clone(), opts()).await;
    assert!(matches!(r.result, Err(UpdateError::HashMismatch { .. })));
    assert!(!d.exists() && !d.with_extension("bin.part").exists());
}

#[tokio::test]
async fn progress_arrives_on_every_tick() {
    let stall = Some((200 * 1024, Duration::from_millis(250)));
    let (srv, url) = start(Server {
        stall_at: stall,
        ..server()
    })
    .await;
    let want = srv.data.lock().unwrap().clone();
    let r = run(
        &url,
        sha(&want),
        dest("tick"),
        Options {
            stall: Duration::from_secs(5),
            ..opts()
        },
    )
    .await;
    r.result.as_ref().unwrap();
    // 250 ms without bytes at a 20 ms tick: progress still came, several times.
    let n = r.events.iter().filter(|e| matches!(e, Event::Progress(_))).count();
    assert!(n >= 8, "{n} progress events");
}
