//! The bench scenarios of plan/09 §4. Each returns a [`BenchResult`]; the same names and metric
//! ids are used by the v2 CDP driver (bench/v2/bench.mjs).

use crate::result::{BenchResult, Metric};
use crate::sample;
use crate::stub::StubAgent;
use crate::target::{Headless, Target};
use crate::viewer::{self, Viewer};
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Scenarios this build can run.
pub const READY: &[&str] = &[
    "start-cold",
    "type-200",
    "scroll-100k",
    "open-1gb",
    "chats-5",
    "idle-cpu",
];
/// Run only by name, never by `all`: they show a window, so they run only on a GitHub-hosted
/// runner (their probe refuses elsewhere).
pub const WINDOWED: &[&str] = &["type-present"];
/// Named in plan/09 §4 but waiting for the product window (GPUI) or the hub.
pub const LATER: &[&str] = &[
    "start-restore",
    "first-launch",
    "scroll-chat-5000",
    "open-50mb",
];

#[derive(Debug, Clone)]
pub struct Opts {
    /// Runs for repeated scenarios (start-cold); 0 = the scenario's default.
    pub runs: usize,
    /// Short pauses and windows, for CI smoke and tests.
    pub quick: bool,
    /// Where generated inputs (the 1 GB log) are kept between runs.
    pub data_dir: PathBuf,
    /// Size of the big log, bytes.
    pub big_log_bytes: u64,
}

impl Default for Opts {
    fn default() -> Self {
        Opts {
            runs: 0,
            quick: false,
            data_dir: std::env::temp_dir().join("faustian-bench"),
            big_log_bytes: 1 << 30,
        }
    }
}

pub fn run(name: &str, o: &Opts) -> Result<BenchResult, String> {
    let r = match name {
        "start-cold" => start_cold(o),
        "type-200" => type_200(o),
        "scroll-100k" => scroll_100k(o),
        "open-1gb" => open_1gb(o),
        "chats-5" => chats(o, false),
        "idle-cpu" => chats(o, true),
        "type-present" => type_present(o),
        n if LATER.contains(&n) => {
            return Err(format!(
                "{n}: needs the product window; not in this build yet"
            ));
        }
        n => {
            return Err(format!(
                "unknown scenario {n}; known: {}, {}",
                READY.join(", "),
                WINDOWED.join(", ")
            ));
        }
    };
    r.map_err(|e| format!("{name}: {e}"))
}

/// ED-S4-13 (j42x8a): a GPUI window's key → presented time from OS timestamps, taken by the
/// `fa-type-probe` binary next to this one (crates/s4-type-probe). The probe shows a window, so it
/// runs only on a GitHub-hosted runner and refuses (exit 4) anywhere else.
fn type_present(o: &Opts) -> std::io::Result<BenchResult> {
    let probe = std::env::current_exe()?.with_file_name(if cfg!(windows) {
        "fa-type-probe.exe"
    } else {
        "fa-type-probe"
    });
    let out = std::env::temp_dir().join(format!("fa-type-present-{}.json", std::process::id()));
    let mut c = Command::new(&probe);
    c.arg("--out").arg(&out);
    if o.quick {
        c.arg("--quick");
    }
    let status = c
        .status()
        .map_err(|e| std::io::Error::other(format!("{}: {e}", probe.display())))?;
    if !status.success() {
        return Err(std::io::Error::other(format!(
            "fa-type-probe exited {status}"
        )));
    }
    let text = std::fs::read_to_string(&out)?;
    let _ = std::fs::remove_file(&out);
    serde_json::from_str(&text).map_err(std::io::Error::other)
}

fn mb(bytes: u64) -> f64 {
    bytes as f64 / (1 << 20) as f64
}

/// Marks a result as the stand-in's: its UI and memory numbers are kept but checked against no gate.
fn note_headless(r: &mut BenchResult) {
    for m in &mut r.metrics {
        m.pass = None;
    }
    r.notes.push(
        "headless stand-in: no window, monotonic clock instead of OS input/present timestamps; \
         UI timings are the CPU floor, not B-budget measurements, so no gate is checked"
            .into(),
    );
}

