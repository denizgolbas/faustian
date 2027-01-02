//! ED-S4-11: the S4 measurement kit for the plan/04 round-1 §8 list.
//!
//! Every scenario here is run two ways from the same code:
//! - **wall clock** with criterion (`benches/s4.rs`): Linux and Windows CI;
//! - **instruction counts** under valgrind cachegrind (`src/bin/kod_bench_instr.rs` and
//!   `scripts/instr-kit.sh`): Linux CI. The driver runs a scenario's setup, then `n` units; the
//!   script runs it with `n = 0` and `n = units`, so (difference / units) is the cost of one unit
//!   without the setup. Setups are deterministic (fixed seeds, one thread), so the counts repeat.
//!
//! The §8 list (plan/04-editor-core.md §8) and where each item is measured:
//!
//! | §8 item | here | elsewhere |
//! |---|---|---|
//! | open 1 MB / 100 MB / 1 GB: time, memory | `open_*`, `examples/open_mem.rs` | 1 GB: `kod_bigfile` (1p6q73) |
//! | 10,000 single-char inserts at random positions | `rope_insert_*`, `buffer_insert_*` | |
//! | 100 cursors typing | `multi_cursor_100_*` | wall clock in detail: c82jnn |
//! | snapshot clone cost | `snapshot_clone_*`, `edit_with_snapshot_held_1mb` | |
//! | anchor resolve, 10,000 anchors | `anchors_10k_*` | wall clock in detail: vpqs1k |
//! | tree-sitter full parse + incremental reparse, 50 kLoC TS | `ts_*` | a2nmkz (real `checker.ts`, memory) |
//! | imara-diff on 10 kLoC with 200 hunks | `diff_10kloc_200hunks` | |
//! | search across a 2 GB monorepo vs `rg` | `examples/search_probe.rs` (wall clock only) | 1 GB single file: 1p6q73 |

use std::collections::BTreeMap;
use std::hint::black_box;
use std::sync::{Mutex, OnceLock};

use kod_rope::{Bias, CancelFlag, Point, Rope};
use kod_select::{SelectionSet, insert_at_selections};
use kod_syntax::{ParseOutcome, ParseScope};
use kod_text::{Anchor, Author, AuthorId, Buffer, BufferId};
use tree_sitter::{Parser, Tree};

pub mod budgets;
pub mod mem;

// ---------------------------------------------------------------------------------------------
// Deterministic inputs
// ---------------------------------------------------------------------------------------------

/// xorshift64*: deterministic, no dependency (the same generator as the other S4 benches).
pub struct Rng(pub u64);

