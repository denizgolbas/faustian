//! ED-S4-07: what does one keystroke cost at 1, 10, 100 and 1,000 cursors?
//!
//! One keystroke is the whole command: resolve the selections (anchors → offsets), build the
//! ranges, make the one `Operation::Edit` in the buffer, and anchor the new cursors.
//!
//! Cases: two files (`small`: ~100 KB; `large`: ~4 MB, ~100k lines of code-like text), each
//! `fresh` (as opened) or `edited` (after 10,000 random edits by another author, so the fragment
//! tree has ~20,000 fragments and many tombstones). Cursors sit at line ends spread evenly over
//! the file. Each case types `KEYS` characters, then deletes them with `KEYS` backspaces, and
//! times every keystroke on its own.
//!
//!     cargo bench -p kod_select --bench multi_cursor                 # wall clock, Markdown
//!     cargo bench -p kod_select --bench multi_cursor -- --instr large edited 100 type 200
//!
//! The second form runs one case without timing (setup, then 200 keystrokes) for an instruction
//! counter: run it under `valgrind --tool=cachegrind --cache-sim=no` with 0 and with 200 keys;
//! the difference divided by 200 is the instructions per keystroke
//! (`ci/kod/instr-multi-cursor.sh`). No criterion on purpose: the shared bench kit is ED-S4-05.

use std::hint::black_box;
use std::time::Instant;

use kod_select::text::{Author, AuthorId, Bias, Buffer, BufferId, Point, Rope};
use kod_select::{SelectionSet, delete_backward, insert_at_selections};

const KEYS: usize = 200;
const HISTORY: usize = 10_000;
const CURSORS: [usize; 4] = [1, 10, 100, 1000];

/// plan/04-editor-core-deep.md §5.1: ≤ 2 ms + 10 µs per extra cursor.
fn budget_us(cursors: usize) -> f64 {
    2000.0 + 10.0 * (cursors as f64 - 1.0)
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

fn some_char(rng: &mut Rng) -> char {
    match rng.below(200) {
        0..=3 => 'é',
        4..=6 => '€',
        7..=9 => '😀',
        10..=39 => ' ',
        n => (b'a' + (n % 26) as u8) as char,
    }
}

/// Code-like text: lines of 0..80 chars, mostly ASCII, ~5% 2/3/4-byte chars.
fn base_text(bytes: usize, rng: &mut Rng) -> String {
    let mut text = String::with_capacity(bytes + 512);
    while text.len() < bytes {
        for _ in 0..rng.below(80) {
            text.push(some_char(rng));
        }
        text.push('\n');
    }
    text
}

struct Case {
    buffer: Buffer,
    user: AuthorId,
    sel: SelectionSet,
}

fn setup(file: &str, history: &str, cursors: usize) -> Case {
    let bytes = match file {
        "small" => 100 << 10,
        "large" => 4 << 20,
        _ => panic!("file is small or large"),
    };
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15 ^ bytes as u64);
    let base = base_text(bytes, &mut rng);
    let mut buffer = Buffer::new(BufferId(1), Rope::from_str(&base), Author::Replay).unwrap();
    let user = buffer.intern_author(Author::User).unwrap();
    let agent = buffer
        .intern_author(Author::Cli {
            client: "bench-agent".into(),
        })
        .unwrap();
    match history {
        "fresh" => {}
        "edited" => {
            for _ in 0..HISTORY {
                let at = buffer
                    .rope()
                    .clip_offset(rng.below(buffer.len()), Bias::Left);
                if rng.below(2) == 0 {
                    let text: String = (0..1 + rng.below(8)).map(|_| some_char(&mut rng)).collect();
                    buffer.edit(agent, [(at..at, text)]).unwrap();
                } else {
                    let end = buffer
                        .rope()
                        .clip_offset((at + 1 + rng.below(8)).min(buffer.len()), Bias::Right);
                    buffer.edit(agent, [(at..end, "")]).unwrap();
                }
            }
        }
        _ => panic!("history is fresh or edited"),
    }
    let rows = buffer.rope().max_point().row + 1;
    let step = (rows as usize / cursors).max(1) as u32;
    let rope = buffer.rope();
    let ends: Vec<_> = (0..cursors as u32)
        .map(|i| {
            let row = (i * step).min(rows - 1);
            let o = rope.point_to_offset(Point::new(row, rope.line_len(row)));
            o..o
        })
        .collect();
    let sel = SelectionSet::from_offsets(&buffer, ends);
    assert_eq!(sel.len(), cursors, "cursors on distinct lines");
    Case { buffer, user, sel }
}