/// Spawn → "ready" from a child that loads a saved layout, as the app will before its first frame.
fn start_cold(o: &Opts) -> std::io::Result<BenchResult> {
    let mut r = BenchResult::new("start-cold", "v3-headless");
    let runs = if o.runs > 0 {
        o.runs
    } else if o.quick {
        3
    } else {
        10
    };
    std::fs::create_dir_all(&o.data_dir)?;
    let layout = o.data_dir.join("layout.json");
    let tabs: Vec<_> = (0..12)
        .map(|i| serde_json::json!({ "path": format!("src/file{i}.rs"), "top": i * 40 }))
        .collect();
    std::fs::write(
        &layout,
        serde_json::json!({ "chats": 6, "tabs": tabs, "visible": "src/file0.rs" }).to_string(),
    )?;
    let exe = std::env::current_exe()?;
    let (mut times, mut mem) = (Vec::new(), 0.0);
    for i in 0..runs {
        let t0 = Instant::now();
        let mut child = Command::new(&exe)
            .args(["--bench-child", "start"])
            .arg(&layout)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let mut line = String::new();
        BufReader::new(child.stdout.take().expect("piped")).read_line(&mut line)?;
        times.push(t0.elapsed().as_secs_f64() * 1e3);
        if i == runs - 1 {
            // Idle memory of a started (headless) app, read from outside after it settles.
            std::thread::sleep(Duration::from_millis(if o.quick { 200 } else { 1000 }));
            mem = mb(sample::usage_sum(&sample::tree(child.id())).mem);
        }
        drop(child.stdin.take());
        child.wait()?;
    }
    r.metrics.push(Metric::new("start_ms", "B1", "ms", times));
    r.metrics.push(Metric::one("idle_mem_mb", "B13", "MB", mem));
    note_headless(&mut r);
    Ok(r)
}

/// What the `--bench-child start` process does: read the saved layout, build the first screen, say ready.
pub fn child_start(layout: &std::path::Path) -> std::io::Result<()> {
    let saved: serde_json::Value = serde_json::from_slice(&std::fs::read(layout)?)?;
    let mut t = Headless::default();
    let text: Vec<String> = (0..200)
        .map(|i| format!("// {} line {i}", saved["visible"].as_str().unwrap_or("")))
        .collect();
    t.open_text(text, 0);
    println!("ready {}", t.frame.len());
    // Stay alive until the parent closes stdin, so it can read our memory.
    let mut s = String::new();
    let _ = std::io::stdin().read_line(&mut s);
    Ok(())
}

fn source_lines(n: usize) -> Vec<String> {
    (0..n)
        .map(|i| match i % 4 {
            0 => format!("export function fn{i}(a: number, b: number): number {{"),
            1 => format!("  const v{i} = a * {i} + b; // keep {i}"),
            2 => format!("  return v{} + {};", i - 1, i % 13),
            _ => "}".into(),
        })
        .collect()
}

fn typing(t: &mut dyn Target, keys: usize, gap: Duration) -> Vec<f64> {
    (0..keys)
        .map(|i| {
            let s = t.key((b'a' + (i % 10) as u8) as char);
            std::thread::sleep(gap);
            s.ms()
        })
        .collect()
}

/// 200 keys at 40 ms in a small file, a 100k-line file and the composer.
fn type_200(o: &Opts) -> std::io::Result<BenchResult> {
    let mut r = BenchResult::new("type-200", "v3-headless");
    let gap = Duration::from_millis(if o.quick { 1 } else { 40 });
    let mut t = Headless::default();
    for (id, budget, lines, cursor) in [
        ("key_to_frame_small_ms", "B4a", source_lines(40), 20),
        ("key_to_frame_100k_ms", "B5a", source_lines(100_000), 50_000),
        ("key_to_frame_composer_ms", "B6", vec![String::new()], 0),
    ] {
        t.open_text(lines, cursor);
        r.metrics
            .push(Metric::new(id, budget, "ms", typing(&mut t, 200, gap)));
    }
    note_headless(&mut r);
    Ok(r)
}

/// 5 s of 120 Hz frames through a 100k-line file.
fn scroll_100k(_o: &Opts) -> std::io::Result<BenchResult> {
    let mut r = BenchResult::new("scroll-100k", "v3-headless");
    let mut t = Headless::default();
    t.open_text(source_lines(100_000), 0);
    let frames: Vec<f64> = (0..600).map(|_| t.scroll_frame(3) as f64 / 1e6).collect();
    let dropped = frames.iter().filter(|&&f| f > 1000.0 / 120.0).count();
    r.metrics
        .push(Metric::new("frame_cpu_ms", "B7", "ms", frames));
    r.metrics.push(Metric::one(
        "dropped_frames",
        "B7",
        "frames",
        dropped as f64,
    ));
    note_headless(&mut r);
    Ok(r)
}

