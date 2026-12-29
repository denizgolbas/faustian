//! REL-0.6 spike: crash capture (plan/08-platforms-release-deep.md §3.10).
//!
//! - Native crashes (segfault, abort, illegal instruction) → an **out-of-process minidump**. The
//!   app starts itself again as `<exe> --crash-handler <socket> <dir>`; that second process runs
//!   a `minidumper` server and writes the dump when the app asks for one from its signal or
//!   exception handler (`crash-handler`).
//! - Panics → a `report.json` written by the panic hook, in process.
//! - Hangs → a watchdog thread notices that the main thread has not reported for 2 s and asks
//!   the same server for a dump of all threads.
//!
//! Every report is scrubbed before it reaches the disk (`scrub`). Sending one is a separate,
//! explicit step (`envelope`): the app asks first, per report.

pub mod envelope;
pub mod scrub;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::scrub::Scrubber;

/// Message kinds sent from the app to the handler process.
const MSG_META: u32 = 1;
const MSG_HANG: u32 = 2;

/// The main thread counts as hung after this long without a `beat` (plan: > 2 s, 09 B17).
pub const HANG_AFTER: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    Panic,
    Native,
    Hang,
}

/// What the app tells the handler about itself, once, at start.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Meta {
    pub version: String,
    /// Addresses of marker functions, so a test can find them in a stack without symbols.
    #[serde(default)]
    pub probes: std::collections::BTreeMap<String, u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Report {
    pub id: String,
    pub kind: Kind,
    pub version: String,
    pub os: String,
    pub arch: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub backtrace: Vec<String>,
    /// File name of the minidump beside this report, if there is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub minidump: Option<String>,
    /// Home-path occurrences overwritten inside the minidump.
    #[serde(default)]
    pub minidump_scrubbed: usize,
    #[serde(default)]
    pub probes: std::collections::BTreeMap<String, u64>,
}

/// A sortable id: milliseconds since the epoch plus the process id. (The plan names ULIDs.)
fn new_id() -> String {
    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    format!("{ms:013}-{:x}", std::process::id())
}

fn write_report(dir: &Path, report: &Report, scrubber: &Scrubber) -> std::io::Result<PathBuf> {
    let folder = dir.join(&report.id);
    std::fs::create_dir_all(&folder)?;
    // Scrub the serialized text as a whole, so no field is forgotten.
    let json = serde_json::to_string_pretty(report).map_err(std::io::Error::other)?;
    let path = folder.join("report.json");
    std::fs::write(&path, scrubber.text(&json))?;
    Ok(path)
}

// ---------------------------------------------------------------- the handler process

struct Handler {
    dir: PathBuf,
    id: String,
    meta: std::sync::Mutex<Meta>,
    hang: AtomicBool,
    scrubber: Scrubber,
}

impl minidumper::ServerHandler for Handler {
    fn create_minidump_file(&self) -> Result<(std::fs::File, PathBuf), std::io::Error> {
        let folder = self.dir.join(&self.id);
        std::fs::create_dir_all(&folder)?;
        let path = folder.join("minidump.dmp");
        Ok((std::fs::File::create(&path)?, path))
    }

    fn on_minidump_created(
        &self,
        result: Result<minidumper::MinidumpBinary, minidumper::Error>,
    ) -> minidumper::LoopAction {
        let meta = self.meta.lock().unwrap().clone();
        let mut report = Report {
            id: self.id.clone(),
            kind: if self.hang.load(Relaxed) {
                Kind::Hang
            } else {
                Kind::Native
            },
            version: meta.version,
            os: std::env::consts::OS.into(),
            arch: std::env::consts::ARCH.into(),
            thread: None,
            message: None,
            backtrace: Vec::new(),
            minidump: None,
            minidump_scrubbed: 0,
            probes: meta.probes,
        };
        match result {
            Ok(bin) => {
                drop(bin.file);
                // The dump names every module by its full path and holds stack memory. Overwrite
                // the home path in place (same length), then the file is safe to keep.
                match std::fs::read(&bin.path) {
                    Ok(mut bytes) => {
                        report.minidump_scrubbed = self.scrubber.binary(&mut bytes);
                        if report.minidump_scrubbed == 0 || std::fs::write(&bin.path, &bytes).is_ok() {
                            report.minidump = Some("minidump.dmp".into());
                        }
                    }
                    Err(e) => report.message = Some(format!("minidump unreadable: {e}")),
                }
            }
            Err(e) => report.message = Some(format!("minidump failed: {e}")),
        }
        let _ = write_report(&self.dir, &report, &self.scrubber);
        minidumper::LoopAction::Exit
    }

    fn on_message(&self, kind: u32, buffer: Vec<u8>) {
        match kind {
            MSG_META => {
                if let Ok(m) = serde_json::from_slice(&buffer) {
                    *self.meta.lock().unwrap() = m;
                }
            }
            MSG_HANG => self.hang.store(true, Relaxed),
            _ => {}
        }
    }

    fn on_client_disconnected(&self, num_clients: usize) -> minidumper::LoopAction {
        // The app went away without a crash: nothing left to watch.
        if num_clients == 0 {
            minidumper::LoopAction::Exit
        } else {
            minidumper::LoopAction::Continue
        }
    }
}

/// The body of `<exe> --crash-handler <socket> <dir>`. Returns when the app is gone. The app
/// builds `scrubber` the same way in both processes (`Scrubber::from_env` plus its accounts).
pub fn run_handler(socket: &str, dir: &Path, scrubber: Scrubber) -> Result<()> {
    let mut server = minidumper::Server::with_name(minidumper::SocketName::path(socket))
        .map_err(|e| anyhow::anyhow!("crash handler socket: {e}"))?;
    let handler = Handler {
        dir: dir.to_path_buf(),
        id: new_id(),
        meta: Default::default(),
        hang: AtomicBool::new(false),
        scrubber,
    };
    let shutdown = AtomicBool::new(false);
    server
        .run(Box::new(handler), &shutdown, Some(Duration::from_secs(30)))
        .map_err(|e| anyhow::anyhow!("crash handler loop: {e}"))
}

