//! The resumable, chunked download (plan/08-deep §3.9 "Download algorithm"; REL-1.6).
//!
//! Ported from the wbs1te spike (`spikes/wbs1te/crates/upd`, measured against GitHub's asset
//! host) and extended for the product:
//!
//! 1. **Disk check:** free space ≥ 2.5 × the size in the staging folder, else `no-space`.
//! 2. **Journal:** `<name>.part` plus `<name>.part.json` with the valid bytes of every 8 MiB
//!    chunk. Data is synced before the journal is written, so a killed or quit process resumes
//!    from the journal at the next start and loses at most the unsynced tail of the chunks in
//!    flight.
//! 3. **Requests:** `Range` + `If-Range: <etag>`, at most 2 chunks in flight. A `200` to a ranged
//!    request with `If-Range` (the asset changed) restarts the file; without it (a proxy that
//!    strips `Range`) the download falls back to one stream. Redirects are followed to `https`
//!    only (GitHub answers each chunk with a `302`).
//! 4. **Stall:** no byte for 30 s → retry that chunk (1, 2, 4 … 60 s), 10 failures in a row
//!    without progress → the next mirror, then `stalled` with the bytes kept.
//! 5. **Progress** at once and then every 250 ms, whether or not bytes arrive.
//! 6. **Pause / resume / cancel** from any holder of the [`Control`]. Cancel removes the
//!    partial file; pause keeps it.
//! 7. **Metered networks:** above 20 MB still to fetch, a metered network makes the download
//!    wait (`waiting`) until the network is unmetered or the user allows it; with
//!    [`Metered::Ask`] it also emits one [`Event::AskMetered`].
//! 8. **Verify:** sha256 of the whole file against the feed; a mismatch removes it.

use std::collections::VecDeque;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use reqwest::StatusCode;
use reqwest::header::{CONTENT_RANGE, ETAG, IF_RANGE, RANGE};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio::sync::watch;
use tokio::time::timeout;

use crate::UpdateError;
use crate::feed::UrlPolicy;
use crate::staging;

pub const CHUNK: u64 = 8 * 1024 * 1024;
pub const MB: u64 = 1_000_000;

/// The network's cost, as the OS reports it (Windows `NetworkCostType`, macOS
/// `NWPath.isExpensive/isConstrained`). The platform probes belong to the app; this crate
/// takes any implementation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cost {
    Unmetered,
    Metered,
    Unknown,
}

pub trait NetworkCost: Send + Sync {
    fn cost(&self) -> Cost;
}

/// The default probe: no OS signal, so the network counts as unmetered.
pub struct AssumeUnmetered;

impl NetworkCost for AssumeUnmetered {
    fn cost(&self) -> Cost {
        Cost::Unknown
    }
}

/// What to do on a metered network above the threshold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Metered {
    /// Wait for an unmetered network (or for the user to allow it).
    Wait,
    /// Wait and ask once ([`Event::AskMetered`]); [`Control::allow_metered`] goes on.
    Ask,
}

#[derive(Clone)]
pub struct Options {
    /// Range chunk size (8 MiB).
    pub chunk: u64,
    /// Chunks in flight (2, so a weak link is not saturated).
    pub concurrency: usize,
    /// No byte for this long → retry the chunk (30 s).
    pub stall: Duration,
    /// Failed attempts in a row, without a single new byte, before giving up on a source (10).
    pub max_retries: u32,
    /// Backoff after the n-th failure in a row: `backoff_base * 2^(n-1)`, capped (1, 2, 4 … 60 s).
    pub backoff_base: Duration,
    pub backoff_max: Duration,
    /// Progress period (250 ms: at most 4 updates a second).
    pub tick: Duration,
    /// Journal period. A killed process loses at most this much of each chunk in flight.
    pub journal_every: Duration,
    /// Free space needed in the staging folder, as a multiple of the size (2.5).
    pub min_free_factor: f64,
    /// Bytes still to fetch above which a metered network is respected (20 MB).
    pub metered_threshold: u64,
    pub metered: Metered,
    pub network: Arc<dyn NetworkCost>,
    pub urls: UrlPolicy,
    /// Optional HTTP proxy.
    pub proxy: Option<String>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            chunk: CHUNK,
            concurrency: 2,
            stall: Duration::from_secs(30),
            max_retries: 10,
            backoff_base: Duration::from_secs(1),
            backoff_max: Duration::from_secs(60),
            tick: Duration::from_millis(250),
            journal_every: Duration::from_secs(1),
            min_free_factor: 2.5,
            metered_threshold: 20 * MB,
            metered: Metered::Ask,
            network: Arc::new(AssumeUnmetered),
            urls: UrlPolicy::default(),
            proxy: None,
        }
    }
}

