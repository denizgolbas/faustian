//! ED-S4-08 probe. Prints one JSON object per section on stdout.
//!
//!     syntax_probe [reparse|cancel|memory|window|all]
//!     syntax_probe file <path> [label]     reparse, cancel and memory on a real file
//!
//! - reparse: 50 kLoC synthetic TS; 200 one-character edits (add or remove an `x` at a word end),
//!   each followed by `tree.edit` + incremental parse over the rope.
//! - cancel:  full parse of 50 MB; the flag is set after 20–200 ms; time from setting it until
//!   `parse` returns.
//! - memory:  bytes tree-sitter holds for the tree (and the peak while parsing) for 1, 8 and 50 MB.
//!   Counted exactly: tree-sitter's allocator is routed through counting wrappers
//!   (`tree_sitter::set_allocator`). The rope's own memory is not included.
//! - window:  windowed parse of the first screen (rows 0..60), a middle and a last screen of 50 MB.
//!
//! Times are wall clock on whatever machine runs it; see spikes/a2nmkz/results for the load.

use std::alloc::{Layout, alloc, alloc_zeroed, dealloc, realloc};
use std::ffi::c_void;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use kod_syntax::{
    CancelFlag, ParseOutcome, ParseScope, Rope, apply_edit, fixture, new_parser, parse, typescript,
};

// --- counting allocator for tree-sitter -------------------------------------------------------

static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);
const HEADER: usize = 16;

fn layout(size: usize) -> Layout {
    Layout::from_size_align(size + HEADER, 16).expect("layout")
}

fn grew(n: usize) {
    let now = LIVE.fetch_add(n, Ordering::Relaxed) + n;
    PEAK.fetch_max(now, Ordering::Relaxed);
}

unsafe fn raw(size: usize, zero: bool) -> *mut c_void {
    unsafe {
        let p = if zero {
            alloc_zeroed(layout(size))
        } else {
            alloc(layout(size))
        };
        if p.is_null() {
            std::process::abort();
        }
        p.cast::<usize>().write(size);
        grew(size);
        p.add(HEADER).cast()
    }
}

unsafe extern "C" fn ts_malloc(size: usize) -> *mut c_void {
    unsafe { raw(size, false) }
}

unsafe extern "C" fn ts_calloc(n: usize, size: usize) -> *mut c_void {
    unsafe { raw(n.checked_mul(size).expect("calloc size"), true) }
}

unsafe extern "C" fn ts_realloc(ptr: *mut c_void, size: usize) -> *mut c_void {
    if ptr.is_null() {
        return unsafe { raw(size, false) };
    }
    unsafe {
        let base = ptr.cast::<u8>().sub(HEADER);
        let old = base.cast::<usize>().read();
        let p = realloc(base, layout(old), size + HEADER);
        if p.is_null() {
            std::process::abort();
        }
        p.cast::<usize>().write(size);
        LIVE.fetch_sub(old, Ordering::Relaxed);
        grew(size);
        p.add(HEADER).cast()
    }
}

unsafe extern "C" fn ts_free(ptr: *mut c_void) {
    if ptr.is_null() {
        return;
    }
    unsafe {
        let base = ptr.cast::<u8>().sub(HEADER);
        let old = base.cast::<usize>().read();
        dealloc(base, layout(old));
        LIVE.fetch_sub(old, Ordering::Relaxed);
    }
}

// --- helpers -------------------------------------------------------------------------------------

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
}

fn ms(d: Duration) -> f64 {
    (d.as_secs_f64() * 1e6).round() / 1e3
}

fn stats(v: &mut [f64]) -> String {
    v.sort_by(f64::total_cmp);
    let p = |q: f64| v[((v.len() - 1) as f64 * q).round() as usize];
    format!(
        "{{\"n\":{},\"min\":{},\"median\":{},\"p95\":{},\"max\":{}}}",
        v.len(),
        v[0],
        p(0.5),
        p(0.95),
        v[v.len() - 1]
    )
}