const TYPED: &[&str] = &["a", "b", "c", "(", ")", " ", "é", "x"];

fn type_key(case: &mut Case, i: usize) {
    let step = insert_at_selections(
        &mut case.buffer,
        &mut case.sel,
        TYPED[i % TYPED.len()],
        case.user,
    );
    black_box(step.expect("an edit"));
}

fn backspace(case: &mut Case) {
    let step = delete_backward(&mut case.buffer, &mut case.sel, case.user);
    black_box(step.expect("an edit"));
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    sorted[((sorted.len() - 1) as f64 * p).round() as usize]
}

fn instr(args: &[String]) {
    let [file, history, cursors, kind, keys] = args else {
        panic!("--instr <small|large> <fresh|edited> <cursors> <type|backspace> <keys>");
    };
    let cursors: usize = cursors.parse().unwrap();
    let keys: usize = keys.parse().unwrap();
    assert!(keys <= KEYS);
    let mut case = setup(file, history, cursors);
    match kind.as_str() {
        "type" => {
            for i in 0..keys {
                type_key(&mut case, i);
            }
        }
        "backspace" => {
            // Setup types KEYS characters whatever `keys` is, so the runs differ only in the
            // measured backspaces.
            for i in 0..KEYS {
                type_key(&mut case, i);
            }
            for _ in 0..keys {
                backspace(&mut case);
            }
        }
        _ => panic!("kind is type or backspace"),
    }
    black_box(case.buffer.len());
}

fn main() {
    // A test runner lists the tests first (`--list`, as cargo-nextest does for `--all-targets`):
    // this bench has none, so it answers with an empty list and runs nothing.
    if std::env::args().any(|a| a == "--list") {
        return;
    }
    let args: Vec<String> = std::env::args()
        .skip(1)
        .filter(|a| a != "--bench")
        .collect();
    if args.first().map(String::as_str) == Some("--instr") {
        instr(&args[1..]);
        return;
    }

    println!(
        "### ED-S4-07: one keystroke at N cursors (µs per keystroke, {KEYS} keystrokes each)\n"
    );
    println!(
        "Budget (plan/04 §5.1): ≤ 2 ms + 10 µs per extra cursor. Release build, one thread.\n"
    );
    println!(
        "| file | history | fragments | cursors | key | p50 | p95 | max | budget | p95 within |"
    );
    println!("|---|---|---:|---:|---|---:|---:|---:|---:|---|");
    for file in ["small", "large"] {
        for history in ["fresh", "edited"] {
            for cursors in CURSORS {
                let mut case = setup(file, history, cursors);
                let fragments = case.buffer.stats().fragments;
                let mut typed = Vec::with_capacity(KEYS);
                for i in 0..KEYS {
                    let t = Instant::now();
                    type_key(&mut case, i);
                    typed.push(t.elapsed().as_secs_f64() * 1e6);
                }
                let mut deleted = Vec::with_capacity(KEYS);
                for _ in 0..KEYS {
                    let t = Instant::now();
                    backspace(&mut case);
                    deleted.push(t.elapsed().as_secs_f64() * 1e6);
                }
                for (key, mut times) in [("type", typed), ("backspace", deleted)] {
                    times.sort_by(f64::total_cmp);
                    let p95 = percentile(&times, 0.95);
                    let budget = budget_us(cursors);
                    println!(
                        "| {file} | {history} | {fragments} | {cursors} | {key} | {:.1} | {:.1} | {:.1} | {:.0} | {} |",
                        percentile(&times, 0.5),
                        p95,
                        times[times.len() - 1],
                        budget,
                        if p95 <= budget { "yes" } else { "**no**" },
                    );
                }
            }
        }
    }
}
