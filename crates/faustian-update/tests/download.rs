#![cfg(feature = "net")]
//! REL-1.6 (library): the download against a local server that cuts, stalls, throttles,
//! changes its ETag or ignores Range; pause, resume, cancel, metered networks, the disk check,
//! and a delta archive that does not match its signed hash.

mod common;

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};
use std::time::{Duration, Instant};

use common::*;
use faustian_update::UpdateError;
use faustian_update::download::{
    Cost, Event, Job, Metered, NetworkCost, Options, Phase, Progress, start,
};
use faustian_update::feed::UrlPolicy;
use faustian_update::progress::notice_text;

const SIZE: usize = 1024 * 1024;
const CHUNK: u64 = 64 * 1024;

fn server() -> Server {
    let s = Server::default();
    s.blobs
        .lock()
        .unwrap()
        .insert("/artifact.bin".into(), noise(SIZE, 1));
    s
}

fn data(srv: &Server) -> Vec<u8> {
    srv.blobs.lock().unwrap()["/artifact.bin"].clone()
}

fn opts() -> Options {
    Options {
        chunk: CHUNK,
        stall: Duration::from_millis(300),
        backoff_base: Duration::from_millis(10),
        backoff_max: Duration::from_millis(50),
        tick: Duration::from_millis(20),
        journal_every: Duration::from_millis(20),
        urls: UrlPolicy {
            allow_loopback_http: true,
        },
        ..Options::default()
    }
}

fn job(base: &str, sha256: String, dir: PathBuf) -> Job {
    Job {
        url: format!("{base}/artifact.bin"),
        mirrors: vec![],
        size: SIZE as u64,
        sha256,
        dir,
        name: "3.0.1-linux-x64.tar.zst".into(),
        source: "full".into(),
    }
}

struct Run {
    result: Result<PathBuf, UpdateError>,
    events: Vec<Event>,
}

