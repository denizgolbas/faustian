//! ED-S4-02: do conversions grow O(log n) between 1 MB and 100 MB?
//!
//! For each text size, times every §2.1 conversion over random inputs and prints ns/op as a
//! Markdown table. A naive `String` scan is timed next to them as the O(n) reference.
//!
//!     cargo bench -p kod_rope --bench conversions
//!     KOD_ROPE_BENCH_MB=1,10 cargo bench -p kod_rope --bench conversions   # smaller sizes
//!
//! No criterion on purpose: the shared bench kit (criterion + instruction counts) is ED-S4-05.
//! Each figure is the median of `ROUNDS` rounds of `QUERIES` calls.

use std::hint::black_box;
use std::time::Instant;

use kod_rope::{Bias, OffsetUtf16, Point, PointUtf16, Rope};

const QUERIES: usize = 100_000;
const ROUNDS: usize = 7;
const NAIVE_QUERIES: usize = 30;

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

/// Code-like text: lines of 0..100 chars, mostly ASCII, ~5% 2/3/4-byte chars.
fn make_text(bytes: usize, rng: &mut Rng) -> String {
    let mut text = String::with_capacity(bytes + 128);
    while text.len() < bytes {
        let line = rng.below(100);
        for _ in 0..line {
            let ch = match rng.below(200) {
                0..=3 => 'é',
                4..=6 => '€',
                7..=9 => '😀',
                10..=39 => ' ',
                n => (b'a' + (n % 26) as u8) as char,
            };
            text.push(ch);
        }
        text.push('\n');
    }
    text
}

fn median(mut xs: Vec<f64>) -> f64 {
    xs.sort_by(f64::total_cmp);
    xs[xs.len() / 2]
}

/// Median ns per call of `f` over `inputs`.
fn time<T: Copy, R>(inputs: &[T], mut f: impl FnMut(T) -> R) -> f64 {
    let rounds = (0..ROUNDS)
        .map(|_| {
            let start = Instant::now();
            for &x in inputs {
                black_box(f(black_box(x)));
            }
            start.elapsed().as_nanos() as f64 / inputs.len() as f64
        })
        .collect();
    median(rounds)
}

struct Row {
    name: &'static str,
    ns: Vec<f64>,
}

