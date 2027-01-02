//! z68jk3 (ED-S4-14): the core's share of the plan/09 budgets the S4 report rules on (B4a, B5,
//! B12, B20–B23). The 1 GB budgets B9–B11 are `kod_bigfile`'s probe (1p6q73).
//!
//! The core has no window, so none of these is a whole budget: each probe times only the
//! editor-core work inside it, and the report says so next to each number. The driver is
//! `examples/budgets.rs`; it runs each probe in a child process of its own and prints JSON.
//!
//! | probe | budget (plan/09) | what is timed here |
//! |---|---|---|
//! | `b4a` | typing, input → GPU submit, p95 ≤ 2 ms | one keystroke at one cursor (`kod_select`), 1,000-line file, 200 keys |
//! | `b5` | the same in a 100k-line file | the same, 100,000-line file |
//! | `b12` | 50 MB: open → highlighted first frame ≤ 300 ms, memory ≤ 2× file | rope from the file (all cores) + tree-sitter on the first screen's window; process memory |
//! | `b20` | keystroke with 1,000 hunks: hunk bookkeeping ≤ 0.05 ms | after a keystroke: find the hunk at the cursor among 1,000 anchored hunks and mark it dirty |
//! | `b21` | full diff, 100k lines vs HEAD, 1,000 hunks ≤ 100 ms | `kod_diff::diff_texts` of the two texts |
//! | `b22` | review-all, 500 files / 10,000 hunks: first frame ≤ 200 ms; ≤ 150 MB | the hunks of the first screen's files; all 10,000 hunks on all cores; memory of the hunk lists |
//! | `b23` | ACP edit event → hunk visible ≤ 100 ms | an agent's edit into an open 100k-line buffer, then the diff of the buffer against HEAD |

use std::hint::black_box;
use std::ops::Range;
use std::time::Instant;

use kod_rope::{Bias, CancelFlag, Point, Rope};
use kod_select::{SelectionSet, insert_at_selections};
use kod_syntax::{ParseOutcome, ParseScope};
use kod_text::{Anchor, Author, Buffer, BufferId};

use crate::{MB, Rng, mem};

/// Keystrokes per typing probe (plan/09 B4a: 200 keys).
pub const KEYS: usize = 200;
/// Rounds of the probes that time one call (B21, B22, B23).
pub const ROUNDS: usize = 10;

const TYPED: &[&str] = &["a", "b", "x", " ", "(", "é", "€", "😀"];

/// One probe's result: the samples (ms) and named extra values.
pub struct Probe {
    pub samples: Vec<f64>,
    pub extra: Vec<(&'static str, f64)>,
}

fn ms(since: Instant) -> f64 {
    since.elapsed().as_secs_f64() * 1e3
}

// ---------------------------------------------------------------------------------------------
// Inputs
// ---------------------------------------------------------------------------------------------

/// Code-like text of exactly `lines` lines (0..100 chars each, ~5% non-ASCII), every line ended
/// by `\n`. The same shape as [`crate::code_text`], counted in lines.
pub fn code_lines(lines: usize) -> String {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15 ^ lines as u64);
    let mut text = String::with_capacity(lines * 52);
    for _ in 0..lines {
        for _ in 0..rng.below(100) {
            text.push(match rng.below(200) {
                0..=3 => 'é',
                4..=6 => '€',
                7..=9 => '😀',
                10..=39 => ' ',
                n => (b'a' + (n % 26) as u8) as char,
            });
        }
        text.push('\n');
    }
    text
}

/// Exactly `lines` lines of the a2nmkz synthetic TypeScript, starting at fixture unit `first`
/// (so files built from different `first` differ).
pub fn ts_lines(first: usize, lines: usize) -> String {
    let mut text = String::new();
    let (mut i, mut have) = (first, 0);
    while have < lines {
        let from = text.len();
        kod_syntax::fixture::unit(&mut text, i);
        have += text[from..].bytes().filter(|&b| b == b'\n').count();
        i += 1;
    }
    let cut = text
        .match_indices('\n')
        .nth(lines - 1)
        .map_or(text.len(), |(i, _)| i + 1);
    text.truncate(cut);
    text
}

