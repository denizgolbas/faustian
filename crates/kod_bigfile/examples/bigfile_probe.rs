//! ED-S4-09 probe: B9 (first screen), B10 (end, full search) and B11 (memory added) on a
//! generated log, plus truncation while viewing.
//!
//!     bigfile_probe gen <path> <bytes>            write a deterministic synthetic log
//!     bigfile_probe run <path> <label> [threads]  measure; one JSON object on stdout
//!     bigfile_probe truncate <path> [threads]     cut the file in half mid-index and mid-search
//!
//! Memory is the plan/09 metric, read from inside the process: macOS `phys_footprint`, Linux
//! PSS (`/proc/self/smaps_rollup`), Windows private bytes (`PrivateUsage`). A sampler thread
//! reads it every 10 ms; "added" is the peak minus the value before `open`.
//! Times are wall clock (`Instant`) and do not include drawing a window (no GPUI here).

use std::fs::{File, OpenOptions};
use std::io::{BufWriter, Write};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use kod_bigfile::{BigFile, CancelFlag, search};

const SCREEN: usize = 60;
const RUNS: usize = 3;
const NEEDLE_NONE: &[u8] = b"kod-bigfile-no-such-text";
const NEEDLE_SOME: &[u8] = b"ERROR";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let a = |i: usize| args.get(i).map(String::as_str);
    match (a(0), a(1)) {
        (Some("gen"), Some(path)) => {
            let bytes: u64 = a(2).and_then(|s| s.parse().ok()).unwrap_or(1 << 30);
            generate(Path::new(path), bytes);
        }
        (Some("run"), Some(path)) => {
            let threads = a(3).and_then(|s| s.parse().ok()).unwrap_or(4);
            run(Path::new(path), a(2).unwrap_or("run"), threads);
        }
        (Some("truncate"), Some(path)) => {
            let threads = a(2).and_then(|s| s.parse().ok()).unwrap_or(4);
            truncate(Path::new(path), threads);
        }
        _ => {
            eprintln!(
                "usage: bigfile_probe gen <path> <bytes> | run <path> <label> [threads] | truncate <path> [threads]"
            );
            std::process::exit(2);
        }
    }
}

// --- fixture ---------------------------------------------------------------------------------

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
}

/// Log-like lines of 60–160 bytes (about 100 on average); 1 in 500 is an ERROR line.
fn generate(path: &Path, bytes: u64) {
    let t = Instant::now();
    let mut w = BufWriter::with_capacity(8 << 20, File::create(path).expect("create fixture"));
    let mut r = Rng(0x5EED_0009);
    let mut written = 0u64;
    let mut lines = 0u64;
    let mut line = Vec::with_capacity(256);
    while written < bytes {
        line.clear();
        let s = lines / 37;
        let level = if r.next().is_multiple_of(500) {
            "ERROR"
        } else {
            "INFO "
        };
        let _ = write!(
            line,
            "2026-12-24T{:02}:{:02}:{:02}.{:03}Z {level} worker-{:02} req={:09} path=/api/v1/items/{} took={}ms ",
            (s / 3600) % 24,
            (s / 60) % 60,
            s % 60,
            lines % 1000,
            r.next() % 32,
            lines,
            r.next() % 100_000,
            r.next() % 5000,
        );
        let pad = (r.next() % 60) as usize;
        line.extend((0..pad).map(|i| b'a' + ((i as u64 * 7 + lines) % 26) as u8));
        line.push(b'\n');
        let room = (bytes - written) as usize;
        if line.len() > room {
            line.truncate(room);
            if let Some(last) = line.last_mut() {
                *last = b'\n';
            }
        }
        w.write_all(&line).expect("write fixture");
        written += line.len() as u64;
        lines += 1;
    }
    w.flush().expect("flush fixture");
    eprintln!(
        "generated {} bytes, {} lines in {:.1} s",
        written,
        lines,
        t.elapsed().as_secs_f64()
    );
}

// --- memory ----------------------------------------------------------------------------------

#[cfg(target_os = "macos")]
fn mem_bytes() -> u64 {
    // phys_footprint, the number Activity Monitor and `footprint` show.
    let mut info: libc::rusage_info_v2 = unsafe { std::mem::zeroed() };
    let rc = unsafe {
        libc::proc_pid_rusage(
            libc::getpid(),
            libc::RUSAGE_INFO_V2,
            (&mut info as *mut libc::rusage_info_v2).cast(),
        )
    };
    if rc == 0 { info.ri_phys_footprint } else { 0 }
}