/// One file to fetch, pinned by the signed feed.
#[derive(Debug, Clone)]
pub struct Job {
    pub url: String,
    /// Tried in order after `url` stalls out.
    pub mirrors: Vec<String>,
    pub size: u64,
    pub sha256: String,
    /// The staging folder (must exist, not a symlink) and the file name in it.
    pub dir: PathBuf,
    pub name: String,
    /// `full` or `delta`, shown as the progress `source`.
    pub source: String,
}

impl Job {
    pub fn dest(&self) -> PathBuf {
        self.dir.join(&self.name)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Phase {
    Checking,
    Downloading,
    Paused,
    /// Offline or metered.
    Waiting,
    Verifying,
    Reconstructing,
    Staged,
    Failed,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub phase: Phase,
    /// Valid bytes on disk (while verifying: bytes hashed).
    pub done: u64,
    pub total: u64,
    pub rate_bps: u64,
    pub eta_s: Option<u64>,
    pub retries: u32,
    /// `full` or `delta`.
    pub source: String,
    /// Body bytes received by this process, including any thrown away.
    pub received: u64,
}

/// What the download reports while it runs.
#[derive(Debug, Clone)]
pub enum Event {
    Progress(Progress),
    /// `resumed` bytes were already on disk from an earlier run.
    Start {
        resumed: u64,
        total: u64,
        chunks: usize,
    },
    Retry {
        chunk: usize,
        reason: String,
        attempt: u32,
        backoff_ms: u64,
    },
    /// The asset changed (ETag): the file starts again.
    Restart {
        reason: String,
    },
    /// The server ignores `Range`: one stream, still with stall detection.
    SingleStream,
    /// Moved to the next mirror after the current source stalled out.
    Mirror {
        url: String,
    },
    /// A metered network and more than the threshold left: the user is asked once.
    AskMetered {
        left: u64,
    },
}

/// Pause, resume, cancel and "allow metered", from any client.
pub struct Control {
    state: watch::Sender<Run>,
    metered_ok: AtomicBool,
    user_paused: AtomicBool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Run {
    Running,
    Paused,
    Waiting,
    Cancelled,
}

impl Control {
    fn new() -> Self {
        Self {
            state: watch::Sender::new(Run::Running),
            metered_ok: AtomicBool::new(false),
            user_paused: AtomicBool::new(false),
        }
    }

    pub fn pause(&self) {
        self.user_paused.store(true, Relaxed);
        self.state.send_if_modified(|s| {
            let ch = *s == Run::Running || *s == Run::Waiting;
            if ch {
                *s = Run::Paused;
            }
            ch
        });
    }

    pub fn resume(&self) {
        self.user_paused.store(false, Relaxed);
        self.state.send_if_modified(|s| {
            let ch = *s == Run::Paused;
            if ch {
                *s = Run::Running;
            }
            ch
        });
    }

    pub fn cancel(&self) {
        self.state.send_replace(Run::Cancelled);
    }

    /// Download on this metered network anyway.
    pub fn allow_metered(&self) {
        self.metered_ok.store(true, Relaxed);
        self.state.send_if_modified(|s| {
            let ch = *s == Run::Waiting;
            if ch {
                *s = Run::Running;
            }
            ch
        });
    }

    fn set_waiting(&self, wait: bool) {
        self.state.send_if_modified(|s| match (wait, *s) {
            (true, Run::Running) => {
                *s = Run::Waiting;
                true
            }
            (false, Run::Waiting) => {
                *s = Run::Running;
                true
            }
            _ => false,
        });
    }
}

/// A running download.
pub struct DownloadHandle {
    /// The latest progress (for a UI that only needs the current line).
    pub progress: watch::Receiver<Progress>,
    /// Every event in order (for the JSONL stream).
    pub events: UnboundedReceiver<Event>,
    control: Arc<Control>,
    task: tokio::task::JoinHandle<Result<PathBuf, UpdateError>>,
}

impl DownloadHandle {
    pub fn control(&self) -> Arc<Control> {
        self.control.clone()
    }
    pub fn pause(&self) {
        self.control.pause()
    }
    pub fn resume(&self) {
        self.control.resume()
    }
    pub fn cancel(&self) {
        self.control.cancel()
    }
    pub fn allow_metered(&self) {
        self.control.allow_metered()
    }

    /// Wait for the end. Returns the verified file.
    pub async fn finish(self) -> (Result<PathBuf, UpdateError>, UnboundedReceiver<Event>) {
        let r = match self.task.await {
            Ok(r) => r,
            Err(e) => Err(UpdateError::Other(format!("download task: {e}"))),
        };
        (r, self.events)
    }

    /// Stop the task where it is, as a quit or a crash would (the journal stays).
    pub fn abort(&self) {
        self.task.abort();
    }
}

/// Start a download on the current Tokio runtime.
pub fn start(job: Job, opts: Options) -> DownloadHandle {
    let (tx, rx) = unbounded_channel();
    let first = Progress {
        phase: Phase::Checking,
        done: 0,
        total: job.size,
        rate_bps: 0,
        eta_s: None,
        retries: 0,
        source: job.source.clone(),
        received: 0,
    };
    let (ptx, prx) = watch::channel(first);
    let control = Arc::new(Control::new());
    let task = tokio::spawn(download(job, opts, tx, ptx, control.clone()));
    DownloadHandle {
        progress: prx,
        events: rx,
        control,
        task,
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct Journal {
    url: String,
    sha256: String,
    etag: Option<String>,
    size: u64,
    chunk: u64,
    /// Valid bytes at the start of each chunk (a full chunk equals its length).
    have: Vec<u64>,
}

enum Fail {
    Retry(String),
    /// `200` to a ranged request. `conditional` tells whether `If-Range` was sent.
    RangeIgnored {
        conditional: bool,
    },
    /// Paused, waiting or cancelled: not a failure of the link.
    Interrupted,
    Fatal(UpdateError),
}

enum Outcome {
    Done,
    Restart,
    SingleStream,
}

struct Shared {
    job: Job,
    opts: Options,
    client: reqwest::Client,
    url: Mutex<String>,
    /// The `.part` file; `None` once closed (Windows cannot rename or delete it while open).
    file: Mutex<Option<File>>,
    have: Mutex<Vec<u64>>,
    etag: Mutex<Option<String>>,
    queue: Mutex<VecDeque<usize>>,
    done: AtomicU64,
    received: AtomicU64,
    retries: AtomicU32,
    hashed: AtomicU64,
    verifying: AtomicBool,
    mirror: AtomicUsize,
    /// Closed once the download ends: no journal is written after that (a late journal write
    /// would bring back a cancelled or finished download).
    journal_closed: Mutex<bool>,
    events: UnboundedSender<Event>,
    ctl: Arc<Control>,
}

fn with_suffix(p: &Path, suffix: &str) -> PathBuf {
    let mut s = p.as_os_str().to_owned();
    s.push(suffix);
    PathBuf::from(s)
}

fn part_path(dest: &Path) -> PathBuf {
    with_suffix(dest, ".part")
}

fn journal_path(dest: &Path) -> PathBuf {
    with_suffix(dest, ".part.json")
}

/// Open (or make) a file in the staging folder without following a symlink at its name.
fn open_nofollow(path: &Path, create: bool) -> std::io::Result<File> {
    if let Ok(m) = fs::symlink_metadata(path)
        && (m.file_type().is_symlink() || !m.is_file())
    {
        return Err(std::io::Error::other(format!(
            "{}: not a plain file",
            path.display()
        )));
    }
    let mut o = OpenOptions::new();
    o.read(true).write(true);
    if create {
        o.create(true).truncate(true);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        o.custom_flags(libc::O_NOFOLLOW);
    }
    o.open(path)
}

impl Shared {
    fn chunk_len(&self, idx: usize) -> u64 {
        let start = idx as u64 * self.opts.chunk;
        self.opts.chunk.min(self.job.size - start)
    }

    fn chunks(&self) -> usize {
        self.job.size.div_ceil(self.opts.chunk) as usize
    }

    fn emit(&self, e: Event) {
        let _ = self.events.send(e);
    }

    fn url(&self) -> String {
        self.url.lock().unwrap().clone()
    }

    fn write_at(&self, off: u64, data: &[u8]) -> std::io::Result<()> {
        let mut g = self.file.lock().unwrap();
        let f = g
            .as_mut()
            .ok_or_else(|| std::io::Error::other("the partial file is closed"))?;
        f.seek(SeekFrom::Start(off))?;
        f.write_all(data)
    }

    /// Data first, journal second: every byte the journal claims is already on disk.
    fn save_journal(&self) -> std::io::Result<()> {
        let closed = self.journal_closed.lock().unwrap();
        if *closed {
            return Ok(());
        }
        let have = self.have.lock().unwrap().clone();
        let etag = self.etag.lock().unwrap().clone();
        if let Some(f) = self.file.lock().unwrap().as_ref() {
            f.sync_data()?;
        }
        let j = Journal {
            url: self.job.url.clone(),
            sha256: self.job.sha256.clone(),
            etag,
            size: self.job.size,
            chunk: self.opts.chunk,
            have,
        };
        let path = journal_path(&self.job.dest());
        let tmp = with_suffix(&path, ".tmp");
        let _ = fs::remove_file(&tmp);
        let mut f = open_nofollow(&tmp, true)?;
        f.write_all(&serde_json::to_vec(&j)?)?;
        drop(f);
        fs::rename(tmp, path)?;
        drop(closed);
        Ok(())
    }

    fn close_journal(&self) {
        *self.journal_closed.lock().unwrap() = true;
    }

    fn reset(&self) {
        let n = self.chunks();
        *self.have.lock().unwrap() = vec![0; n];
        *self.etag.lock().unwrap() = None;
        *self.queue.lock().unwrap() = (0..n).collect();
        self.done.store(0, Relaxed);
    }

    /// Resolves when the download is no longer running (paused, waiting or cancelled).
    async fn interrupted(&self) {
        let mut rx = self.ctl.state.subscribe();
        let _ = rx.wait_for(|s| *s != Run::Running).await;
    }

    /// Wait while paused or waiting. Errors when cancelled.
    async fn until_running(&self) -> Result<(), UpdateError> {
        let mut rx = self.ctl.state.subscribe();
        match rx
            .wait_for(|s| *s == Run::Running || *s == Run::Cancelled)
            .await
        {
            Ok(s) if *s == Run::Cancelled => Err(UpdateError::Cancelled),
            Ok(_) => Ok(()),
            Err(_) => Err(UpdateError::Cancelled),
        }
    }

    /// One request for the missing tail of chunk `idx`.
    async fn attempt(&self, idx: usize) -> Result<(), Fail> {
        let start = idx as u64 * self.opts.chunk;
        let end = start + self.chunk_len(idx); // exclusive
        let mut off = start + self.have.lock().unwrap()[idx];
        if off >= end {
            return Ok(());
        }
        let etag = self.etag.lock().unwrap().clone();
        let mut req = self
            .client
            .get(self.url())
            .header(RANGE, format!("bytes={off}-{}", end - 1));
        if let Some(e) = &etag {
            req = req.header(IF_RANGE, e);
        }
        let mut resp = tokio::select! {
            biased;
            _ = self.interrupted() => return Err(Fail::Interrupted),
            r = timeout(self.opts.stall, req.send()) => match r {
                Err(_) => return Err(Fail::Retry("stall: no response".into())),
                Ok(Err(e)) => return Err(Fail::Retry(format!("connect: {}", root_cause(&e)))),
                Ok(Ok(r)) => r,
            },
        };
        match resp.status() {
            StatusCode::PARTIAL_CONTENT => {}
            StatusCode::OK => {
                return Err(Fail::RangeIgnored {
                    conditional: etag.is_some(),
                });
            }
            s if s.is_server_error() || s == StatusCode::TOO_MANY_REQUESTS => {
                return Err(Fail::Retry(format!("status {s}")));
            }
            s => return Err(Fail::Fatal(UpdateError::Http(format!("status {s}")))),
        }
        let range = resp
            .headers()
            .get(CONTENT_RANGE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        match parse_content_range(range) {
            Some((s, total)) if s == off && total == self.job.size => {}
            Some((_, total)) if total != self.job.size => {
                return Err(Fail::Fatal(UpdateError::SizeMismatch {
                    want: self.job.size,
                    got: total,
                }));
            }
            _ => {
                return Err(Fail::Fatal(UpdateError::Http(format!(
                    "unexpected content-range: {range:?}"
                ))));
            }
        }
        if etag.is_none() {
            let new = resp
                .headers()
                .get(ETAG)
                .and_then(|v| v.to_str().ok())
                .map(str::to_owned);
            let mut slot = self.etag.lock().unwrap();
            if slot.is_none() {
                *slot = new;
            }
        }
        loop {
            let bytes = tokio::select! {
                biased;
                _ = self.interrupted() => return Err(Fail::Interrupted),
                r = timeout(self.opts.stall, resp.chunk()) => match r {
                    Err(_) => {
                        return Err(Fail::Retry(format!(
                            "stall: no byte for {} s",
                            self.opts.stall.as_secs_f32()
                        )));
                    }
                    Ok(Err(e)) => return Err(Fail::Retry(format!("read: {}", root_cause(&e)))),
                    Ok(Ok(None)) => break,
                    Ok(Ok(Some(b))) => b,
                },
            };
            let n = bytes.len() as u64;
            self.received.fetch_add(n, Relaxed);
            if off + n > end {
                return Err(Fail::Fatal(UpdateError::Http(
                    "server sent more than the range".into(),
                )));
            }
            self.write_at(off, &bytes)
                .map_err(|e| Fail::Fatal(e.into()))?;
            off += n;
            self.have.lock().unwrap()[idx] += n;
            self.done.fetch_add(n, Relaxed);
        }
        if off < end {
            return Err(Fail::Retry("connection closed early".into()));
        }
        Ok(())
    }

    /// Fetch chunks from the queue until it is empty.
    async fn worker(&self) -> Result<Outcome, UpdateError> {
        loop {
            let Some(idx) = self.queue.lock().unwrap().pop_front() else {
                return Ok(Outcome::Done);
            };
            let mut fails = 0u32;
            loop {
                self.until_running().await?;
                let before = self.have.lock().unwrap()[idx];
                let used = self.url();
                match self.attempt(idx).await {
                    Ok(()) => break,
                    Err(Fail::Interrupted) => continue,
                    Err(Fail::Fatal(e)) => return Err(e),
                    Err(Fail::RangeIgnored { conditional: true }) => return Ok(Outcome::Restart),
                    Err(Fail::RangeIgnored { conditional: false }) => {
                        return Ok(Outcome::SingleStream);
                    }
                    Err(Fail::Retry(reason)) => {
                        if self.have.lock().unwrap()[idx] > before {
                            fails = 0; // the attempt moved forward, so it was not a dead link
                        }
                        fails += 1;
                        self.retries.fetch_add(1, Relaxed);
                        if fails > self.opts.max_retries {
                            if self.next_mirror(&used) {
                                fails = 0;
                                continue;
                            }
                            return Err(UpdateError::Stalled {
                                kept: self.done.load(Relaxed),
                                detail: reason,
                            });
                        }
                        let backoff = backoff(&self.opts, fails);
                        self.emit(Event::Retry {
                            chunk: idx,
                            reason,
                            attempt: fails,
                            backoff_ms: backoff.as_millis() as u64,
                        });
                        tokio::select! {
                            _ = tokio::time::sleep(backoff) => {}
                            _ = self.interrupted() => {}
                        }
                    }
                }
            }
        }
    }

    /// Switch to the next mirror, keeping the bytes (the final sha256 still decides). `used` is
    /// the source that failed; if another worker already moved on, this one just follows.
    fn next_mirror(&self, used: &str) -> bool {
        let mut url = self.url.lock().unwrap();
        if *url != used {
            return true;
        }
        let i = self.mirror.fetch_add(1, Relaxed);
        let Some(m) = self.job.mirrors.get(i) else {
            return false;
        };
        *url = m.clone();
        drop(url);
        // Another host has its own ETag: the first request there is unconditional.
        *self.etag.lock().unwrap() = None;
        self.emit(Event::Mirror { url: m.clone() });
        true
    }

    /// The fallback for a server or proxy that ignores `Range`: one stream from byte 0.
    async fn single_stream(&self) -> Result<(), UpdateError> {
        let mut fails = 0u32;
        loop {
            self.until_running().await?;
            self.done.store(0, Relaxed);
            let reason = match self.single_attempt().await {
                Ok(()) => return Ok(()),
                Err(Fail::Fatal(e)) => return Err(e),
                Err(Fail::Interrupted) => continue,
                Err(Fail::RangeIgnored { .. }) => unreachable!("no range was sent"),
                Err(Fail::Retry(r)) => r,
            };
            fails += 1;
            self.retries.fetch_add(1, Relaxed);
            if fails > self.opts.max_retries {
                return Err(UpdateError::Stalled {
                    kept: 0,
                    detail: reason,
                });
            }
            let backoff = backoff(&self.opts, fails);
            self.emit(Event::Retry {
                chunk: 0,
                reason,
                attempt: fails,
                backoff_ms: backoff.as_millis() as u64,
            });
            tokio::time::sleep(backoff).await;
        }
    }

    async fn single_attempt(&self) -> Result<(), Fail> {
        let mut resp = tokio::select! {
            biased;
            _ = self.interrupted() => return Err(Fail::Interrupted),
            r = timeout(self.opts.stall, self.client.get(self.url()).send()) => match r {
                Err(_) => return Err(Fail::Retry("stall: no response".into())),
                Ok(Err(e)) => return Err(Fail::Retry(format!("connect: {}", root_cause(&e)))),
                Ok(Ok(r)) => r,
            },
        };
        if resp.status() != StatusCode::OK {
            return Err(Fail::Fatal(UpdateError::Http(format!(
                "status {}",
                resp.status()
            ))));
        }
        let mut off = 0u64;
        loop {
            let bytes = tokio::select! {
                biased;
                _ = self.interrupted() => return Err(Fail::Interrupted),
                r = timeout(self.opts.stall, resp.chunk()) => match r {
                    Err(_) => return Err(Fail::Retry("stall: no byte".into())),
                    Ok(Err(e)) => return Err(Fail::Retry(format!("read: {}", root_cause(&e)))),
                    Ok(Ok(None)) => break,
                    Ok(Ok(Some(b))) => b,
                },
            };
            let n = bytes.len() as u64;
            self.received.fetch_add(n, Relaxed);
            if off + n > self.job.size {
                return Err(Fail::Fatal(UpdateError::SizeMismatch {
                    want: self.job.size,
                    got: off + n,
                }));
            }
            self.write_at(off, &bytes)
                .map_err(|e| Fail::Fatal(e.into()))?;
            off += n;
            self.done.store(off, Relaxed);
        }
        if off < self.job.size {
            return Err(Fail::Retry("connection closed early".into()));
        }
        Ok(())
    }
}

fn backoff(opts: &Options, attempt: u32) -> Duration {
    let exp = attempt.saturating_sub(1).min(16);
    (opts.backoff_base * 2u32.pow(exp)).min(opts.backoff_max)
}

/// rustls needs one process-wide crypto provider; this picks `ring`. Safe to call many times.
///
/// rustls 0.23.49 marks the `ring` provider deprecated (no post-quantum key exchange). Its
/// replacement, `aws-lc-rs`, brings the OpenSSL licence, which is not on the allow-list, so
/// this stays on `ring` until the owner decides (wbs1te report, open decision 2).
#[allow(deprecated)]
pub fn init_tls() {
    let _ = rustls::crypto::ring::default_provider().install_default();
}

/// An HTTP client that follows redirects only to URLs the policy accepts.
pub fn http_client(opts: &Options) -> Result<reqwest::Client, UpdateError> {
    init_tls();
    let urls = opts.urls;
    let policy = reqwest::redirect::Policy::custom(move |a| {
        if a.previous().len() >= 10 {
            a.error("too many redirects")
        } else if urls.check(a.url().as_str()).is_err() {
            a.error("redirect to a URL that is not https")
        } else {
            a.follow()
        }
    });
    let mut b = reqwest::Client::builder()
        .connect_timeout(opts.stall)
        .redirect(policy)
        .user_agent(concat!("faustian-update/", env!("CARGO_PKG_VERSION")));
    if let Some(p) = &opts.proxy {
        b = b.proxy(reqwest::Proxy::all(p).map_err(|e| UpdateError::Other(format!("proxy: {e}")))?);
    } else {
        b = b.no_proxy();
    }
    b.build()
        .map_err(|e| UpdateError::Other(format!("http client: {e}")))
}

fn root_cause(e: &dyn std::error::Error) -> String {
    let mut cur = e;
    while let Some(next) = cur.source() {
        cur = next;
    }
    cur.to_string()
}

/// `bytes 100-199/1000` → (100, 1000).
fn parse_content_range(v: &str) -> Option<(u64, u64)> {
    let rest = v.strip_prefix("bytes ")?;
    let (range, total) = rest.split_once('/')?;
    let (start, _) = range.split_once('-')?;
    Some((start.trim().parse().ok()?, total.trim().parse().ok()?))
}

/// Rate over the last few seconds, so one burst or one pause does not swing the ETA.
struct RateWindow {
    samples: VecDeque<(Instant, u64)>,
}

impl RateWindow {
    const SPAN: Duration = Duration::from_secs(3);

    fn rate(&mut self, now: Instant, received: u64) -> u64 {
        self.samples.push_back((now, received));
        while self.samples.len() > 2 && now.duration_since(self.samples[0].0) > Self::SPAN {
            self.samples.pop_front();
        }
        let (t0, b0) = self.samples[0];
        let dt = now.duration_since(t0).as_secs_f64();
        if dt < 0.05 {
            0
        } else {
            ((received - b0) as f64 / dt) as u64
        }
    }
}

fn open_part(
    job: &Job,
    opts: &Options,
    chunks: usize,
) -> Result<(File, Vec<u64>, Option<String>), UpdateError> {
    let dest = job.dest();
    let part = part_path(&dest);
    let prior = fs::read(journal_path(&dest))
        .ok()
        .and_then(|b| serde_json::from_slice::<Journal>(&b).ok());
    if let Some(j) = prior {
        let same = j.sha256 == job.sha256
            && j.size == job.size
            && j.chunk == opts.chunk
            && j.have.len() == chunks
            && j.have
                .iter()
                .enumerate()
                .all(|(i, h)| *h <= opts.chunk.min(job.size - i as u64 * opts.chunk));
        let len_ok = fs::symlink_metadata(&part)
            .map(|m| m.is_file() && m.len() == job.size)
            .unwrap_or(false);
        // A journal without an ETag cannot be tied to the server's copy, so it is not reused.
        if same && len_ok && j.etag.is_some() {
            let file = open_nofollow(&part, false)?;
            return Ok((file, j.have, j.etag));
        }
    }
    // A fresh start: the disk check first.
    let free = fs4::available_space(&job.dir)?;
    let need = (job.size as f64 * opts.min_free_factor).ceil() as u64;
    if free < need {
        return Err(UpdateError::NoSpace { need, free });
    }
    let _ = fs::remove_file(journal_path(&dest));
    let file = open_nofollow(&part, true)?;
    file.set_len(job.size)?;
    Ok((file, vec![0; chunks], None))
}

fn sha256_of(file: &mut File, hashed: &AtomicU64) -> std::io::Result<String> {
    file.seek(SeekFrom::Start(0))?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
        hashed.fetch_add(n as u64, Relaxed);
    }
    Ok(hex::encode(h.finalize()))
}

fn check_job(job: &Job, opts: &Options) -> Result<(), UpdateError> {
    if job.size == 0 {
        return Err(UpdateError::BadFeed("the feed gives a zero size".into()));
    }
    if !crate::feed::is_sha256_hex(&job.sha256) {
        return Err(UpdateError::BadFeed(
            "the feed gives no valid sha256".into(),
        ));
    }
    staging::check_name(&job.name)?;
    staging::SafeTree::new(&job.dir)?;
    opts.urls.check(&job.url)?;
    for m in &job.mirrors {
        opts.urls.check(m)?;
    }
    Ok(())
}

async fn download(
    job: Job,
    opts: Options,
    events: UnboundedSender<Event>,
    progress: watch::Sender<Progress>,
    ctl: Arc<Control>,
) -> Result<PathBuf, UpdateError> {
    let fail = |e: UpdateError, progress: &watch::Sender<Progress>| {
        progress.send_modify(|p| p.phase = Phase::Failed);
        e
    };
    if let Err(e) = check_job(&job, &opts) {
        return Err(fail(e, &progress));
    }
    let client = match http_client(&opts) {
        Ok(c) => c,
        Err(e) => return Err(fail(e, &progress)),
    };
    let chunks = job.size.div_ceil(opts.chunk) as usize;
    let (file, have, etag) = match open_part(&job, &opts, chunks) {
        Ok(x) => x,
        Err(e) => return Err(fail(e, &progress)),
    };
    let resumed: u64 = have.iter().sum();
    let sh = Arc::new(Shared {
        client,
        url: Mutex::new(job.url.clone()),
        file: Mutex::new(Some(file)),
        etag: Mutex::new(etag),
        queue: Mutex::new((0..chunks).collect()),
        done: AtomicU64::new(resumed),
        received: AtomicU64::new(0),
        retries: AtomicU32::new(0),
        hashed: AtomicU64::new(0),
        verifying: AtomicBool::new(false),
        mirror: AtomicUsize::new(0),
        journal_closed: Mutex::new(false),
        have: Mutex::new(have),
        events,
        ctl,
        job,
        opts,
    });
    sh.emit(Event::Start {
        resumed,
        total: sh.job.size,
        chunks,
    });

    // Progress at once, then on every tick; the metered gate is checked on the same tick.
    let progress = Arc::new(progress);
    let ticker = {
        let sh = sh.clone();
        let progress = progress.clone();
        tokio::spawn(async move {
            let mut win = RateWindow {
                samples: VecDeque::new(),
            };
            let mut asked = false;
            let mut iv = tokio::time::interval(sh.opts.tick);
            iv.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            loop {
                iv.tick().await;
                let left = sh.job.size.saturating_sub(sh.done.load(Relaxed));
                let verifying = sh.verifying.load(Relaxed);
                if !verifying {
                    let metered = sh.opts.network.cost() == Cost::Metered
                        && left > sh.opts.metered_threshold
                        && !sh.ctl.metered_ok.load(Relaxed);
                    sh.ctl.set_waiting(metered);
                    if metered && !asked && sh.opts.metered == Metered::Ask {
                        asked = true;
                        sh.emit(Event::AskMetered { left });
                    }
                }
                let state = *sh.ctl.state.borrow();
                let received = sh.received.load(Relaxed);
                let mut rate = win.rate(Instant::now(), received);
                let phase = match state {
                    _ if verifying => Phase::Verifying,
                    Run::Paused => Phase::Paused,
                    Run::Waiting => Phase::Waiting,
                    _ => Phase::Downloading,
                };
                if matches!(phase, Phase::Paused | Phase::Waiting) {
                    rate = 0;
                }
                let done = if verifying {
                    sh.hashed.load(Relaxed)
                } else {
                    sh.done.load(Relaxed)
                };
                let p = Progress {
                    phase,
                    done,
                    total: sh.job.size,
                    rate_bps: rate,
                    eta_s: (phase == Phase::Downloading && rate > 0).then(|| left / rate),
                    retries: sh.retries.load(Relaxed),
                    source: sh.job.source.clone(),
                    received,
                };
                sh.emit(Event::Progress(p.clone()));
                let _ = progress.send_replace(p);
            }
        })
    };
    let saver = {
        let sh = sh.clone();
        tokio::spawn(async move {
            let mut iv = tokio::time::interval(sh.opts.journal_every);
            loop {
                iv.tick().await;
                let sh2 = sh.clone();
                let _ = tokio::task::spawn_blocking(move || sh2.save_journal()).await;
            }
        })
    };
    // Abort the helpers even if this task itself is aborted (a quit).
    struct Guard(Vec<tokio::task::AbortHandle>);
    impl Drop for Guard {
        fn drop(&mut self) {
            for h in &self.0 {
                h.abort();
            }
        }
    }
    let guard = Guard(vec![ticker.abort_handle(), saver.abort_handle()]);

    let result = run(&sh).await;
    saver.abort();
    let _ = saver.await;
    let result = match result {
        Ok(()) => {
            sh.close_journal();
            verify(&sh).await
        }
        Err(UpdateError::Cancelled) => {
            sh.close_journal();
            drop(sh.file.lock().unwrap().take());
            let dest = sh.job.dest();
            let _ = fs::remove_file(part_path(&dest));
            let _ = fs::remove_file(journal_path(&dest));
            Err(UpdateError::Cancelled)
        }
        Err(e) => {
            let _ = sh.save_journal(); // keep what arrived for the next run
            sh.close_journal();
            Err(e)
        }
    };
    drop(guard);
    let _ = ticker.await;
    let p = Progress {
        phase: if result.is_ok() {
            Phase::Staged
        } else {
            Phase::Failed
        },
        done: sh.done.load(Relaxed),
        total: sh.job.size,
        rate_bps: 0,
        eta_s: None,
        retries: sh.retries.load(Relaxed),
        source: sh.job.source.clone(),
        received: sh.received.load(Relaxed),
    };
    sh.emit(Event::Progress(p.clone()));
    let _ = progress.send_replace(p);
    result
}

async fn run(sh: &Arc<Shared>) -> Result<(), UpdateError> {
    let mut restarts = 0;
    loop {
        let mut set = tokio::task::JoinSet::new();
        for _ in 0..sh.opts.concurrency.max(1) {
            let sh = sh.clone();
            set.spawn(async move { sh.worker().await });
        }
        let mut next = Outcome::Done;
        while let Some(joined) = set.join_next().await {
            match joined.map_err(|e| UpdateError::Other(format!("worker: {e}")))? {
                Ok(Outcome::Done) => {}
                Ok(other) => {
                    set.abort_all();
                    next = other;
                    break;
                }
                Err(e) => {
                    set.abort_all();
                    return Err(e);
                }
            }
        }
        while set.join_next().await.is_some() {}
        match next {
            Outcome::Done => return Ok(()),
            Outcome::Restart if restarts < 2 => {
                restarts += 1;
                sh.emit(Event::Restart {
                    reason: "etag changed".into(),
                });
                sh.reset();
            }
            Outcome::Restart => return Err(UpdateError::Http("the asset keeps changing".into())),
            Outcome::SingleStream => {
                sh.emit(Event::SingleStream);
                sh.reset();
                sh.queue.lock().unwrap().clear();
                let _ = fs::remove_file(journal_path(&sh.job.dest()));
                return sh.single_stream().await;
            }
        }
    }
}

async fn verify(sh: &Arc<Shared>) -> Result<PathBuf, UpdateError> {
    sh.verifying.store(true, Relaxed);
    let sh2 = sh.clone();
    let got = tokio::task::spawn_blocking(move || {
        let mut f = sh2
            .file
            .lock()
            .unwrap()
            .take()
            .ok_or_else(|| std::io::Error::other("the partial file is closed"))?;
        f.sync_data()?;
        sha256_of(&mut f, &sh2.hashed)
        // `f` is closed here, before the rename or the removal below.
    })
    .await
    .map_err(|e| UpdateError::Other(format!("hash task: {e}")))??;
    let dest = sh.job.dest();
    let part = part_path(&dest);
    let journal = journal_path(&dest);
    if !got.eq_ignore_ascii_case(&sh.job.sha256) {
        // Nothing says which chunk is bad, so the next run starts clean.
        let _ = fs::remove_file(&part);
        let _ = fs::remove_file(&journal);
        return Err(UpdateError::HashMismatch {
            want: sh.job.sha256.clone(),
            got,
        });
    }
    fs::rename(&part, &dest)?;
    let _ = fs::remove_file(&journal);
    Ok(dest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_range() {
        assert_eq!(
            parse_content_range("bytes 1000-1999/209043592"),
            Some((1000, 209043592))
        );
        assert_eq!(parse_content_range("bytes */10"), None);
        assert_eq!(parse_content_range(""), None);
    }

    #[test]
    fn backoff_doubles_to_the_cap() {
        let opts = Options::default();
        let secs: Vec<u64> = (1..=9).map(|n| backoff(&opts, n).as_secs()).collect();
        assert_eq!(secs, [1, 2, 4, 8, 16, 32, 60, 60, 60]);
    }
}