/// `old` with `hunks` changes, one every `spacing` lines starting at `spacing / 2`: a line
/// changed, two lines added, a line removed, or three lines rewritten, in turn. With
/// `spacing = 50, hunks = 200` this is the kit's `diff_10kloc_200hunks` copy.
pub fn changed_copy(old: &str, spacing: usize, hunks: usize) -> String {
    let lines: Vec<&str> = old.split_inclusive('\n').collect();
    let mut new = String::with_capacity(old.len() + 64 * hunks);
    let mut row = 0;
    while row < lines.len() {
        let k = row / spacing;
        if row % spacing == spacing / 2 && k < hunks {
            match k % 4 {
                0 => {
                    new.push_str(&format!("  // changed {k}\n"));
                    row += 1;
                }
                1 => {
                    new.push_str(lines[row]);
                    new.push_str(&format!(
                        "  const added{k}a = {k};\n  const added{k}b = {k} * 2;\n"
                    ));
                    row += 1;
                }
                2 => row += 1,
                _ => {
                    for j in 0..3 {
                        new.push_str(&format!("  rewritten({k}, {j});\n"));
                    }
                    row += 3;
                }
            }
        } else {
            new.push_str(lines[row]);
            row += 1;
        }
    }
    new
}

/// B21 / B23: 100,000 lines and a copy with 1,000 hunks (one every 100 lines).
pub const BIG_LINES: usize = 100_000;
pub const BIG_HUNKS: usize = 1_000;

pub fn big_diff_inputs() -> (String, String) {
    let old = ts_lines(0, BIG_LINES);
    let new = changed_copy(&old, BIG_LINES / BIG_HUNKS, BIG_HUNKS);
    (old, new)
}

/// B22: 500 files of 2,000 lines, 20 hunks each (10,000 hunks).
pub const REVIEW_FILES: usize = 500;
pub const REVIEW_LINES: usize = 2_000;
pub const REVIEW_HUNKS: usize = 20;
/// Files with hunks on the first screen of review-all: 60 rows of hunks and their context reach
/// into the third file (20 hunks per file); 2 screens are materialised (plan/04-deep §5.3), so 6.
pub const REVIEW_FIRST_FILES: usize = 6;

pub fn review_file(f: usize) -> (String, String) {
    let old = ts_lines(f * 40, REVIEW_LINES);
    let new = changed_copy(&old, REVIEW_LINES / REVIEW_HUNKS, REVIEW_HUNKS);
    (old, new)
}

// ---------------------------------------------------------------------------------------------
// Probes
// ---------------------------------------------------------------------------------------------

/// B4a / B5: `KEYS` keystrokes at one cursor at the end of the middle line of a `lines`-line
/// file; each sample is one `insert_at_selections` (buffer edit + selection update).
pub fn typing(lines: usize) -> Probe {
    let mut buffer = Buffer::new(
        BufferId(1),
        Rope::from_str(&code_lines(lines)),
        Author::Replay,
    )
    .unwrap();
    let user = buffer.intern_author(Author::User).unwrap();
    let row = (lines / 2) as u32;
    let at = buffer
        .rope()
        .point_to_offset(Point::new(row, buffer.rope().line_len(row)));
    let mut sel = SelectionSet::from_offsets(&buffer, std::iter::once(at..at));
    let samples = (0..KEYS)
        .map(|i| {
            let t = Instant::now();
            black_box(insert_at_selections(
                &mut buffer,
                &mut sel,
                TYPED[i % TYPED.len()],
                user,
            ));
            ms(t)
        })
        .collect();
    Probe {
        samples,
        extra: vec![("lines", lines as f64), ("bytes", buffer.len() as f64)],
    }
}

/// B12: opens `path` (a 50 MB TypeScript file) into a rope on all cores, then parses the first
/// screen (rows 0..60) with tree-sitter's window parse. One sample: open + window parse. Memory:
/// the process memory added, as a multiple of the file.
pub fn open_highlighted(path: &std::path::Path) -> Probe {
    let file_bytes = std::fs::metadata(path).expect("stat").len() as f64;
    let mut parser = kod_syntax::new_parser(&kod_syntax::typescript());
    let before = mem::bytes();
    let sampler = mem::Sampler::start();
    let t = Instant::now();
    let rope = Rope::from_reader_parallel(
        std::fs::File::open(path).expect("open"),
        0,
        &CancelFlag::default(),
    )
    .expect("valid UTF-8");
    let open_ms = ms(t);
    let tw = Instant::now();
    let tree = match kod_syntax::parse(
        &mut parser,
        &rope,
        None,
        &ParseScope::Window { rows: 0..60 },
        &CancelFlag::default(),
        None,
    ) {
        ParseOutcome::Partial { tree, .. } | ParseOutcome::Done(tree) => tree,
        ParseOutcome::Cancelled => panic!("no cancel, no deadline"),
    };
    let window_ms = ms(tw);
    let total = ms(t);
    let peak = sampler.finish();
    let after = mem::bytes();
    black_box((&rope, &tree));
    Probe {
        samples: vec![total],
        extra: vec![
            ("file_bytes", file_bytes),
            ("open_ms", open_ms),
            ("window_parse_ms", window_ms),
            ("mem_added_bytes", after.saturating_sub(before) as f64),
            (
                "mem_added_x_file",
                after.saturating_sub(before) as f64 / file_bytes,
            ),
            ("peak_added_bytes", peak.saturating_sub(before) as f64),
        ],
    }
}

