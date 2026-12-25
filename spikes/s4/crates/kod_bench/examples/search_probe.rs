//! ED-S4-11, §8 "search across a 2 GB monorepo (vs rg)".
//!
//! There is no `kod_search` in S4 (project search is editor M1). This probe answers the part S4
//! can: how long `rg` takes on a 2 GB tree on the free CI runners, and how far a plain Rust
//! scanner (directory walk + `memchr::memmem` per file on all cores, no ignore rules, no regex)
//! is from it. Both must report the same number of matching lines.
//!
//!     cargo run --release -p kod_bench --example search_probe -- gen <dir> <bytes>
//!     cargo run --release -p kod_bench --example search_probe -- run <dir> [runs] [rg path] [both|ours|rg] [label]
//!
//! `gen`: a deterministic tree of TypeScript-like files (2–120 KB each, 3 levels of folders).
//! One file in 97 gets a line with the needle; a few files get it twice.
//! `run`: each run times the Rust scan and then `rg -c -F --no-ignore --hidden`; prints one JSON
//! line per run and tool. The page cache is warm after `gen` (cold runs: drop caches first, Linux
//! only; `scripts/search-2g.sh`).

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use kod_bench::Rng;
use rayon::prelude::*;

const NEEDLE: &str = "kodSearchNeedle_7f3a";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [cmd, dir, bytes] if cmd == "gen" => {
            generate(Path::new(dir), bytes.parse().expect("bytes"))
        }
        [cmd, dir, rest @ ..] if cmd == "run" => {
            let runs = rest.first().map_or(3, |r| r.parse().expect("runs"));
            let rg = rest.get(1).cloned().unwrap_or_else(|| "rg".into());
            let which = rest.get(2).map_or("both", String::as_str);
            let label = rest.get(3).map_or("warm", String::as_str);
            for run in 1..=runs {
                if which != "rg" {
                    let (ms, files, lines, matches) = scan(Path::new(dir));
                    println!(
                        "{{\"tool\":\"kod_bench-memmem\",\"cache\":\"{label}\",\"run\":{run},\"ms\":{ms:.1},\"files\":{files},\"matching_files\":{matches},\"matching_lines\":{lines}}}"
                    );
                }
                if which != "ours" {
                    let (ms, files, lines) = ripgrep(&rg, Path::new(dir));
                    println!(
                        "{{\"tool\":\"rg\",\"cache\":\"{label}\",\"run\":{run},\"ms\":{ms:.1},\"matching_files\":{files},\"matching_lines\":{lines}}}"
                    );
                }
            }
        }
        _ => {
            eprintln!(
                "usage: search_probe gen <dir> <bytes> | search_probe run <dir> [runs] [rg] [both|ours|rg] [label]"
            );
            std::process::exit(2);
        }
    }
}

fn generate(dir: &Path, total: u64) {
    // A pool of ~8 MB of synthetic TypeScript; each file is a line-aligned slice of it with its
    // own header, so files differ but generation stays fast.
    let pool = kod_syntax::fixture::by_bytes(8 << 20);
    let starts: Vec<usize> = std::iter::once(0)
        .chain(pool.match_indices('\n').map(|(i, _)| i + 1))
        .filter(|&i| i < pool.len())
        .collect();
    let mut rng = Rng(0x6A09_E667_F3BC_C908);
    let mut written = 0u64;
    let mut n = 0usize;
    let t = Instant::now();
    while written < total {
        let sub = dir
            .join(format!("pkg{:02}", n % 40))
            .join(format!("mod{:02}", (n / 40) % 30));
        if n < 40 * 30 {
            fs::create_dir_all(&sub).expect("mkdir");
        }
        let want = 2048 + rng.below(118 * 1024);
        let a = starts[rng.below(starts.len())];
        let end = pool[a..]
            .char_indices()
            .skip(want)
            .find(|&(_, c)| c == '\n')
            .map_or(pool.len(), |(i, _)| a + i + 1);
        let mut body = format!("// file {n}\n");
        body.push_str(&pool[a..end]);
        if n.is_multiple_of(97) {
            body.push_str(&format!("export const hit{n} = \"{NEEDLE}\";\n"));
            if n.is_multiple_of(97 * 5) {
                body.push_str(&format!("// {NEEDLE} again\n"));
            }
        }
        let path: PathBuf = sub.join(format!("f{n:06}.ts"));
        fs::File::create(&path)
            .and_then(|mut f| f.write_all(body.as_bytes()))
            .expect("write");
        written += body.len() as u64;
        n += 1;
    }
    eprintln!(
        "generated {n} files, {written} bytes in {:.1} s",
        t.elapsed().as_secs_f64()
    );
    println!("{{\"files\":{n},\"bytes\":{written}}}");
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("read_dir") {
        let entry = entry.expect("entry");
        let ty = entry.file_type().expect("file type");
        if ty.is_dir() {
            walk(&entry.path(), out);
        } else if ty.is_file() {
            out.push(entry.path());
        }
    }
}

/// (ms, files, matching lines, matching files)
fn scan(dir: &Path) -> (f64, usize, u64, u64) {
    let t = Instant::now();
    let mut files = Vec::new();
    walk(dir, &mut files);
    let finder = memchr::memmem::Finder::new(NEEDLE.as_bytes());
    let (lines, matched) = files
        .par_iter()
        .map(|p| {
            let bytes = fs::read(p).expect("read");
            // Count matching lines, like `rg -c`: after a hit, skip to the end of its line.
            let mut lines = 0u64;
            let mut at = 0;
            while let Some(i) = finder.find(&bytes[at..]) {
                lines += 1;
                let hit = at + i;
                at = memchr::memchr(b'\n', &bytes[hit..]).map_or(bytes.len(), |j| hit + j + 1);
                if at >= bytes.len() {
                    break;
                }
            }
            (lines, u64::from(lines > 0))
        })
        .reduce(|| (0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
    (t.elapsed().as_secs_f64() * 1e3, files.len(), lines, matched)
}

/// (ms, matching files, matching lines)
fn ripgrep(rg: &str, dir: &Path) -> (f64, u64, u64) {
    let t = Instant::now();
    let out = Command::new(rg)
        .args([
            "-c",
            "-F",
            "--no-ignore",
            "--hidden",
            "--no-messages",
            NEEDLE,
        ])
        .arg(dir)
        .output()
        .expect("run rg");
    let ms = t.elapsed().as_secs_f64() * 1e3;
    let text = String::from_utf8_lossy(&out.stdout);
    let mut files = 0;
    let mut lines = 0;
    for line in text.lines() {
        if let Some((_, n)) = line.rsplit_once(':') {
            files += 1;
            lines += n.trim().parse::<u64>().expect("count");
        }
    }
    (ms, files, lines)
}