/// Open a 1 GB log read-only: first screen, last screen, whole-file search, memory added.
fn open_1gb(o: &Opts) -> std::io::Result<BenchResult> {
    let mut r = BenchResult::new("open-1gb", "v3-headless");
    let path = o.data_dir.join(format!("log-{}.log", o.big_log_bytes));
    let size = viewer::ensure_log(&path, o.big_log_bytes)?;
    let me = std::process::id();
    let before = sample::usage(me).map(|u| u.mem).unwrap_or(0);
    // B11 is the memory added *while viewing*: a sampler thread keeps the peak, because the
    // viewer's read buffers are freed by the time the scenario ends.
    let peak = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(before));
    let done = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let sampler = {
        let (peak, done) = (peak.clone(), done.clone());
        std::thread::spawn(move || {
            use std::sync::atomic::Ordering::Relaxed;
            while !done.load(Relaxed) {
                if let Some(u) = sample::usage(me) {
                    peak.fetch_max(u.mem, Relaxed);
                }
                std::thread::sleep(Duration::from_millis(2));
            }
        })
    };
    let t0 = Instant::now();
    let v = Viewer::open(&path)?;
    let first = v.first_screen(crate::target::ROWS)?;
    let first_ms = t0.elapsed().as_secs_f64() * 1e3;
    let t1 = Instant::now();
    let last = v.last_screen(crate::target::ROWS)?;
    let jump_ms = t1.elapsed().as_secs_f64() * 1e3;
    let t2 = Instant::now();
    let idx = v.index(1024)?;
    let index_ms = t2.elapsed().as_secs_f64() * 1e3;
    // Warm search: the index pass above has read the file once.
    let t3 = Instant::now();
    let hit = v.search(viewer::NEEDLE.as_bytes())?;
    let search_ms = t3.elapsed().as_secs_f64() * 1e3;
    done.store(true, std::sync::atomic::Ordering::Relaxed);
    let _ = sampler.join();
    let after = peak.load(std::sync::atomic::Ordering::Relaxed);
    if first.is_empty() || last.is_empty() || hit.is_none() {
        return Err(std::io::Error::other("viewer read nothing"));
    }
    r.metrics
        .push(Metric::one("first_screen_ms", "B9", "ms", first_ms));
    r.metrics
        .push(Metric::one("jump_last_ms", "B10", "ms", jump_ms));
    r.metrics
        .push(Metric::one("search_ms", "B10", "ms", search_ms));
    r.metrics.push(Metric::one(
        "mem_added_mb",
        "B11",
        "MB",
        mb(after.saturating_sub(before)),
    ));
    r.metrics
        .push(Metric::one("line_index_ms", "", "ms", index_ms));
    r.metrics.push(Metric::one(
        "line_index_kb",
        "",
        "KB",
        idx.bytes() as f64 / 1024.0,
    ));
    r.notes.push(format!(
        "{} bytes, {} lines; page cache warm (the file was written or read before); viewer core only, no text drawing; \
         mem_added_mb is the peak footprint while viewing (2 ms sampler) minus the footprint before",
        size, idx.lines
    ));
    // No window draws the text, so B9–B11 are not checked against their gates here either.
    note_headless(&mut r);
    Ok(r)
}

