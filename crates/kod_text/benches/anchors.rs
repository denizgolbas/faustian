//! ED-S4-04: how long does it take to resolve 10,000 anchors?
//!
//! A ~4 MB code-like file is edited by a random but editor-like history (typing runs, backspaces,
//! deletions, replacements with one or several ranges, pastes). 10,000 anchors are made along the
//! way, half at random places and half near the latest edit. After the history, the bench times
//! resolving all of them, three ways, and prints a Markdown table per history length.
//!
//!     cargo bench -p kod_text --bench anchors
//!     KOD_TEXT_BENCH_EDITS=0,1000 cargo bench -p kod_text --bench anchors   # shorter histories
//!
//! No criterion on purpose: the shared bench kit (criterion + instruction counts) is ED-S4-05.
//! Each resolve figure is over `ROUNDS` rounds; the table shows the fastest round, the median and
//! the 95th percentile.

use std::hint::black_box;
use std::time::Instant;

use kod_text::{Anchor, Author, AuthorId, Bias, Buffer, BufferId, BufferSnapshot, OpId, Rope};

const ANCHORS: usize = 10_000;
const ROUNDS: usize = 201;
const BASE_BYTES: usize = 4 << 20;
const KEYSTROKES: usize = 2_000;
/// ED-S4-04: resolving 10,000 anchors takes at most this long.
const BUDGET_MS: f64 = 2.0;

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
        40..=45 => '\n',
        n => (b'a' + (n % 26) as u8) as char,
    }
}

fn some_text(chars: usize, rng: &mut Rng) -> String {
    (0..chars).map(|_| some_char(rng)).collect()
}

/// Code-like text: lines of 0..100 chars, mostly ASCII, ~5% 2/3/4-byte chars.
fn base_text(bytes: usize, rng: &mut Rng) -> String {
    let mut text = String::with_capacity(bytes + 512);
    while text.len() < bytes {
        for _ in 0..rng.below(100) {
            let ch = some_char(rng);
            text.push(if ch == '\n' { ' ' } else { ch });
        }
        text.push('\n');
    }
    text
}

/// A random char boundary.
fn somewhere(buffer: &Buffer, rng: &mut Rng) -> usize {
    buffer
        .rope()
        .clip_offset(rng.below(buffer.len() + 1), Bias::Left)
}

/// A char boundary at most `reach` bytes from `near`.
fn close_to(buffer: &Buffer, near: usize, reach: usize, rng: &mut Rng) -> usize {
    let low = near.saturating_sub(reach);
    let high = (near + reach).min(buffer.len());
    buffer
        .rope()
        .clip_offset(low + rng.below(high - low + 1), Bias::Left)
}

struct Session {
    buffer: Buffer,
    authors: [AuthorId; 3],
    anchors: Vec<Anchor>,
    rng: Rng,
    /// Operations so far and the target.
    ops: usize,
    target: usize,
    /// Where the latest edit was.
    last: usize,
}

impl Session {
    fn new(base: &str, target: usize) -> Self {
        let mut buffer = Buffer::new(BufferId(1), Rope::from_str(base), Author::Replay).unwrap();
        let authors = [
            buffer.intern_author(Author::User).unwrap(),
            buffer
                .intern_author(Author::Cli {
                    client: "bench-agent".into(),
                })
                .unwrap(),
            buffer
                .intern_author(Author::Disk {
                    attributed_to: None,
                })
                .unwrap(),
        ];
        Session {
            buffer,
            authors,
            anchors: Vec::with_capacity(ANCHORS),
            rng: Rng(0x9E37_79B9_7F4A_7C15 ^ target as u64),
            ops: 0,
            target,
            last: 0,
        }
    }

    fn done(&self) -> bool {
        self.ops >= self.target
    }

    /// One operation, then the anchors that are due: they are spread evenly over the history.
    fn edit(&mut self, author: usize, edits: Vec<(std::ops::Range<usize>, String)>) {
        if self.done() {
            return;
        }
        if let Some((range, text)) = edits.last() {
            self.last = range.start + text.len();
        }
        if self
            .buffer
            .edit(self.authors[author], edits)
            .unwrap()
            .is_some()
        {
            self.ops += 1;
            self.last = self.last.min(self.buffer.len());
            let due = ANCHORS * self.ops / self.target;
            while self.anchors.len() < due {
                self.add_anchor();
            }
        }
    }

    fn add_anchor(&mut self) {
        let position = if self.rng.below(2) == 0 {
            somewhere(&self.buffer, &mut self.rng)
        } else {
            close_to(&self.buffer, self.last, 200, &mut self.rng)
        };
        let bias = if self.rng.below(2) == 0 {
            Bias::Left
        } else {
            Bias::Right
        };
        self.anchors.push(self.buffer.anchor_at(position, bias));
    }

