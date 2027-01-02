//! ED-S4-03: open time and memory of a rope built from a file, at the `CHUNK_MAX` this binary
//! was built with (`KOD_ROPE_CHUNK_MAX`, default 1024).
//!
//!     cargo bench -p kod_rope --bench open
//!     KOD_ROPE_CHUNK_MAX=512 cargo bench -p kod_rope --bench open
//!     KOD_ROPE_OPEN_MB=1 KOD_ROPE_OPEN_ROUNDS=3 cargo bench -p kod_rope --bench open
//!
//! Per size it writes a code-like UTF-8 file into the temp dir (warm page cache), then times, in
//! interleaved rounds so that both see the same machine load:
//! - `read`: `fs::read` alone (the floor for any open);
//! - `seq`: `fs::read` + UTF-8 check + `Rope::from_str` on one thread;
//! - `par`: `Rope::from_reader_parallel(File, 0, …)` on the global rayon pool.
//!
//! Memory comes from a counting global allocator over all threads. It counts what malloc really
//! hands out (`malloc_size` on macOS, `malloc_usable_size` on Linux, so size-class rounding is
//! in; the requested size on other systems). `rope` is what the finished rope holds; `peak` is
//! the most held at once while opening. Both are above the heap held before the open.

use std::alloc::{GlobalAlloc, Layout, System};
use std::fs::File;
use std::hint::black_box;
use std::io::Write as _;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use kod_rope::{BLOCK, CHUNK_MAX, CancelFlag, Chunk, ChunkData, Rope, TextSummary};

struct Counting;

static HELD: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

#[cfg(target_os = "macos")]
unsafe extern "C" {
    fn malloc_size(ptr: *const std::ffi::c_void) -> usize;
}
#[cfg(all(target_os = "linux", target_env = "gnu"))]
unsafe extern "C" {
    fn malloc_usable_size(ptr: *mut std::ffi::c_void) -> usize;
}

/// Bytes malloc really reserved for `ptr` (falls back to the requested size).
#[cfg(target_os = "macos")]
fn real_size(ptr: *mut u8, _requested: usize) -> usize {
    unsafe { malloc_size(ptr.cast()) }
}
#[cfg(all(target_os = "linux", target_env = "gnu"))]
fn real_size(ptr: *mut u8, _requested: usize) -> usize {
    unsafe { malloc_usable_size(ptr.cast()) }
}
#[cfg(not(any(target_os = "macos", all(target_os = "linux", target_env = "gnu"))))]
fn real_size(_ptr: *mut u8, requested: usize) -> usize {
    requested
}

fn add(n: usize) {
    let now = HELD.fetch_add(n, Ordering::Relaxed) + n;
    PEAK.fetch_max(now, Ordering::Relaxed);
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(layout) };
        if !p.is_null() {
            add(real_size(p, layout.size()));
        }
        p
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        HELD.fetch_sub(real_size(ptr, layout.size()), Ordering::Relaxed);
        unsafe { System.dealloc(ptr, layout) };
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let old = real_size(ptr, layout.size());
        let p = unsafe { System.realloc(ptr, layout, new_size) };
        if !p.is_null() {
            HELD.fetch_sub(old, Ordering::Relaxed);
            add(real_size(p, new_size));
        }
        p
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;

/// Heap held now, and resets the peak to it.
fn heap_mark() -> usize {
    let now = HELD.load(Ordering::Relaxed);
    PEAK.store(now, Ordering::Relaxed);
    now
}

/// xorshift64*: deterministic, no dependency.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

/// Code-like text, as in `conversions.rs`: lines of 0..100 chars, ~5% 2/3/4-byte chars.
fn write_text(path: &Path, bytes: usize, seed: u64) {
    let mut rng = Rng(seed);
    let mut out = std::io::BufWriter::new(File::create(path).expect("create temp file"));
    let mut line = String::with_capacity(512);
    let mut written = 0;
    while written < bytes {
        line.clear();
        for _ in 0..rng.below(100) {
            line.push(match rng.below(200) {
                0..=3 => 'é',
                4..=6 => '€',
                7..=9 => '😀',
                10..=39 => ' ',
                n => (b'a' + (n % 26) as u8) as char,
            });
        }
        line.push('\n');
        out.write_all(line.as_bytes()).expect("write temp file");
        written += line.len();
    }
    out.flush().expect("flush temp file");
}

fn open_seq(path: &Path) -> Rope {
    let bytes = std::fs::read(path).expect("read");
    let text = String::from_utf8(bytes).expect("UTF-8");
    Rope::from_str(&text)
}

fn open_par(path: &Path) -> Rope {
    let file = File::open(path).expect("open");
    Rope::from_reader_parallel(file, 0, &CancelFlag::default()).expect("par open")
}

fn ms(start: Instant) -> f64 {
    start.elapsed().as_secs_f64() * 1e3
}

fn median(mut xs: Vec<f64>) -> f64 {
    xs.sort_by(f64::total_cmp);
    xs[xs.len() / 2]
}

fn min(xs: &[f64]) -> f64 {
    xs.iter().copied().fold(f64::INFINITY, f64::min)
}

struct Result {
    mb: usize,
    len: usize,
    chunks: usize,
    read: Vec<f64>,
    seq: Vec<f64>,
    par: Vec<f64>,
    rope_seq: usize,
    rope_par: usize,
    peak_seq: usize,
    peak_par: usize,
}