// ---------------------------------------------------------------- the app side

/// Keeps crash capture alive. Drop it only at exit.
pub struct Capture {
    handler: crash_handler::CrashHandler,
    client: Arc<minidumper::Client>,
    beat: Arc<AtomicU64>,
    started: Instant,
    _server: std::process::Child,
}

fn socket_name() -> String {
    let name = format!("wbs-crash-{}", std::process::id());
    if cfg!(target_os = "macos") {
        name // a Mach service name, not a file
    } else {
        std::env::temp_dir()
            .join(format!("{name}.sock"))
            .to_string_lossy()
            .into_owned()
    }
}

/// Start the handler process, connect to it and hook panics and native crashes. `scrubber` is
/// what the panic hook uses; the handler process builds its own (`run_handler`).
pub fn install(dir: &Path, meta: Meta, scrubber: Scrubber) -> Result<Capture> {
    std::fs::create_dir_all(dir)?;
    let socket = socket_name();
    let exe = std::env::current_exe().context("current exe")?;
    let server = std::process::Command::new(exe)
        .arg("--crash-handler")
        .arg(&socket)
        .arg(dir)
        .stdin(std::process::Stdio::null())
        .spawn()
        .context("start the crash handler process")?;

    let deadline = Instant::now() + Duration::from_secs(10);
    let client = loop {
        match minidumper::Client::with_name(minidumper::SocketName::path(&socket)) {
            Ok(c) => break c,
            Err(e) if Instant::now() > deadline => anyhow::bail!("crash handler did not come up: {e}"),
            Err(_) => std::thread::sleep(Duration::from_millis(20)),
        }
    };
    client
        .send_message(MSG_META, serde_json::to_vec(&meta)?)
        .map_err(|e| anyhow::anyhow!("meta: {e}"))?;
    // On macOS messages and crash events travel on different channels. The ping returns only
    // after the handler has read the message above, so an early crash cannot overtake it.
    client.ping().map_err(|e| anyhow::anyhow!("crash handler ping: {e}"))?;
    let client = Arc::new(client);

    let in_handler = client.clone();
    // SAFETY: the closure runs inside a signal or exception handler. It only asks the other
    // process for a dump over the already-open channel; it does not allocate or take locks that
    // the crashed thread could hold.
    let handler = crash_handler::CrashHandler::attach(unsafe {
        crash_handler::make_crash_event(move |ctx: &crash_handler::CrashContext| {
            crash_handler::CrashEventResult::Handled(in_handler.request_dump(ctx).is_ok())
        })
    })
    .map_err(|e| anyhow::anyhow!("attach crash handler: {e}"))?;
    // Linux (Yama): let exactly the handler process read this one.
    #[cfg(any(target_os = "linux", target_os = "android"))]
    handler.set_ptracer(Some(server.id()));

    install_panic_hook(dir.to_path_buf(), meta, scrubber);
    Ok(Capture {
        handler,
        client,
        beat: Arc::new(AtomicU64::new(0)),
        started: Instant::now(),
        _server: server,
    })
}

fn install_panic_hook(dir: PathBuf, meta: Meta, scrubber: Scrubber) {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let payload = info.payload();
        let text = payload
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| payload.downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "panic".into());
        let at = info
            .location()
            .map(|l| format!(" at {}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_default();
        let trace = std::backtrace::Backtrace::force_capture().to_string();
        let report = Report {
            id: new_id(),
            kind: Kind::Panic,
            version: meta.version.clone(),
            os: std::env::consts::OS.into(),
            arch: std::env::consts::ARCH.into(),
            thread: std::thread::current().name().map(str::to_owned),
            message: Some(format!("{text}{at}")),
            backtrace: trace.lines().map(|l| l.trim().to_string()).collect(),
            minidump: None,
            minidump_scrubbed: 0,
            probes: meta.probes.clone(),
        };
        let _ = write_report(&dir, &report, &scrubber);
        previous(info);
    }));
}

impl Capture {
    /// The main thread calls this from its loop to say it is alive.
    pub fn beat(&self) {
        self.beat.store(self.started.elapsed().as_millis() as u64 + 1, Relaxed);
    }

    /// Start the watchdog. If `beat` stops for `HANG_AFTER`, the handler process writes a dump
    /// of every thread and the app exits with code 3.
    pub fn watch_hangs(self: &Arc<Self>) {
        self.beat();
        let me = self.clone();
        std::thread::Builder::new()
            .name("hang-watchdog".into())
            .spawn(move || {
                loop {
                    std::thread::sleep(Duration::from_millis(250));
                    let now = me.started.elapsed().as_millis() as u64 + 1;
                    if now.saturating_sub(me.beat.load(Relaxed)) > HANG_AFTER.as_millis() as u64 {
                        let _ = me.client.send_message(MSG_HANG, b"hang");
                        let _ = me.client.ping();
                        me.dump_now();
                        std::process::exit(3);
                    }
                }
            })
            .expect("spawn the watchdog");
    }

    /// Ask for a dump of this process as it is, without a real crash.
    fn dump_now(&self) {
        #[cfg(any(target_os = "linux", target_os = "android"))]
        {
            const SIGALRM: u32 = 14;
            let _ = self.handler.simulate_signal(SIGALRM);
        }
        #[cfg(not(any(target_os = "linux", target_os = "android")))]
        {
            let _ = self.handler.simulate_exception(None);
        }
    }
}