    fn run(&mut self) {
        if self.target == 0 {
            while self.anchors.len() < ANCHORS {
                self.add_anchor();
            }
        }
        while !self.done() {
            match self.rng.below(100) {
                // Typing: 5..40 chars forwards, one operation each, with the odd backspace.
                0..=69 => {
                    let mut at = somewhere(&self.buffer, &mut self.rng);
                    for _ in 0..5 + self.rng.below(36) {
                        if self.rng.below(12) == 0 && at > 0 {
                            let from = self.buffer.rope().clip_offset(at - 1, Bias::Left);
                            self.edit(0, vec![(from..at, String::new())]);
                            at = from;
                        } else {
                            let ch = some_char(&mut self.rng);
                            self.edit(0, vec![(at..at, ch.to_string())]);
                            at += ch.len_utf8();
                        }
                    }
                }
                // Deleting 1..200 bytes.
                70..=84 => {
                    let start = somewhere(&self.buffer, &mut self.rng);
                    let reach = 1 + self.rng.below(200);
                    let end = close_to(&self.buffer, start + reach, 0, &mut self.rng).max(start);
                    self.edit(0, vec![(start..end, String::new())]);
                }
                // An agent replacing up to 300 bytes with up to 300 chars, in 1 or 3 places.
                85..=94 => {
                    let places = if self.rng.below(3) == 0 { 3 } else { 1 };
                    let mut starts: Vec<usize> = (0..places)
                        .map(|_| somewhere(&self.buffer, &mut self.rng))
                        .collect();
                    starts.sort_unstable();
                    let mut edits = Vec::new();
                    for (i, &start) in starts.iter().enumerate() {
                        let limit = starts.get(i + 1).copied().unwrap_or(self.buffer.len());
                        let reach = self.rng.below(300);
                        let end =
                            close_to(&self.buffer, (start + reach).min(limit), 0, &mut self.rng)
                                .clamp(start, limit);
                        let text = some_text(self.rng.below(300), &mut self.rng);
                        edits.push((start..end, text));
                    }
                    self.edit(1, edits);
                }
                // A paste of 1..5 KB.
                _ => {
                    let at = somewhere(&self.buffer, &mut self.rng);
                    let text = some_text(1_000 + self.rng.below(4_000), &mut self.rng);
                    self.edit(2, vec![(at..at, text)]);
                }
            }
        }
    }
}

/// (fastest, median, 95th percentile) in milliseconds of `ROUNDS` runs of `f`.
fn time_ms<R>(mut f: impl FnMut() -> R) -> (f64, f64, f64) {
    let mut rounds: Vec<f64> = (0..ROUNDS)
        .map(|_| {
            let start = Instant::now();
            black_box(f());
            start.elapsed().as_secs_f64() * 1e3
        })
        .collect();
    rounds.sort_by(f64::total_cmp);
    (rounds[0], rounds[ROUNDS / 2], rounds[ROUNDS * 95 / 100])
}

fn cell((min, median, p95): (f64, f64, f64)) -> String {
    format!("{min:.2} / {median:.2} / {p95:.2}")
}

/// Times resolving `anchors` three ways and making as many anchors again; returns the table cells
/// and the two `resolve_many` medians (creation order, document order).
fn measure(snapshot: &BufferSnapshot, anchors: &[Anchor]) -> (String, [f64; 2]) {
    assert_eq!(anchors.len(), ANCHORS);
    let offsets = snapshot.resolve_many(anchors);
    let one_by_one: Vec<usize> = anchors.iter().map(|a| snapshot.resolve(a)).collect();
    assert_eq!(offsets, one_by_one, "resolve_many and resolve disagree");
    // Document order, the way a list of selections or diagnostics is kept sorted.
    let mut in_order = anchors.to_vec();
    in_order.sort_by(|a, b| snapshot.cmp_anchors(a, b));
    assert!(snapshot.resolve_many(&in_order).is_sorted());

    let many = time_ms(|| snapshot.resolve_many(black_box(anchors)));
    let many_sorted = time_ms(|| snapshot.resolve_many(black_box(&in_order)));
    let single = time_ms(|| {
        anchors
            .iter()
            .map(|anchor| snapshot.resolve(black_box(anchor)))
            .sum::<usize>()
    });
    let make = time_ms(|| {
        offsets
            .iter()
            .map(|&offset| snapshot.anchor_at(black_box(offset), Bias::Right).offset() as usize)
            .sum::<usize>()
    });
    let base = anchors
        .iter()
        .filter(|anchor| anchor.insertion() == OpId::BASE)
        .count();
    (
        format!(
            "{}% | {} | {} | {} | {}",
            base * 100 / ANCHORS,
            cell(many),
            cell(many_sorted),
            cell(single),
            cell(make)
        ),
        [many.1, many_sorted.1],
    )
}

