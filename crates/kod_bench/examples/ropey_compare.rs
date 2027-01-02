//! z68jk3 (ED-S4-14), "sum-tree or Ropey": the same four measures for `kod_rope` (on the vendored
//! `gpui_sum_tree`) and for Ropey (MIT), on the same text.
//!
//!     cargo run --release -p kod_bench --example ropey_compare -- [sizes in MiB, default 1,100]
//!
//! Measures, each in a child process of its own (one thread, so the two are compared alike;
//! `kod_rope`'s parallel build is ED-S4-03's number):
//! - `open`: build from a `&str` already in memory; time, and process memory added as a multiple
//!   of the text (`kod_bench::mem`);
//! - `insert`: 10,000 single-char inserts at random byte offsets (Ropey takes char indices, so
//!   its insert includes `byte_to_char`, as an editor that works in bytes would pay);
//! - `point`: 10,000 random byte offsets → (row, column in bytes);
//! - `utf16`: 10,000 random byte offsets → UTF-16 offset.
//!
//! Ropey is a dev-dependency of this spike only; no product crate uses it. One JSON line per
//! (impl, size, measure, run).

use std::hint::black_box;
use std::process::Command;
use std::time::Instant;

use kod_bench::{MB, Rng, mem};
use kod_rope::Bias;

const RUNS: usize = 5;
const OPS: usize = 10_000;
const TYPED: &[&str] = &["a", "b", "x", " ", "(", "é", "€", "😀"];

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [cmd, imp, mib, measure] if cmd == "child" => {
            child(imp, mib.parse().expect("MiB"), measure)
        }
        rest => {
            let sizes: Vec<usize> = rest
                .first()
                .map_or("1,100", String::as_str)
                .split(',')
                .map(|s| s.parse().expect("MiB"))
                .collect();
            let me = std::env::current_exe().expect("own path");
            for &mib in &sizes {
                for measure in ["open", "insert", "point", "utf16"] {
                    for imp in ["kod_rope", "ropey"] {
                        for run in 1..=RUNS {
                            let out = Command::new(&me)
                                .args(["child", imp, &mib.to_string(), measure])
                                .output()
                                .expect("child");
                            assert!(out.status.success(), "child failed: {out:?}");
                            println!(
                                "{{\"impl\":\"{imp}\",\"mib\":{mib},\"measure\":\"{measure}\",\"run\":{run},{}}}",
                                String::from_utf8_lossy(&out.stdout).trim()
                            );
                        }
                    }
                }
            }
        }
    }
}

/// Random byte offsets on char boundaries of `text`.
fn offsets(text: &str, n: usize, seed: u64) -> Vec<usize> {
    let mut rng = Rng(seed);
    (0..n)
        .map(|_| {
            let mut o = rng.below(text.len() + 1);
            while !text.is_char_boundary(o) {
                o -= 1;
            }
            o
        })
        .collect()
}

fn child(imp: &str, mib: usize, measure: &str) {
    let text = kod_bench::code_text(mib * MB);
    let bytes = text.len() as f64;
    match (imp, measure) {
        ("kod_rope", "open") => {
            let before = mem::bytes();
            let t = Instant::now();
            let rope = kod_rope::Rope::from_str(&text);
            let ms = t.elapsed().as_secs_f64() * 1e3;
            let added = mem::bytes().saturating_sub(before) as f64;
            black_box(&rope);
            open_line(ms, added, bytes);
        }
        ("ropey", "open") => {
            let before = mem::bytes();
            let t = Instant::now();
            let rope = ropey::Rope::from_str(&text);
            let ms = t.elapsed().as_secs_f64() * 1e3;
            let added = mem::bytes().saturating_sub(before) as f64;
            black_box(&rope);
            open_line(ms, added, bytes);
        }
        ("kod_rope", "insert") => {
            let mut rope = kod_rope::Rope::from_str(&text);
            let mut rng = Rng(0xD1B5_4A32_D192_ED03);
            let t = Instant::now();
            for i in 0..OPS {
                let at = rope.clip_offset(rng.below(rope.len() + 1), Bias::Left);
                rope.replace(at..at, TYPED[i % TYPED.len()]).unwrap();
            }
            per_op_line(t);
            black_box(&rope);
        }
        ("ropey", "insert") => {
            let mut rope = ropey::Rope::from_str(&text);
            let mut rng = Rng(0xD1B5_4A32_D192_ED03);
            let t = Instant::now();
            for i in 0..OPS {
                // The same random byte, moved back to a char boundary, as a char index.
                let char_idx = rope.byte_to_char(rng.below(rope.len_bytes() + 1));
                rope.insert(char_idx, TYPED[i % TYPED.len()]);
            }
            per_op_line(t);
            black_box(&rope);
        }
        ("kod_rope", "point") => {
            let rope = kod_rope::Rope::from_str(&text);
            let at = offsets(&text, OPS, 0xA076_1D64_78BD_642F);
            let t = Instant::now();
            for &o in &at {
                black_box(rope.offset_to_point(o));
            }
            per_op_line(t);
        }
        ("ropey", "point") => {
            let rope = ropey::Rope::from_str(&text);
            let at = offsets(&text, OPS, 0xA076_1D64_78BD_642F);
            let t = Instant::now();
            for &o in &at {
                let row = rope.byte_to_line(o);
                black_box((row, o - rope.line_to_byte(row)));
            }
            per_op_line(t);
        }
        ("kod_rope", "utf16") => {
            let rope = kod_rope::Rope::from_str(&text);
            let at = offsets(&text, OPS, 0x2545_F491_4F6C_DD1D);
            let t = Instant::now();
            for &o in &at {
                black_box(rope.offset_to_offset_utf16(o));
            }
            per_op_line(t);
        }
        ("ropey", "utf16") => {
            let rope = ropey::Rope::from_str(&text);
            let at = offsets(&text, OPS, 0x2545_F491_4F6C_DD1D);
            let t = Instant::now();
            for &o in &at {
                black_box(rope.char_to_utf16_cu(rope.byte_to_char(o)));
            }
            per_op_line(t);
        }
        _ => panic!("unknown {imp} / {measure}"),
    }
}

fn open_line(ms: f64, added: f64, bytes: f64) {
    println!(
        "\"ms\":{ms:.3},\"mem_metric\":\"{}\",\"mem_added_bytes\":{added:.0},\"x_file\":{:.3}",
        mem::metric(),
        added / bytes
    );
}

fn per_op_line(t: Instant) {
    let us = t.elapsed().as_secs_f64() * 1e6 / OPS as f64;
    println!("\"ops\":{OPS},\"us_per_op\":{us:.4}");
}