#[cfg(target_os = "linux")]
fn mem_bytes() -> u64 {
    // PSS, as plan/09 measures Linux.
    let s = std::fs::read_to_string("/proc/self/smaps_rollup").unwrap_or_default();
    s.lines()
        .find_map(|l| l.strip_prefix("Pss:"))
        .and_then(|v| v.trim().trim_end_matches("kB").trim().parse::<u64>().ok())
        .map_or(0, |kb| kb * 1024)
}

#[cfg(windows)]
fn mem_bytes() -> u64 {
    // Private bytes (PROCESS_MEMORY_COUNTERS_EX.PrivateUsage).
    #[repr(C)]
    #[derive(Default)]
    struct Pmc {
        cb: u32,
        page_fault_count: u32,
        peak_working_set_size: usize,
        working_set_size: usize,
        quota_peak_paged_pool_usage: usize,
        quota_paged_pool_usage: usize,
        quota_peak_non_paged_pool_usage: usize,
        quota_non_paged_pool_usage: usize,
        pagefile_usage: usize,
        peak_pagefile_usage: usize,
        private_usage: usize,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> isize;
        fn K32GetProcessMemoryInfo(process: isize, pmc: *mut Pmc, cb: u32) -> i32;
    }
    let mut pmc = Pmc {
        cb: std::mem::size_of::<Pmc>() as u32,
        ..Default::default()
    };
    let ok = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut pmc, pmc.cb) };
    if ok != 0 { pmc.private_usage as u64 } else { 0 }
}

#[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
fn mem_bytes() -> u64 {
    0
}

fn metric_name() -> &'static str {
    if cfg!(target_os = "macos") {
        "phys_footprint"
    } else if cfg!(target_os = "linux") {
        "pss"
    } else if cfg!(windows) {
        "private_bytes"
    } else {
        "none"
    }
}

struct Sampler {
    peak: Arc<AtomicU64>,
    stop: Arc<AtomicBool>,
    join: Option<std::thread::JoinHandle<()>>,
}

impl Sampler {
    fn start() -> Self {
        let peak = Arc::new(AtomicU64::new(mem_bytes()));
        let stop = Arc::new(AtomicBool::new(false));
        let (p, s) = (peak.clone(), stop.clone());
        let join = std::thread::spawn(move || {
            while !s.load(Ordering::Relaxed) {
                p.fetch_max(mem_bytes(), Ordering::Relaxed);
                std::thread::sleep(Duration::from_millis(10));
            }
        });
        Self {
            peak,
            stop,
            join: Some(join),
        }
    }
    fn finish(mut self) -> u64 {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
        self.peak.fetch_max(mem_bytes(), Ordering::Relaxed);
        self.peak.load(Ordering::Relaxed)
    }
}

// --- run -------------------------------------------------------------------------------------

fn ms(d: Duration) -> f64 {
    (d.as_secs_f64() * 1e6).round() / 1e3
}

fn list(v: &[f64]) -> String {
    let parts: Vec<String> = v.iter().map(|x| format!("{x}")).collect();
    format!("[{}]", parts.join(","))
}