fn main() {
    // A test runner lists the tests first (`--list`, as cargo-nextest does for `--all-targets`):
    // this bench has none, so it answers with an empty list and runs nothing.
    if std::env::args().any(|a| a == "--list") {
        return;
    }
    let sizes_mb: Vec<usize> = std::env::var("KOD_ROPE_BENCH_MB")
        .unwrap_or_else(|_| "1,10,100".into())
        .split(',')
        .map(|s| {
            s.trim()
                .parse()
                .expect("KOD_ROPE_BENCH_MB: comma-separated MB")
        })
        .collect();

    let names = [
        "offset_to_point",
        "point_to_offset",
        "offset_to_point_utf16",
        "point_utf16_to_offset",
        "offset_to_offset_utf16",
        "offset_utf16_to_offset",
        "offset_to_chars",
        "chars_to_offset",
        "clip_offset",
        "clip_point",
        "line_len",
        "offset_to_point (64 KB window)",
        "point_to_offset (64 KB window)",
        "replace (insert or delete 1 byte)",
        "naive String scan: offset_to_point",
    ];
    let mut rows: Vec<Row> = names
        .iter()
        .map(|&name| Row {
            name,
            ns: Vec::new(),
        })
        .collect();
    let mut info = Vec::new();

    for &mb in &sizes_mb {
        let mut rng = Rng(0x9E37_79B9_7F4A_7C15 ^ mb as u64);
        let text = make_text(mb << 20, &mut rng);

        let start = Instant::now();
        let rope = Rope::from_str(&text);
        let build_ms = start.elapsed().as_secs_f64() * 1e3;
        let summary = rope.summary();
        let chunks = rope.chunk_count();
        info.push(format!(
            "{mb} MB: {} bytes, {} rows, {chunks} chunks (avg {:.0} B), build {build_ms:.0} ms",
            summary.len,
            summary.lines.row + 1,
            summary.len as f64 / chunks as f64,
        ));

        let len = rope.len();
        let offsets: Vec<usize> = (0..QUERIES).map(|_| rng.below(len + 1)).collect();
        let points: Vec<Point> = offsets.iter().map(|&o| rope.offset_to_point(o)).collect();
        let points_utf16: Vec<PointUtf16> = offsets
            .iter()
            .map(|&o| rope.offset_to_point_utf16(o))
            .collect();
        let utf16: Vec<OffsetUtf16> = (0..QUERIES)
            .map(|_| OffsetUtf16(rng.below(summary.len_utf16.0 + 1)))
            .collect();
        let chars: Vec<usize> = (0..QUERIES).map(|_| rng.below(summary.chars + 1)).collect();
        let rows_in: Vec<u32> = (0..QUERIES)
            .map(|_| rng.below(summary.lines.row as usize + 1) as u32)
            .collect();
        let window = rng.below(len.saturating_sub(1 << 16));
        let local: Vec<usize> = (0..QUERIES).map(|_| window + rng.below(1 << 16)).collect();
        let local_points: Vec<Point> = local.iter().map(|&o| rope.offset_to_point(o)).collect();
        let edits: Vec<usize> = (0..QUERIES / 5)
            .map(|_| rope.clip_offset(rng.below(len + 1), Bias::Left))
            .collect();
        let naive: Vec<usize> = offsets[..NAIVE_QUERIES].to_vec();

        let results = [
            time(&offsets, |o| rope.offset_to_point(o)),
            time(&points, |p| rope.point_to_offset(p)),
            time(&offsets, |o| rope.offset_to_point_utf16(o)),
            time(&points_utf16, |p| rope.point_utf16_to_offset(p)),
            time(&offsets, |o| rope.offset_to_offset_utf16(o)),
            time(&utf16, |u| rope.offset_utf16_to_offset(u)),
            time(&offsets, |o| rope.offset_to_chars(o)),
            time(&chars, |n| rope.chars_to_offset(n)),
            time(&offsets, |o| rope.clip_offset(o, Bias::Left)),
            time(&points, |p| rope.clip_point(p, Bias::Left)),
            time(&rows_in, |r| rope.line_len(r)),
            time(&local, |o| rope.offset_to_point(o)),
            time(&local_points, |p| rope.point_to_offset(p)),
            {
                // Each round edits its own O(1) clone. Insert "x" at a random char boundary and
                // delete it again, so the text (and every precomputed offset) stays valid.
                let rounds = (0..ROUNDS)
                    .map(|_| {
                        let mut r = rope.clone();
                        let start = Instant::now();
                        for &o in &edits {
                            r.replace(o..o, "x").unwrap();
                            r.replace(o..o + 1, "").unwrap();
                        }
                        black_box(&r);
                        start.elapsed().as_nanos() as f64 / (2 * edits.len()) as f64
                    })
                    .collect();
                median(rounds)
            },
            time(&naive, |o| {
                let o = o.min(text.len());
                // Bytes, not `&str`: `o` may fall inside a char.
                let before = &text.as_bytes()[..o];
                let row = before.iter().filter(|&&b| b == b'\n').count();
                let col = o - before
                    .iter()
                    .rposition(|&b| b == b'\n')
                    .map_or(0, |i| i + 1);
                (row, col)
            }),
        ];
        for (row, ns) in rows.iter_mut().zip(results) {
            row.ns.push(ns);
        }
    }

    println!(
        "## kod_rope conversions (ns/op, median of {ROUNDS} rounds × {QUERIES} random queries)\n"
    );
    println!(
        "{} {}, {} threads available\n",
        std::env::consts::OS,
        std::env::consts::ARCH,
        std::thread::available_parallelism().map_or(0, |n| n.get())
    );
    for line in &info {
        println!("- {line}");
    }
    println!();
    let header: Vec<String> = sizes_mb.iter().map(|mb| format!("{mb} MB")).collect();
    let last = sizes_mb.len() - 1;
    println!(
        "| op | {} | {} / {} |",
        header.join(" | "),
        header[last],
        header[0]
    );
    println!("|---|{}---:|", "---:|".repeat(sizes_mb.len()));
    for row in &rows {
        let cells: Vec<String> = row.ns.iter().map(|ns| format!("{ns:.0}")).collect();
        println!(
            "| {} | {} | {:.2}× |",
            row.name,
            cells.join(" | "),
            row.ns[last] / row.ns[0]
        );
    }
    let first_mb = sizes_mb[0] as f64;
    let last_mb = sizes_mb[last] as f64;
    // With ~256-byte chunks the tree holds n/256 leaves; a seek visits log(n/256) levels.
    let leaves = |mb: f64| mb * 1_048_576.0 / 256.0;
    println!(
        "\nReference growth from {first_mb} MB to {last_mb} MB: O(n) = {:.0}×, O(log n) = {:.2}× (log2 of leaf count).",
        last_mb / first_mb,
        leaves(last_mb).log2() / leaves(first_mb).log2()
    );
}
