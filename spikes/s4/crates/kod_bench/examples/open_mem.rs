//! ED-S4-11, §8 "open 1 MB / 100 MB: time, RSS": opens a file from disk into a rope and reports
//! the time and the process memory (macOS phys_footprint, Linux PSS, Windows private bytes; see
//! `kod_bench::mem` for how the Windows number differs from plan/09's), so the memory includes what the allocator really holds, not only the rope's
//! own bytes (zw4cd2 counted those).
//!
//!     cargo run --release -p kod_bench --example open_mem -- <dir> [sizes in MiB, default 1,100]
//!
//! Each size: the file is written to `<dir>` (warm page cache), then each mode runs in a child
//! process of its own (so the numbers do not inherit freed memory from the run before), 5 times.
//! Modes: `seq` = `fs::read` + UTF-8 check + `Rope::from_str` (one thread); `par` =
//! `Rope::from_reader_parallel(File, all cores)`. Prints one JSON line per run.
//!
//! "First paint" is not here: the core has no window (GPUI is ED-S4-13 / S1). The 1 GB case is
//! the read-only viewer, measured by `kod_bigfile`'s probe (1p6q73).

use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use kod_bench::mem;
use kod_rope::{CancelFlag, Rope};

const RUNS: usize = 5;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [cmd, path, mode] if cmd == "child" => child(Path::new(path), mode),
        [dir, rest @ ..] => {
            let sizes: Vec<usize> = rest
                .first()
                .map_or("1,100", String::as_str)
                .split(',')
                .map(|s| s.parse().expect("MiB"))
                .collect();
            parent(Path::new(dir), &sizes);
        }
        _ => {
            eprintln!("usage: open_mem <dir> [MiB,MiB,...]");
            std::process::exit(2);
        }
    }
}

fn parent(dir: &Path, sizes: &[usize]) {
    std::fs::create_dir_all(dir).expect("dir");
    let me = std::env::current_exe().expect("own path");
    for &mib in sizes {
        let path: PathBuf = dir.join(format!("open-{mib}mb.txt"));
        {
            let text = kod_bench::code_text(mib * kod_bench::MB);
            let mut f = File::create(&path).expect("create");
            f.write_all(text.as_bytes()).expect("write");
        }
        let file_bytes = std::fs::metadata(&path).expect("stat").len();
        for mode in ["seq", "par"] {
            for run in 1..=RUNS {
                let out = Command::new(&me)
                    .args(["child", path.to_str().unwrap(), mode])
                    .output()
                    .expect("child");
                assert!(out.status.success(), "child failed: {out:?}");
                let line = String::from_utf8_lossy(&out.stdout);
                println!(
                    "{{\"mib\":{mib},\"file_bytes\":{file_bytes},\"mode\":\"{mode}\",\"run\":{run},{}}}",
                    line.trim()
                );
            }
        }
        std::fs::remove_file(&path).ok();
    }
}

fn child(path: &Path, mode: &str) {
    // The pool `from_reader_parallel(.., 0, ..)` uses (the global rayon pool); the reading thread
    // comes on top.
    let threads = rayon::current_num_threads();
    let before = mem::bytes();
    let sampler = mem::Sampler::start();
    let t = Instant::now();
    let rope = match mode {
        "seq" => {
            let bytes = std::fs::read(path).expect("read");
            let text = String::from_utf8(bytes).expect("UTF-8");
            Rope::from_str(&text)
        }
        "par" => {
            Rope::from_reader_parallel(File::open(path).expect("open"), 0, &CancelFlag::default())
                .expect("valid")
        }
        _ => panic!("mode is seq or par"),
    };
    let ms = t.elapsed().as_secs_f64() * 1e3;
    let peak = sampler.finish();
    let after = mem::bytes();
    let len = rope.len() as u64;
    std::hint::black_box(&rope);
    print!(
        "\"open_ms\":{ms:.2},\"metric\":\"{}\",\"before\":{before},\"after\":{after},\"added\":{},\"peak_added\":{},\"added_per_file_byte\":{:.3},\"rope_len\":{len},\"threads\":{threads}",
        mem::metric(),
        after.saturating_sub(before),
        peak.saturating_sub(before),
        after.saturating_sub(before) as f64 / len.max(1) as f64,
    );
}