fn run(path: &Path, label: &str, threads: usize) {
    // Touch the code paths the sampler and allocator use before taking the baseline.
    let _ = mem_bytes();
    let base = mem_bytes();
    let sampler = Sampler::start();
    let len = std::fs::metadata(path).expect("fixture").len();

    // B9: open → first screen. The first of these is the one that may be cold.
    let mut first = Vec::new();
    for _ in 0..RUNS {
        let t = Instant::now();
        let f = BigFile::open(path).expect("open");
        let rows = f.first_lines(SCREEN).expect("first_lines");
        first.push(ms(t.elapsed()));
        assert_eq!(rows.len(), SCREEN);
    }

    // B10a: jump to the end without an index.
    let mut end = Vec::new();
    for _ in 0..RUNS {
        let f = BigFile::open(path).expect("open");
        let t = Instant::now();
        let rows = f.last_lines(SCREEN).expect("last_lines");
        end.push(ms(t.elapsed()));
        assert_eq!(rows.len(), SCREEN);
    }

    // Background index (not a budget of its own; it bounds when exact line numbers appear).
    let mut index = Vec::new();
    let mut lines = 0;
    let mut index_heap = 0;
    let mut f = None;
    for _ in 0..RUNS {
        let g = BigFile::open(path).expect("open");
        let t = Instant::now();
        g.start_index(threads).wait();
        index.push(ms(t.elapsed()));
        let idx = g.index().expect("index ready");
        lines = idx.lines();
        index_heap = idx.heap_bytes();
        f = Some(g);
    }
    let f = f.expect("one run");

    // Go to a line after indexing: random screens through the block cache.
    let mut goto = Vec::new();
    let mut r = 0x1234_5678_u64;
    for _ in 0..RUNS * 10 {
        r = r
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        let at = (r >> 11) % lines.saturating_sub(SCREEN as u64).max(1);
        let t = Instant::now();
        let rows = f
            .lines(at..at + SCREEN as u64)
            .expect("io")
            .expect("indexed");
        goto.push(ms(t.elapsed()));
        assert_eq!(rows.len(), SCREEN);
    }
    goto.sort_by(f64::total_cmp);

    // B10b: full search, no hits and many hits.
    let mut search_none = Vec::new();
    let mut search_some = Vec::new();
    let mut hits = 0;
    for (needle, out) in [
        (NEEDLE_NONE, &mut search_none),
        (NEEDLE_SOME, &mut search_some),
    ] {
        for _ in 0..RUNS {
            let t = Instant::now();
            let res = search(
                path,
                len,
                needle,
                threads,
                &CancelFlag::default(),
                &AtomicU64::new(0),
            )
            .expect("io")
            .expect("not cancelled");
            out.push(ms(t.elapsed()));
            if needle == NEEDLE_SOME {
                hits = res.matches;
            } else {
                assert_eq!(res.matches, 0);
            }
        }
    }
    let cache = f.cache_bytes();
    drop(f);
    let peak = sampler.finish();
    let added = peak.saturating_sub(base);

    println!(
        "{{\"label\":\"{label}\",\"os\":\"{}\",\"arch\":\"{}\",\"cpus\":{},\"threads\":{threads},\
\"file_bytes\":{len},\"lines\":{lines},\"screen_lines\":{SCREEN},\
\"first_screen_ms\":{},\"end_ms\":{},\"index_ms\":{},\"goto_ms_median\":{},\"goto_ms_max\":{},\
\"search_none_ms\":{},\"search_error_ms\":{},\"search_error_hits\":{hits},\
\"index_heap_bytes\":{index_heap},\"cache_bytes\":{cache},\
\"mem_metric\":\"{}\",\"mem_base_bytes\":{base},\"mem_peak_bytes\":{peak},\"mem_added_bytes\":{added}}}",
        std::env::consts::OS,
        std::env::consts::ARCH,
        std::thread::available_parallelism().map_or(0, |n| n.get()),
        list(&first),
        list(&end),
        list(&index),
        goto[goto.len() / 2],
        goto[goto.len() - 1],
        list(&search_none),
        list(&search_some),
        metric_name(),
    );
}

// --- truncation ------------------------------------------------------------------------------

/// Opens the file, starts the index and a search, and halves the file from another handle while
/// both run. Then reads the old end through the viewer. Passing means: no crash, no error.
fn truncate(path: &Path, threads: usize) {
    let len = std::fs::metadata(path).expect("fixture").len();
    let mut f = BigFile::open(path).expect("open");
    let h = f.start_index(threads);
    let p = path.to_path_buf();
    let searcher = std::thread::spawn(move || {
        search(
            &p,
            len,
            NEEDLE_NONE,
            2,
            &CancelFlag::default(),
            &AtomicU64::new(0),
        )
    });
    std::thread::sleep(Duration::from_millis(30));
    let cut = len / 2;
    let t = Instant::now();
    // On Windows this succeeds only because nothing maps the file (§5.2 reason 3).
    OpenOptions::new()
        .write(true)
        .open(path)
        .expect("open for write")
        .set_len(cut)
        .expect("truncate while viewing");
    let truncate_ms = ms(t.elapsed());
    h.wait();
    let state = format!("{:?}", f.index_state(None));
    let s = searcher.join().expect("search thread").expect("search io");
    let s = s.expect("not cancelled");
    let tail_rows = f
        .index()
        .map(|idx| {
            let n = idx.lines();
            f.lines(n.saturating_sub(SCREEN as u64)..n)
                .expect("io")
                .map_or(0, |v| v.len())
        })
        .unwrap_or(0);
    let last = f
        .last_lines(SCREEN)
        .expect("last_lines after truncation")
        .len();
    let change = format!("{:?}", f.refresh().expect("refresh"));
    f.start_index(threads).wait();
    let reindexed = f.index().map_or(0, |i| i.scanned_bytes);
    println!(
        "{{\"truncate\":\"ok\",\"os\":\"{}\",\"from_bytes\":{len},\"to_bytes\":{cut},\
\"truncate_call_ms\":{truncate_ms},\"index_state_after\":\"{state}\",\
\"search_scanned_bytes\":{},\"search_saw_truncation\":{},\"tail_rows_read\":{tail_rows},\
\"last_lines_after\":{last},\"refresh\":\"{change}\",\"reindexed_bytes\":{reindexed}}}",
        std::env::consts::OS,
        s.scanned_bytes,
        s.truncated_during_scan,
    );
    assert_eq!(reindexed, cut);
}