fn full(p: &mut tree_sitter::Parser, rope: &Rope) -> (tree_sitter::Tree, f64) {
    let t = Instant::now();
    match parse(
        p,
        rope,
        None,
        &ParseScope::Full,
        &CancelFlag::default(),
        None,
    ) {
        ParseOutcome::Done(tree) => (tree, ms(t.elapsed())),
        o => panic!("{o:?}"),
    }
}

// --- sections ----------------------------------------------------------------------------------

fn reparse(label: &str, text: &str) {
    let mut text = text.to_string();
    let mut rope = Rope::from_str(&text);
    let lang = typescript();
    let mut p = new_parser(&lang);
    let mut full_ms = Vec::new();
    let mut tree = None;
    for _ in 0..3 {
        let (t, d) = full(&mut p, &rope);
        full_ms.push(d);
        tree = Some(t);
    }
    let mut tree = tree.expect("parsed");
    let has_error = tree.root_node().has_error();
    let cancel = CancelFlag::default();
    let mut r = Rng(0xED58);
    let (mut edit_ms, mut parse_ms) = (Vec::new(), Vec::new());
    let mut inserted: Vec<usize> = Vec::new();
    for i in 0..200 {
        // Even steps add an `x` at a random word end; odd steps remove the last one added.
        let (range, ins) = if i % 2 == 0 {
            let b = text.as_bytes();
            let at = loop {
                let at = 1 + (r.next() as usize) % (b.len() - 2);
                if b[at - 1].is_ascii_alphabetic() && !b[at].is_ascii_alphanumeric() {
                    break at;
                }
            };
            inserted.push(at);
            (at..at, "x")
        } else {
            let at = inserted.pop().expect("an x to remove");
            (at..at + 1, "")
        };
        let t = Instant::now();
        let e = apply_edit(&mut rope, range.clone(), ins).unwrap();
        tree.edit(&e);
        edit_ms.push(ms(t.elapsed()));
        text.replace_range(range, ins);
        let t = Instant::now();
        tree = match parse(&mut p, &rope, Some(&tree), &ParseScope::Full, &cancel, None) {
            ParseOutcome::Done(t) => t,
            o => panic!("{o:?}"),
        };
        parse_ms.push(ms(t.elapsed()));
    }
    let same = tree.root_node().to_sexp() == full(&mut p, &rope).0.root_node().to_sexp();
    println!(
        "{{\"section\":\"reparse\",\"input\":\"{label}\",\"lines\":{},\"bytes\":{},\"has_error\":{has_error},\
\"full_parse_ms\":{:?},\"rope_and_tree_edit_ms\":{},\"reparse_ms\":{},\"final_tree_equals_fresh\":{same}}}",
        rope.max_point().row + 1,
        rope.len(),
        full_ms,
        stats(&mut edit_ms),
        stats(&mut parse_ms),
    );
}

fn cancel(label: &str, text: &str, step_ms: u64) {
    let rope = Rope::from_str(text);
    let mut lat = Vec::new();
    let mut finished_first = 0;
    for i in 0..10u64 {
        let after = Duration::from_millis(step_ms + i * step_ms);
        let flag = CancelFlag::default();
        let (r, f) = (rope.clone(), flag.clone());
        let worker = std::thread::spawn(move || {
            let mut p = new_parser(&typescript());
            let o = parse(&mut p, &r, None, &ParseScope::Full, &f, None);
            (matches!(o, ParseOutcome::Cancelled), Instant::now())
        });
        std::thread::sleep(after);
        let set = Instant::now();
        flag.cancel();
        let (cancelled, end) = worker.join().expect("worker");
        if cancelled {
            lat.push(ms(end.saturating_duration_since(set)));
        } else {
            finished_first += 1;
        }
    }
    println!(
        "{{\"section\":\"cancel\",\"input\":\"{label}\",\"bytes\":{},\"cancel_after_ms\":\"{step_ms}..{}\",\"latency_ms\":{},\"finished_before_cancel\":{finished_first}}}",
        rope.len(),
        step_ms * 10,
        stats(&mut lat)
    );
}

