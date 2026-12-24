//! The chunked, resumable download.

use std::collections::VecDeque;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use reqwest::StatusCode;
use reqwest::header::{CONTENT_RANGE, ETAG, IF_RANGE, RANGE};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::sync::mpsc::UnboundedSender;
use tokio::time::timeout;

use crate::UpdateError;

pub const CHUNK: u64 = 8 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct Options {
    /// Range chunk size (8 MiB).
    pub chunk: u64,
    /// Chunks in flight (2, so a weak link is not saturated).
    pub concurrency: usize,
    /// No byte for this long → retry the chunk (30 s).
    pub stall: Duration,
    /// Failed attempts in a row, without a single new byte, before giving up on a chunk (10).
    pub max_retries: u32,
    /// Backoff after the n-th failure in a row: `backoff_base * 2^(n-1)`, capped (1, 2, 4 … 60 s).
    pub backoff_base: Duration,
    pub backoff_max: Duration,
    /// Progress period. 200 ms, so that with timer jitter two updates are never more than the
    /// plan's 250 ms apart.
    pub tick: Duration,
    /// Journal period. A killed process loses at most this much of each chunk in flight.
    pub journal_every: Duration,
    /// Optional HTTP proxy (the bench's throttling proxy).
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
            tick: Duration::from_millis(200),
            journal_every: Duration::from_secs(1),
            proxy: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Job {
    pub url: String,
    pub size: u64,
    pub sha256: String,
    /// The finished file. The partial file is `<dest>.part`, the journal `<dest>.part.json`.
    pub dest: PathBuf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Phase {
    Downloading,
    Verifying,
    Staged,
    Failed,
}

#[derive(Debug, Clone, Serialize)]
pub struct Progress {
    pub phase: Phase,
    /// Valid bytes on disk (while verifying: bytes hashed).
    pub done: u64,
    pub total: u64,
    pub rate_bps: u64,
    pub eta_s: Option<u64>,
    pub retries: u32,
    /// Body bytes received by this process, including any that were thrown away.
    pub received: u64,
}

/// What the download reports while it runs. The CLI prints these as JSONL.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "event", rename_all = "kebab-case")]
pub enum Event {
    Progress(Progress),
    /// Start state: `resumed` bytes were already on disk from an earlier run.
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
    /// The ETag changed (the asset was re-uploaded): the file starts again.
    Restart {
        reason: String,
    },
    /// The server ignores `Range`: one stream, still with stall detection.
    SingleStream,
}

#[derive(Debug, Serialize, Deserialize)]
struct Journal {
    url: String,
    etag: Option<String>,
    size: u64,
    chunk: u64,
    /// Valid bytes at the start of each chunk. A full chunk equals its length, so this is the
    /// plan's bitmap plus the offset inside the chunks that were in flight.
    have: Vec<u64>,
}

enum Fail {
    /// Worth another attempt.
    Retry(String),
    /// `200` to a ranged request. `conditional` tells whether `If-Range` was sent.
    RangeIgnored {
        conditional: bool,
    },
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
    file: Mutex<File>,
    have: Mutex<Vec<u64>>,
    etag: Mutex<Option<String>>,
    queue: Mutex<VecDeque<usize>>,
    done: AtomicU64,
    received: AtomicU64,
    retries: AtomicU32,
    hashed: AtomicU64,
    verifying: AtomicBool,
    events: UnboundedSender<Event>,
}

fn part_path(dest: &Path) -> PathBuf {
    let mut s = dest.as_os_str().to_owned();
    s.push(".part");
    PathBuf::from(s)
}

fn journal_path(dest: &Path) -> PathBuf {
    let mut s = dest.as_os_str().to_owned();
    s.push(".part.json");
    PathBuf::from(s)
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

    fn write_at(&self, off: u64, data: &[u8]) -> std::io::Result<()> {
        let mut f = self.file.lock().unwrap();
        f.seek(SeekFrom::Start(off))?;
        f.write_all(data)
    }

    /// Data first, journal second: every byte the journal claims is already on disk.
    fn save_journal(&self) -> std::io::Result<()> {
        let have = self.have.lock().unwrap().clone();
        let etag = self.etag.lock().unwrap().clone();
        self.file.lock().unwrap().sync_data()?;
        let j = Journal {
            url: self.job.url.clone(),
            etag,
            size: self.job.size,
            chunk: self.opts.chunk,
            have,
        };
        let path = journal_path(&self.job.dest);
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, serde_json::to_vec(&j)?)?;
        fs::rename(tmp, path)
    }

    fn reset(&self) {
        let n = self.chunks();
        *self.have.lock().unwrap() = vec![0; n];
        *self.etag.lock().unwrap() = None;
        *self.queue.lock().unwrap() = (0..n).collect();
        self.done.store(0, Relaxed);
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
            .get(&self.job.url)
            .header(RANGE, format!("bytes={off}-{}", end - 1));
        if let Some(e) = &etag {
            req = req.header(IF_RANGE, e);
        }
        let mut resp = match timeout(self.opts.stall, req.send()).await {
            Err(_) => return Err(Fail::Retry("stall: no response".into())),
            Ok(Err(e)) => return Err(Fail::Retry(format!("connect: {}", root_cause(&e)))),
            Ok(Ok(r)) => r,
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
            let bytes = match timeout(self.opts.stall, resp.chunk()).await {
                Err(_) => {
                    return Err(Fail::Retry(format!(
                        "stall: no byte for {} s",
                        self.opts.stall.as_secs_f32()
                    )));
                }
                Ok(Err(e)) => return Err(Fail::Retry(format!("read: {}", root_cause(&e)))),
                Ok(Ok(None)) => break,
                Ok(Ok(Some(b))) => b,
            };
            let n = bytes.len() as u64;
            self.received.fetch_add(n, Relaxed);
            if off + n > end {
                return Err(Fail::Fatal(UpdateError::Http("server sent more than the range".into())));
            }
            self.write_at(off, &bytes).map_err(|e| Fail::Fatal(e.into()))?;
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
                let before = self.have.lock().unwrap()[idx];
                match self.attempt(idx).await {
                    Ok(()) => break,
                    Err(Fail::Fatal(e)) => return Err(e),
                    Err(Fail::RangeIgnored { conditional: true }) => return Ok(Outcome::Restart),
                    Err(Fail::RangeIgnored { conditional: false }) => return Ok(Outcome::SingleStream),
                    Err(Fail::Retry(reason)) => {
                        if self.have.lock().unwrap()[idx] > before {
                            fails = 0; // the attempt moved forward, so it was not a dead link
                        }
                        fails += 1;
                        self.retries.fetch_add(1, Relaxed);
                        if fails > self.opts.max_retries {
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
                        tokio::time::sleep(backoff).await;
                    }
                }
            }
        }
    }

    /// The fallback for a server or proxy that ignores `Range`: one stream from byte 0.
    async fn single_stream(&self) -> Result<(), UpdateError> {
        let mut fails = 0u32;
        loop {
            self.done.store(0, Relaxed);
            let reason = match self.single_attempt().await {
                Ok(()) => return Ok(()),
                Err(Fail::Fatal(e)) => return Err(e),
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
        let mut resp = match timeout(self.opts.stall, self.client.get(&self.job.url).send()).await {
            Err(_) => return Err(Fail::Retry("stall: no response".into())),
            Ok(Err(e)) => return Err(Fail::Retry(format!("connect: {}", root_cause(&e)))),
            Ok(Ok(r)) => r,
        };
        if resp.status() != StatusCode::OK {
            return Err(Fail::Fatal(UpdateError::Http(format!("status {}", resp.status()))));
        }
        let mut off = 0u64;
        loop {
            let bytes = match timeout(self.opts.stall, resp.chunk()).await {
                Err(_) => return Err(Fail::Retry("stall: no byte".into())),
                Ok(Err(e)) => return Err(Fail::Retry(format!("read: {}", root_cause(&e)))),
                Ok(Ok(None)) => break,
                Ok(Ok(Some(b))) => b,
            };
            let n = bytes.len() as u64;
            self.received.fetch_add(n, Relaxed);
            if off + n > self.job.size {
                return Err(Fail::Fatal(UpdateError::SizeMismatch {
                    want: self.job.size,
                    got: off + n,
                }));
            }
            self.write_at(off, &bytes).map_err(|e| Fail::Fatal(e.into()))?;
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
/// replacement, `aws-lc-rs`, brings the OpenSSL licence, which is not on the allow-list
/// (`deny.toml`), so the spike stays on `ring` and the report lists this as an open decision.
#[allow(deprecated)]
pub fn init_tls() {
    let _ = rustls::crypto::ring::default_provider().install_default();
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

fn open_part(job: &Job, opts: &Options, chunks: usize) -> std::io::Result<(File, Vec<u64>, Option<String>)> {
    let part = part_path(&job.dest);
    let prior = fs::read(journal_path(&job.dest))
        .ok()
        .and_then(|b| serde_json::from_slice::<Journal>(&b).ok());
    if let Some(j) = prior {
        let same = j.url == job.url && j.size == job.size && j.chunk == opts.chunk && j.have.len() == chunks;
        let len_ok = fs::metadata(&part).map(|m| m.len() == job.size).unwrap_or(false);
        // A journal without an ETag cannot be tied to the server's copy, so it is not reused.
        if same && len_ok && j.etag.is_some() {
            let file = OpenOptions::new().read(true).write(true).open(&part)?;
            return Ok((file, j.have, j.etag));
        }
    }
    if let Some(dir) = job.dest.parent() {
        fs::create_dir_all(dir)?;
    }
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(true)
        .open(&part)?;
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

/// Download `job.url` into `job.dest`, resuming from an earlier run's journal if there is one.
///
/// Events go to `events`; a `Progress` is sent at once and then every `opts.tick`, whether or not
/// bytes arrived, so the UI can always show a live line.
pub async fn download(job: Job, opts: Options, events: UnboundedSender<Event>) -> Result<PathBuf, UpdateError> {
    if job.size == 0 {
        return Err(UpdateError::Other("the feed gives a zero size".into()));
    }
    init_tls();
    let mut builder = reqwest::Client::builder().connect_timeout(opts.stall);
    if let Some(p) = &opts.proxy {
        builder = builder.proxy(reqwest::Proxy::all(p).map_err(|e| UpdateError::Other(format!("proxy: {e}")))?);
    }
    let client = builder
        .build()
        .map_err(|e| UpdateError::Other(format!("http client: {e}")))?;

    let chunks = job.size.div_ceil(opts.chunk) as usize;
    let (file, have, etag) = open_part(&job, &opts, chunks)?;
    let resumed: u64 = have.iter().sum();
    let sh = Arc::new(Shared {
        client,
        file: Mutex::new(file),
        etag: Mutex::new(etag),
        queue: Mutex::new((0..chunks).collect()),
        done: AtomicU64::new(resumed),
        received: AtomicU64::new(0),
        retries: AtomicU32::new(0),
        hashed: AtomicU64::new(0),
        verifying: AtomicBool::new(false),
        have: Mutex::new(have),
        events,
        job,
        opts,
    });
    sh.emit(Event::Start {
        resumed,
        total: sh.job.size,
        chunks,
    });

    // Progress: at once, then on every tick.
    let ticker = {
        let sh = sh.clone();
        tokio::spawn(async move {
            let mut win = RateWindow {
                samples: VecDeque::new(),
            };
            let mut iv = tokio::time::interval(sh.opts.tick);
            iv.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            loop {
                iv.tick().await;
                let verifying = sh.verifying.load(Relaxed);
                let received = sh.received.load(Relaxed);
                let rate = win.rate(Instant::now(), received);
                let done = if verifying {
                    sh.hashed.load(Relaxed)
                } else {
                    sh.done.load(Relaxed)
                };
                let left = sh.job.size.saturating_sub(sh.done.load(Relaxed));
                sh.emit(Event::Progress(Progress {
                    phase: if verifying {
                        Phase::Verifying
                    } else {
                        Phase::Downloading
                    },
                    done,
                    total: sh.job.size,
                    rate_bps: rate,
                    eta_s: (!verifying && rate > 0).then(|| left / rate),
                    retries: sh.retries.load(Relaxed),
                    received,
                }));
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

    let result = run(&sh).await;
    saver.abort();
    let _ = saver.await;
    let result = match result {
        Ok(()) => verify(&sh).await,
        Err(e) => {
            let _ = sh.save_journal(); // keep what arrived for the next run
            Err(e)
        }
    };
    ticker.abort();
    let _ = ticker.await;
    let final_phase = if result.is_ok() { Phase::Staged } else { Phase::Failed };
    sh.emit(Event::Progress(Progress {
        phase: final_phase,
        done: sh.done.load(Relaxed),
        total: sh.job.size,
        rate_bps: 0,
        eta_s: None,
        retries: sh.retries.load(Relaxed),
        received: sh.received.load(Relaxed),
    }));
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
                let _ = fs::remove_file(journal_path(&sh.job.dest));
                return sh.single_stream().await;
            }
        }
    }
}

async fn verify(sh: &Arc<Shared>) -> Result<PathBuf, UpdateError> {
    sh.verifying.store(true, Relaxed);
    let sh2 = sh.clone();
    let got = tokio::task::spawn_blocking(move || {
        let mut f = sh2.file.lock().unwrap();
        f.sync_data()?;
        sha256_of(&mut f, &sh2.hashed)
    })
    .await
    .map_err(|e| UpdateError::Other(format!("hash task: {e}")))??;
    let part = part_path(&sh.job.dest);
    let journal = journal_path(&sh.job.dest);
    if !got.eq_ignore_ascii_case(&sh.job.sha256) {
        // Nothing says which chunk is bad, so the next run starts clean.
        let _ = fs::remove_file(&part);
        let _ = fs::remove_file(&journal);
        return Err(UpdateError::HashMismatch {
            want: sh.job.sha256.clone(),
            got,
        });
    }
    fs::rename(&part, &sh.job.dest)?;
    let _ = fs::remove_file(&journal);
    Ok(sh.job.dest.clone())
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