/// `ANCHORS` anchors that all sit in text inserted after the base text: the slow case, where
/// every anchor needs the insertion index. `None` if there is no such text.
fn anchors_in_edited_text(snapshot: &BufferSnapshot, rng: &mut Rng) -> Option<Vec<Anchor>> {
    let spans: Vec<_> = snapshot
        .spans_in_range(0..snapshot.len())
        .filter(|span| span.insertion != OpId::BASE)
        .map(|span| span.range)
        .collect();
    if spans.is_empty() {
        return None;
    }
    Some(
        (0..ANCHORS)
            .map(|_| {
                let span = &spans[rng.below(spans.len())];
                let offset = snapshot
                    .rope()
                    .clip_offset(span.start + rng.below(span.len()), Bias::Left)
                    .max(span.start);
                // `Right` at the span's start and `Left` at its end are both tied to the span.
                if offset == span.start || rng.below(2) == 0 {
                    snapshot.anchor_at(offset, Bias::Right)
                } else {
                    snapshot.anchor_at(offset, Bias::Left)
                }
            })
            .collect(),
    )
}

fn main() {
    // A test runner lists the tests first (`--list`, as cargo-nextest does for `--all-targets`):
    // this bench has none, so it answers with an empty list and runs nothing.
    if std::env::args().any(|a| a == "--list") {
        return;
    }
    let histories: Vec<usize> = std::env::var("KOD_TEXT_BENCH_EDITS")
        .unwrap_or_else(|_| "0,1000,10000,100000".into())
        .split(',')
        .map(|s| {
            s.trim()
                .parse()
                .expect("KOD_TEXT_BENCH_EDITS: comma-separated operation counts")
        })
        .collect();

    let base = base_text(BASE_BYTES, &mut Rng(0x2545_F491_4F6C_DD1D));
    println!(
        "{} {}, {} threads available",
        std::env::consts::OS,
        std::env::consts::ARCH,
        std::thread::available_parallelism().map_or(0, |n| n.get())
    );
    println!(
        "\nBase text: {} bytes, {} lines. {ANCHORS} anchors, {ROUNDS} rounds; times are fastest / median / p95 in ms.",
        base.len(),
        base.lines().count()
    );
    println!(
        "Each history ends with {KEYSTROKES} keystrokes timed one by one. \"Along the history\": anchors made while editing, half at random places, half near the latest edit. \"Edited text only\": every anchor sits in text inserted after the file was opened.\n"
    );
    println!(
        "| operations | fragments (tombstones) | key digits mean / max | history: µs per operation | keystroke: median / p95 µs | anchors | in base text | `resolve_many`, creation order | `resolve_many`, document order | {ANCHORS} × `resolve` | {ANCHORS} × `anchor_at` |"
    );
    println!("|---:|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|");

    // Worst medians: [creation order, document order].
    let mut worst = [0.0f64; 2];
    for &target in &histories {
        let mut session = Session::new(&base, target);
        let start = Instant::now();
        session.run();
        let per_op = if target == 0 {
            0.0
        } else {
            start.elapsed().as_secs_f64() * 1e6 / session.ops as f64
        };

        // 2,000 more keystrokes in one place, timed one by one.
        let mut keystrokes = Vec::with_capacity(KEYSTROKES);
        let first = somewhere(&session.buffer, &mut session.rng);
        for at in first..first + KEYSTROKES {
            let start = Instant::now();
            black_box(
                session
                    .buffer
                    .edit(session.authors[0], [(at..at, "x")])
                    .unwrap(),
            );
            keystrokes.push(start.elapsed().as_secs_f64() * 1e6);
        }
        keystrokes.sort_by(f64::total_cmp);

        let snapshot = session.buffer.snapshot();
        let stats = snapshot.stats();
        assert_eq!(
            stats.rekeys, 0,
            "a plain editing history never renumbers keys"
        );
        let sizes = format!(
            "| {} | {} ({}) | {:.2} / {} | {:.1} | {:.1} / {:.1} |",
            session.ops + KEYSTROKES,
            stats.fragments,
            stats.tombstones,
            stats.total_key_digits as f64 / stats.fragments.max(1) as f64,
            stats.max_key_digits,
            per_op,
            keystrokes[KEYSTROKES / 2],
            keystrokes[KEYSTROKES * 95 / 100],
        );

        let (cells, medians) = measure(&snapshot, &session.anchors);
        worst = [worst[0].max(medians[0]), worst[1].max(medians[1])];
        println!("{sizes} along the history | {cells} |");
        if let Some(anchors) = anchors_in_edited_text(&snapshot, &mut session.rng) {
            let (cells, medians) = measure(&snapshot, &anchors);
            worst = [worst[0].max(medians[0]), worst[1].max(medians[1])];
            println!("| | | | | | edited text only | {cells} |");
        }
    }

    let verdict = |ms: f64| {
        if ms <= BUDGET_MS {
            "within budget"
        } else {
            "OVER BUDGET"
        }
    };
    println!(
        "\nBudget (ED-S4-04): `resolve_many` of {ANCHORS} anchors in at most {BUDGET_MS} ms. Worst median on this machine:"
    );
    println!(
        "- anchors in document order: {:.2} ms, {}",
        worst[1],
        verdict(worst[1])
    );
    println!(
        "- anchors in creation (shuffled) order: {:.2} ms, {}",
        worst[0],
        verdict(worst[0])
    );
}
