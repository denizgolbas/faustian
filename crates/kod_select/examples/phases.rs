//! ED-S4-07: where the time of one multi-cursor keystroke goes.
//!
//! A ~90 KB file, N cursors at line ends, 100 keystrokes of one character. Prints, per keystroke,
//! the time of each phase of `insert_at_selections`: resolving the selections, `Buffer::edit` (the
//! one operation), and anchoring the new cursors. Then the same N one-character `Rope::replace`
//! calls on a plain rope, to show how much of `Buffer::edit` is the rope.
//!
//!     cargo run --release -p kod_select --example phases

use std::hint::black_box;
use std::time::Instant;

use kod_select::SelectionSet;
use kod_select::text::{Author, Bias, Buffer, BufferId, Point, Rope};

const KEYS: usize = 100;

fn main() {
    let base: String = (0..2500)
        .map(|i| format!("line number {i} with some text here\n"))
        .collect();
    println!(
        "| cursors | resolve selections | Buffer::edit | anchor new cursors | N × Rope::replace alone | fragments after |"
    );
    println!("|---:|---:|---:|---:|---:|---:|");
    for n in [1usize, 10, 100, 1000] {
        let mut buffer = Buffer::new(BufferId(1), Rope::from_str(&base), Author::Replay).unwrap();
        let user = buffer.intern_author(Author::User).unwrap();
        let step = 2500 / n;
        let rope = buffer.rope().clone();
        let ends = (0..n).map(|i| {
            let row = (i * step) as u32;
            let o = rope.point_to_offset(Point::new(row, rope.line_len(row)));
            o..o
        });
        let mut sel = SelectionSet::from_offsets(&buffer, ends);
        let (mut resolve, mut edit, mut anchor) = (0.0, 0.0, 0.0);
        for _ in 0..KEYS {
            let t = Instant::now();
            let current = sel.all(&buffer);
            resolve += t.elapsed().as_secs_f64();
            let edits: Vec<_> = current.iter().map(|s| (s.range(), "a")).collect();
            let t = Instant::now();
            black_box(buffer.edit(user, edits).unwrap());
            edit += t.elapsed().as_secs_f64();
            let after: Vec<_> = current
                .iter()
                .enumerate()
                .map(|(i, s)| s.start + i + 1..s.start + i + 1)
                .collect();
            let t = Instant::now();
            sel = SelectionSet::from_offsets(&buffer, after);
            anchor += t.elapsed().as_secs_f64();
        }

        let mut plain = Rope::from_str(&base);
        let t = Instant::now();
        for k in 0..KEYS {
            for i in 0..n {
                let len = plain.len();
                let o = plain.clip_offset((i * len / n + k).min(len), Bias::Left);
                plain.replace(o..o, "a").unwrap();
            }
        }
        let rope_only = t.elapsed().as_secs_f64();

        let us = |x: f64| x * 1e6 / KEYS as f64;
        println!(
            "| {n} | {:.1} µs | {:.1} µs | {:.1} µs | {:.1} µs | {} |",
            us(resolve),
            us(edit),
            us(anchor),
            us(rope_only),
            buffer.stats().fragments
        );
    }
}