/// B20: a 100,000-line buffer with 1,000 hunks held as anchor pairs (sorted). Each sample is the
/// main-thread bookkeeping after one keystroke (the keystroke itself is B5's): find the hunk at
/// or after the cursor by binary search over the hunk start anchors and mark it dirty (a re-diff
/// of that span goes to the background). The cursor moves to a random place every 10 keys.
pub fn hunk_bookkeeping() -> Probe {
    let lines = BIG_LINES;
    let mut buffer = Buffer::new(
        BufferId(1),
        Rope::from_str(&code_lines(lines)),
        Author::Replay,
    )
    .unwrap();
    let user = buffer.intern_author(Author::User).unwrap();
    let spacing = lines / BIG_HUNKS;
    let hunks: Vec<(Anchor, Anchor)> = (0..BIG_HUNKS)
        .map(|k| {
            let row = (k * spacing + spacing / 2) as u32;
            let start = buffer.rope().point_to_offset(Point::new(row, 0));
            let end = buffer.rope().point_to_offset(Point::new(row + 3, 0));
            (
                buffer.anchor_at(start, Bias::Left),
                buffer.anchor_at(end, Bias::Right),
            )
        })
        .collect();
    let mut dirty = vec![false; hunks.len()];
    let mut rng = Rng(0x1234_5678_9ABC_DEF1);
    let mut at = 0;
    let mut samples = Vec::with_capacity(KEYS);
    for i in 0..KEYS {
        if i % 10 == 0 {
            at = buffer
                .rope()
                .clip_offset(rng.below(buffer.len()), Bias::Left);
        }
        let text = TYPED[i % TYPED.len()];
        buffer.edit(user, [(at..at, text)]).unwrap();
        at += text.len();
        let t = Instant::now();
        // The first hunk whose end is at or after the cursor.
        let k = hunks.partition_point(|(_, end)| buffer.resolve(end) < at);
        if let Some((start, _)) = hunks.get(k)
            && buffer.resolve(start) <= at
        {
            dirty[k] = true;
        }
        black_box(&dirty);
        samples.push(ms(t));
    }
    Probe {
        samples,
        extra: vec![
            ("hunks", hunks.len() as f64),
            ("dirty", dirty.iter().filter(|&&d| d).count() as f64),
        ],
    }
}

/// B21: `ROUNDS` full diffs of the 100,000-line pair (1,000 hunks).
pub fn full_diff() -> Probe {
    let (old, new) = big_diff_inputs();
    let mut hunks = 0;
    let samples = (0..ROUNDS)
        .map(|_| {
            let t = Instant::now();
            hunks = black_box(kod_diff::diff_texts(&old, &new)).len();
            ms(t)
        })
        .collect();
    Probe {
        samples,
        extra: vec![("lines", BIG_LINES as f64), ("hunks", hunks as f64)],
    }
}

/// Hunks kept for review-all: `(u32 row, u32 len)` pairs on both sides (plan/04-deep §5.3).
type CompactHunk = [u32; 4];

fn compact(old: &str, new: &str) -> Vec<CompactHunk> {
    kod_diff::diff_texts(old, new)
        .into_iter()
        .map(|h| {
            [
                h.before_rows.start,
                h.before_rows.end - h.before_rows.start,
                h.after_rows.start,
                h.after_rows.end - h.after_rows.start,
            ]
        })
        .collect()
}

/// B22: the samples are the hunks of the first `REVIEW_FIRST_FILES` files (the first frame's
/// share), one thread. Extra: all 500 files on all cores (texts read one file at a time and
/// dropped, as review-all would), and the memory the 10,000 kept hunks add.
pub fn review_all(texts: &[(String, String)]) -> Probe {
    use rayon::prelude::*;
    let samples = (0..ROUNDS)
        .map(|_| {
            let t = Instant::now();
            for (old, new) in &texts[..REVIEW_FIRST_FILES] {
                black_box(compact(old, new));
            }
            ms(t)
        })
        .collect();
    let before = mem::bytes();
    let t = Instant::now();
    let all: Vec<Vec<CompactHunk>> = texts.par_iter().map(|(o, n)| compact(o, n)).collect();
    let all_ms = ms(t);
    let after = mem::bytes();
    let hunks: usize = all.iter().map(Vec::len).sum();
    black_box(&all);
    Probe {
        samples,
        extra: vec![
            ("files", texts.len() as f64),
            ("hunks", hunks as f64),
            ("all_files_ms", all_ms),
            ("threads", rayon::current_num_threads() as f64),
            ("hunks_mem_added_bytes", after.saturating_sub(before) as f64),
        ],
    }
}