fn memory(label: &str, text: &str) {
    {
        let rope = Rope::from_str(text);
        let mut p = new_parser(&typescript());
        let base = LIVE.load(Ordering::Relaxed);
        PEAK.store(base, Ordering::Relaxed);
        let (tree, parse_ms) = full(&mut p, &rope);
        let peak = PEAK.load(Ordering::Relaxed) - base;
        drop(p); // parser buffers are not part of the tree
        let held = LIVE.load(Ordering::Relaxed) - base;
        let nodes = tree.root_node().descendant_count();
        let has_error = tree.root_node().has_error();
        drop(tree);
        let after_drop = LIVE.load(Ordering::Relaxed).saturating_sub(base);
        let size_mb = rope.len() as f64 / (1 << 20) as f64;
        println!(
            "{{\"section\":\"memory\",\"input\":\"{label}\",\"bytes\":{},\"parse_ms\":{parse_ms},\"has_error\":{has_error},\"nodes\":{nodes},\
\"tree_bytes\":{held},\"tree_bytes_per_source_mb\":{},\"tree_to_source_ratio\":{:.2},\"peak_during_parse_bytes\":{peak},\"left_after_drop_bytes\":{after_drop}}}",
            rope.len(),
            (held as f64 / size_mb).round(),
            held as f64 / rope.len() as f64,
        );
    }
}

fn window() {
    let rope = Rope::from_str(&fixture::by_bytes(50 << 20));
    let rows = rope.max_point().row;
    for (name, start) in [("first", 0u32), ("middle", rows / 2), ("last", rows - 60)] {
        let scope = ParseScope::Window {
            rows: start..start + 60,
        };
        let mut times = Vec::new();
        let mut covered = 0;
        let mut errors = false;
        for _ in 0..10 {
            let t = Instant::now();
            let mut p = new_parser(&typescript());
            match parse(&mut p, &rope, None, &scope, &CancelFlag::default(), None) {
                ParseOutcome::Partial { tree, bytes } => {
                    times.push(ms(t.elapsed()));
                    covered = bytes.len();
                    errors = tree.root_node().has_error();
                }
                o => panic!("{o:?}"),
            }
        }
        println!(
            "{{\"section\":\"window\",\"file_bytes\":{},\"screen\":\"{name}\",\"rows\":\"{start}..{}\",\"window_bytes\":{covered},\"has_error\":{errors},\"ms_incl_parser_new\":{}}}",
            rope.len(),
            start + 60,
            stats(&mut times)
        );
    }
}

fn main() {
    // SAFETY: called once, before any other tree-sitter call; the four functions are one family
    // (Rust's global allocator with a size header) and keep malloc's 16-byte alignment.
    unsafe {
        tree_sitter::set_allocator(Some(tree_sitter::Allocator {
            malloc: ts_malloc,
            calloc: ts_calloc,
            realloc: ts_realloc,
            free: ts_free,
        }));
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let what = args.first().map_or("all", String::as_str);
    let all = what == "all";
    if what == "file" {
        // A real file given on the command line (not committed; see RAPOR.md).
        let path = args.get(1).expect("syntax_probe file <path> [label]");
        let label = args.get(2).map_or("file", String::as_str);
        let text = std::fs::read_to_string(path).expect("UTF-8 file");
        // Memory first: cancel() frees its halted parsers on background threads.
        memory(label, &text);
        reparse(label, &text);
        cancel(label, &text, 10);
        return;
    }
    // Memory first: cancel() frees its halted parsers on background threads.
    if all || what == "memory" {
        for mb in [1usize, 8, 50] {
            memory(&format!("synthetic-{mb}mb"), &fixture::by_bytes(mb << 20));
        }
    }
    if all || what == "reparse" {
        reparse("synthetic-50kloc", &fixture::by_lines(50_000));
    }
    if all || what == "cancel" {
        cancel("synthetic-50mb", &fixture::by_bytes(50 << 20), 20);
    }
    if all || what == "window" {
        window();
    }
}