/// Five stand-in chats: steady memory (`chats-5`), or idle CPU and wakeups (`idle-cpu`).
fn chats(o: &Opts, idle: bool) -> std::io::Result<BenchResult> {
    let name = if idle { "idle-cpu" } else { "chats-5" };
    let mut r = BenchResult::new(name, "v3-headless");
    let cwd = o.data_dir.join("chats");
    std::fs::create_dir_all(&cwd)?;
    let mut agents = Vec::new();
    for i in 0..5 {
        let mut a = StubAgent::start(&cwd)?;
        a.prompt(&format!(
            "chat {i}\nREPLY: Merhaba, buradayım.\nREPLY: {}",
            "Uzun bir cevap satırı. ".repeat(40)
        ))?;
        agents.push(a);
    }
    let settle = Duration::from_secs(if o.quick { 2 } else { 30 });
    std::thread::sleep(settle);
    let me = std::process::id();
    let agent_pids: Vec<u32> = {
        let procs = sample::all_procs();
        agents
            .iter()
            .flat_map(|a| sample::tree_of(&procs, a.pid()))
            .collect()
    };
    // Editor-owned: everything under the harness except the agents (later: UI, hub, islands, faustian-mcp).
    let editor: Vec<u32> = sample::tree(me)
        .into_iter()
        .filter(|p| !agent_pids.contains(p))
        .collect();
    if idle {
        let window = Duration::from_secs(if o.quick { 3 } else { 10 });
        let (e0, a0, t0) = (
            sample::usage_sum(&editor),
            sample::usage_sum(&agent_pids),
            Instant::now(),
        );
        std::thread::sleep(window);
        let (e1, a1, secs) = (
            sample::usage_sum(&editor),
            sample::usage_sum(&agent_pids),
            t0.elapsed().as_secs_f64(),
        );
        let pct = |a: u64, b: u64| (b.saturating_sub(a)) as f64 / 1e9 / secs * 100.0;
        let rate = |a: u64, b: u64| b.saturating_sub(a) as f64 / secs;
        r.metrics.push(Metric::one(
            "cpu_pct",
            "B16",
            "% of one core",
            pct(e0.cpu_ns, e1.cpu_ns),
        ));
        r.metrics.push(Metric::one(
            "wakeups_per_s",
            "B16",
            "1/s",
            rate(e0.wakeups, e1.wakeups),
        ));
        r.metrics.push(Metric::one(
            "agents_cpu_pct",
            "",
            "% of one core",
            pct(a0.cpu_ns, a1.cpu_ns),
        ));
        r.metrics.push(Metric::one(
            "agents_wakeups_per_s",
            "",
            "1/s",
            rate(a0.wakeups, a1.wakeups),
        ));
    } else {
        let (e, a) = (sample::usage_sum(&editor), sample::usage_sum(&agent_pids));
        r.metrics
            .push(Metric::one("editor_mem_mb", "B14", "MB", mb(e.mem)));
        r.metrics
            .push(Metric::one("tree_mem_mb", "B15", "MB", mb(e.mem + a.mem)));
        r.metrics
            .push(Metric::one("agents_mem_mb", "", "MB", mb(a.mem)));
        r.metrics.push(Metric::one(
            "chat_updates",
            "",
            "count",
            agents.iter().map(|a| a.updates as f64).sum(),
        ));
    }
    // The file name only: an absolute path would carry the machine's user name into results.
    let script = crate::stub::script();
    let script = script
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    r.notes.push(format!(
        "5 Node stub agents ({script}); editor-owned = the harness process only until the app and hub exist; \
         B15 here counts stub agents, not real Claude CLIs"
    ));
    note_headless(&mut r);
    Ok(r)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `faustian-bench --bench all` runs READY: a scenario that shows a window is never among them, so
    /// no smoke run opens one.
    #[test]
    fn a_windowed_scenario_is_never_part_of_all() {
        assert!(
            WINDOWED
                .iter()
                .all(|w| !READY.contains(w) && !LATER.contains(w))
        );
        assert!(WINDOWED.contains(&"type-present"));
    }

    /// The headless target checks no gate, and its results carry no absolute paths.
    #[test]
    fn headless_results_claim_no_pass() {
        let dir = std::env::temp_dir().join(format!("faustian-bench-scen-{}", std::process::id()));
        let o = Opts {
            runs: 2,
            quick: true,
            data_dir: dir.clone(),
            big_log_bytes: 2_000_000,
        };
        // Not start-cold: it spawns current_exe, which is the test runner here.
        for name in ["open-1gb", "scroll-100k", "type-200"] {
            let r = run(name, &o).unwrap();
            assert!(
                r.metrics.iter().all(|m| m.pass.is_none()),
                "{name} claims a pass"
            );
            let json = serde_json::to_string(&r).unwrap();
            assert!(
                !json.contains(&dir.display().to_string())
                    && !json.contains("/Users/")
                    && !json.contains("/home/"),
                "{name}: path in result"
            );
        }
        let r = run("open-1gb", &o).unwrap();
        let mem = r.metrics.iter().find(|m| m.id == "mem_added_mb").unwrap();
        assert!(mem.p50 >= 0.0);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