/// B23: an open 100,000-line buffer whose HEAD text is the B21 `old`; each sample is one agent
/// edit (20 lines replaced at a random place) followed by the diff of the buffer's text against
/// HEAD: `Buffer::edit`, the rope to a string, `diff_texts` of the whole file (no trimming, no
/// incremental re-diff: the upper bound of plan/04-deep §5.3's path).
pub fn acp_edit_to_hunk() -> Probe {
    let (head, _) = big_diff_inputs();
    let mut buffer = Buffer::new(BufferId(1), Rope::from_str(&head), Author::Replay).unwrap();
    let agent = buffer
        .intern_author(Author::Cli {
            client: "acp-agent".into(),
        })
        .unwrap();
    let mut rng = Rng(0x0BAD_C0DE_1234_5678);
    let replacement: String = (0..20).map(|j| format!("  agentLine({j});\n")).collect();
    let mut hunks = 0;
    let samples = (0..ROUNDS)
        .map(|_| {
            let rows = buffer.rope().max_point().row;
            let row = rng.below(rows as usize - 20) as u32;
            let range: Range<usize> = buffer.rope().point_to_offset(Point::new(row, 0))
                ..buffer.rope().point_to_offset(Point::new(row + 20, 0));
            let t = Instant::now();
            buffer.edit(agent, [(range, replacement.as_str())]).unwrap();
            let now = buffer.rope().to_string();
            hunks = black_box(kod_diff::diff_texts(&head, &now)).len();
            ms(t)
        })
        .collect();
    Probe {
        samples,
        extra: vec![("lines", BIG_LINES as f64), ("hunks_after", hunks as f64)],
    }
}

/// B12's file: at least 50 MB of the synthetic TypeScript.
pub fn b12_text() -> String {
    kod_syntax::fixture::by_bytes(50 * MB)
}

/// (min, median, p95, max) of `samples`; p95 by nearest rank.
pub fn stats(samples: &[f64]) -> (f64, f64, f64, f64) {
    let mut s = samples.to_vec();
    s.sort_by(f64::total_cmp);
    let rank = |q: f64| s[((q * s.len() as f64).ceil() as usize).clamp(1, s.len()) - 1];
    let median = if s.len() % 2 == 1 {
        s[s.len() / 2]
    } else {
        (s[s.len() / 2 - 1] + s[s.len() / 2]) / 2.0
    };
    (s[0], median, rank(0.95), s[s.len() - 1])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_lines_has_the_line_count() {
        assert_eq!(code_lines(1_000).lines().count(), 1_000);
    }

    #[test]
    fn ts_lines_has_the_line_count_and_files_differ() {
        let a = ts_lines(0, 2_000);
        assert_eq!(a.lines().count(), 2_000);
        assert_ne!(a, ts_lines(40, 2_000));
    }

    #[test]
    fn changed_copy_matches_the_kit_fixture() {
        let (old, new) = crate::diff_inputs();
        assert_eq!(changed_copy(&old, 50, 200), new);
    }

    #[test]
    fn big_pair_has_100k_lines_and_1000_hunks() {
        let (old, new) = big_diff_inputs();
        assert_eq!(old.lines().count(), BIG_LINES);
        let hunks = kod_diff::diff_texts(&old, &new);
        assert_eq!(hunks.len(), BIG_HUNKS);
        assert_eq!(kod_diff::apply_hunks(&old, &new, &hunks), new);
    }

    #[test]
    fn review_files_have_20_hunks_each() {
        for f in [0, 1, REVIEW_FILES - 1] {
            let (old, new) = review_file(f);
            assert_eq!(kod_diff::diff_texts(&old, &new).len(), REVIEW_HUNKS);
        }
    }

    #[test]
    fn probes_run_small() {
        assert_eq!(typing(100).samples.len(), KEYS);
        let texts: Vec<_> = (0..REVIEW_FIRST_FILES + 1).map(review_file).collect();
        let p = review_all(&texts);
        assert_eq!(p.samples.len(), ROUNDS);
    }

    #[test]
    fn stats_by_nearest_rank() {
        let s: Vec<f64> = (1..=20).map(f64::from).collect();
        assert_eq!(stats(&s), (1.0, 10.5, 19.0, 20.0));
    }
}