fn measure(dir: &Path, mb: usize, rounds: usize) -> Result {
    let path = dir.join(format!("open-{mb}mb.txt"));
    write_text(&path, mb << 20, 0x9E37_79B9_7F4A_7C15 ^ mb as u64);
    let len = std::fs::metadata(&path).expect("stat").len() as usize;

    // Memory: one cold-ish run of each, heap measured around it.
    let base = heap_mark();
    let rope_s = open_seq(&path);
    let peak_seq = PEAK.load(Ordering::Relaxed) - base;
    let rope_seq = HELD.load(Ordering::Relaxed) - base;
    let base = heap_mark();
    let rope_p = open_par(&path);
    let peak_par = PEAK.load(Ordering::Relaxed) - base;
    let rope_par = HELD.load(Ordering::Relaxed) - base;
    assert_eq!(rope_p.summary(), rope_s.summary(), "par and seq disagree");
    assert!(rope_p == rope_s, "par and seq texts differ");
    let chunks = rope_p.chunk_count();
    drop((rope_s, rope_p));

    let (mut read, mut seq, mut par) = (Vec::new(), Vec::new(), Vec::new());
    for _ in 0..rounds {
        let t = Instant::now();
        black_box(std::fs::read(&path).expect("read"));
        read.push(ms(t));
        let t = Instant::now();
        black_box(open_seq(&path));
        seq.push(ms(t));
        let t = Instant::now();
        black_box(open_par(&path));
        par.push(ms(t));
    }
    std::fs::remove_file(&path).ok();
    Result {
        mb,
        len,
        chunks,
        read,
        seq,
        par,
        rope_seq,
        rope_par,
        peak_seq,
        peak_par,
    }
}

fn main() {
    // A test runner lists the tests first (`--list`, as cargo-nextest does for `--all-targets`):
    // this bench has none, so it answers with an empty list and runs nothing.
    if std::env::args().any(|a| a == "--list") {
        return;
    }
    let sizes_mb: Vec<usize> = std::env::var("KOD_ROPE_OPEN_MB")
        .unwrap_or_else(|_| "1,100".into())
        .split(',')
        .map(|s| {
            s.trim()
                .parse()
                .expect("KOD_ROPE_OPEN_MB: comma-separated MB")
        })
        .collect();
    let rounds: usize = std::env::var("KOD_ROPE_OPEN_ROUNDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(7);
    let dir = std::env::temp_dir().join(format!("kod_rope_open_{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    rayon::broadcast(|_| ()); // start the pool's threads before timing

    let results: Vec<Result> = sizes_mb
        .iter()
        .map(|&mb| measure(&dir, mb, rounds))
        .collect();
    std::fs::remove_dir_all(&dir).ok();

    let chunk = std::mem::size_of::<Chunk>();
    let data = std::mem::size_of::<ChunkData>();
    let summary = std::mem::size_of::<TextSummary>();
    let node = std::mem::size_of::<kod_rope::sum_tree::Node<Chunk>>();
    let layout = match (cfg!(feature = "boxed-chunks"), !cfg!(feature = "wide-bits")) {
        (false, false) => "inline (ChunkData in the tree), 4-byte-char bitmap",
        (true, false) => "boxed (Box<ChunkData> in the tree), 4-byte-char bitmap",
        (false, true) => "inline, no 4-byte-char bitmap",
        (true, true) => "boxed, no 4-byte-char bitmap",
    };
    println!("## kod_rope open: CHUNK_MAX = {CHUNK_MAX}, {layout}\n");
    println!(
        "{} {}, {} rayon threads, block {} KiB, {rounds} rounds (median / min ms)\n",
        std::env::consts::OS,
        std::env::consts::ARCH,
        rayon::current_num_threads(),
        BLOCK >> 10,
    );
    println!(
        "size_of: Chunk (as stored) {chunk} B, ChunkData {data} B, TextSummary {summary} B, \
         tree node (leaf or inner, up to {} items) {node} B\n",
        2 * kod_rope::sum_tree::TREE_BASE
    );
    println!(
        "| size | bytes | chunks | avg fill | read ms | seq ms | par ms | par min ms | rope (par) | ×file | rope (seq) | ×file | peak par | peak seq |"
    );
    println!("|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|");
    let mib = |b: usize| format!("{:.1} MiB", b as f64 / 1_048_576.0);
    for r in &results {
        println!(
            "| {} MB | {} | {} | {:.1} B | {:.1} | {:.1} | {:.1} | {:.1} | {} | {:.3} | {} | {:.3} | {} | {} |",
            r.mb,
            r.len,
            r.chunks,
            r.len as f64 / r.chunks as f64,
            median(r.read.clone()),
            median(r.seq.clone()),
            median(r.par.clone()),
            min(&r.par),
            mib(r.rope_par),
            r.rope_par as f64 / r.len as f64,
            mib(r.rope_seq),
            r.rope_seq as f64 / r.len as f64,
            mib(r.peak_par),
            mib(r.peak_seq),
        );
    }
    println!("\nRaw rounds (ms):\n");
    for r in &results {
        let fmt = |xs: &[f64]| {
            xs.iter()
                .map(|x| format!("{x:.1}"))
                .collect::<Vec<_>>()
                .join(" ")
        };
        println!("- {} MB read: {}", r.mb, fmt(&r.read));
        println!("- {} MB seq:  {}", r.mb, fmt(&r.seq));
        println!("- {} MB par:  {}", r.mb, fmt(&r.par));
    }
}