impl Run {
    fn progress(&self) -> Vec<&Progress> {
        self.events
            .iter()
            .filter_map(|e| {
                if let Event::Progress(p) = e {
                    Some(p)
                } else {
                    None
                }
            })
            .collect()
    }
    fn last(&self) -> &Progress {
        self.progress().last().copied().expect("a progress event")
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
    fn resumed(&self) -> Option<u64> {
        self.events.iter().find_map(|e| {
            if let Event::Start { resumed, .. } = e {
                Some(*resumed)
            } else {
                None
            }
        })
    }
}

async fn run(j: Job, o: Options) -> Run {
    let h = start(j, o);
    let (result, mut rx) = h.finish().await;
    let mut events = Vec::new();
    while let Ok(e) = rx.try_recv() {
        events.push(e);
    }
    Run { result, events }
}

#[tokio::test]
async fn plain_download_with_range_and_if_range() {
    let (srv, base) = start_server(server()).await;
    let want = data(&srv);
    let dir = tmp("plain");
    let r = run(job(&base, sha(&want), dir.clone()), opts()).await;
    let path = r.result.as_ref().unwrap();
    assert_eq!(path, &dir.join("3.0.1-linux-x64.tar.zst"));
    assert_eq!(std::fs::read(path).unwrap(), want);
    assert_eq!(r.last().phase, Phase::Staged);
    assert_eq!(r.last().received, SIZE as u64);
    assert_eq!(
        std::fs::read_dir(&dir).unwrap().count(),
        1,
        "no .part or journal left"
    );
    let reqs = srv.requests.lock().unwrap();
    assert_eq!(reqs.len(), 16);
    assert!(reqs.iter().all(|r| r.contains("bytes=")));
    assert!(
        reqs.iter().filter(|r| r.contains("\\\"v1\\\"")).count() >= 14,
        "{reqs:?}"
    );
}

async fn start_server(s: Server) -> (Arc<Server>, String) {
    common::start(s).await
}

#[tokio::test]
async fn cut_connection_resumes_inside_the_chunk() {
    let (srv, base) = start_server(Server {
        cut_at: Some(500 * 1024),
        ..server()
    })
    .await;
    let want = data(&srv);
    let r = run(job(&base, sha(&want), tmp("cut")), opts()).await;
    assert_eq!(std::fs::read(r.result.as_ref().unwrap()).unwrap(), want);
    assert!(!r.retries().is_empty());
    let lost = r.last().received - SIZE as u64;
    assert!(lost <= CHUNK, "lost {lost}");
}

#[tokio::test]
async fn stall_triggers_a_retry() {
    let (srv, base) = start_server(Server {
        stall_at: Some((300 * 1024, Duration::from_secs(5))),
        ..server()
    })
    .await;
    let want = data(&srv);
    let t = Instant::now();
    let r = run(job(&base, sha(&want), tmp("stall")), opts()).await;
    assert_eq!(std::fs::read(r.result.as_ref().unwrap()).unwrap(), want);
    assert!(
        r.retries().iter().any(|x| x.starts_with("stall")),
        "{:?}",
        r.retries()
    );
    assert!(t.elapsed() < Duration::from_secs(4), "{:?}", t.elapsed());
}

#[tokio::test]
async fn dead_link_fails_keeps_the_bytes_and_tries_the_mirror() {
    let (_dead, dead_base) = start_server(Server {
        dead: true,
        ..server()
    })
    .await;
    let dir = tmp("dead");
    let o = Options {
        max_retries: 2,
        ..opts()
    };
    let r = run(job(&dead_base, "00".repeat(32), dir.clone()), o.clone()).await;
    assert!(
        matches!(r.result, Err(UpdateError::Stalled { .. })),
        "{:?}",
        r.result
    );
    assert_eq!(r.last().phase, Phase::Failed);
    assert!(dir.join("3.0.1-linux-x64.tar.zst.part").exists());

    // With a good mirror, the same job finishes there.
    let (good, good_base) = start_server(server()).await;
    let want = data(&good);
    let mut j = job(&dead_base, sha(&want), tmp("mirror"));
    j.mirrors = vec![format!("{good_base}/artifact.bin")];
    let r = run(j, o).await;
    assert_eq!(std::fs::read(r.result.as_ref().unwrap()).unwrap(), want);
    assert!(r.events.iter().any(|e| matches!(e, Event::Mirror { .. })));
}

#[tokio::test]
async fn killed_run_resumes_from_the_journal() {
    let (srv, base) = start_server(Server {
        stall_at: Some((520 * 1024, Duration::from_secs(30))),
        ..server()
    })
    .await;
    let want = data(&srv);
    let dir = tmp("resume");
    let o = Options {
        stall: Duration::from_secs(60),
        ..opts()
    };
    let mut h = start(job(&base, sha(&want), dir.clone()), o.clone());
    let mut received_first = 0;
    let mut done = 0;
    while let Some(e) = h.events.recv().await {
        if let Event::Progress(p) = e {
            (received_first, done) = (p.received, p.done);
            if p.done >= SIZE as u64 / 2 {
                break;
            }
        }
    }
    // The server holds the rest back for 30 s. Wait until the journal on disk claims what the
    // progress said (the journal timer runs on a blocking thread and syncs the data first, so
    // under load it can lag the events by more than any fixed sleep), then kill the run.
    let journal = dir.join("3.0.1-linux-x64.tar.zst.part.json");
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        while let Ok(e) = h.events.try_recv() {
            if let Event::Progress(p) = e {
                (received_first, done) = (p.received, p.done);
            }
        }
        if journal_claims(&journal) >= done {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "the journal never caught up with {done} bytes"
        );
        // sleep-ok: polling loop with a deadline above; waits for the journal to catch up
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    h.abort(); // as a quit or a crash would
    while let Ok(e) = h.events.try_recv() {
        if let Event::Progress(p) = e {
            received_first = p.received;
        }
    }
    assert!(journal.exists());

    let r = run(job(&base, sha(&want), dir), o).await;
    assert_eq!(std::fs::read(r.result.as_ref().unwrap()).unwrap(), want);
    let resumed = r.resumed().unwrap();
    assert!(resumed >= SIZE as u64 / 2 - 2 * CHUNK, "resumed {resumed}");
    let lost = (received_first + r.last().received).saturating_sub(SIZE as u64);
    assert!(lost <= 2 * CHUNK, "lost {lost}");
}

/// The bytes a download journal says are on disk (0 while there is none).
fn journal_claims(p: &std::path::Path) -> u64 {
    std::fs::read(p)
        .ok()
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
        .and_then(|v| {
            v["have"]
                .as_array()
                .map(|a| a.iter().filter_map(|x| x.as_u64()).sum())
        })
        .unwrap_or(0)
}

#[tokio::test]
async fn changed_etag_restarts_the_file() {
    let new = noise(SIZE, 99);
    let (srv, base) = start_server(Server {
        swap_at: Some((400 * 1024, new.clone())),
        ..server()
    })
    .await;
    let r = run(job(&base, sha(&new), tmp("etag")), opts()).await;
    assert_eq!(std::fs::read(r.result.as_ref().unwrap()).unwrap(), new);
    assert!(r.events.iter().any(|e| matches!(e, Event::Restart { .. })));
    assert_eq!(*srv.etag.lock().unwrap(), "\"v2\"");
}

#[tokio::test]
async fn server_without_range_falls_back_to_one_stream() {
    let (srv, base) = start_server(Server {
        ignore_range: true,
        ..server()
    })
    .await;
    let want = data(&srv);
    let r = run(job(&base, sha(&want), tmp("norange")), opts()).await;
    assert_eq!(std::fs::read(r.result.as_ref().unwrap()).unwrap(), want);
    assert!(r.events.iter().any(|e| matches!(e, Event::SingleStream)));
}

#[tokio::test]
async fn wrong_hash_is_refused_and_cleaned_up() {
    let (_srv, base) = start_server(server()).await;
    let dir = tmp("hash");
    let r = run(job(&base, "00".repeat(32), dir.clone()), opts()).await;
    assert!(matches!(r.result, Err(UpdateError::HashMismatch { .. })));
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
}

/// wbs1te condition: a delta archive is bound to the signed feed. The server's delta differs
/// from what the feed pinned (one byte of its index changed): it is refused before any use,
/// and nothing of it is left in the staging folder.
#[tokio::test]
async fn a_delta_that_does_not_match_the_feed_is_never_kept() {
    let signed_delta = noise(200 * 1024, 5);
    let mut served = signed_delta.clone();
    served[10] ^= 1;
    let s = Server::default();
    s.blobs.lock().unwrap().insert("/delta.tar".into(), served);
    let (_srv, base) = start_server(s).await;
    let dir = tmp("delta");
    let j = Job {
        url: format!("{base}/delta.tar"),
        mirrors: vec![],
        size: signed_delta.len() as u64,
        sha256: sha(&signed_delta),
        dir: dir.clone(),
        name: "delta-3.0.0-3.0.1-linux-x64.tar".into(),
        source: "delta".into(),
    };
    let r = run(j, opts()).await;
    assert!(
        matches!(r.result, Err(UpdateError::HashMismatch { .. })),
        "{:?}",
        r.result
    );
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
}

#[tokio::test]
async fn names_and_urls_from_outside_are_checked() {
    let dir = tmp("names");
    for name in ["..", "a/b", ""] {
        let mut j = job("http://127.0.0.1:9", "00".repeat(32), dir.clone());
        j.name = name.into();
        assert!(
            matches!(run(j, opts()).await.result, Err(UpdateError::UnsafePath(_))),
            "{name:?}"
        );
    }
    let j = job("http://example.invalid", "00".repeat(32), dir.clone());
    assert!(matches!(
        run(j, opts()).await.result,
        Err(UpdateError::BadFeed(_))
    ));
}

#[cfg(unix)]
#[tokio::test]
async fn a_symlink_at_the_part_file_is_not_followed() {
    let (srv, base) = start_server(server()).await;
    let dir = tmp("partlink");
    let outside = tmp("partlink-outside");
    std::os::unix::fs::symlink(
        outside.join("victim"),
        dir.join("3.0.1-linux-x64.tar.zst.part"),
    )
    .unwrap();
    let r = run(job(&base, sha(&data(&srv)), dir), opts()).await;
    assert!(r.result.is_err());
    assert_eq!(std::fs::read_dir(&outside).unwrap().count(), 0);
}

/// The staging folder itself may not be a symlink (it would carry every write elsewhere).
#[cfg(unix)]
#[tokio::test]
async fn a_staging_folder_that_is_a_symlink_is_refused_before_any_byte() {
    let (srv, base) = start_server(server()).await;
    let outside = tmp("dirlink-outside");
    let link = tmp("dirlink").join("staging");
    std::os::unix::fs::symlink(&outside, &link).unwrap();
    let r = run(job(&base, sha(&data(&srv)), link), opts()).await;
    assert!(
        matches!(r.result, Err(UpdateError::UnsafePath(_))),
        "{:?}",
        r.result
    );
    assert!(srv.requests.lock().unwrap().is_empty());
    assert_eq!(std::fs::read_dir(&outside).unwrap().count(), 0);
}

#[tokio::test]
async fn not_enough_disk_space_is_refused_before_any_byte() {
    let (srv, base) = start_server(server()).await;
    let o = Options {
        min_free_factor: 1e15,
        ..opts()
    };
    let r = run(job(&base, sha(&data(&srv)), tmp("space")), o).await;
    match r.result {
        Err(e @ UpdateError::NoSpace { .. }) => assert_eq!((e.code(), e.exit()), ("no-space", 1)),
        x => panic!("{x:?}"),
    }
    assert!(srv.requests.lock().unwrap().is_empty());
}

/// Throttled to 1 Mbit/s: within 1 s the notice shows MB, rate and ETA, and progress keeps
/// coming every tick.
#[tokio::test]
async fn throttled_to_1_mbit_progress_shows_mb_rate_and_eta_within_a_second() {
    let (srv, base) = start_server(Server {
        throttle_bps: 125_000,
        ..server()
    })
    .await;
    let o = Options {
        tick: Duration::from_millis(250),
        ..opts()
    };
    let t0 = Instant::now();
    let mut h = start(job(&base, sha(&data(&srv)), tmp("throttle")), o);
    let mut first_progress = None;
    let mut full_notice = None;
    while let Some(e) = h.events.recv().await {
        if let Event::Progress(p) = e {
            first_progress.get_or_insert(t0.elapsed());
            let text = notice_text("Faustian", "3.0.1", &p);
            if p.rate_bps > 0 && p.eta_s.is_some() {
                full_notice = Some((t0.elapsed(), text, p.clone()));
                break;
            }
        }
    }
    h.cancel();
    let _ = h.finish().await;
    let first = first_progress.unwrap();
    let (at, text, p) = full_notice.unwrap();
    assert!(
        first < Duration::from_millis(100),
        "first progress after {first:?}"
    );
    assert!(
        at <= Duration::from_secs(1),
        "MB, rate and ETA after {at:?}: {text}"
    );
    assert!(text.starts_with("Downloading Faustian 3.0.1 · "), "{text}");
    assert!(
        text.contains(" MB of 1.0 MB · ") && text.contains(" MB/s · about "),
        "{text}"
    );
    // The rate is about 1 Mbit/s (125 kB/s), not a burst.
    assert!((40_000..=250_000).contains(&p.rate_bps), "{}", p.rate_bps);
}

#[tokio::test]
async fn pause_resume_and_cancel() {
    let (srv, base) = start_server(Server {
        throttle_bps: 400_000,
        ..server()
    })
    .await;
    let want = data(&srv);
    let dir = tmp("pause");
    let h = start(
        job(&base, sha(&want), dir.clone()),
        Options {
            stall: Duration::from_secs(5),
            ..opts()
        },
    );
    let mut rx = h.progress.clone();
    rx.wait_for(|p| p.done > 100 * 1024).await.unwrap();
    h.pause();
    rx.wait_for(|p| p.phase == Phase::Paused).await.unwrap();
    let at_pause = srv.served.load(Relaxed);
    // sleep-ok: negative check: no byte may arrive while paused, which needs elapsed time
    tokio::time::sleep(Duration::from_millis(600)).await;
    // While paused: no new bytes (beyond what was already on the wire), no rate, no ETA.
    let p = rx.borrow().clone();
    assert_eq!(p.phase, Phase::Paused);
    assert_eq!((p.rate_bps, p.eta_s), (0, None));
    assert!(
        srv.served.load(Relaxed) - at_pause <= 128 * 1024,
        "served while paused"
    );
    h.resume();
    rx.wait_for(|p| p.phase == Phase::Downloading && p.done > 300 * 1024)
        .await
        .unwrap();
    h.cancel();
    let (r, mut events) = h.finish().await;
    assert!(matches!(r, Err(UpdateError::Cancelled)), "{r:?}");
    assert_eq!(
        std::fs::read_dir(&dir).unwrap().count(),
        0,
        "cancel removes the partial file"
    );
    let mut phases = vec![];
    while let Ok(e) = events.try_recv() {
        if let Event::Progress(p) = e {
            phases.push(p.phase);
        }
    }
    assert!(
        phases.contains(&Phase::Paused) && phases.last() == Some(&Phase::Failed),
        "{phases:?}"
    );
}

struct Switch(AtomicU8);
impl NetworkCost for Switch {
    fn cost(&self) -> Cost {
        if self.0.load(Relaxed) == 1 {
            Cost::Metered
        } else {
            Cost::Unmetered
        }
    }
}

#[tokio::test]
async fn metered_network_waits_then_goes_on_when_unmetered() {
    let (srv, base) = start_server(server()).await;
    let want = data(&srv);
    let net = Arc::new(Switch(AtomicU8::new(1)));
    let o = Options {
        metered_threshold: 1000,
        metered: Metered::Wait,
        network: net.clone(),
        ..opts()
    };
    let h = start(job(&base, sha(&want), tmp("metered-wait")), o);
    let mut rx = h.progress.clone();
    rx.wait_for(|p| p.phase == Phase::Waiting).await.unwrap();
    // sleep-ok: negative check: nothing may start while the connection is metered, which needs elapsed time
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(rx.borrow().phase, Phase::Waiting);
    assert!(
        srv.served.load(Relaxed) <= 2 * CHUNK,
        "barely started while metered"
    );
    net.0.store(0, Relaxed);
    let (r, events) = h.finish().await;
    assert_eq!(std::fs::read(r.unwrap()).unwrap(), want);
    drop(events);
}

#[tokio::test]
async fn metered_network_asks_once_and_goes_on_when_allowed() {
    let (srv, base) = start_server(server()).await;
    let want = data(&srv);
    let o = Options {
        metered_threshold: 1000,
        metered: Metered::Ask,
        network: Arc::new(Switch(AtomicU8::new(1))),
        ..opts()
    };
    let mut h = start(job(&base, sha(&want), tmp("metered-ask")), o);
    loop {
        match h.events.recv().await.unwrap() {
            Event::AskMetered { left } => {
                assert!(left > 0);
                break;
            }
            _ => continue,
        }
    }
    h.allow_metered();
    let (r, mut events) = h.finish().await;
    assert_eq!(std::fs::read(r.unwrap()).unwrap(), want);
    while let Ok(e) = events.try_recv() {
        assert!(!matches!(e, Event::AskMetered { .. }), "asked twice");
    }
}

#[tokio::test]
async fn small_downloads_ignore_the_metered_rule() {
    let (srv, base) = start_server(server()).await;
    let want = data(&srv);
    let o = Options {
        network: Arc::new(Switch(AtomicU8::new(1))),
        ..opts()
    }; // 20 MB threshold
    let r = run(job(&base, sha(&want), tmp("metered-small")), o).await;
    assert_eq!(std::fs::read(r.result.unwrap()).unwrap(), want);
}