impl Rng {
    pub fn next_u64(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    pub fn below(&mut self, n: usize) -> usize {
        (self.next_u64() % n.max(1) as u64) as usize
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

/// Code-like text of at least `bytes` bytes: lines of 0..100 chars, mostly ASCII, ~5% 2/3/4-byte
/// chars. The same shape as the kod_rope / kod_text / kod_select benches.
pub fn code_text(bytes: usize) -> String {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15 ^ bytes as u64);
    let mut text = String::with_capacity(bytes + 512);
    while text.len() < bytes {
        for _ in 0..rng.below(100) {
            text.push(some_char(&mut rng));
        }
        text.push('\n');
    }
    text
}

/// [`code_text`], built once per size and process (criterion calls setups many times). A
/// `BTreeMap`, not a `HashMap`: a randomly seeded hash would add noise to the instruction counts.
pub fn cached_text(bytes: usize) -> &'static str {
    static CACHE: OnceLock<Mutex<BTreeMap<usize, &'static str>>> = OnceLock::new();
    let mut map = CACHE.get_or_init(Default::default).lock().unwrap();
    map.entry(bytes)
        .or_insert_with(|| Box::leak(code_text(bytes).into_boxed_str()))
}

/// A rope of [`cached_text`], built once per size; cloning it is O(1).
pub fn cached_rope(bytes: usize) -> Rope {
    static CACHE: OnceLock<Mutex<BTreeMap<usize, Rope>>> = OnceLock::new();
    let mut map = CACHE.get_or_init(Default::default).lock().unwrap();
    map.entry(bytes)
        .or_insert_with(|| Rope::from_str(cached_text(bytes)))
        .clone()
}

pub const MB: usize = 1 << 20;

// ---------------------------------------------------------------------------------------------
// Scenarios
// ---------------------------------------------------------------------------------------------

/// One prepared scenario: `step(i)` runs unit `i`.
pub trait Runner {
    fn step(&mut self, i: usize);
}

pub struct Scenario {
    pub name: &'static str,
    /// The round-1 §8 item it answers.
    pub item: &'static str,
    /// What one unit is.
    pub unit: &'static str,
    /// Units per batch: criterion times one batch; the instruction count divides by this.
    pub units: usize,
    /// Whether a unit changes the state (criterion then prepares a fresh state per batch).
    pub mutates: bool,
    /// Whether the instruction kit counts it (no: multi-threaded, or too slow under valgrind).
    pub instr: bool,
    pub prepare: fn() -> Box<dyn Runner>,
}

pub fn scenarios() -> Vec<Scenario> {
    vec![
        Scenario {
            name: "open_1mb",
            item: "open 1 MB",
            unit: "Rope::from_str of 1 MiB, one thread, then drop",
            units: 1,
            mutates: false,
            instr: true,
            prepare: || Box::new(Open(cached_text(MB))),
        },
        Scenario {
            name: "open_10mb",
            item: "open 100 MB (10 MB step for the count)",
            unit: "Rope::from_str of 10 MiB, one thread, then drop",
            units: 1,
            mutates: false,
            instr: true,
            prepare: || Box::new(Open(cached_text(10 * MB))),
        },
        Scenario {
            name: "open_100mb",
            item: "open 100 MB",
            unit: "Rope::from_str of 100 MiB, one thread, then drop",
            units: 1,
            mutates: false,
            instr: false,
            prepare: || Box::new(Open(cached_text(100 * MB))),
        },
        Scenario {
            name: "open_100mb_parallel",
            item: "open 100 MB",
            unit: "Rope::from_reader_parallel of 100 MiB (all cores), then drop",
            units: 1,
            mutates: false,
            instr: false,
            prepare: || Box::new(OpenParallel(cached_text(100 * MB))),
        },
        Scenario {
            name: "rope_insert_random_1mb",
            item: "10,000 single-char inserts at random positions",
            unit: "Rope::replace(at..at, one char), random char boundary",
            units: 10_000,
            mutates: true,
            instr: true,
            prepare: || Box::new(RopeInsert::new(MB)),
        },
        Scenario {
            name: "buffer_insert_random_1mb",
            item: "10,000 single-char inserts at random positions",
            unit: "Buffer::edit (kod_text, fragments + op log) of one char, random place",
            units: 10_000,
            mutates: true,
            instr: true,
            prepare: || Box::new(BufferInsert::new(MB, false)),
        },
        Scenario {
            name: "buffer_insert_random_10mb",
            item: "10,000 single-char inserts at random positions",
            unit: "Buffer::edit of one char, random place, 10 MiB file",
            units: 10_000,
            mutates: true,
            instr: true,
            prepare: || Box::new(BufferInsert::new(10 * MB, false)),
        },
        Scenario {
            name: "multi_cursor_100_fresh",
            item: "100 cursors typing",
            unit: "one keystroke at 100 cursors (kod_select), 4 MiB file as opened",
            units: 200,
            mutates: true,
            instr: true,
            prepare: || Box::new(MultiCursor::new(100, false)),
        },
        Scenario {
            name: "multi_cursor_100_edited",
            item: "100 cursors typing",
            unit: "one keystroke at 100 cursors, 4 MiB file after 10,000 edits",
            units: 200,
            mutates: true,
            instr: true,
            prepare: || Box::new(MultiCursor::new(100, true)),
        },
        Scenario {
            name: "snapshot_clone_1mb",
            item: "snapshot clone cost",
            unit: "Buffer::snapshot() then drop, 1 MiB file as opened",
            units: 1_000_000,
            mutates: false,
            instr: true,
            prepare: || Box::new(SnapshotClone(BufferInsert::new(MB, false).buffer)),
        },
        Scenario {
            name: "snapshot_clone_edited",
            item: "snapshot clone cost",
            unit: "Buffer::snapshot() then drop, 4 MiB file after 10,000 edits",
            units: 1_000_000,
            mutates: false,
            instr: true,
            prepare: || Box::new(SnapshotClone(edited_buffer(4 * MB, 10_000).0)),
        },
        Scenario {
            name: "edit_with_snapshot_held_1mb",
            item: "snapshot clone cost",
            unit: "snapshot(), one-char Buffer::edit (copies the shared path), drop: compare with buffer_insert_random_1mb",
            units: 10_000,
            mutates: true,
            instr: true,
            prepare: || Box::new(BufferInsert::new(MB, true)),
        },
        Scenario {
            name: "anchors_10k_sorted",
            item: "anchor resolve, 10,000 anchors",
            unit: "resolve_many of 10,000 anchors in document order, 4 MiB file, 12,000-op history",
            units: 10,
            mutates: false,
            instr: true,
            prepare: || Box::new(Anchors::new(true)),
        },
        Scenario {
            name: "anchors_10k_mixed",
            item: "anchor resolve, 10,000 anchors",
            unit: "resolve_many of 10,000 anchors in the order they were made",
            units: 10,
            mutates: false,
            instr: true,
            prepare: || Box::new(Anchors::new(false)),
        },
        Scenario {
            name: "ts_full_parse_50kloc",
            item: "tree-sitter full parse, 50 kLoC TS",
            unit: "full parse of 50,000 lines of synthetic TypeScript from the rope",
            units: 1,
            mutates: false,
            instr: true,
            prepare: || Box::new(TsFull::new()),
        },
        Scenario {
            name: "ts_reparse_50kloc",
            item: "tree-sitter incremental reparse, 50 kLoC TS",
            unit: "one-char edit (rope + tree.edit) + incremental reparse",
            units: 20,
            mutates: true,
            instr: true,
            prepare: || Box::new(TsReparse::new()),
        },
        Scenario {
            name: "diff_10kloc_200hunks",
            item: "imara-diff on a 10 kLoC file with 200 hunks",
            unit: "kod_diff::diff_texts (imara-diff histogram, interned lines, byte ranges)",
            units: 1,
            mutates: false,
            instr: true,
            prepare: || Box::new(Diff::new()),
        },
    ]
}

pub fn find(name: &str) -> Option<Scenario> {
    scenarios().into_iter().find(|s| s.name == name)
}

/// Runs `n` units of a scenario after its setup (the instruction counter's body).
pub fn run_units(scenario: &Scenario, n: usize) {
    let mut runner = (scenario.prepare)();
    for i in 0..n {
        runner.step(i);
    }
    black_box(&runner);
}

// --- open ------------------------------------------------------------------------------------

struct Open(&'static str);

impl Runner for Open {
    fn step(&mut self, _: usize) {
        black_box(Rope::from_str(black_box(self.0)));
    }
}

struct OpenParallel(&'static str);

impl Runner for OpenParallel {
    fn step(&mut self, _: usize) {
        let rope = Rope::from_reader_parallel(self.0.as_bytes(), 0, &CancelFlag::default())
            .expect("valid UTF-8");
        black_box(rope);
    }
}

// --- inserts ---------------------------------------------------------------------------------

const INSERTED: &[&str] = &["a", "b", "x", " ", "(", "é", "€", "😀"];

struct RopeInsert {
    rope: Rope,
    rng: Rng,
}

impl RopeInsert {
    fn new(bytes: usize) -> Self {
        RopeInsert {
            rope: cached_rope(bytes),
            rng: Rng(0xD1B5_4A32_D192_ED03),
        }
    }
}

impl Runner for RopeInsert {
    fn step(&mut self, i: usize) {
        let at = self
            .rope
            .clip_offset(self.rng.below(self.rope.len() + 1), Bias::Left);
        self.rope
            .replace(at..at, INSERTED[i % INSERTED.len()])
            .expect("`at` is clipped to a char boundary");
    }
}

pub struct BufferInsert {
    pub buffer: Buffer,
    user: AuthorId,
    rng: Rng,
    hold_snapshot: bool,
}

impl BufferInsert {
    fn new(bytes: usize, hold_snapshot: bool) -> Self {
        let mut buffer = Buffer::new(BufferId(1), cached_rope(bytes), Author::Replay).unwrap();
        let user = buffer.intern_author(Author::User).unwrap();
        BufferInsert {
            buffer,
            user,
            rng: Rng(0xD1B5_4A32_D192_ED03),
            hold_snapshot,
        }
    }
}

impl Runner for BufferInsert {
    fn step(&mut self, i: usize) {
        let at = self
            .buffer
            .rope()
            .clip_offset(self.rng.below(self.buffer.len() + 1), Bias::Left);
        let held = self.hold_snapshot.then(|| self.buffer.snapshot());
        black_box(
            self.buffer
                .edit(self.user, [(at..at, INSERTED[i % INSERTED.len()])])
                .unwrap(),
        );
        drop(black_box(held));
    }
}

/// A buffer after `edits` random small inserts and deletes by an agent (many fragments and
/// tombstones), and the user's author id.
fn edited_buffer(bytes: usize, edits: usize) -> (Buffer, AuthorId) {
    let mut rng = Rng(0x5851_F42D_4C95_7F2D ^ bytes as u64);
    let mut buffer = Buffer::new(BufferId(1), cached_rope(bytes), Author::Replay).unwrap();
    let user = buffer.intern_author(Author::User).unwrap();
    let agent = buffer
        .intern_author(Author::Cli {
            client: "bench-agent".into(),
        })
        .unwrap();
    for _ in 0..edits {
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
    (buffer, user)
}

// --- multi-cursor ----------------------------------------------------------------------------

struct MultiCursor {
    buffer: Buffer,
    user: AuthorId,
    sel: SelectionSet,
}

impl MultiCursor {
    fn new(cursors: usize, edited: bool) -> Self {
        let (buffer, user) = edited_buffer(4 * MB, if edited { 10_000 } else { 0 });
        let rope = buffer.rope();
        let rows = rope.max_point().row + 1;
        let step = (rows as usize / cursors).max(1) as u32;
        let ends: Vec<_> = (0..cursors as u32)
            .map(|i| {
                let row = (i * step).min(rows - 1);
                let o = rope.point_to_offset(Point::new(row, rope.line_len(row)));
                o..o
            })
            .collect();
        let sel = SelectionSet::from_offsets(&buffer, ends);
        assert_eq!(sel.len(), cursors, "cursors on distinct lines");
        MultiCursor { buffer, user, sel }
    }
}

impl Runner for MultiCursor {
    fn step(&mut self, i: usize) {
        let step = insert_at_selections(
            &mut self.buffer,
            &mut self.sel,
            INSERTED[i % INSERTED.len()],
            self.user,
        );
        black_box(step.expect("an edit"));
    }
}

// --- snapshots -------------------------------------------------------------------------------

struct SnapshotClone(Buffer);

impl Runner for SnapshotClone {
    fn step(&mut self, _: usize) {
        black_box(self.0.snapshot());
    }
}

// --- anchors ---------------------------------------------------------------------------------

struct Anchors {
    buffer: Buffer,
    anchors: Vec<Anchor>,
}

impl Anchors {
    /// 4 MiB, 12,000 random edits; 10,000 anchors made along the history, half at random places
    /// and half next to the latest edit (most on the base text, some on typed text).
    fn new(sorted: bool) -> Self {
        const OPS: usize = 12_000;
        const ANCHORS: usize = 10_000;
        let mut rng = Rng(0xA076_1D64_78BD_642F);
        let mut buffer = Buffer::new(BufferId(1), cached_rope(4 * MB), Author::Replay).unwrap();
        let user = buffer.intern_author(Author::User).unwrap();
        let mut anchors = Vec::with_capacity(ANCHORS);
        for op in 1..=OPS {
            let at = buffer
                .rope()
                .clip_offset(rng.below(buffer.len()), Bias::Left);
            let last = if rng.below(3) == 0 {
                let end = buffer
                    .rope()
                    .clip_offset((at + 1 + rng.below(20)).min(buffer.len()), Bias::Right);
                buffer.edit(user, [(at..end, "")]).unwrap();
                at
            } else {
                let text: String = (0..1 + rng.below(30))
                    .map(|_| some_char(&mut rng))
                    .collect();
                let last = at + text.len();
                buffer.edit(user, [(at..at, text)]).unwrap();
                last
            };
            while anchors.len() < ANCHORS * op / OPS {
                let len = buffer.len();
                let at = if rng.below(2) == 0 {
                    rng.below(len + 1)
                } else {
                    let low = last.saturating_sub(200).min(len);
                    let high = (last + 200).min(len);
                    low + rng.below(high - low + 1)
                };
                let at = buffer.rope().clip_offset(at, Bias::Left);
                let bias = if rng.below(2) == 0 {
                    Bias::Left
                } else {
                    Bias::Right
                };
                anchors.push(buffer.anchor_at(at, bias));
            }
        }
        if sorted {
            anchors.sort_by(|a, b| buffer.cmp_anchors(a, b));
        }
        Anchors { buffer, anchors }
    }
}

impl Runner for Anchors {
    fn step(&mut self, _: usize) {
        black_box(self.buffer.resolve_many(&self.anchors));
    }
}

// --- tree-sitter -----------------------------------------------------------------------------

/// 50,000 lines of the a2nmkz synthetic TypeScript (~1.25 MB), as a rope.
fn ts_rope() -> Rope {
    static TEXT: OnceLock<String> = OnceLock::new();
    let text = TEXT.get_or_init(|| {
        let mut t = kod_syntax::fixture::by_lines(50_000);
        let cut = t
            .match_indices('\n')
            .nth(49_999)
            .map_or(t.len(), |(i, _)| i + 1);
        t.truncate(cut);
        t
    });
    Rope::from_str(text)
}

fn full_parse(parser: &mut Parser, rope: &Rope, old: Option<&Tree>) -> Tree {
    match kod_syntax::parse(
        parser,
        rope,
        old,
        &ParseScope::Full,
        &CancelFlag::default(),
        None,
    ) {
        ParseOutcome::Done(tree) => tree,
        _ => panic!("a full parse without cancel or deadline finishes"),
    }
}

struct TsFull {
    parser: Parser,
    rope: Rope,
}

impl TsFull {
    fn new() -> Self {
        TsFull {
            parser: kod_syntax::new_parser(&kod_syntax::typescript()),
            rope: ts_rope(),
        }
    }
}

impl Runner for TsFull {
    fn step(&mut self, _: usize) {
        black_box(full_parse(&mut self.parser, &self.rope, None));
    }
}

struct TsReparse {
    parser: Parser,
    rope: Rope,
    tree: Tree,
    /// Ends of words, spread over the file; even steps add `x` there, odd steps take it away.
    spots: Vec<usize>,
}

impl TsReparse {
    fn new() -> Self {
        let mut parser = kod_syntax::new_parser(&kod_syntax::typescript());
        let rope = ts_rope();
        let tree = full_parse(&mut parser, &rope, None);
        let text = rope.to_string();
        let bytes = text.as_bytes();
        let ends: Vec<usize> = (1..bytes.len())
            .filter(|&i| {
                bytes[i - 1].is_ascii_alphabetic()
                    && !bytes[i].is_ascii_alphanumeric()
                    && bytes[i] != b'_'
            })
            .collect();
        let mut rng = Rng(0x2545_F491_4F6C_DD1D);
        let spots = (0..64).map(|_| ends[rng.below(ends.len())]).collect();
        TsReparse {
            parser,
            rope,
            tree,
            spots,
        }
    }
}

impl Runner for TsReparse {
    fn step(&mut self, i: usize) {
        let at = self.spots[(i / 2) % self.spots.len()];
        let edit = if i.is_multiple_of(2) {
            kod_syntax::apply_edit(&mut self.rope, at..at, "x")
        } else {
            kod_syntax::apply_edit(&mut self.rope, at..at + 1, "")
        }
        .expect("the spots are ASCII char boundaries and each \"x\" is taken out again");
        self.tree.edit(&edit);
        self.tree = full_parse(&mut self.parser, &self.rope, Some(&self.tree));
    }
}

// --- diff ------------------------------------------------------------------------------------

pub const DIFF_LINES: usize = 10_000;
pub const DIFF_HUNKS: usize = 200;

/// 10,000 lines of synthetic TypeScript and a copy with 200 changes, one every 50 lines: a line
/// changed, two lines added, a line removed, or three lines rewritten, in turn.
pub fn diff_inputs() -> (String, String) {
    let mut old = kod_syntax::fixture::by_lines(DIFF_LINES);
    let cut = old
        .match_indices('\n')
        .nth(DIFF_LINES - 1)
        .map_or(old.len(), |(i, _)| i + 1);
    old.truncate(cut);
    let lines: Vec<&str> = old.split_inclusive('\n').collect();
    let mut new = String::with_capacity(old.len() + 64 * DIFF_HUNKS);
    let mut row = 0;
    while row < lines.len() {
        let k = row / 50;
        if row % 50 == 25 && k < DIFF_HUNKS {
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
    (old, new)
}

struct Diff {
    old: String,
    new: String,
}

impl Diff {
    fn new() -> Self {
        let (old, new) = diff_inputs();
        let hunks = kod_diff::diff_texts(&old, &new).len();
        assert_eq!(hunks, DIFF_HUNKS, "the fixture makes exactly 200 hunks");
        Diff { old, new }
    }
}

impl Runner for Diff {
    fn step(&mut self, _: usize) {
        black_box(kod_diff::diff_texts(&self.old, &self.new));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diff_fixture_has_10k_lines_and_200_hunks() {
        let (old, new) = diff_inputs();
        assert_eq!(old.lines().count(), DIFF_LINES);
        let hunks = kod_diff::diff_texts(&old, &new);
        assert_eq!(hunks.len(), DIFF_HUNKS);
        assert_eq!(kod_diff::apply_hunks(&old, &new, &hunks), new);
    }

    #[test]
    fn every_scenario_runs_two_units() {
        for s in scenarios() {
            if s.name.contains("100mb") || s.name.starts_with("ts_") {
                continue; // covered by the bench smoke run; slow in debug builds
            }
            run_units(&s, 2.min(s.units));
        }
    }

    #[test]
    fn names_are_unique() {
        let mut names: Vec<_> = scenarios().iter().map(|s| s.name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), scenarios().len());
    }
}
