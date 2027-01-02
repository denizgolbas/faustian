# 04 · Editor core, round 2 (deep)

*Round 1: [04-editor-core.md](04-editor-core.md). Master plan: [00-master-plan.md](00-master-plan.md). Planning only: no product code exists. Every Rust signature below is a design target for spike S4 and editor M1. It is not copied from any project. Zed's GPL crates were read for design ideas only (00 §1).*

## Summary (5 lines)

1. **Layout:** 14 small `kod_*` crates. The text core (`kod_rope`, `kod_text`, `kod_select`, `kod_multibuffer`, `kod_diff`, `kod_review`, `kod_bigfile`) has **no GPUI dependency**, so the app, the `faustian` CLI and CI run the same code. Only `kod_display` and `kod_editor` touch GPUI.
2. **Agent-edit model:** one buffer holds every author's operations as fragments in a sum-tree. Undo means "hide these operations", so **rejecting a hunk removes only that agent's text** and keeps anything the user typed inside it. Disk and agent edits merge into a dirty buffer through `apply_at(base_snapshot, …)`. A conflict arises only when those edits overlap unsaved user text. Conflicts are never resolved silently.
3. **Review ledger:** agent change sets are stored in an append-only, versioned ledger under the data root. The hub is its only writer, so review survives app crashes and works with the app closed. A buffer is rebuilt by **replaying the ledger chain plus the disk delta**. The app and the headless CLI share this one code path.
4. **Performance:**
   - The prototype in /tmp/v3-bench/04-deep changed one round-1 choice: the 1 GB viewer should **read with `pread`, not mmap**. Both build the line index in about 0.1–0.4 s, and pread adds about 16 MB of memory. Mmap has three problems: about 1 GB of resident pages (they count in Linux PSS), SIGBUS when another process truncates the file, and Windows blocking log rotation while a mapping exists.
   - **The typing budget only works at 120 Hz, with a CPU budget of 2 ms per keystroke**. At 60 Hz, p95 ≤ 10 ms "to presented" cannot be met (§5.1).
5. **CLI and tasks:**
   - `faustian open`, `faustian diff` and `faustian changes list|show|accept|reject|ask|wait|record` cover every review action, with `--json` and the exit codes of the one table in 11 §4.4 (conflict = 11; a wait that times out with hunks still pending = 124). Names and codes were reconciled in [12-round2-decisions.md](12-round2-decisions.md) §1–2.
   - `faustian diff` needs no hub. Agents get read-only review tools; deciding needs a grant they do not have by default.
   - The table at the end has **14 S4 tasks and 69 M1 tasks**, all 1–5 days with acceptance tests: about 8 person-weeks for S4 and about 48 for M1. LSP is split out into P3, as 00 C1 asks.

**Recommendation:**
- Start S4 with tasks ED-S4-01…14, in this order: rope, anchors and ops, selective undo, `apply_at`, replay, bench.
- Make the **ledger format v1 and the `review.*` Link ops** the first M1 deliverable, because the hub, the app, the CLI and MCP all depend on them.
- Fix B4's definition in 09 before G0 (§5.1, Q1).

---

## 0. What changed since round 1

| Topic | Round 1 | Round 2 decision | Why |
|---|---|---|---|
| Huge-file read path | mmap + lazy line index | **`pread` block cache + parallel `pread` scan**. Mmap stays an option behind the `ByteSource` trait | The prototype (§5.2) shows equal speed. Mmap also brings resident-page growth (Linux PSS), SIGBUS on truncation, and Windows truncation lock-out |
| Where agent change sets live | "persisted" (M2) | **Ledger v1 in M1, written only by the hub** | Agents edit while the app is closed (the hub owns sessions, 05). The CLI and CI need review without the app |
| How a buffer gets agent history | Live op log only | **Replay**: ledger chain (base → after₁ → … → afterₙ) + disk delta → transactions with agent authors | One code path for the app, the headless CLI and app restart. Deterministic hunk ids |
| Reject semantics | "selective undo" | Undo = hide ops (fragment visibility). Defined dependency rule and `RejectMode` (§3.4) | Makes F-REV-5 (10 §2.4) exact. Two-agent stacks need a rule |
| Typing budget | p95 ≤ 10 ms (09) | **CPU ≤ 2 ms p95 per keystroke and draw-on-input**. B4 is measured at 120 Hz | §5.1 arithmetic: waiting for vsync alone uses most of 10 ms |
| 50 MB "highlighted" | Full features < 50 MB | **Windowed parse for the first frame. Full parse in the background only up to a measured size cap** (default 8 MB, S4 sets it) | A tree-sitter tree may cost more than the 2× memory budget of B12. S4 measures it |
| CLI | Not covered | §6: `open`, `diff`, and the `changes` group (`list`, `show`, `accept`, `reject`, `ask`, `record`, `wait`; first written here as `review …`, renamed in plan/12 §2) | Owner override: "put great weight on the CLI" |

---

## 1. Crate layout

```
crates/
  kod_sum_tree/     vendored gpui_sum_tree 0.3 (Apache-2.0), unchanged + NOTICE; thin re-export
  kod_rope/         Rope, chunks, TextSummary, offset/point/UTF-16 conversion, parallel build
  kod_text/         Buffer, BufferSnapshot, fragments, Anchor, Author, Operation, History, apply_at
  kod_select/       Selection, SelectionSet, multi-cursor commands (pure functions over snapshots)
  kod_multibuffer/  MultiBuffer, excerpts, MultiAnchor, edits fanned out to buffers
  kod_syntax/       LanguageRegistry, SyntaxMap (layers, injections), highlight/indent/outline/folds
  kod_lsp/          ServerRegistry, LanguageServer lifecycle, LspStore (doc sync, features)
  kod_search/       SearchQuery, project search (ignore + grep-*), buffer search, replace plans
  kod_diff/         DiffBase, BufferDiff (incremental), word diff, git bases via gix
  kod_review/       ChangeSet, ReviewHunk, HunkState, ReviewStore, ledger reader, replay
  kod_bigfile/      BigFile viewer: ByteSource, LineIndex, block cache, scan/search, follow
  kod_fs/           DiskSync, watcher (notify), encodings, atomic save, unsaved-buffer journal
  kod_display/      display map: tabs → folds → wrap → inlays → blocks (GPUI text metrics)
  kod_editor/       GPUI views: editor, inline review, review-all, side-by-side diff, big-file view
  kod_bench/        criterion + instruction-count benches, scenario fixtures for `faustian --bench`
```

| Crate | Depends on | GPUI? | Used by | First phase |
|---|---|---|---|---|
| `kod_sum_tree` | — | no | everything | P0 (S4) |
| `kod_rope` | sum_tree | no | text, diff, search | P0 |
| `kod_text` | rope | no | all below | P0 |
| `kod_select` | text | no | editor | P0 (S4 multi-cursor) / P2 |
| `kod_multibuffer` | text | no | editor, search results, review-all | P2 |
| `kod_syntax` | text, `tree-sitter` | no | editor, CLI `faustian outline` (later) | P0 (S4 reparse) / P2 |
| `kod_lsp` | text, `async-lsp`, LSP types fork | no | app; CLI `faustian check` (P3) | P3 |
| `kod_search` | text, `ignore`, `grep-searcher`, `grep-regex` | no | app, CLI `faustian search` | P2 |
| `kod_diff` | text, `imara-diff`, `similar`, `gix` | no | app, CLI (the Node hub does no diffing, §3.2) | P2 |
| `kod_review` | text, diff | no | app, CLI, `faustian-mcp` | P0 (replay prototype) / P2 |
| `kod_bigfile` | `memchr`, `regex` | no | app, CLI `faustian open --viewer` | P0 / P2 |
| `kod_fs` | text, `notify`, `encoding_rs`, `chardetng` | no | app, CLI | P2 |
| `kod_display` | text, syntax, gpui (text system only) | yes | editor | P2 |
| `kod_editor` | all + gpui | yes | app | P2 |

Rules:
- **No `gpui` import below `kod_display`.** CI enforces this with `cargo tree -i gpui` on each core crate. This keeps the CLI binary small and its start time short (the CLI goal is ≤ 15 ms process start, /tmp/v3-bench/11-cli/notes.md).
- **The core is single-writer and has no `Mutex`.** A `Buffer` is mutated only by its owner thread (the app's main thread, or the CLI's one thread). Readers take a `BufferSnapshot` (an `Arc` clone, O(1)) to any thread.
- **No async runtime in the core crates.** Long work takes a `&CancelFlag` and returns. The app schedules it on GPUI's background executor, and the CLI runs it inline. `kod_lsp` is the one crate with async (it needs a reactor for stdio). It uses `async-lsp` on a small `tokio` current-thread runtime of its own on a worker thread.
- **Every public type is `Send + Sync`, except `Buffer`, `MultiBuffer` and `BufferStore`, which are `Send` only.**
- Licence gate: `cargo-deny` allow-list (MIT, Apache-2.0, BSD, ISC, Unicode, Zlib, CC0, Unlicense, MPL-2.0 for unmodified `nucleo`). No GPL/AGPL (00 Q23).

---

## 2. Public APIs (Rust signatures)

Signatures are design targets. Names may change in S4, but the **semantics** written next to them may not change without updating this doc.

### 2.1 `kod_rope`

```rust
pub struct Rope { /* SumTree<Chunk> */ }
pub struct Chunk { /* ArrayString<CHUNK_MAX> + newline/char/utf16 bitmaps */ }
pub const CHUNK_MIN: usize = 128;      // S4 tunes; Zed's PR #10321 shows chunk size drives memory
pub const CHUNK_MAX: usize = 256;

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct TextSummary {
    pub len: usize,              // bytes (UTF-8)
    pub chars: usize,
    pub len_utf16: OffsetUtf16,
    pub lines: Point,            // rows + column of the last line, in bytes
    pub first_line_chars: u32,
    pub last_line_chars: u32,
    pub last_line_len_utf16: u32,
    pub longest_row: u32,
    pub longest_row_chars: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default)]
pub struct Point { pub row: u32, pub column: u32 }          // column in bytes
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default)]
pub struct PointUtf16 { pub row: u32, pub column: u32 }     // LSP default encoding
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default)]
pub struct OffsetUtf16(pub usize);

impl Rope {
    pub fn new() -> Self;
    pub fn from_str(text: &str) -> Self;
    /// Builds leaves on `threads` workers, then the tree level by level (Zed PR #7731 idea).
    pub fn from_reader_parallel(r: impl std::io::Read, threads: usize, cancel: &CancelFlag)
        -> std::io::Result<Self>;
    pub fn len(&self) -> usize;
    pub fn summary(&self) -> TextSummary;
    pub fn max_point(&self) -> Point;
    pub fn replace(&mut self, range: std::ops::Range<usize>, text: &str) -> Result<(), RangeError>;
    pub fn slice(&self, range: std::ops::Range<usize>) -> Rope;
    pub fn chunks_in_range(&self, range: std::ops::Range<usize>) -> Chunks<'_>;
    pub fn reversed_chunks_in_range(&self, range: std::ops::Range<usize>) -> Chunks<'_>;
    pub fn bytes_in_range(&self, range: std::ops::Range<usize>) -> Bytes<'_>;
    pub fn chars_at(&self, offset: usize) -> impl Iterator<Item = char> + '_;
    pub fn line_len(&self, row: u32) -> u32;
    // All conversions are O(log n) seeks on the summary:
    pub fn offset_to_point(&self, offset: usize) -> Point;
    pub fn point_to_offset(&self, p: Point) -> usize;
    pub fn offset_to_point_utf16(&self, offset: usize) -> PointUtf16;
    pub fn point_utf16_to_offset(&self, p: PointUtf16) -> usize;      // clips inside surrogate pairs
    pub fn offset_to_offset_utf16(&self, offset: usize) -> OffsetUtf16;
    pub fn clip_offset(&self, offset: usize, bias: Bias) -> usize;     // to a char boundary
    pub fn clip_point(&self, p: Point, bias: Bias) -> Point;
    pub fn clip_range(&self, range: std::ops::Range<usize>) -> std::ops::Range<usize>;
    pub fn check_range(&self, range: std::ops::Range<usize>) -> Result<(), RangeError>;
}

/// Why `replace` refused a range; the rope is unchanged.
pub enum RangeError { Reversed { start: usize, end: usize }, PastEnd { end: usize, len: usize }, InsideChar { offset: usize } }

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Bias { #[default] Left, Right }

#[derive(Clone, Default)]
pub struct CancelFlag(std::sync::Arc<std::sync::atomic::AtomicBool>);
impl CancelFlag { pub fn cancel(&self); pub fn is_cancelled(&self) -> bool; }
```

No `kod_rope` call panics on its input (ED-M1-01, cbw89k).
- **Conversions clamp.** Past the end means the end, and a column past its row means the row's end.
- **Writes refuse.** `replace` returns a `RangeError` and leaves the rope as it was when the range is reversed, goes past the end or has a bound inside a char. An edit from an agent or a language server with a wrong range must not land elsewhere in the text.
- **Reads clip.** `slice`, `chunks_in_range` and `reversed_chunks_in_range` first clip the range with `clip_range`:
  - a bound past the end means the end;
  - a reversed range is empty at its start;
  - a start inside a char moves to that char's start and an end inside a char to its end, so the char is covered whole.

  `bytes_in_range` keeps mid-char bounds.

Outside its tests the crate denies `unwrap`, `expect`, `panic!`, `unreachable!` and indexing that may panic (clippy), and `missing_docs`.

Text is always UTF-8 in memory and line endings are `\n`. File encoding, BOM and line-ending style live in `kod_fs::FileMeta`. They are written back unchanged on save (round 1 §3.1).

### 2.2 `kod_text`: buffer, operations, anchors, undo

```rust
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)] pub struct BufferId(u64);
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct OpId { pub lamport: u32, pub replica: ReplicaId }   // replica 0 = this process
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)] pub struct ReplicaId(pub u16);
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)] pub struct TransactionId(pub OpId);

/// Who made an edit. Interned per buffer as AuthorId(u16) inside fragments.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Author {
    User,
    Agent(AgentRef),
    Lsp { server: String, kind: LspEditKind },        // format, rename, code action
    Disk { attributed_to: Option<ChatId> },           // reload not tied to a known tool call
    Cli { client: String },                           // `faustian` replace/apply, scripts
    Replay,                                           // base text materialised by replay (§3.5)
}
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct AgentRef {
    pub chat: ChatId,                 // hub chat id
    pub tool_call: Option<String>,    // ACP toolCallId; None for watcher-only attribution
    pub change_set: Option<ChangeSetId>,
    pub machine: Option<String>,      // set when the agent runs on another computer (05)
}
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)] pub enum LspEditKind { Format, Rename, CodeAction, Completion }

/// A position that survives edits: (insertion id, offset inside that insertion, bias).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Anchor { insertion: OpId, offset: u32, bias: Bias }
impl Anchor { pub const MIN: Anchor; pub const MAX: Anchor; }

pub trait ToOffset { fn to_offset(&self, s: &BufferSnapshot) -> usize; }   // usize, Point, PointUtf16, Anchor
pub trait ToPoint  { fn to_point(&self, s: &BufferSnapshot) -> Point; }

#[derive(Clone, Debug)]
pub enum Operation {
    Edit   { id: OpId, author: AuthorId, version: Version,           // version the edit was made at
             ranges: SmallVec<[std::ops::Range<FullOffset>; 1]>, new_text: SmallVec<[Arc<str>; 1]> },
    Undo   { id: OpId, author: AuthorId, counts: SmallVec<[(OpId, u32); 2]> },  // odd = hidden
}

/// Opaque vector clock. With one replica it is (lamport, undo generation).
#[derive(Clone, PartialEq, Eq, Debug, Default)] pub struct Version(/* private */);

pub struct Buffer { /* fragments: SumTree<Fragment>, insertions, undo map, history, ... */ }
#[derive(Clone)] pub struct BufferSnapshot { /* Arc'd trees + version */ }

impl Buffer {
    pub fn new(id: BufferId, base: Rope, base_author: Author) -> Result<Self, EditError>; // base >= 4 GiB
    pub fn id(&self) -> BufferId;
    pub fn snapshot(&self) -> BufferSnapshot;                // O(1)
    pub fn version(&self) -> &Version;

    // ---- editing (main thread)
    pub fn start_transaction(&mut self, author: Author, cause: Cause) -> Result<TransactionId, EditError>;
    /// Returns None if the transaction made no edits (it is then dropped).
    pub fn end_transaction(&mut self) -> Option<TransactionId>;
    pub fn edit<I, S, T>(&mut self, edits: I) -> Result<Patch, EditError>
        where I: IntoIterator<Item = (std::ops::Range<S>, T)>, S: ToOffset, T: Into<Arc<str>>;
    /// Edits expressed against an OLDER snapshot (disk reload, agent write, replay).
    /// Ranges are converted to anchors in `base`, then applied now. See §3.3.
    pub fn apply_at(&mut self, base: &BufferSnapshot,
                    edits: Vec<(std::ops::Range<usize>, Arc<str>)>,
                    author: Author, cause: Cause, policy: OverlapPolicy) -> MergeOutcome;

    // ---- undo
    /// Undo the last transaction whose author is `Author::User` (Cmd-Z). Never undoes agents.
    pub fn undo(&mut self) -> Option<TransactionId>;
    pub fn redo(&mut self) -> Option<TransactionId>;
    /// Selective undo of a whole transaction (reject a change set or a file of it).
    pub fn undo_transaction(&mut self, tx: TransactionId, mode: RejectMode)
        -> Result<UndoReport, UndoConflict>;
    /// Selective undo of the ops of `tx` that intersect `range` (reject one hunk).
    pub fn undo_ops(&mut self, ops: &[OpId], mode: RejectMode) -> Result<UndoReport, UndoConflict>;
    pub fn redo_ops(&mut self, ops: &[OpId]) -> Result<UndoReport, UndoConflict>;  // "un-reject"
    pub fn set_group_interval(&mut self, d: std::time::Duration);                 // default 300 ms
    pub fn transaction(&self, tx: TransactionId) -> Option<&TransactionInfo>;

    // ---- IME (not an operation, not undoable, §3.6 case K7)
    pub fn set_marked_text(&mut self, range: std::ops::Range<Anchor>, text: &str);
    pub fn clear_marked_text(&mut self) -> Option<std::ops::Range<Anchor>>;

    // ---- observers
    pub fn subscribe(&mut self) -> Subscription;              // yields Patch since last read
    pub fn compact(&mut self, keep: &dyn Fn(OpId) -> bool);   // drop tombstones not needed by `keep`
}

impl BufferSnapshot {
    pub fn text(&self) -> String;
    pub fn len(&self) -> usize;
    pub fn rope(&self) -> &Rope;                                 // visible text
    pub fn version(&self) -> &Version;
    pub fn anchor_at(&self, pos: impl ToOffset, bias: Bias) -> Anchor;
    pub fn anchor_before(&self, pos: impl ToOffset) -> Anchor;   // = anchor_at(pos, Left)
    pub fn anchor_after(&self, pos: impl ToOffset) -> Anchor;
    pub fn resolve(&self, a: &Anchor) -> usize;
    pub fn resolve_many<'a>(&self, a: impl IntoIterator<Item = &'a Anchor>) -> Vec<usize>; // one pass, sorted
    pub fn text_for_range(&self, r: std::ops::Range<impl ToOffset>) -> Chunks<'_>;
    /// Deleted text still in tombstones (for "deleted lines" blocks in review).
    pub fn deleted_text_between(&self, a: Anchor, b: Anchor, by: &[OpId]) -> String;
    pub fn edits_since(&self, v: &Version) -> impl Iterator<Item = Edit<usize>> + '_;
    pub fn ops_in_range(&self, r: std::ops::Range<Anchor>) -> impl Iterator<Item = (OpId, AuthorId)> + '_;
    pub fn author(&self, id: AuthorId) -> Option<&Author>;
    pub fn has_edits_since(&self, v: &Version) -> bool;
}

#[derive(Clone, Debug)] pub struct Edit<D> { pub old: std::ops::Range<D>, pub new: std::ops::Range<D> }
#[derive(Clone, Debug, Default)] pub struct Patch(Vec<Edit<usize>>);   // compose(), invert(), old_to_new()

#[derive(Clone, Debug)]
pub enum Cause { Typing, Paste, Command(&'static str), AgentToolCall, DiskReload, Replay, Review, Lsp }

#[derive(Clone, Copy, Debug)] pub enum OverlapPolicy { Apply, HoldOverlapping }   // §3.3
#[derive(Debug)] pub struct MergeOutcome {
    pub applied: Option<TransactionId>,
    pub held: Vec<HeldEdit>,      // overlapping edits not applied (only with HoldOverlapping)
}
#[derive(Debug)] pub struct HeldEdit { pub range: std::ops::Range<Anchor>, pub new_text: Arc<str>,
                                       pub overlaps: Vec<OpId> }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum RejectMode {
    #[default] Refuse,  // refuse if another AGENT's live op depends on these ops (§3.4)
    Cascade,            // also undo the dependent ops (reported back)
    KeepLater,          // undo only ops whose text is still visible; dependants stay
}
#[derive(Debug)] pub struct UndoReport { pub undone: Vec<OpId>, pub cascaded: Vec<OpId>, pub patch: Patch }
#[derive(Debug)] pub struct UndoConflict { pub dependants: Vec<(OpId, AuthorId)> }
```

No `kod_text` call panics on its input (5kg8u5), in the same way as `kod_rope`:
- **Edits refuse.** `edit` checks every range before it changes anything. A range that is reversed, goes past the end, has a bound inside a char or starts before the previous one ends, a `Point` past its row or the text, a `PointUtf16` inside a surrogate pair, an anchor of another buffer, an unknown author or another author's open transaction is an `EditError`. The buffer, its log and its clock stay as they were. Nothing is clipped, so a wrong range from an agent or a language server never lands elsewhere in the text. `start_transaction`, `intern_author` (65,536 authors at most) and `new` (base under 4 GiB) refuse the same way. `undo_ops` and `apply_at` return their own errors, and `undo`/`redo` give `None` while a transaction is open.
- **Reads clip.** `resolve`, `resolve_many`, `full_offset` and `cmp_anchors` read an anchor the buffer has no text for as offset 0. `try_resolve` says `None` for it.
- **Inner checks do not panic either.** If the trees and ropes ever disagree (a bug), the operation is dropped and the error is `Inconsistent`. The work is done on copies, so nothing changes.

Outside its tests and the fuzz harness, the crate denies `unwrap`, `expect`, `panic!`, `unreachable!` and indexing that may panic (clippy), and `missing_docs`. `check_invariants` is for tests and panics on purpose.

How it works (design, written from Zed's public blog posts on ropes and CRDTs, not from its code):
- The buffer is a `SumTree<Fragment>`. Each fragment is a piece of one insertion: `{insertion: OpId, offset range, author, deletions: SmallVec<OpId>, visible: bool}`. Deleted text stays as a hidden fragment (a tombstone).
- Visibility is computed as: the insertion is not undone, and every deletion of it is undone. An `UndoMap` maps `OpId → count`, and an odd count means undone. Undo and redo just flip counts. That is why selective undo never corrupts other authors' text.
- The visible rope (`BufferSnapshot::rope`) is kept in step with the fragments. Rendering and search never walk tombstones.
- Undo stacks are per author. `undo()` only pops `Author::User` transactions. Agent transactions are undone only through review (`undo_transaction`, `undo_ops`).
- `compact` runs on save and when idle. It drops tombstones whose ops are (a) not in the last 1,000 user transactions, (b) not referenced by a pending or undecided hunk in `kod_review`, and (c) older than the oldest open snapshot.

### 2.3 `kod_select`: selections and multi-cursor

```rust
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)] pub struct SelectionId(u32);
#[derive(Clone, Debug, PartialEq)]
pub struct Selection<T> { pub id: SelectionId, pub start: T, pub end: T,
                          pub reversed: bool, pub goal: SelectionGoal }
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum SelectionGoal { #[default] None, Column(u32), Position(f32),
                         Block { start_col: u32, end_col: u32 } }

/// Sorted, non-overlapping, stored as anchors. Always has >= 1 selection.
#[derive(Clone)] pub struct SelectionSet { /* Arc<[Selection<Anchor>]>, pending, next_id */ }

pub trait RowGeometry {   // supplied by kod_display (soft wrap aware); tests use a plain impl
    fn up(&self, p: Point, goal: SelectionGoal) -> (Point, SelectionGoal);
    fn down(&self, p: Point, goal: SelectionGoal) -> (Point, SelectionGoal);
}

impl SelectionSet {
    pub fn single(at: Anchor) -> Self;
    pub fn all(&self, s: &BufferSnapshot) -> Vec<Selection<usize>>;     // resolved, sorted
    pub fn newest(&self) -> &Selection<Anchor>;
    pub fn change(&mut self, s: &BufferSnapshot, f: impl FnOnce(&mut SelectionsMut<'_>));  // merges overlaps
    pub fn add_cursor_above(&mut self, s: &BufferSnapshot, g: &dyn RowGeometry);
    pub fn add_cursor_below(&mut self, s: &BufferSnapshot, g: &dyn RowGeometry);
    pub fn select_next_occurrence(&mut self, s: &BufferSnapshot, o: OccurrenceOptions) -> bool;
    pub fn select_all_occurrences(&mut self, s: &BufferSnapshot, o: OccurrenceOptions) -> usize;
    pub fn split_into_lines(&mut self, s: &BufferSnapshot);
    pub fn column_select(&mut self, s: &BufferSnapshot, from: Point, to: Point, g: &dyn RowGeometry);
    pub fn undo_selection(&mut self) -> bool;   // the selection history ring (Cmd-U)
}

/// One transaction, one Edit op with N ranges; cursors after the edit land after inserted text.
pub fn insert_at_selections(b: &mut Buffer, sel: &mut SelectionSet, text: &str, author: Author) -> Patch;
/// Distributes N clipboard lines over N cursors, else pastes the whole text at each.
pub fn paste(b: &mut Buffer, sel: &mut SelectionSet, clip: &Clipboard, author: Author) -> Patch;
pub fn delete_backward(b: &mut Buffer, sel: &mut SelectionSet, unit: DeleteUnit, author: Author) -> Patch;
pub struct OccurrenceOptions { pub case_sensitive: bool, pub whole_word: bool, pub wrap: bool }
```

A multi-cursor edit is **one** `Operation::Edit` with N ranges, so a 100-cursor keystroke is one op and one undo step. Selections are anchors, so remote edits (agents, disk) move them correctly.

### 2.4 `kod_multibuffer`

```rust
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)] pub struct ExcerptId(u32);
#[derive(Clone, Debug)]
pub struct ExcerptRange { pub context: std::ops::Range<Anchor>, pub primary: std::ops::Range<Anchor> }
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct MultiAnchor { pub excerpt: ExcerptId, pub buffer: BufferId, pub text: Anchor }
pub enum MultiBufferKind { ReviewAll, ProjectSearch, Diagnostics, References, SingleBuffer }

/// The app owns buffers here; MultiBuffer refers to them by id (no GPUI types in core).
pub struct BufferStore { /* HashMap<BufferId, Buffer>, path index */ }
impl BufferStore {
    pub fn open(&mut self, path: &std::path::Path, fs: &dyn kod_fs::Fs) -> Result<BufferId, OpenError>;
    pub fn get(&self, id: BufferId) -> Option<&Buffer>;
    pub fn get_mut(&mut self, id: BufferId) -> Option<&mut Buffer>;
    pub fn by_path(&self, path: &std::path::Path) -> Option<BufferId>;
}

pub struct MultiBuffer { /* SumTree<Excerpt>, per-buffer subscriptions */ }
#[derive(Clone)] pub struct MultiBufferSnapshot { /* excerpts + buffer snapshots */ }

impl MultiBuffer {
    pub fn new(kind: MultiBufferKind) -> Self;
    pub fn push_excerpts(&mut self, store: &BufferStore, buffer: BufferId,
                         ranges: impl IntoIterator<Item = ExcerptRange>) -> Vec<ExcerptId>;
    pub fn insert_excerpts_after(&mut self, after: ExcerptId, store: &BufferStore, buffer: BufferId,
                                 ranges: impl IntoIterator<Item = ExcerptRange>) -> Vec<ExcerptId>;
    pub fn remove_excerpts(&mut self, ids: impl IntoIterator<Item = ExcerptId>);
    pub fn expand_excerpt(&mut self, id: ExcerptId, lines_up: u32, lines_down: u32, store: &BufferStore);
    pub fn sync(&mut self, store: &BufferStore) -> Patch;    // pull buffer patches into multi coordinates
    pub fn snapshot(&self) -> MultiBufferSnapshot;
    /// Splits edits by excerpt, opens one transaction per touched buffer (same author).
    pub fn edit(&mut self, store: &mut BufferStore,
                edits: impl IntoIterator<Item = (std::ops::Range<usize>, Arc<str>)>,
                author: Author) -> Vec<(BufferId, TransactionId)>;
}
impl MultiBufferSnapshot {
    pub fn len(&self) -> usize;
    pub fn excerpt_at(&self, offset: usize) -> Option<(ExcerptId, BufferId, std::ops::Range<usize>)>;
    pub fn to_buffer(&self, offset: usize) -> Option<(BufferId, usize)>;
    pub fn anchor_at(&self, offset: usize, bias: Bias) -> MultiAnchor;
    pub fn resolve(&self, a: &MultiAnchor) -> Option<usize>;     // None if the excerpt was removed
    pub fn excerpts_in(&self, r: std::ops::Range<usize>) -> impl Iterator<Item = ExcerptInfo> + '_;
}
```

Review-all, project search, diagnostics and references are all `MultiBuffer`s. **Editing inside review-all edits the real file** (round 1 §3.9) with `Author::User`.

### 2.5 `kod_syntax`: tree-sitter, incremental

```rust
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)] pub struct LanguageId(u16);
pub struct Language {
    pub id: LanguageId, pub name: Arc<str>,
    pub config: LanguageConfig,                  // from languages/<name>/config.toml
    grammar: Option<Grammar>,                    // tree-sitter Language + compiled queries
}
pub struct LanguageConfig {
    pub path_suffixes: Vec<String>, pub first_line_pattern: Option<String>, pub shebangs: Vec<String>,
    pub line_comment: Option<String>, pub block_comment: Option<(String, String)>,
    pub brackets: Vec<BracketPair>, pub auto_close: Vec<BracketPair>, pub word_chars: String,
    pub tab_size: u32, pub hard_tabs: bool, pub lsp_servers: Vec<String>,   // ids in servers.toml
}
pub struct Queries { pub highlights: Query, pub injections: Option<Query>, pub indents: Option<Query>,
                     pub brackets: Option<Query>, pub outline: Option<Query>, pub folds: Option<Query>,
                     pub textobjects: Option<Query> }

pub struct LanguageRegistry { /* bundled + (P3) WASM grammars */ }
impl LanguageRegistry {
    pub fn bundled() -> Self;                                         // ~20 languages, 00 Q8
    pub fn detect(&self, path: &std::path::Path, first_line: &str) -> Option<Arc<Language>>;
    pub fn by_name(&self, name: &str) -> Option<Arc<Language>>;
    pub fn load_wasm(&mut self, name: &str, wasm: &[u8], queries: QuerySources) -> Result<LanguageId, LoadError>; // P3
}

pub struct SyntaxMap { /* SumTree<SyntaxLayer>: root + injection layers, each with a Tree */ }
#[derive(Clone)] pub struct SyntaxSnapshot { /* Arc layers + parsed version */ }
pub enum ParseOutcome { Done(SyntaxSnapshot), Partial(SyntaxSnapshot /*windowed*/), Cancelled }
pub enum ParseScope { Full, Window { rows: std::ops::Range<u32> } }

impl SyntaxMap {
    pub fn new(lang: Arc<Language>, reg: Arc<LanguageRegistry>) -> Self;
    /// Main thread, O(edits): shifts old trees by the patch (tree.edit) so highlights stay
    /// aligned until the next parse finishes. Never parses.
    pub fn interpolate(&mut self, patch: &Patch, new: &BufferSnapshot);
    /// Background thread. Uses tree-sitter's progress callback to stop on `cancel` or budget.
    pub fn reparse(&self, text: &BufferSnapshot, scope: ParseScope,
                   budget: std::time::Duration, cancel: &CancelFlag) -> ParseOutcome;
    pub fn install(&mut self, s: SyntaxSnapshot) -> bool;   // false if stale (version moved on)
    pub fn snapshot(&self) -> SyntaxSnapshot;
}
impl SyntaxSnapshot {
    pub fn highlights<'a>(&'a self, text: &'a BufferSnapshot, r: std::ops::Range<usize>)
        -> impl Iterator<Item = HighlightSpan> + 'a;           // (range, HighlightId)
    pub fn node_at(&self, offset: usize) -> Option<NodeInfo>;
    pub fn enclosing_node(&self, r: std::ops::Range<usize>) -> Option<NodeInfo>;  // "ask about this function"
    pub fn indent_for_row(&self, text: &BufferSnapshot, row: u32) -> Option<IndentSuggestion>;
    pub fn bracket_pair_at(&self, offset: usize) -> Option<(std::ops::Range<usize>, std::ops::Range<usize>)>;
    pub fn outline(&self, text: &BufferSnapshot) -> Vec<OutlineItem>;
    pub fn fold_ranges(&self, text: &BufferSnapshot) -> Vec<std::ops::Range<Point>>;
    pub fn is_complete(&self) -> bool;                      // false for windowed parses
}
```

Scheduling rules:
- **One parse task per buffer, latest wins.** A new edit sets the old task's `CancelFlag`.
- The default budget is 50 ms of CPU per slice. A cancelled parse is restarted after the next quiet 30 ms.
- Large files:
  - Up to `syntax.full_parse_max_bytes`, a full parse runs in the background. The default is 8 MB until S4 measures tree memory.
  - The first frame of any file larger than 1 MB uses `ParseScope::Window` around the viewport. Its start row is snapped to an outline boundary found by a line heuristic: the last line at column 0 that matches the language's `top_level_start` pattern.
  - Above the cap, only windowed parses run, and they follow the scroll.
- The queries come from the grammar repositories and from nvim-treesitter (Apache-2.0). `languages/<name>/LICENSE-QUERIES` records the origin of each file, and a CI check refuses query files without a recorded origin. Zed's queries are not used (round 1 §3.5).

### 2.6 `kod_lsp`: client, lifecycle, server registry, capabilities

**Server registry file** (bundled `servers.toml`). The user can add to it through `<data root>/settings/servers.toml` and override it per project with `.faustian/servers.toml`:

```toml
[server.rust-analyzer]
languages = ["rust"]
command = ["rust-analyzer"]
root_markers = ["Cargo.toml", "rust-project.json"]
install = { kind = "github-release", repo = "rust-lang/rust-analyzer", asset = "rust-analyzer-{target}.gz" }  # M2 auto-install
init_options = {}
settings = { "rust-analyzer" = { checkOnSave = true } }

[server.typescript]
languages = ["typescript", "tsx", "javascript"]
command = ["typescript-language-server", "--stdio"]
root_markers = ["tsconfig.json", "jsconfig.json", "package.json"]
```

```rust
#[derive(Clone, PartialEq, Eq, Hash, Debug)] pub struct ServerId(Arc<str>);
pub struct ServerSpec { pub id: ServerId, pub languages: Vec<String>, pub command: Vec<String>,
    pub env: BTreeMap<String, String>, pub root_markers: Vec<String>,
    pub init_options: serde_json::Value, pub settings: serde_json::Value,
    pub install: Option<InstallSpec>, pub enabled: bool }
pub struct ServerRegistry { /* bundled ⊕ user ⊕ project, later wins per key */ }
impl ServerRegistry {
    pub fn load(bundled: &str, user: Option<&str>, project: Option<&str>) -> Result<Self, RegistryError>;
    pub fn servers_for(&self, lang: &str) -> Vec<&ServerSpec>;      // M1 uses the first; M2 several
    pub fn resolve_command(&self, s: &ServerSpec, path_env: &OsStr) -> Result<PathBuf, Missing>;
}

#[derive(Clone, Debug)]
pub enum ServerState {
    Starting, Initializing,
    Running { caps: Arc<ServerCaps> },
    Restarting { attempt: u8, next_in: Duration },
    Failed { reason: String, stderr_tail: Arc<str> },   // after 5 crashes in 3 minutes
    ShuttingDown, Stopped,
}

/// What the client may use, resolved once from ServerCapabilities + dynamic registrations.
#[derive(Clone, Debug, Default)]
pub struct ServerCaps {
    pub position_encoding: PositionEncoding,             // Utf8 if offered, else Utf16
    pub sync: SyncKind,                                  // None | Full | Incremental
    pub hover: bool, pub definition: bool, pub references: bool, pub rename: RenameCaps,
    pub completion: Option<CompletionCaps>, pub signature_help: Option<Vec<char>>,
    pub formatting: bool, pub range_formatting: bool, pub code_actions: Option<Vec<String>>,
    pub document_symbols: bool, pub workspace_symbols: bool,
    pub inlay_hints: bool, pub semantic_tokens: Option<SemanticLegend>,
    pub diagnostics_pull: bool,                          // textDocument/diagnostic
    pub dynamic: Vec<Registration>,                      // client/registerCapability
}

pub struct LanguageServer { /* async-lsp ServerSocket + state watch */ }
impl LanguageServer {
    pub fn state(&self) -> ServerState;
    pub async fn request<R: lsp::Request>(&self, p: R::Params, cancel: &CancelFlag) -> Result<R::Result, LspError>;
    pub fn notify<N: lsp::Notification>(&self, p: N::Params) -> Result<(), LspError>;
}

/// App-facing: owns servers per (ServerId, workspace root); maps buffers to servers.
pub struct LspStore { /* ... */ }
impl LspStore {
    pub fn new(reg: Arc<ServerRegistry>, events: Sender<LspEvent>) -> Self;
    pub fn buffer_opened(&mut self, b: BufferId, path: &Path, lang: &Language, s: &BufferSnapshot);
    pub fn buffer_changed(&mut self, b: BufferId, s: &BufferSnapshot, patch: &Patch); // coalesced 50 ms
    pub fn buffer_saved(&mut self, b: BufferId);
    pub fn buffer_closed(&mut self, b: BufferId);
    pub fn diagnostics(&self, b: BufferId) -> Arc<[Diagnostic]>;          // ranges are Anchors
    pub fn hover(&self, b: BufferId, at: Anchor) -> Task<Result<Option<Hover>, LspError>>;
    pub fn definition(&self, b: BufferId, at: Anchor) -> Task<Result<Vec<Location>, LspError>>;
    pub fn references(&self, b: BufferId, at: Anchor) -> Task<Result<Vec<Location>, LspError>>;
    pub fn completion(&self, b: BufferId, at: Anchor, trigger: CompletionTrigger) -> Task<Result<CompletionList, LspError>>;
    pub fn rename(&self, b: BufferId, at: Anchor, new_name: &str) -> Task<Result<WorkspaceEdit, LspError>>;
    pub fn format(&self, b: BufferId, r: Option<Range<Anchor>>) -> Task<Result<Vec<TextEdit>, LspError>>;
    pub fn code_actions(&self, b: BufferId, r: Range<Anchor>) -> Task<Result<Vec<CodeAction>, LspError>>;
    pub fn restart(&mut self, s: &ServerId);
    pub fn status(&self) -> Vec<(ServerId, PathBuf, ServerState)>;
}
```

Lifecycle (LSP 3.17):
1. `spawn` runs on a worker thread, never the UI thread (B17).
2. `initialize` sends client capabilities with `general.positionEncodings: ["utf-8","utf-16"]`. Our rope indexes both cheaply, so UTF-8 is chosen when the server offers it.
3. Then `initialized`, `workspace/didChangeConfiguration` and `didOpen` for the open buffers.
4. **Document sync:** edits are coalesced for 50 ms and are always flushed before any request. Incremental ranges are computed from the snapshot that was last sent (a stored `Version`) to the current one.
5. **Stale requests:** a request whose buffer version moved on gets `$/cancelRequest`, and its result is dropped.
6. **Workspace edits** (rename, format, code action) are applied as one transaction per buffer with `Author::Lsp{..}`. They are undoable with Cmd-Z, because the user started them.
7. **Shutdown:** `shutdown`, then `exit`. After 2 s the process is killed.
8. **Crash:** the server restarts with backoff (1, 2, 4, 8, 16 s). After 5 crashes in 3 minutes its state is `Failed`, and the user sees a banner with the stderr tail and a "Restart" button. Diagnostics from a dead server are greyed out, not deleted.
9. Servers run in the project folder with the user's environment, resolved once on a worker thread and cached. Env resolution is the cause of most "server not found" reports in other editors.

### 2.7 `kod_search`

```rust
pub struct SearchQuery {
    pub pattern: String, pub kind: QueryKind /* Literal | Regex */, pub case: Case /* Smart|Sensitive|Insensitive */,
    pub whole_word: bool, pub multiline: bool,
    pub include: Vec<String>, pub exclude: Vec<String>,         // globs
    pub respect_ignore: bool, pub include_hidden: bool, pub max_file_bytes: u64,  // default 8 MB
}
pub trait BufferOverlay: Sync {           // unsaved buffers win over disk
    fn snapshot_for(&self, path: &Path) -> Option<BufferSnapshot>;
    fn dirty_paths(&self) -> Vec<PathBuf>;
}
pub struct FileMatches { pub path: PathBuf, pub source: MatchSource /* Disk | Buffer(BufferId) */,
                         pub matches: Vec<LineMatch> }
pub struct LineMatch { pub row: u32, pub byte_range: Range<usize>, pub line: Arc<str> }

pub fn search_project(roots: &[PathBuf], q: &SearchQuery, overlay: &dyn BufferOverlay,
                      out: &dyn Fn(FileMatches) -> Flow, cancel: &CancelFlag) -> SearchStats;
pub fn search_buffer(s: &BufferSnapshot, q: &SearchQuery, cancel: &CancelFlag) -> Vec<Range<usize>>;
pub fn plan_replace(results: &[FileMatches], q: &SearchQuery, replacement: &str) -> ReplacePlan;
pub fn apply_replace(plan: &ReplacePlan, store: &mut BufferStore, fs: &dyn kod_fs::Fs,
                     author: Author) -> Vec<(PathBuf, Result<TransactionId, ReplaceError>)>;
```

- The walk uses `ignore::WalkParallel`. Matching uses `grep-searcher` + `grep-regex`. Results stream in batches of 64 files or every 50 ms, whichever comes first.
- Dirty paths are skipped on disk and searched from their snapshots instead (round 1 §3.8).
- Replace opens closed files into the `BufferStore` (headless) and writes them with an atomic save. It is one transaction per file, so it is undoable per file.

### 2.8 `kod_diff`

```rust
#[derive(Clone, Debug)]
pub enum DiffBase {
    Text(Arc<str>),                       // two in-memory texts (v2's faustian-diff: scheme)
    BeforeTransaction(TransactionId),     // "before this call"
    BeforeChangeSet(ChangeSetId), BeforeChat(ChatId),
    GitHead, GitIndex, GitRef(String), MergeBase { with: String },
    Disk,                                 // buffer vs saved file
}
pub struct DiffOptions { pub algorithm: Algorithm /* Histogram | Myers */, pub ignore_whitespace: bool,
                         pub slice_budget: Duration /* 250 ms */, pub word_diff_max_bytes: usize /* 10 KB */ }
#[derive(Clone, Debug)]
pub struct DiffHunk { pub buffer_range: Range<Anchor>, pub base_range: Range<usize>, pub kind: HunkKind,
                      pub base_rows: Range<u32> }
pub enum HunkKind { Added, Removed, Modified, LineEndingsOnly, Replaced /* over budget or binary */ }

pub struct BufferDiff { /* base: Rope, hunks: SumTree<DiffHunk> */ }
impl BufferDiff {
    pub fn compute(base: Rope, cur: &BufferSnapshot, o: &DiffOptions, cancel: &CancelFlag) -> Self;
    /// Re-diffs only the rows touched by `patch`, widened to the nearest unchanged hunk edges.
    pub fn update(&mut self, cur: &BufferSnapshot, patch: &Patch, o: &DiffOptions, cancel: &CancelFlag) -> Range<u32>;
    pub fn hunks_in(&self, cur: &BufferSnapshot, rows: Range<u32>) -> impl Iterator<Item = &DiffHunk>;
    pub fn word_diff(&self, h: &DiffHunk, cur: &BufferSnapshot) -> Option<Vec<WordChange>>;
    pub fn stat(&self) -> DiffStat;                        // added/removed lines
    pub fn to_unified(&self, cur: &BufferSnapshot, context: u32, paths: (&str, &str)) -> String;
}
pub fn diff_texts(a: &str, b: &str, o: &DiffOptions) -> Vec<TextHunk>;   // used by replay and the CLI

pub struct GitBases { /* gix repo, blob cache keyed by (ref, path) */ }
impl GitBases {
    pub fn open(root: &Path) -> Result<Self, GitError>;
    pub fn text_at(&self, base: &DiffBase, path: &Path) -> Result<Option<Arc<str>>, GitError>;
    pub fn changed_paths(&self, base: &DiffBase) -> Result<Vec<(PathBuf, ChangeKind)>, GitError>;
}
```

**Determinism rule:** `diff_texts` with `DIFF_ALGO = "histogram-v1"` (imara-diff histogram, line tokens, no heuristics that depend on time) must give the same hunks on every OS and in every run. Hunk ids in the ledger depend on it (§4). A time budget may **coarsen** a hunk to `Replaced`, but only in views. Replay never uses a time budget.

### 2.9 `kod_review`: change sets, hunks, decisions

```rust
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)] pub struct ChangeSetId(pub Ulid);
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct HunkId { pub change_set: ChangeSetId, pub file: u16, pub index: u16 }  // text: "01jg7k:2:3"

pub struct ChangeSet {
    pub id: ChangeSetId, pub project: ProjectKey,
    pub agent: AgentRef, pub agent_name: String, pub color: String,  // as v2's agent marks
    pub cause: ChangeCause,           // { turn_id, prompt_excerpt (≤ 200 chars, v2 "said") }
    pub source: Source, pub created_ms: u64,
    pub files: Vec<FileChange>,
}
pub enum Source { AcpDiff, McpEdit, Watcher, CliRecord, Reconcile }
pub struct FileChange {
    pub path: RelPath, pub before: BlobState, pub after: BlobState,
    pub kind: FileChangeKind,         // Modified | Created | Deleted | Renamed{from} | Binary | TooLarge
    pub hunks: Vec<ReviewHunk>,
}
pub enum BlobState { Stored(BlobHash), Absent /* file did not exist */, Unknown /* reject impossible */ }
pub struct ReviewHunk {
    pub id: HunkId, pub before_rows: Range<u32>, pub after_rows: Range<u32>,
    pub before_text: Arc<str>, pub after_text: Arc<str>, pub content_hash: u64,
    pub state: HunkState,
    pub live: Option<LiveHunk>,       // present only when a buffer for the file is open
}
pub struct LiveHunk { pub range: Range<Anchor>, pub ops: SmallVec<[OpId; 2]> }

#[derive(Clone, Debug, PartialEq)]
pub enum HunkState {
    Pending,
    Accepted { by: Actor, at_ms: u64 },
    Rejected { by: Actor, at_ms: u64 },
    Conflicted(ConflictKind),
    Superseded { by: HunkId },        // a later hunk replaced this text; returns to Pending if that one is rejected
    Stale { reason: StaleReason },    // file deleted, git checkout, base gone
}
#[derive(Clone, Debug, PartialEq)]
pub enum ConflictKind { OverlapsUnsavedUserEdit, DependsOnLater(Vec<HunkId>), DiskDiverged, BaseUnknown }
pub enum Actor { User, Cli { client: String }, Agent(ChatId) /* only with grant */, Policy(&'static str) }

pub enum Target { Hunk(HunkId), File { cs: ChangeSetId, path: RelPath }, ChangeSet(ChangeSetId),
                  Chat(ChatId), Path(RelPath), All }
pub enum Decision { Accept, Reject(RejectMode), Ask { verb: AskVerb, text: String }, Reopen }
pub enum AskVerb { Ask, Fix, WriteTest, Explain }       // v2's Sor / Düzelt / Test yaz / Açıkla

pub struct DecisionReport { pub decided: Vec<(HunkId, HunkState)>, pub conflicts: Vec<(HunkId, ConflictKind)>,
                            pub files_written: Vec<RelPath>, pub notices_queued: Vec<ChatId> }

/// Read side: built from the ledger (§4); live side: attached buffers.
pub struct ReviewStore { /* change sets, per-path chains, live attachments */ }
impl ReviewStore {
    pub fn load(ledger: &LedgerReader) -> Result<Self, LedgerError>;
    pub fn apply_record(&mut self, r: &LedgerRecord);            // incremental, from hub events
    pub fn query(&self, f: &ReviewFilter) -> Vec<&ChangeSet>;    // by chat, state, path, since
    pub fn chain(&self, path: &RelPath) -> Option<&FileChain>;   // base → after₁ → … (§3.5)
    pub fn attach(&mut self, path: &RelPath, b: &mut Buffer, disk_now: &str) -> AttachReport; // replay
    pub fn detach(&mut self, path: &RelPath);
    /// Plans a decision without side effects (used by --dry-run and by the UI to warn).
    pub fn plan(&self, t: &Target, d: &Decision, mode: RejectMode) -> Result<DecisionPlan, ReviewError>;
    /// Applies a plan to attached buffers (reject = undo_ops) and returns the records to append.
    pub fn execute(&mut self, p: DecisionPlan, store: &mut BufferStore) -> Result<(DecisionReport, Vec<LedgerRecord>), ReviewError>;
}
```

### 2.10 `kod_bigfile`

```rust
pub trait ByteSource: Send + Sync {
    fn len(&self) -> u64;
    fn read_at(&self, offset: u64, buf: &mut [u8]) -> std::io::Result<usize>;
    fn identity(&self) -> FileIdentity;                    // dev+inode / file id + size + mtime
}
pub struct PreadSource { /* File + 64 KB block LRU, cap 16 MB */ }   // default on every OS
pub struct MmapSource  { /* memmap2::Mmap */ }                        // opt-in, benches only (§5.2)

pub struct LineIndex { /* every 1024th line start: Vec<u64>; ~80 KB per 10 M lines */ }
pub enum IndexState { Building { scanned: u64, lines_so_far: u64 }, Ready { lines: u64 } }

pub struct BigFile { /* Arc<dyn ByteSource>, Arc<RwLock<LineIndex>>, encoding, follow */ }
impl BigFile {
    pub fn open(path: &Path) -> std::io::Result<Self>;              // no read beyond the first 64 KB
    pub fn first_lines(&self, n: usize) -> Vec<Arc<str>>;           // from one 64 KB read
    pub fn last_lines(&self, n: usize) -> Vec<Arc<str>>;            // backward scan, no index needed
    pub fn start_index(&self, threads: usize, cancel: CancelFlag) -> IndexHandle;  // 4 MB chunks, parallel
    pub fn index_state(&self) -> IndexState;
    pub fn lines(&self, rows: Range<u64>) -> Result<Vec<Arc<str>>, NotIndexedYet>; // ≤ 1024-line seek
    pub fn line_at_byte(&self, offset: u64) -> LineGuess;           // exact if indexed, else estimate
    pub fn search(&self, q: &SearchQuery, threads: usize, out: &dyn Fn(BigMatch) -> Flow, cancel: &CancelFlag);
    pub fn follow(&mut self, on: bool);   // tail -f: watcher extends the index; shrink = reopen
    pub fn long_line_cap(&self) -> usize; // lines over 64 KB are shown in 64 KB slices with a banner
}
```

### 2.11 `kod_fs`: disk sync, watcher, encodings

```rust
pub struct FileMeta { pub encoding: &'static encoding_rs::Encoding, pub bom: bool,
                      pub line_ending: LineEnding /* Lf | CrLf | Mixed(first) */,
                      pub identity: FileIdentity, pub hash: u64 /* xxh3 of the bytes */ }
pub trait Fs: Send + Sync {   // RealFs, FakeFs (tests: slow disk, ENOSPC, EACCES, rename races)
    fn load(&self, p: &Path) -> std::io::Result<(Rope, FileMeta)>;
    fn save_atomic(&self, p: &Path, text: &Rope, meta: &FileMeta) -> std::io::Result<FileMeta>; // temp + fsync + rename, keeps mode/xattrs
    fn metadata(&self, p: &Path) -> std::io::Result<FileIdentity>;
    fn watch(&self, roots: &[PathBuf], tx: Sender<FsEvent>) -> Result<WatchHandle, WatchError>;
}
pub enum FsEvent { Changed(PathBuf), Created(PathBuf), Removed(PathBuf),
                   Renamed { from: PathBuf, to: PathBuf }, Rescan /* overflow */, GitHeadMoved }
pub struct DiskSync { /* per open buffer: last_synced snapshot + FileMeta */ }
impl DiskSync {
    /// Called on FsEvent for an open buffer. Reads off-thread; same hash → no-op.
    pub fn on_disk_change(&mut self, b: &mut Buffer, new: (Rope, FileMeta), attribution: Attribution) -> SyncOutcome;
    pub fn mark_saved(&mut self, b: &Buffer, meta: FileMeta);
}
pub enum Attribution { ToolCall(AgentRef), Probable(AgentRef), Unknown }
pub struct UnsavedJournal { /* <data root>/kod/unsaved/<hash>.json, written when idle for 2 s */ }
```

---

## 3. The agent-edit model

### 3.1 Where agent edits come from

| Path | How the hub/app learns of it | Attribution | Notes |
|---|---|---|---|
| **A. ACP tool call with a diff** | The hub receives `tool_call` / `tool_call_update` with content `{type:"diff", path, oldText, newText}` (ACP spec). v2 already reads this as `i.diffs` (`extension/extension.js:2230`, `:2689`) | Exact (chat + toolCallId) | The agent writes the disk itself. `oldText` may be a snippet (Edit) or absent (Write) |
| **B. MCP edit via `faustian-mcp`** | Tool call routed hub → app (`editor.apply`) | Exact | Optional: agents that support it can write through Faustian (00 Q43) |
| **C. Agent writes from a shell** (`sed`, codegen, `git checkout -p`) | Watcher event in the app. The hub correlates it with the chat's running tool call on that cwd | Probable (chat), else Unknown | The most common path for terminal agents (round 1 §3.10) |
| **D. External tools** (formatter, git, another editor) | Watcher | Unknown → `Disk{None}` | Recorded and auto-accepted by `Policy("unattributed")` unless the setting `review.trackUnattributed` is on |
| **E. CLI record** | `faustian review record -- <cmd>` snapshots before/after | `Cli{client}` or `--author` | For CI and for agents outside Faustian |

### 3.2 Who owns what

```
 hub (faustiand)             = ONLY writer of the review ledger; knows tool calls; leases paths
 app (kod_*) main thread      = ONLY writer of an open buffer; claims paths it has open
 faustian CLI                 = reader of the ledger; writer of files only under a hub lease
 faustian-mcp (per chat)      = asks the hub; agents get read-only review ops by default
```

- **The hub writes ledger records, and Rust decides text.** The hub stays Node in v3.0 (00 §1), so it does no diffing. It stores observations, blobs and decisions in the order it receives them. The app and the CLI compute hunks with the deterministic `diff_texts` (§2.8).
- **Path claims:** the app sends `editor.claim {paths}` for every open buffer, and the hub drops the claims when the `ui` connection closes. While a path is claimed, a `review.decide` from the CLI or the phone is forwarded to the app, which applies it in the buffer. While it is unclaimed, the hub grants a **lease** (`review.lease`, TTL 10 s, renewable) to the asking CLI, which replays, applies and writes the file, then sends the decision.

### 3.3 Merging into one buffer: the rules

Let `S` be the buffer's last snapshot that equals disk (`DiskSync.last_synced`). A disk change arrives with text `D`:

1. `edits = diff_texts(S.text, D)`. The edits are expressed in `S` coordinates.
2. `buffer.apply_at(&S, edits, author, cause, policy)`:
   - Each range is turned into anchors in `S`, then resolved in the current buffer.
   - **Overlap test:** a range overlaps when any *visible* op made since `S` by a different author touches it. "Touches" means it inserted inside the range, deleted inside it, or inserted at an edge on the same row.
   - Non-overlapping edits are applied as one transaction by `author`.
   - Overlapping edits: with `OverlapPolicy::HoldOverlapping` (the app's default for disk changes while the buffer is dirty), they are **not applied**. They come back as `HeldEdit`s, and the review store turns each into a hunk in state `Conflicted(OverlapsUnsavedUserEdit)`.
3. `DiskSync.last_synced` becomes the snapshot that *would* equal `D`: `S` plus all of `edits`, including the held ones. It is kept as a separate rope only while held edits exist. Otherwise it is the current snapshot minus the user's unsaved edits, which is cheap with fragments.
4. **If the buffer is clean** (no unsaved user ops), nothing can overlap. The change is applied fully and the buffer stays clean (it equals disk).
5. **Not dirty after an agent edit:** a buffer whose only edits since save are agent ops that came *from* disk is clean. Agent edits never make a buffer dirty on their own. Only user edits do.

**Consequence:** the user's typing is never blocked or overwritten. Agents' writes are never lost: they are on disk, in the ledger, and visible either as a pending hunk or as a conflict. A save with open conflicts asks "Saving replaces agent X's change in lines 40–52 of foo.rs: Keep mine / Take agent's / Review". The CLI has no save. Its decisions go through the lease, and it refuses to write while conflicts are open unless given `--force`.

### 3.4 Accept, reject and the dependency rule

- **Accept** changes no text. The hunk's state becomes `Accepted`, and a `hunk.decided` record is appended. With `review.gitAddOnAccept` (default off, 00 Q42) the app also stages that hunk with `git apply --cached` on a generated patch.
- **Reject** = `undo_ops(hunk.live.ops, mode)`. The text written by the agent's ops is hidden, and the text they deleted comes back. Any text the user typed inside the hunk stays, because it is a separate op.
- **Dependency:** a later op L *depends on* op A if L deleted a fragment inserted by A, or if L inserted inside a fragment inserted by A.
  - If every dependant is a `User` op, the reject proceeds. The user's insertions stay, and their deletions of the agent's text become moot.
  - If a dependant belongs to **another agent or another change set still Pending**:
    - `Refuse` (the default) returns `Conflicted(DependsOnLater([...]))` and changes nothing.
    - `Cascade` also rejects the dependants and reports them.
    - `KeepLater` rejects only the parts of A that are still visible, and leaves later hunks as they are.
- **Superseded:** if agent B replaces text that agent A inserted (a dependant), A's hunk becomes `Superseded{by: B's hunk}`. Accepting B finalises A as superseded. Rejecting B returns A to `Pending`. Rejecting A while B is pending falls under the dependency rule above.
- **Reopen** (un-reject) = `redo_ops`, allowed while the ops still exist in the buffer or in the ledger chain.
- **Rejecting while the agent is still running** queues a notice in its chat ("The user rejected your change in `foo.rs` lines 40–52. Do not apply it again."), delivered as a queued message after the turn (v2's CLI already has `send --queue`). The setting `review.notifyAgentOnReject` defaults to on.

### 3.5 Replay: one code path for live, restart and headless

For each tracked path, the review store keeps a **chain**: `base blob → (cs₁, after₁) → (cs₂, after₂) → … → (csₙ, afterₙ)`, plus decisions. To attach a buffer:

1. `Buffer::new(base, Author::Replay)`.
2. For each link `k`: `edits = diff_texts(after_{k-1}, after_k)`, applied with `apply_at` as author `Agent(cs_k)`. Each hunk's ops are recorded as `LiveHunk`.
3. Apply decisions in ledger order. A rejected hunk means `undo_ops`. These are the decisions already executed earlier, so the result must equal disk.
4. Compute `delta = diff_texts(expected, disk_now)`. If it is empty, the buffer matches disk. If not, apply it as `Disk{attributed_to: None}` (outside change while nobody watched). Hunks overlapping the delta become `Conflicted(DiskDiverged)`.
5. **Cost:** n diffs of the file. n is capped by `review.maxChainPerFile` (default 50). Older links are folded into a new base once all their hunks are decided. A file with 50 pending agent writes is unusual, and 50 diffs of a 10k-line file take well under 50 ms (S4 measures this).

The app runs replay when it opens a tracked file. The CLI runs the same code in memory for `reject`. Hunk ids are `(change set, file index, hunk index in diff_texts(after_{k-1}, after_k))`, which is stable because `diff_texts` is deterministic.

### 3.6 Conflict and edge cases

| # | Situation | Result | User sees | CLI |
|---|---|---|---|---|
| K1 | Agent writes lines 40–52, the user has unsaved edits at line 200 | Merged: buffer = user's edits + agent's. Hunk `Pending`. Buffer still dirty only because of the user's edits | Agent tint on 40–52 | `review list` shows it pending |
| K2 | Agent writes lines 40–52, the user has unsaved edits on line 45 | Agent edit **held**. Hunk `Conflicted(OverlapsUnsavedUserEdit)`. Disk has the agent's version | Inline 3-way block: base / mine / agent's, with Keep mine · Take agent's · Both | Exit 9 for `accept`/`reject` on it until the user decides |
| K3 | The user types inside a pending agent hunk, then rejects it | Agent ops hidden; user's text kept (F-REV-5) | Only the agent's text goes | Same through the lease |
| K4 | The user deletes all of a pending agent hunk, then rejects it | The text the agent replaced comes back; the user's deletion is moot | Original text back | Same |
| K5 | Agent B rewrites lines agent A just wrote (both pending) | A → `Superseded{by B}` | Stack: "B over A", reject B → A back | `reject A` exits 11 (`conflict`) unless `--cascade` or `--keep-later` |
| K6 | Two agents write different parts of one file at about the same time | Each disk write is diffed against the previous `after`; attribution comes from tool-call correlation (§3.7) | Two colours | Two change sets |
| K7 | Agent write arrives during IME composition | Composition is an overlay, not an op. The agent op applies. If it deletes the composition anchor, the composition is cancelled and a notice is shown | Composition keeps going or cancels cleanly | — |
| K8 | `git checkout` / branch switch | `GitHeadMoved` + many changes: pending hunks in changed files → `Stale{GitCheckout}`; no change sets created for the checkout | Banner: "Branch changed: N agent changes are stale" | `review list --state stale` |
| K9 | File deleted while hunks pending | Hunks `Stale{Deleted}`. If an agent deleted it via a tool call: a `Deleted` FileChange that can be rejected (the file is restored from the before blob) | Deleted file in review-all | `reject` restores the file |
| K10 | File renamed (watcher `Renamed`, or delete + create with the same hash within 2 s) | A `path.moved` record; chain follows | Hunks follow | Paths shown as new path, `--json` has `renamedFrom` |
| K11 | App closed, agent edits, someone else edits the same lines, then `faustian reject` | Replay finds the delta overlapping → `Conflicted(DiskDiverged)`; nothing written | Next app start shows conflict | Exit 9, JSON lists the rows |
| K12 | Agent writes a > 8 MB file or binary | `TooLarge`/`Binary` FileChange, no hunks; reject restores the whole before blob if it was stored (≤ `review.maxBlobBytes`, 8 MB), else accept-only | "File replaced (12 MB)" | `reject` exits 5 (notAllowed) with `reason: "no-before-blob"` |
| K13 | Agent converts CRLF → LF for the whole file | One `LineEndingsOnly` hunk, not 10,000 | "Line endings changed" | One hunk |
| K14 | User's Cmd-Z after an agent edit | Undoes only the user's last transaction | Agent text untouched | — |
| K15 | User's Cmd-Z of text an agent later edited inside | Proceeds (the user asked for it). The agent's insertion stays where its anchor resolves. Hunk stays Pending, marked "context changed" | Hunk badge | — |
| K16 | ACP `oldText` is a snippet and the file changed twice before the hub read it | §3.7: the hub derives `after₁` by applying the snippet to `before`. Changes it cannot explain wait for the next tool call or become `Disk{Probable}` | Correct split in most cases | — |
| K17 | Accept/reject arrives for a hunk whose content hash differs (algorithm version changed, or a race) | Refused: `ReviewError::HunkChanged` | "This change moved; review again" | Exit 9 with `reason: "hunk-changed"` |
| K18 | Very large tool call (one call edits 2,000 files) | One change set, files loaded lazily in review-all | Grouped by folder, collapsed | `review list --summary` |

### 3.7 Attribution details (hub side)

- **ACP diff (path A):**
  - At `tool_call_update` with `status: completed`, the hub reads the file and stores it as `after`.
  - `before` is the previous `after` in the chain if the file's identity and hash still match it. Otherwise, if `oldText` is non-empty and `newText` occurs exactly once in `after`, then `before = after` with that occurrence replaced by `oldText`. Otherwise `before = Unknown`.
  - When the snippet does not explain all of `after − before`, the hub keeps `after_derived = apply(before, oldText → newText)` for this call. The rest waits up to 2 s for another tool call on the same path, and otherwise goes to `Disk{Probable(chat)}`.
- **Watcher (path C):**
  - The app sends `review.observe {path, before_hash, after_blob, at}`.
  - The hub attributes the change to the chat whose `in_progress` tool call of kind `edit`/`execute` started before the event in that cwd. If several chats are running there, it is `Unknown`, shown as "one of: A, B".
- **De-duplication:** the same `(path, after_hash)` from path A and path C within 5 s is one observation, and the one with exact attribution wins.

### 3.8 Sequence diagrams

**(a) Agent edit arrives while the user types in the same file**

```mermaid
sequenceDiagram
  participant Ag as Agent CLI
  participant Hub as faustiand
  participant App as App main thread
  participant Buf as Buffer (kod_text)
  participant BG as Background (diff/syntax)
  Ag->>Ag: writes src/a.rs on disk
  Ag-->>Hub: ACP tool_call_update {diff path=a.rs oldText newText, completed}
  Hub->>Hub: read a.rs → after blob; derive before (§3.7)
  Hub->>Hub: append cs.open + file.observed (fsync batch ≤100 ms)
  Hub-->>App: event review.observed {cs, path, before, after}
  Note over App: watcher also fires for a.rs → deduped by after_hash
  App->>BG: diff_texts(last_synced, after) (cancelable)
  BG-->>App: edits in last_synced coordinates
  App->>Buf: apply_at(last_synced, edits, Agent(cs), HoldOverlapping)
  Buf-->>App: MergeOutcome {applied tx, held: [] or [overlaps]}
  App->>App: ReviewStore: hunks Pending / Conflicted; agent tint; scrollbar marks
  App->>BG: syntax.reparse + diff.update (latest wins)
  Note over App,Buf: user keystrokes keep flowing on the main thread, never wait
```

**(b) Reject one hunk that has user text inside (app open)**

```mermaid
sequenceDiagram
  participant U as User
  participant App as App
  participant Buf as Buffer
  participant Hub as faustiand
  participant Ag as Agent chat
  U->>App: "n" on hunk 01jg7k:1:2
  App->>App: ReviewStore.plan(Hunk, Reject(Refuse))
  App->>Buf: undo_ops(hunk.ops, Refuse)
  Buf-->>App: UndoReport (user ops kept) | UndoConflict(dependants)
  alt ok
    App->>App: save buffer if it was clean before (atomic)
    App->>Hub: review.decide {hunk, rejected, content_hash}
    Hub->>Hub: append hunk.decided
    Hub-->>Ag: queued notice "user rejected lines 40–52" (if still running)
  else other agent depends on it
    App-->>U: "Agent B changed this after A: Reject both / Keep B's text / Cancel"
  end
```

**(c) Headless: `faustian reject 01jg7k:1:2` with the app closed**

```mermaid
sequenceDiagram
  participant CLI as faustian CLI
  participant Hub as faustiand (auto-started headless)
  participant FS as Disk
  CLI->>Hub: review.lease {path: src/a.rs}
  alt path claimed by an app window
    Hub-->>CLI: {claimedBy: "ui"}
    CLI->>Hub: review.decide {...} (hub forwards to the app; flow (b))
  else lease granted
    Hub-->>CLI: {lease, ttl: 10s, chain, decisions, blobs}
    CLI->>FS: read src/a.rs
    CLI->>CLI: replay chain + disk delta (§3.5) → undo_ops
    alt conflict (K11)
      CLI->>Hub: review.release
      CLI-->>CLI: exit 11, JSON {conflicts:[...]}
    else ok
      CLI->>FS: save_atomic (encoding/EOL preserved)
      CLI->>Hub: review.decide {hunk, rejected, lease, written_hash}
      Hub->>Hub: append hunk.decided; release lease
      CLI-->>CLI: exit 0, JSON DecisionReport
    end
  end
```

**(d) External change on disk while the user has unsaved overlapping edits**

```mermaid
sequenceDiagram
  participant Tool as git / formatter
  participant W as Watcher (kod_fs)
  participant App as App
  participant Buf as Buffer
  Tool->>W: writes b.rs
  W-->>App: FsEvent::Changed(b.rs) (debounced 50 ms)
  App->>App: read off-thread; hash equal? → done
  App->>Buf: apply_at(last_synced, edits, Disk{None}, HoldOverlapping)
  Buf-->>App: held edits on lines the user changed
  App-->>App: banner "b.rs changed on disk; 1 conflict" + inline 3-way
  Note over App: no silent overwrite; save asks first
```

---

## 4. The review ledger: file format and versioning

### 4.1 Layout

```
<data root>/review/                     data root = ~/.faustian (v3.0) or ~/.faustian-preview (P1–P3, 00 C5)
  format.json                           {"format": "faustian-review", "v": 1, "created": "..."}
  <project-key>/                        project-key = first 16 hex of sha256(canonical project root)
    project.json                        {"v":1, "root": "/abs/path", "gitDir": ".../.git" | null}
    ledger/000001.jsonl                 append-only segments, rotated at 16 MB
    ledger/000002.jsonl
    state.json                          compacted snapshot (atomic temp+rename), rebuilt from segments if missing/bad
    blobs/ab/cdef….z                    content-addressed by sha256 of the raw bytes; zstd if the hub's Node has it, else gzip;
                                        readers detect by magic bytes; raw if < 512 bytes
    leases.json                         not persisted state: only for debugging, rewritten by the hub
```

### 4.2 Records

One JSON object per line, UTF-8, `\n`-terminated. Every record has `v`, `seq` (strictly increasing within a project), `t` (ms since epoch) and `type`. The JSON Schema is checked into `schema/review-ledger.json` and generated into JS (hub) and Rust (`kod_review`), like the other protocol schemas (00 §2).

```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "$id": "https://faustian.dev/schema/review-ledger-v1.json",
  "type": "object",
  "required": ["v", "seq", "t", "type"],
  "properties": {
    "v": { "const": 1 },
    "seq": { "type": "integer", "minimum": 1 },
    "t": { "type": "integer" },
    "type": { "enum": ["cs.open", "file.observed", "hunk.decided", "cs.closed", "path.moved",
                       "ask.sent", "chain.folded", "stale.marked"] }
  },
  "allOf": [
    { "if": { "properties": { "type": { "const": "cs.open" } } }, "then": {
      "required": ["cs", "chat", "agentName", "color", "source"],
      "properties": {
        "cs": { "type": "string", "pattern": "^[0-9a-hjkmnp-tv-z]{26}$" },
        "chat": { "type": "string" }, "toolCall": { "type": ["string", "null"] },
        "machine": { "type": ["string", "null"] }, "agentName": { "type": "string", "maxLength": 60 },
        "color": { "type": "string", "pattern": "^#[0-9a-fA-F]{6}$" },
        "source": { "enum": ["acp-diff", "mcp-edit", "watcher", "cli-record", "reconcile"] },
        "turn": { "type": ["string", "null"] }, "said": { "type": "string", "maxLength": 200 } } } },
    { "if": { "properties": { "type": { "const": "file.observed" } } }, "then": {
      "required": ["cs", "file", "path", "before", "after", "kind", "diffAlgo"],
      "properties": {
        "cs": { "type": "string" }, "file": { "type": "integer", "minimum": 0, "maximum": 65535 },
        "path": { "type": "string", "description": "project-relative, '/' separators, NFC" },
        "before": { "description": "blob hash | 'absent' | 'unknown'", "type": "string" },
        "after":  { "description": "blob hash | 'absent' (deleted)", "type": "string" },
        "kind": { "enum": ["modified", "created", "deleted", "binary", "too-large"] },
        "attribution": { "enum": ["exact", "probable", "unknown"] },
        "diffAlgo": { "const": "histogram-v1" },
        "eol": { "enum": ["lf", "crlf", "mixed"] }, "encoding": { "type": "string" } } } },
    { "if": { "properties": { "type": { "const": "hunk.decided" } } }, "then": {
      "required": ["hunk", "state", "by", "contentHash"],
      "properties": {
        "hunk": { "type": "string", "pattern": "^[0-9a-z]{26}:[0-9]+:[0-9]+$" },
        "state": { "enum": ["accepted", "rejected", "reopened", "superseded-final"] },
        "mode": { "enum": ["refuse", "cascade", "keep-later"] },
        "by": { "type": "object", "required": ["kind"], "properties": {
          "kind": { "enum": ["user", "cli", "agent", "policy"] }, "client": { "type": "string" },
          "machine": { "type": ["string", "null"] } } },
        "contentHash": { "type": "string", "pattern": "^[0-9a-f]{16}$" },
        "writtenHash": { "type": ["string", "null"], "description": "sha256 of the file after a reject" } } } }
  ]
}
```

`attribution` left out means unknown: `schema/review-ledger.json` (the v 1 as built) lists only `exact` and `probable`, a reader takes the value `"unknown"` as left out, and a writer does not write it (plan/13, "inceleme defteri v1 biçim seçimleri").

`cs.closed` is written when every hunk of a change set is decided or stale. `chain.folded {path, newBase}` folds decided links into a new base (§3.5). `stale.marked {hunks, reason}` records stale hunks. `ask.sent {hunk, chat, verb}` records an Ask.

### 4.3 Rules

- **Versioning:** `v` is the major version.
  - A reader that sees a higher `v` in `format.json` refuses to write and opens the ledger read-only. The CLI exits 5 with `reason: "ledger-newer"`.
  - Additive fields and new record `type`s do not change `v`. Readers skip unknown types and fields.
  - A change of meaning, or a new `diffAlgo`, needs `v: 2` and a migration that writes new segments. It never rewrites old ones.
- **Crash safety:**
  - The hub appends with one `write` per batch. It fsyncs within 100 ms for observations and **before acknowledging** a `hunk.decided`.
  - On read, a last line without `\n` or with invalid JSON is a torn write. It is ignored and truncated on the next open.
  - `seq` gaps are logged and tolerated. `state.json` is only a cache.
- **Single writer:** the hub holds `<project-key>/ledger/.lock`, created with `O_EXCL` and containing its pid and start time. If the lock is stale (pid dead, or start time differs), it is taken over.
  - The CLI never appends. If no hub is running, mutating CLI commands start `faustiand --headless` (§6.4).
  - Read-only commands read the segments directly. They tolerate concurrent appends by reading up to the last `\n`.
- **Size and garbage collection:**
  - Blobs are stored only for files ≤ `review.maxBlobBytes` (8 MB).
  - A closed change set older than `review.keepDecidedDays` (14) is dropped. Its blobs are kept only while a newer chain still refers to them.
  - Total cap is `review.maxBytes` (1 GB). Above it, the oldest closed sets go first. **Pending sets are never collected automatically**. Instead, a notice shows them with their age.
- **Privacy:** the ledger holds file contents (blobs) and prompt excerpts (`said`). It lives in the data root with the same permissions as chats (0700 dir, 0600 files on Unix). The crash reporter never attaches it.
- **v2 import:** v2 has no persisted change sets. Its in-memory `shellEdits` (`extension/extension.js:2686`) covers the last 40 calls and is lost on restart, so nothing is imported.

### 4.4 Link ops for the editor and review

New rows in the Link ops table (`link/ops.js` → the shared ops schema, 05 §6.3). The CLI, `faustian-mcp` and the phone are generated from them.

**Renamed in plan/12 §6:** v2 already uses `review.start` / `review.submit` for project items, so the change-set ops below are named `changes.*` (`changes.list`, `changes.get`, `changes.diff`, `changes.watch`, `changes.decide`, `changes.lease`, `changes.release`, `changes.observe`, `changes.record.begin` / `.end`), and the grants `review` / `reviewDecide` are `changes` / `changesDecide`. `editor.open` is `ui.open` with `kind: "file"` (03-deep §9). The rows keep their first names here for the record.

| Op | Grant | Params → Result | Notes |
|---|---|---|---|
| `editor.open` | `control` | `{path, line?, col?, diffBase?, viewer?, wait?}` → `{window, buffer}` | Opens in the app. With `wait`, returns when the tab closes (git `core.editor` use) |
| `editor.claim` / `editor.release` | ui role only | `{paths[]}` | Internal |
| `editor.apply` | `edit` (new; agents through MCP route B) | `{path, edits[{range, text}] , baseHash, toolCall}` → `{applied, conflicts}` | Exact attribution path |
| `review.list` | `review` (new, read) | `ReviewFilter` → `{v:1, changeSets:[…]}` | Agents have it by default |
| `review.get` | `review` | `{target}` → full change set with hunk texts | |
| `review.diff` | `review` | `{target | path, base, format}` → unified patch or JSON hunks | |
| `review.watch` | `review` | stream of `review.observed` / `review.decided` events | NDJSON in the CLI |
| `review.decide` | `reviewDecide` (new; **not** granted to agents by default) | `{target, decision, mode, dryRun, contentHashes}` → `DecisionReport` | Forwarded to the claiming app or executed under a lease |
| `review.lease` / `review.release` | `reviewDecide` | `{path}` → `{lease, ttl, chain, decisions, blobs}` / `{claimedBy}` | CLI headless |
| `review.observe` | ui role, CLI (`review record`) | `{path, beforeHash, after (blob upload), attribution?}` | |
| `review.record.begin` / `.end` | `reviewDecide` | `{root, author}` → snapshot id / change set | §6 `review record` |

**Why agents cannot decide by default:** an agent that accepts its own changes defeats review. A user can grant `reviewDecide` to one chat, for example a "reviewer" agent, in the chat's permissions. That grant is shown on the chat's card.

---

## 5. Performance design

### 5.1 Typing: p95 ≤ 10 ms (B4/B5)

**The arithmetic 09 must take into account.** B4 is measured from the OS input timestamp to the frame *presented*.
- A frame can only be presented at a display refresh. If an app draws on the next display-link tick after input, latency = wait for the tick (uniform 0..T) + the drawing time, landing at the *following* refresh (+T).
- At **60 Hz** (T = 16.7 ms), even an app that draws instantly when input arrives has p95 ≥ 0.95 × 16.7 ≈ **15.8 ms**. B4's 10 ms cannot be met on the reference Mac's internal 60 Hz panel.
- At **120 Hz** (T = 8.33 ms), drawing **immediately on input** (not on the next tick) with CPU time `c` gives p95 ≈ c + 7.9 ms. **So c must be ≤ ~2 ms**. Drawing on the next tick instead gives p95 ≈ 16 ms.

So two design rules and one measurement rule:
1. **Draw on input.** A key event runs the edit and requests an immediate frame from the input handler, without waiting for the display link. Whether GPUI can present outside its display-link callback on each OS is a **spike question** (ED-S4-13, joins S1). If it cannot, we carry a small patch in our pinned GPUI (00 Q22).
2. **CPU per keystroke ≤ 2 ms p95 on R-mac**, budgeted per stage (single cursor, 100k-line file, soft wrap on):

| Stage | Budget p95 | Thread | How |
|---|---|---|---|
| Event → action dispatch (keymap) | 0.10 ms | main | Precompiled keymap trie |
| Buffer edit + selection refresh | 0.10 ms | main | O(log n) sum-tree insert; anchors resolved in one sorted pass |
| Syntax interpolate (no parse) | 0.05 ms | main | `tree.edit` only; parse runs after, in the background |
| Review/diff/marks bookkeeping | 0.05 ms | main | Only the hunks whose anchor range contains the edit are marked dirty. Re-diff runs in the background after 50 ms |
| LSP `didChange` | 0 ms on main | worker | Snapshot handed over; coalesced 50 ms; flushed before requests |
| Display map update | 0.25 ms | main | Wrap map re-wraps only the edited rows; folds and inlays shift by the patch |
| Layout of visible rows | 0.70 ms | main | Shaped-line cache keyed by (text hash, font, width); only the edited line is reshaped |
| Scene build + GPU submit | 0.60 ms | main | Glyph atlas warm; no per-frame allocation over 64 KB |
| Slack | 0.15 ms | | |
| **Total CPU** | **≤ 2.0 ms** | | Instruction-count bench `type_100k_wrap` on every PR (09 T1) |

3. **Measurement:** we propose that 09 split B4:
   - **B4a:** input → GPU submit ≤ 2 ms p95 (CPU, all OSes).
   - **B4b:** input → presented ≤ 10 ms p95 **at 120 Hz**.
   - **B4c:** at 60 Hz, ≤ one refresh + 2 ms (≤ 18.7 ms).

   This is open question Q1. Zed's own end-to-end measurement of ~24–26 ms keypress-to-pixel at 120 Hz (09 [Z2]) includes the keyboard, compositor and display, and is consistent with this arithmetic.

Typing never waits on:
- a parse (old tree interpolated),
- an LSP response (completion opens when it arrives; a typed character never waits for it),
- a diff (gutter updated within 50 ms in the background),
- a save (atomic save on a worker; the buffer snapshot is handed over),
- the hub (review events are applied between frames),
- the disk.

The debug watchdog (09 B17) fails tests when the main thread blocks for over 16 ms in the typing scenarios.

**Multi-cursor:** 100 cursors = one op with 100 ranges. Budget ≤ 2 ms + 10 µs per extra cursor (ED-S4-07 measures it).

**Agent edits while typing:**
- An `apply_at` of a 200-line agent change costs the diff, which runs in the background, plus O(k log n) to apply on the main thread. Budget: ≤ 1 ms on the main thread per agent write. Larger writes are applied in slices of ≤ 1 ms between frames, behind an "applying…" marker. Each slice is a separate op with the same transaction id, so undo/reject remains one unit.
- Arrival → visible hunk ≤ 100 ms (proposed budget B23).

### 5.2 The 1 GB file (B9–B11): prototype numbers and the design

**Prototype** (/tmp/v3-bench/04-deep, C, 1 GB synthetic log, 10,116,141 lines, warm page cache). The machine was an Apple M5 at **load average ~50** (other agents running), so treat these as noisy upper bounds and re-measure on R-mac in S4.

| Method | Index time (3 runs) | Memory added | Notes |
|---|---|---|---|
| mmap, 1 thread, memchr | 2303 / 188 / 411 ms | phys_footprint +0.5 MB, **RSS +1,024 MB** | The first run paid page-fault costs. Resident pages fall to 0 only after `MADV_DONTNEED` + `munmap` |
| mmap, 4 threads | 42 / 62 / 50 ms | (same pages) | |
| mmap, 4 threads, memmem search (no hits) | 257 / 486 / 484 ms | | |
| **pread 4 MB chunks, 1 thread** | 182 / 324 / 284 ms | **footprint +4 MB, RSS +4 MB** | |
| **pread 4 MB chunks, 4 threads** | 383 / 149 / 95 ms | **+16 MB** | |
| pread 4 threads, memmem search | 732 / 468 / 439 ms | +16 MB | Inside B10's ≤ 2 s |
| First 60 lines (one 64 KB pread) | 0.006–0.034 ms | | B9 first screen is bounded by the window, not the file |
| Last 60 lines (backward scan) | < 0.01 ms | | B10 "jump to end" needs no index |
| Sparse index size (every 1024th line) | 77 KB | | Matches 09's 70 KB for 9.3 M lines |

**Decision: pread by default on all OSes; mmap only as an opt-in `ByteSource`.** Reasons:
1. **Memory accounting:** 09 measures Linux with **PSS**, which counts resident file-backed pages of a mapping. A full scan through a mapping makes them resident (RSS +1 GB above), which would break B11 (≤ 100 MB) on Linux unless every chunk is `madvise`d away. pread keeps the pages in the kernel's page cache, outside the process.
2. **Truncation:** if another process truncates a mapped file (log rotation), reading the lost pages raises SIGBUS. `memmap2` documents that changing a mapped file is undefined behaviour. pread just returns fewer bytes.
3. **Windows:** while a mapping exists, `SetEndOfFile` on that file fails with `ERROR_USER_MAPPED_FILE`, so mapping a live log would break the writing program's rotation.
4. **Speed is not a reason to choose mmap:** both are well inside budget, and scans are parallel either way.

**Viewer design:**
- `open` reads 64 KB and draws, without waiting for the index (B9 ≤ 500 ms; the expected time is single-digit ms plus window creation).
- The index builds on 4 threads in 4 MB chunks, with `posix_fadvise(SEQUENTIAL)` on Linux and `F_RDAHEAD` on macOS.
- Until the index is ready, the scrollbar is byte-proportional and line numbers show "≈". "Go to end" uses a backward scan.
- Display reads go through a 64 KB-block LRU (16 MB cap).
- Search is a parallel chunked scan with an overlap of `pattern_len − 1` bytes. Regex uses the `regex` crate's literal prefilter, and multi-line regex is off in the viewer.
- **Growing files:** the watcher extends the index from the last offset. If the file shrinks, or its identity (inode/file id) changes, the viewer reopens it and keeps the scroll position by line number.
- **Long lines** (minified files): lines over 64 KB are shown in 64 KB slices with a banner, and shaping covers the visible slice only (round 1 §3.4).
- **Encodings:** UTF-8 and ASCII are viewed directly. UTF-16 files over 50 MB are transcoded per block (BOM-detected). Other legacy encodings over 50 MB are shown as UTF-8 with replacement characters, plus a banner.

**Size tiers** (round 1 §3.4, now concrete):

| Size | Mode | Parse | LSP | Review/diff |
|---|---|---|---|---|
| ≤ 8 MB (S4 may move it) | Full editor | Full background parse | Yes | Yes |
| 8–50 MB | Full editor | Windowed parse (follows scroll) | No (banner) | Yes (diff in background, budgeted) |
| 50 MB – 1 GB | Editor "degraded": rope loaded in the background with progress; soft wrap off by default | Off | No | Accept-only (`TooLarge`) |
| > 1 GB or binary | **BigFile viewer**, read-only | Off | No | Accept-only |

**B12 (50 MB, memory ≤ 2× file):**
- Rope memory depends on chunk size: Zed's 64-byte chunks gave about 2.9× for a 138 MB file (PR #10321). ED-S4-03 measured ours: at `CHUNK_MAX = 256` the rope alone is 1.82× the file, and 1.45× at 1024 without the 4-byte-char bitmap (plan/p0/s4-editor-cekirdegi.md §3).
- **The default stays `CHUNK_MAX = 256` with the 4-byte-char bitmap (z10zfo).** The S4 report proposed 1024 without the bitmap for memory (§5.2 there). z10zfo measured both layouts one after the other on the same machine, with s4-measure's `layouts_only` input. The B4a, B5 and B12 probes (`kod_bench::budgets`, the core's share, no window) ran on Linux ubuntu-24.04 (run 53283054266) and Windows windows-2025 (53283056920), 5 runs each, and on macOS macos-15 arm64 (53283059769), 4 runs because GitHub found no machine for run 3. Each cell is the median of the runs, with the worst run in brackets:

  | probe | Linux 256 | Linux 1024 | Windows 256 | Windows 1024 | macOS 256 | macOS 1024 |
  |---|---:|---:|---:|---:|---:|---:|
  | B4a, 1,000 lines, p95 of 200 keys (ms; budget 2) | 0.017 [0.018] | 0.036 [0.038] | 0.021 [0.030] | 0.079 [0.116] | 0.014 [0.029] | 0.048 [0.082] |
  | B5, 100,000 lines, p95 of 200 keys (ms; budget 2) | 0.024 [0.031] | 0.039 [0.044] | 0.028 [0.032] | 0.042 [0.052] | 0.036 [0.056] | 0.054 [0.067] |
  | B12, 50 MB: open + first screen's window parse (ms; budget 300) | 115.8 [121.7] | 117.1 [119.0] | 75.0 [78.8] | 68.3 [73.0] | 81.9 [82.8] | 87.4 [154.1] |
  | B12 memory added, × file (budget 2) | 1.964 [2.000] | 1.726 [1.884] | 1.948 [1.955] | 1.559 [1.562] | 1.925 [1.955] | 1.492 [1.492] |

  The memory metric is PSS on Linux, private bytes on Windows and `phys_footprint` on macOS. The macOS columns have 4 runs, so they do not meet the 5-run rule.

  These probes alone would allow the change:
  - B4a and B5 cost 1.5–4 times more per key, but the worst run is 0.116 ms, 6 % of the 2 ms budget.
  - B12's open time stays within noise. macOS's 154 ms comes from one run out of four; the other three are 83–88 ms.
  - B12's memory falls. At 256 the worst Linux run was right at the 2× limit (1.9995×); at 1024 it is 1.88×.

  **The multi-cursor budget is why the default stays.** plan/04 §5.1 gives 100 cursors ≤ 2.99 ms. We ran ED-S4-07's bench (`kod_select`, 200 keys per case) at both layouts: Linux run 53296318097 and Windows run 53296321301, 5 runs each. Each cell is the p95 median over the eight cases (small/large file, fresh/edited, type/backspace), and how many of the eight are over 2.99 ms:

  | 100 cursors, p95 (ms) | Linux 256 | Linux 1024 | Windows 256 | Windows 1024 |
  |---|---:|---:|---:|---:|
  | lowest case | 1.66 | 2.65 | 1.24 | 1.73 |
  | highest case (large, edited, backspace) | 3.17 | 4.98 | 3.59 | 4.27 |
  | cases over 2.99 ms | 1 of 8 | 6 of 8 | 1 of 8 | 2 of 8 |

  The instruction-count kit on the pull request (perf-t1-kit and s4-bench, Linux) found the same cost:
  - 100 cursors per key: ×4.3 (12.2 M → 52.6 M instructions);
  - a rope insert: ×7.4;
  - a buffer insert: ×3.9;
  - open: ×1.7.

  Each edit copies the 1024-byte chunk and recomputes its bitmaps. At 256, multi-cursor already had no margin (S4 report §3). At 1024 it breaks the budget in most cases.

  Ways to keep the memory margin without this cost, none of them measured yet:
  - shrink the sum-tree inner nodes (zw4cd2 §4);
  - update a chunk's bitmaps only from the edit onward, instead of rebuilding them;
  - try 512, which gave 1.66× for the rope alone in ED-S4-03.
- A tree-sitter tree for 50 MB of code is not counted here, because 50 MB is in the windowed-parse tier above.

### 5.3 Large diffs

Proposed new budgets for 09 (R-mac). Q2 asks the owner to adopt them. *They were written as B19–B23 and renumbered B20–B24 in plan/12 §3, because the CLI took B19; 09 now lists them.*

| # | Scenario | Budget |
|---|---|---|
| B20 | Keystroke in a 100k-line file with 1,000 diff hunks: main-thread cost of hunk bookkeeping | ≤ 0.05 ms (included in §5.1); gutter updated ≤ 50 ms later |
| B21 | Full diff of a 100k-line file vs HEAD, 1,000 hunks, background | ≤ 100 ms |
| B22 | Review-all with 500 files / 10,000 hunks: first frame; scrolling | ≤ 200 ms; 0 dropped frames at 120 Hz; ≤ 150 MB extra |
| B23 | ACP edit event → hunk visible in an open buffer | ≤ 100 ms |
| B24 | `faustian changes list --json` with 10,000 hunks; `faustian diff --stat` in a 10k-file repo | ≤ 150 ms; ≤ 300 ms |

How:
- **Trim first.** Common prefix and suffix lines are cut by memcmp before any diff. Most agent edits touch a few hundred lines of a large file, so the real diff input stays small.
- **Interned lines.** Each line is hashed to a u32 token, so the diff compares integers. imara-diff's histogram algorithm on tokens is the default.
- **Pathological inputs** (e.g. 200k lines rewritten in a different order): views cut the slice at unique lines on both sides, patience-style, and diff each part with the 250 ms slice budget. Parts over budget become one `Replaced` hunk. **Replay and the ledger never use budgets** (determinism, §2.8). They run off the UI thread, so a slow diff only delays the review list.
- **Incremental:** `BufferDiff::update` re-diffs only from the unchanged hunk boundary above the edit to the one below.
- **Word diff** (`similar`) runs only for hunks on screen and ≤ 10 KB. Larger hunks show line-level colour only.
- **Virtualised review-all:** each file is an excerpt group that is materialised (text loaded, diff run) only when within 2 screens of the viewport. Hunks are stored as `(u32 row, u32 len)` pairs. 10,000 hunks ≈ 0.5 MB of metadata. File headers come from the ledger without loading file text.
- **`LineEndingsOnly` and whitespace-only** detection runs before the diff, so a CRLF→LF rewrite of a 1M-line file is one hunk.
- **CLI:** `faustian diff --stat` never computes hunks beyond counts. It uses gix's tree diff for changed paths, then token counts per file in parallel.

### 5.4 Memory and threads (B13, B14)

- The editor's share of idle memory (B13 ≤ 150 MB whole tree): no buffers open = no rope; tree-sitter grammars are loaded lazily per language; LSP servers start only when a file of that language opens. Their memory belongs to the servers and is shown per server in the Resources view.
- Threads: the main thread; a background pool of `min(4, cores−1)` (parse, diff, search, index); one LSP runtime thread; one watcher thread (notify's). **No thread per buffer.**
- Snapshots are `Arc`s. An old snapshot held by a slow background task pins at most one old tree version's changed nodes (structural sharing), not a full copy.

---

## 6. The `faustian` CLI for the editor and review

**Conventions:** these are inherited from v2's `cli/faustian.js`, which v3's Rust CLI keeps (05 §4):
- Text goes to stdout and messages to stderr.
- `--json` prints one document with `"v": 1`, and streams print one object per line.
- Global flags: `--machine/-m` (another computer, through the hub), `--launch`, `--yes`, `--color`.
- Exit codes: the one table in **11 §4.4** (plan/12 §1). v2's `ok 0, failed 1, usage 2, notRunning 3, notFound 4, notAllowed 5, permission 6, skipped 7, offline 8, timeout 124` (`cli/faustian.js:30`) are kept. This topic uses **11 `conflict`** (a hunk or file changed under a decision) and **124 `timeout`** for a wait that ends with hunks still pending (`error.detail.pending`). There is no separate "pending" code.
- **Command names (plan/12 §2):** the canonical group is `faustian changes …`. Top-level `faustian accept` / `reject` are not used, because v2's `faustian reject` already answers a permission card. `faustian diff` and `faustian open` stay top-level.

### 6.1 Commands

```
faustian open <path>[:line[:col]]... [--diff <base>] [--viewer] [--readonly] [--new-window] [--wait]
faustian diff [<path>...] [--base head|index|<ref>|merge-base:<ref>|chat:<chat>|cs:<id>|call:<toolCallId>]
              [--against <path2>] [--stat|--name-only|--patch|--json] [--word] [-U <n>] [--open]
faustian review [list] [--chat C] [--state pending|conflicted|stale|decided|all] [--path GLOB]
              [--since 2h] [--summary] [--json]
faustian review show <target> [--patch|--json]
faustian review watch [--chat C] [--json]                 # NDJSON events until Ctrl+C
faustian review wait [--chat C] [--until empty|idle] [--timeout S]   # CI gate; exit 124 on timeout, error.detail.pending
faustian review record [--author NAME] [--chat C] -- <command> [args...]
faustian review gc [--dry-run]
faustian accept <target>... [--all] [--chat C] [--path GLOB] [--dry-run] [--json]
faustian reject <target>... [--all] [--chat C] [--path GLOB] [--cascade|--keep-later] [--force] [--dry-run] [--json]
faustian ask <hunk> (<text>|-) [--verb ask|fix|test|explain] [--wait] [--timeout S]
```

**Targets** (shell-friendly, unique-prefix like git):

| Form | Meaning |
|---|---|
| `01jg7k:2:3` | Hunk 3 of file 2 of change set `01jg7k…` (ULID prefix ≥ 6 chars) |
| `01jg7k` | Whole change set |
| `01jg7k:2` | One file of a change set |
| `src/a.rs:120` | The pending hunk covering line 120 of that file (error if several: exit 4 `ambiguous` with candidates) |
| `src/a.rs` | Every pending hunk in that file |
| `--chat Recep` | Every pending hunk from that chat (v2 chat names and ids both work) |

### 6.2 Behaviour per command

- **`open`**: Link `editor.open`. Starts the app if `--launch` is given or the app is already running. Otherwise it exits 3 when no hub runs, or 9 `no-window` when the hub runs but no app is attached (11 §4.4); `--launch` opens the app and continues.
  - `--wait` blocks until the tab closes, so `git config core.editor "faustian open --wait"` works.
  - `--diff head` opens the side-by-side diff.
  - `--viewer` forces BigFile mode.
  - With `--json`, it prints `{v:1, window, path, mode: "editor"|"viewer"}`.
- **`diff`**: **pure local Rust** (`kod_diff` + gix). No hub is needed for git bases and `--against`. It is safe for CI, hooks and agents.
  - `--base chat:<chat>`, `cs:` and `call:` read the ledger: through the hub if it is running, else straight from the segments, read-only.
  - The default output is a unified patch, git-compatible enough for `git apply`.
  - `--json` gives `{v:1, base, files:[{path, status, added, removed, hunks:[{beforeStart, beforeLines, afterStart, afterLines, kind, text?}]}]}`.
  - Exit 0 always for a successful diff. With `--exit-code` it exits 1 if there are differences (like `git diff --exit-code`).
- **`review list`**: Link `review.list`, or a direct ledger read when no hub is running. Text output is a table: change set, chat, agent, files, +/−, pending/conflicted counts, age. JSON schema:

```json
{ "v": 1, "project": "/abs/root",
  "changeSets": [ { "id": "01jg7k…", "chat": "c_…", "agent": "Recep", "color": "#a78bfa",
      "toolCall": "toolu_…", "source": "acp-diff", "said": "fix the login test", "createdMs": 0,
      "files": [ { "index": 2, "path": "src/a.rs", "kind": "modified", "renamedFrom": null,
          "hunks": [ { "id": "01jg7k…:2:3", "state": "pending", "conflict": null,
              "before": { "start": 40, "lines": 3 }, "after": { "start": 40, "lines": 13 },
              "added": 12, "removed": 2, "contentHash": "9f…" } ] } ] } ],
  "totals": { "pending": 14, "conflicted": 1, "stale": 0 } }
```

- **`accept` / `reject`**: Link `review.decide`. `--dry-run` returns the `DecisionPlan` (what would change and which conflicts would occur) without writing.
  - Reject goes through a lease or the app (§3.2).
  - Exits: 0 when all were decided; 11 on any conflict (nothing is applied for conflicted hunks, the rest are applied; the JSON lists both); 4 for an unknown target; 5 without the `changesDecide` grant (for example, when called from an agent's MCP without the grant).
  - `--force` lets a reject write while the file has other open conflicts.
- **`ask`**: sends the hunk's lines with the verb's prompt to the hunk's chat (v2 `VERBS` in `extension/shell/kod.js:19`). `--wait` prints the reply, like `faustian send --wait`.
- **`review wait`**: for CI and scripts. Example: start agents, then `faustian review wait --until idle` (all chats idle), then `faustian review list --json` to decide.
- **`review record -- <cmd>`**: snapshots the tracked files (git-tracked + untracked-not-ignored) by hash, runs the command, and records every changed file as a change set authored by `--author` (default `cli:<cmd name>`). This lets any tool, such as a CI codegen step or an agent outside Faustian, produce reviewable hunks. Cost: one hash pass before and after (parallel). Files over 8 MB are recorded `too-large`.

### 6.3 Examples

```sh
# Agent wrote things while I was away; see and decide from a terminal (or over ssh to my machine):
faustian review                                   # table of pending change sets
faustian diff --base chat:Recep --stat
faustian accept --chat Recep --path 'src/**/*.rs'
faustian reject src/login.rs:88 --json | jq .conflicts

# CI: a job lets an agent fix lint, then gates the PR on a human decision being recorded:
faustian start --account ci --prompt "fix clippy warnings" --wait
faustian review wait --until idle --timeout 1800
faustian review list --state pending --json > pending.json
test "$(jq .totals.pending pending.json)" -eq 0 || exit 1

# Another computer (hub-to-hub, 05 WIRE 1); needs the review/reviewDecide grants there:
faustian -m studio review list
faustian -m studio accept 01jg7k

# Git integration:
git config --global core.editor "faustian open --wait"
git difftool -x 'faustian open --diff' HEAD~1
```

### 6.4 Headless and offline

- **No hub running:**
  - `diff` (git bases), `review list/show` and `diff --base chat:` (read-only ledger) work.
  - `accept`, `reject`, `ask` and `review record` auto-start `faustiand --headless` (no window) and leave it running with the normal idle exit (the hub's own policy, 05).
  - In CI, a scratch `FAUSTIAN_HOME` gives an isolated ledger (10 §7.1 rule 7).
- **Hub on another computer offline:** `-m` exits 8 (offline) after the hub's connect timeout. Nothing is queued silently.
- **The CLI never opens a GPUI window and never links GPUI.** `faustian open` asks the app through the hub.
- **Agents:** through `faustian-mcp`, agents get `review_list`, `review_get`, `review_diff` (grant `review`) and, if granted, `review_decide`. The MCP tool descriptions are generated from the same ops rows.

---

## 7. Failure modes

| Failure | What happens | Recovery |
|---|---|---|
| App crashes with unsaved edits | `UnsavedJournal` holds each dirty buffer's text (written when idle for 2 s and on blur) | Next start offers "Restore N unsaved files". Pending hunks come back from the ledger |
| App crashes mid-transaction | Nothing half-written. Buffers are in memory, and saves are atomic (temp + fsync + rename) | — |
| Hub crashes mid-append | Torn last line ignored (§4.3). Decisions are acknowledged only after fsync, so an unacknowledged decision is re-sent by the app/CLI (idempotent by `contentHash` + hunk id) | Automatic |
| Slow disk / network drive (SMB, NFS) | All reads are off the main thread, and big-file mode uses pread. The watcher falls back to polling (2 s) on network file systems, with a notice | "Slow disk" banner after 500 ms for an open |
| Disk full on save | Atomic save fails before the rename. The original file is intact and the buffer stays dirty | Error with the free-space figure. The journal keeps the text |
| Disk full on ledger append | The hub stops writing observations, shows a notice and keeps decisions in memory until space returns. It never drops a decision silently | `review gc` |
| Permission denied (read-only file, root-owned) | Opens read-only with a lock icon. A reject on such a file exits 5 (`not-allowed`, reason `fs-denied`) | — |
| Watcher overflow (inotify limit, FSEvents dropped) | `FsEvent::Rescan`: hash-compare open buffers and tracked paths | Linux: a notice with the `fs.inotify.max_user_watches` hint |
| File is huge or binary | Tiers in §5.2. Binary detection = NUL in the first 8 KB or invalid UTF-8/UTF-16 beyond the detector's confidence | "Open as hex" (later) / "Open externally" |
| Invalid encoding bytes | Decoded with replacement characters; **save refuses** to write over a file whose bytes would change, unless the user confirms | — |
| Mixed line endings | Kept per line (stored as a `Mixed(first)` meta plus a per-row CRLF bitmap only when mixed) | — |
| Grammar panics or hangs | The parse runs on the background pool with a progress callback. A panic is caught at the task boundary, and the language is disabled for that buffer with a notice | Logged with grammar version |
| LSP server crash loop | Backoff, then `Failed` (§2.6) | Restart button / `faustian lsp restart` (P3) |
| Huge chat with thousands of edit calls | Each call is a change set. Review-all loads lazily. Ledger GC keeps decided sets 14 days. v2's cap of 40 calls (`shellEdits`) goes away | `review list --summary` |
| Two app windows open the same file | One `BufferStore` per app process, shared by windows: one buffer, two views | — |
| v2 and Preview edit the same project | Both see disk changes through their watchers. Preview's ledger is in `~/.faustian-preview` (00 C5) | No shared state |
| Clock skew between machines (`-m`) | Ordering uses the hub's `seq`, not `t` | — |

---

## 8. Mapping from v2

| v2 file / feature | What it does today | v3 home |
|---|---|---|
| `extension/agentmarks.js` (`noteEdit` :51, `changedBlock` :40, `draw` :101, `LIFETIME` 1 h :10, `MAX_LINES` 400 :12, `BADGE_COLORS` :22) | Re-finds changed text on every draw and colours it for 1 hour; file badges | `kod_review` hunks with anchors (no re-finding) + `kod_editor` decorations. The age fade is a setting (`review.markFadeMinutes`, default 60). Badges come from `ReviewStore::query` in the file tree. Colours from the account colour, as today |
| `extension/extension.js:2230` (`agentmarks.noteEdit(file, tool.diffs, …)` in the session's tool handler) | Feeds marks from ACP diffs | Hub path A (§3.7) → ledger `file.observed` |
| `extension/extension.js:2385` `openDiff` + `faustian-diff:` provider (:2960) | Opens before/after of one tool call in VS Code's diff | `DiffBase::Text` / `BeforeTransaction`; `faustian diff --base call:<id>`; side-by-side view in `kod_editor` |
| `extension/extension.js:2686` `shellEdits` (last 40 calls, 64 KB limit, "said") | Undo list on the notes page; text-replace undo | Ledger change sets (no 40 cap, 8 MB blob cap, `said` kept); reject = selective undo (§3.4) |
| `extension/shell/kod.js:217` `viewDiff` ("Fark") | File vs HEAD/branch base | `DiffBase::GitHead / MergeBase`; `faustian open --diff merge-base:main` |
| `extension/shell/kod.js:560` `openAsk`, `VERBS` :19 (Sor / Düzelt / Test yaz / Açıkla) | Inline comment box sending selected lines to an agent | `Decision::Ask{verb}` on hunks and an "Ask about selection" command (uses `enclosing_node`); `faustian ask` |
| `extension/shell/kod.js:226` `createFileSystemWatcher('**/*')` | Refreshes the changed-files list | `kod_fs` watcher + `DiskSync` + `review.observe` |
| Kod "Geçmiş" (timeline) | VS Code timeline | Change sets of the file + `git log` for the file (gix), one list |
| `extension/cli/faustian.js` `open` (`[path]`, local) | Brings the app forward on a folder | `faustian open path[:line[:col]] [--wait] [--diff] [--viewer]` |
| `extension/cli/faustian.js` `EXIT` table (:30) | Exit codes for scripts | Kept; adds `conflict 9`, `pending 10` |
| `extension/link/ops.js` (grants) | One ops table for CLI/MCP | New ops and grants `edit`, `review`, `reviewDecide` (§4.4) |
| VS Code text editor, IME, find/replace, multi-cursor | Built in | `kod_text`, `kod_select`, `kod_display`, `kod_editor` |
| VS Code search view | ripgrep inside VS Code | `kod_search` + search multibuffer; `faustian search` (later, same crate) |
| Language features from installed VS Code extensions | Extension host | `kod_lsp` + `servers.toml` (P3); `faustian check` (P3) |
| VS Code large-file mode (switches off features at 20 MB) | Built in | Tiers in §5.2; BigFile viewer |
| VS Code git gutter, diff editor | Built in | `kod_diff` incremental gutter, side-by-side view |
| VS Code merge editor | Built in | Not in M1; K2 inline 3-way only. Full merge editor in M3 (round 1 §4) |

---

## 9. Tests per area

These follow 10's rules: test at the lowest level that can fail, no sleeps, and fake clocks.

| Area | Tests |
|---|---|
| Rope | proptest against a `String` model for byte/char/UTF-16/point conversions; fuzz target `rope_edits` |
| Buffer | proptest: random edits by random authors → text equals a model. Undo/redo returns the same text. **Selective undo of author A never changes text inserted by B**. `apply_at` on a clean buffer = disk text. Held edits only when overlap is real |
| Review | proptest: rejecting every hunk of a change set gives back `before`. Replay(chain, decisions) == disk text after the same decisions (headless vs live give the same bytes). Hunk ids are stable across 3 OSes (golden file) |
| Ledger | Golden records shared by the JS writer and Rust reader (schema test, 10 §2). Torn-line corpus. Higher-`v` refusal. Fuzz target `ledger_reader` |
| Diff | Determinism golden (same hunks for a corpus on all OSes); fuzz `diff_texts`; `LineEndingsOnly` cases |
| Big file | Fixture generator (no 1 GB file checked in); truncation while viewing; growth while following; UTF-16 file |
| Disk sync | `FakeFs`: atomic-rename saves, case-only rename, ENOSPC, EACCES, slow reads (fake clock), watcher overflow |
| LSP | Scripted fake server (crash, slow, wrong encoding); 5 real servers in nightly (10 T-3.x) |
| CLI | Black-box contract tests: every command × `--json` golden × exit code, with a scratch `FAUSTIAN_HOME` and a stub agent writing files |
| E2E | 10's F-REV-1..6 and F-KOD-1..4 scenarios, plus F-REV-7 (new): "app closed, agent edits, `faustian reject` from the CLI, app opens and shows the decision" |
| Perf | `faustian --bench` scenarios: `type_small`, `type_100k_wrap`, `type_100_cursors`, `scroll_100k`, `open_1g`, `end_1g`, `search_1g`, `open_50m`, `diff_100k_1000`, `review_all_500x10k`, `agent_edit_visible` |

---

## 10. Open questions for the owner

1. **B4 definition (to 09)** *(adopted in plan/12 §3 and 09)*: split into B4a (input → submit ≤ 2 ms CPU), B4b (input → presented ≤ 10 ms at 120 Hz) and B4c (60 Hz: ≤ one refresh + 2 ms)? **Recommended: yes.** As written, B4 cannot be met on a 60 Hz panel by any app (§5.1).
2. **New budgets B20–B24** *(first proposed as B19–B23; renumbered in plan/12 §3 because 11 took B19)* for diffs, review and the CLI (§5.3): adopt them as G2 gate values? **Recommended: B22 and B23 as gates, the rest as targets.**
3. **Agents deciding reviews:** keep `reviewDecide` off for agents by default, grantable per chat? **Recommended: yes.**
4. **Unattributed outside changes** (formatters, git, other editors): auto-accept and only record them, or show them for review? **Recommended: record and auto-accept, with a setting to review them.**
5. ~~Exit codes 9 (conflict) and 10 (pending)~~ **Resolved in plan/12 §1:** conflict = 11, a wait that times out with pending hunks = 124 (11 §4.4).
6. **Ledger retention:** keep decided change sets 14 days, cap the ledger at 1 GB, never collect pending ones automatically? **Recommended: yes.**
7. **Notify the agent on reject** by default (queued message after the turn)? **Recommended: on.** Some users may find it noisy, so it is a setting.
8. **50 MB "highlighted" (B12):** accept windowed parsing for 8–50 MB files (highlighting correct on screen, no whole-file outline or folds)? **Recommended: yes**, with the cap set by S4's memory numbers.
9. **`review record`** for CI and outside agents: in M1, or later? **Recommended: M1**, because it costs about 4 days and makes the review model useful beyond Faustian's own chats.

---

## 11. Sources

Facts about other projects. Round-1 sources (04 §7) still apply. The rows below were added in round 2 and were not re-fetched in this round:

| Fact | Source |
|---|---|
| ACP tool calls carry `diff` content with `path`, `oldText`, `newText` | https://agentclientprotocol.com/protocol/tool-calls |
| LSP 3.17: `positionEncoding` negotiation (`utf-8`, `utf-16`, `utf-32`), lifecycle (`initialize`, `initialized`, `shutdown`, `exit`), `$/cancelRequest`, pull diagnostics | https://microsoft.github.io/language-server-protocol/specifications/lsp/3.17/specification/ |
| tree-sitter parse cancellation via `ParseOptions` progress callback (0.25+) | https://github.com/tree-sitter/tree-sitter/releases |
| `memmap2`: modifying a mapped file from another process is undefined behaviour | https://docs.rs/memmap2/latest/memmap2/struct.Mmap.html |
| Linux PSS counts resident shared/file-backed pages proportionally | https://www.kernel.org/doc/html/latest/filesystems/proc.html |
| Windows `SetEndOfFile` fails with `ERROR_USER_MAPPED_FILE` while a mapping exists | https://learn.microsoft.com/en-us/windows/win32/api/fileapi/nf-fileapi-setendoffile |
| Zed's CRDT/fragment design for buffers (design reading only) | https://zed.dev/blog/crdts , https://zed.dev/blog/zed-decoded-rope-sumtree |
| Zed chunk size vs memory (138 MB file: 827 → 396 MB) | https://github.com/zed-industries/zed/pull/10321 |
| Zed parallel rope build | https://github.com/zed-industries/zed/pull/7731 |
| imara-diff (histogram, Myers) | https://crates.io/crates/imara-diff |
| `ignore`, `grep-searcher`, `grep-regex` | https://github.com/BurntSushi/ripgrep |
| gix feature status | https://github.com/GitoxideLabs/gitoxide/blob/main/crate-status.md |

Local benchmark: /tmp/v3-bench/04-deep (`gen.c`, `idx.c`, `pidx.c`, README). v2 files read: `extension/agentmarks.js`, `extension/extension.js` (:2230, :2385, :2686, :2960), `extension/shell/kod.js` (:19, :217, :226, :560), `extension/cli/faustian.js` (:1–110), `extension/link/ops.js`.

---

## New project tasks

Sizes: **S** = 1–2 days, **M** = 3–4 days, **L** = 5 days (one engineer with coding agents). Phases follow 00 §5: S4 is in **P0**; editor M1 is in **P2**, except the ledger schema and Link ops (**P1**, because the hub's ops schema is built in P1) and LSP (**P3**, 00 C1). "S1", "S12" refer to the other P0 spikes. Every task's acceptance test runs in CI unless it says "report".

**Totals:**
- S4: 14 tasks, about 40 engineer-days, roughly 8 person-weeks.
- M1: 69 tasks, about 240 engineer-days, roughly 48 person-weeks (≈ 11 PM). This is inside round 1's 4–5 months × 2–3 engineers.

### P0 · Spike S4 (editor core)

| id | title (TR) | size | phase | depends on | acceptance criteria |
|---|---|---|---|---|---|
| ED-S4-01 | Deneme deposunda `kod_*` çalışma alanını kur, `gpui_sum_tree`'yi içe al, `cargo-deny` lisans denetimini ekle | S | P0 | — | `cargo build` passes on macOS, Windows and Linux. `cargo deny check licenses` is green with the §1 allow-list. A NOTICE file exists for the vendored crate. `cargo tree -i gpui` is empty for every core crate |
| ED-S4-02 | `kod_rope`: parçalı rope, `TextSummary`, bayt/karakter/UTF-16/satır dönüşümleri | M | P0 | ED-S4-01 | proptest against a `String` model (10,000 cases) is green for every conversion in §2.1. A bench shows conversions grow O(log n) between 1 MB and 100 MB |
| ED-S4-03 | Rope'u dosyadan paralel kur; 1 MB / 100 MB açılış ve bellek ölçümü, parça boyu ayarı | S | P0 | ED-S4-02 | Report: open time and memory at CHUNK_MAX 64/128/256/512. 100 MB opens in ≤ 1 s on R-mac. Rope memory is ≤ 1.5× the file at the chosen size |
| ED-S4-04 | `kod_text`: fragment ağacı, `Anchor`, yazar etiketli işlemler, Lamport saati | L | P0 | ED-S4-02 | proptest: after 1,000 random edits, each anchor stays next to the same character (the model tracks it). Resolving 10,000 anchors takes ≤ 2 ms on R-mac |
| ED-S4-05 | Transaction'lar ve seçmeli geri alma (görünürlük sayacı), `RejectMode` | M | P0 | ED-S4-04 | proptest: undoing author A's ops never changes text inserted by author B; undo then redo returns the same text. Unit tests for K3, K4, K5 with Refuse/Cascade/KeepLater give the expected bytes |
| ED-S4-06 | `apply_at`: eski anlık görüntüye göre birleştirme ve çakışma tespiti | M | P0 | ED-S4-05 | Unit tests K1 (merged) and K2 (held, reported as `HeldEdit`). proptest: on a clean buffer, `apply_at(S, diff(S, D))` gives D exactly |
| ED-S4-07 | Çoklu imleç: 10 ve 100 imleçte tek işlemle yazma, ölçüm | S | P0 | ED-S4-04 | A 100-cursor keystroke is one op and one undo step. An instruction-count bench is recorded, with a target ≤ 3 ms on R-mac |
| ED-S4-08 | tree-sitter: anlık görüntü üzerinde arka planda artımlı ayrıştırma, iptal, pencereli ayrıştırma | M | P0 | ED-S4-04 | Report: reparse time after a 1-char edit in a 50 kLoC TS file; cancellation takes effect in ≤ 5 ms; tree memory per MB for 8 MB and 50 MB files, which sets `full_parse_max_bytes`. A windowed parse of the first screen of a 50 MB file finishes in ≤ 100 ms |
| ED-S4-09 | Büyük dosya görüntüleyici prototipi: `pread` blok önbelleği + paralel satır dizini, 3 işletim sistemi | S | P0 | ED-S4-01 | 1 GB fixture on R-mac, R-win and R-linux: first screen ≤ 500 ms, end ≤ 300 ms, full search ≤ 2 s, memory added ≤ 100 MB (09's metric per OS). Truncating the file while viewing causes no crash |
| ED-S4-10 | proptest model testi ve bir `cargo-fuzz` hedefi (rope düzenlemeleri) | M | P0 | ED-S4-05 | 10 T-0.3 is met. A 10-minute fuzz run has no crash. The corpus is checked in, and the PR lane runs it for 60 s |
| ED-S4-11 | Ölçüm takımı: criterion + komut sayımı, 04 §8 listesi | M | P0 | ED-S4-06, ED-S4-08 | Every item in round-1 §8 has a number in the S4 report. Instruction counts vary ≤ 1% across 3 runs |
| ED-S4-12 | Defter yeniden oynatma prototipi: 3 değişiklik seti, hunk reddi, başsız çalışma | M | P0 | ED-S4-06 | Replay equals the disk text. Rejecting hunk 2 of change set 3 gives the expected bytes. Hunk ids match a golden file on macOS, Windows and Linux |
| ED-S4-13 | Yazma gecikmesi sondası: GPUI'de girişte çizim, 120 Hz ve 60 Hz'de tuş→sunum p95 | M | P0 | ED-S4-04, S1, S12 | Written answer: can GPUI present from the input handler on each OS, and if not, how big is the patch? Key→present p50/p95 at 120 Hz and 60 Hz, using OS timestamps from the S12 harness |
| ED-S4-14 | S4 raporu ve karar: sum-tree mi Ropey mi; eşikler (tam ayrıştırma sınırı, parça boyu) | S | P0 | ED-S4-01…13 | The report is in plan/ with go/no-go per budget (B4a, B5, B9–B12, B20–B23). The owner signs it as a G0 item |

### P1–P3 · Editor M1

| id | title (TR) | size | phase | depends on | acceptance criteria |
|---|---|---|---|---|---|
| ED-M1-01 | `kod_rope`'u üretime hazırla: belgeler, sınır durumları, panik yok | M | P2 | ED-S4-14 | No `unwrap` on input paths (clippy lint). The S4 proptests and fuzz pass. Public docs exist for each item in §2.1 |
| ED-M1-02 | `kod_text` Buffer API'sini sabitle: `Patch`, `Subscription`, `edits_since` | L | P2 | ED-M1-01 | Every §2.2 signature exists. A patch composition proptest is green. Subscription patches equal `edits_since` |
| ED-M1-03 | Kullanıcı geri al/yinele: 300 ms gruplama, yazara göre yığın | M | P2 | ED-M1-02 | Unit tests: grouping with a fake clock. Cmd-Z never undoes an agent transaction (K14). Redo is cleared after a new user edit |
| ED-M1-04 | Seçmeli geri alma: `undo_transaction`, `undo_ops`, `redo_ops`, bağımlılık kuralı | L | P2 | ED-M1-02 | proptest of §3.4. Unit tests K3–K5 and K15. `UndoConflict` lists the dependants |
| ED-M1-05 | Tombstone sıkıştırma ve geçmiş sınırları; 8 saatlik yazma bellek testi | M | P2 | ED-M1-04 | After compaction, text and live hunks are unchanged (proptest). The soak scenario grows memory < 10% after the first hour (10 §5) |
| ED-M1-06 | Kodlama ve satır sonu: algılama, BOM, CRLF/karışık koruma, gidiş-dönüş derlemi | M | P2 | ED-M1-01 | A corpus of 40 files (UTF-8 ± BOM, UTF-16 LE/BE, Windows-1254, Shift-JIS, CRLF, mixed) round-trips byte-identical. Save refuses lossy writes |
| ED-M1-07 | Yükle/kaydet: arka planda yükleme, atomik kaydetme, izin ve xattr koruma | M | P2 | ED-M1-06 | `FakeFs` tests: ENOSPC leaves the original intact; mode bits and xattrs are kept; a 50 MB load never blocks the main thread (watchdog) |
| ED-M1-08 | Kaydedilmemiş tampon kurtarma günlüğü | M | P2 | ED-M1-07 | E2E: kill the app with 3 dirty buffers; on restart it offers to restore them, and the restored text is byte-equal |
| ED-M1-09 | IME işaretli metin katmanı | S | P2 | ED-M1-02 | Unit test: marked text is not an op and not undoable. K7: an agent edit deleting the composition anchor cancels it cleanly |
| ED-M1-10 | `SelectionSet` çekirdeği: birleştirme, hedef sütun, seçim geçmişi | M | P2 | ED-M1-02 | proptest: selections stay sorted and non-overlapping after any change. The goal column survives up/down over short lines |
| ED-M1-11 | Çoklu imleç komutları: yukarı/aşağı ekle, sonraki/tüm eşleşmeler, satırlara böl, sütun seçimi | M | P2 | ED-M1-10 | View tests (10 §2.3) with `simulate_keystrokes` for each command, with text snapshots |
| ED-M1-12 | Çoklu imleçte düzenleme: otomatik girinti, parantez kapatma, yapıştırmayı dağıtma | M | P2 | ED-M1-11, ED-M1-19 | Unit tests: N clipboard lines over N cursors; auto-close at 3 cursors; one undo step each |
| ED-M1-13 | `MultiBuffer`: alıntılar, anlık görüntü, `MultiAnchor` | L | P2 | ED-M1-02 | proptest: multi offsets map to buffer offsets and back. Removing an excerpt makes its anchors resolve to `None` |
| ED-M1-14 | `MultiBuffer` üzerinden düzenleme: tampon başına tek transaction | M | P2 | ED-M1-13 | Unit test: an edit spanning 3 excerpts of 2 buffers gives 2 transactions with the same author |
| ED-M1-15 | `LanguageRegistry` ve dil algılama: uzantı, shebang, ilk satır | S | P2 | ED-S4-14 | A table test of 60 paths and first lines maps to the expected language |
| ED-M1-16 | `SyntaxMap`: enjeksiyon katmanları, artımlı ayrıştırma zamanlayıcı, iptal | L | P2 | ED-M1-15, ED-M1-02 | Tests: HTML with JS and CSS injections, Markdown with fenced code. A stale parse is never installed. Cancellation within 5 ms (bench) |
| ED-M1-17 | Vurgulama çalıştırıcı, tema kapsam eşlemesi, düzenlemede `interpolate` | M | P2 | ED-M1-16 | Screen-grid snapshot (10 §2.3) per language fixture. Typing never waits for a parse (watchdog in `type_100k_wrap`) |
| ED-M1-18 | İlk 10 dilin grameri ve sorguları, lisans manifestiyle | M | P2 | ED-M1-17 | Rust, TS/TSX/JS, Python, Go, JSON, YAML, TOML, Markdown, Bash, HTML/CSS have highlight snapshots. CI refuses a query file without a recorded origin |
| ED-M1-19 | Yapı servisleri: girinti, parantez eşleşmesi, katlama, ana hat, kapsayan düğüm | M | P2 | ED-M1-16 | Per-language unit fixtures for `indent_for_row`, `bracket_pair_at`, `outline` and `enclosing_node` |
| ED-M1-20 | Kalan 10 dilin grameri ve sorguları | M | P2 | ED-M1-18 | Java, Kotlin, Swift, C/C++, C#, Ruby, PHP, SQL, Dockerfile, and one more have snapshots, and the licence manifest is complete |
| ED-M1-21 | `kod_bigfile`: `ByteSource` (pread), blok önbelleği, paralel satır dizini | M | P2 | ED-S4-09 | `open_1g` and `end_1g` bench scenarios are inside B9/B10 on all three reference machines. Memory is inside B11 |
| ED-M1-22 | Büyük dosya: arama, sona atlama, büyüyen dosyayı izleme, uzun satırlar | M | P2 | ED-M1-21 | `search_1g` ≤ 2 s. Follow test: append 10 MB and the index extends. Truncation and identity change trigger a reopen. A 10 MB single line shows in slices |
| ED-M1-23 | Boyut kademeleri politikası ve büyük dosya uyarıları | S | P2 | ED-M1-21, ED-M1-16 | Table test: the §5.2 tier per file size. View snapshot of each banner |
| ED-M1-24 | `kod_fs` izleyici: notify, debounce, yeniden adlandırma, atomik kayıt, taşma | M | P2 | ED-M1-07 | `FakeFs` and real-FS tests: atomic-rename save = one `Changed`; case-only rename on macOS/Windows; `Rescan` on overflow |
| ED-M1-25 | `DiskSync`: diskten yeniden yükleme `apply_at` ile, çakışma, aynı hash'i atlama | M | P2 | ED-M1-24, ED-M1-04 | F-REV-6 (external change while hunks are pending) passes. Same-hash writes cause no transaction. K2 shows held edits |
| ED-M1-26 | `kod_diff`: imara-diff histogram, belirlenimli `diff_texts`, yalnız satır sonu algılama | M | P2 | ED-M1-01 | The determinism golden on 3 OSes is green. K13 is one hunk. The fuzz target runs nightly |
| ED-M1-27 | Artımlı yeniden diff ve görünür hunk'lar için kelime farkı | M | P2 | ED-M1-26 | B20 bench: main-thread cost ≤ 0.05 ms. The result of `update` equals a full `compute` (proptest) |
| ED-M1-28 | Git tabanları (gix): HEAD, index, ref, merge-base, blob önbelleği | M | P2 | ED-M1-26 | Fixture repo tests for each `DiffBase`. Changed paths equal the output of `git diff --name-status` for 20 cases |
| ED-M1-29 | Defter biçimi v1: şema, hub'da yazıcı (Node), Rust okuyucu, yırtık satır kurtarma | L | P1 | ED-S4-12 | `schema/review-ledger.json` is checked in and generated to JS and Rust. Golden records cross-test (JS writes, Rust reads). The torn-line corpus passes. A higher `v` opens read-only |
| ED-M1-30 | Blob deposu, çöp toplama ve boyut sınırları | M | P2 | ED-M1-29 | Tests: blobs over 8 MB are not stored; GC keeps pending sets and blobs that are still referenced; 1 GB cap with the oldest closed sets dropped first |
| ED-M1-31 | ACP araç çağrısı farklarından gözlem kaydı: snippet'i tersine çevirme, çift yazma yarışı | L | P2 | ED-M1-29 | Hub tests with the stub agent (10 T-0.5): Edit with a snippet gives the correct `before`; Write gives `before` = previous after; K16 race splits correctly in 5 scripted cases |
| ED-M1-32 | Uygulamada izleyici atfı: hub araç çağrısı olaylarıyla eşleştirme, çiftleri ayıklama | M | P2 | ED-M1-31, ED-M1-25 | E2E: a stub agent writes through a shell tool, and the hunk carries that chat's colour. Two chats in the same cwd give "one of: A, B". A and C paths are deduplicated |
| ED-M1-33 | Yeniden oynatma: defter zinciri → tampon işlemleri (canlı ve başsız), kararlı `HunkId` | L | P2 | ED-M1-29, ED-M1-04, ED-M1-26 | proptest: replay(chain, decisions) == disk. Live and headless produce identical bytes. 50 links on a 10k-line file take ≤ 50 ms |
| ED-M1-34 | `ReviewStore`: durumlar, kararlar, çakışmalar, üst üste binen yığınlar | L | P2 | ED-M1-33 | Unit tests for every row K1–K18 that the store can see. `plan` has no side effects. `execute` returns the ledger records |
| ED-M1-35 | Hub'da yol talebi (claim) ve kiralama (lease) | M | P2 | ED-M1-29, ED-M1-39 | Hub tests: a claimed path forwards to the ui; an expired lease is refused; the ui disconnecting drops its claims |
| ED-M1-36 | Red bildirimi (kuyruğa alınmış) ve Sor / Düzelt / Test yaz / Açıkla | S | P2 | ED-M1-34 | F-REV-3 (Ask goes to the right chat). The reject notice is queued and delivered after the turn with the stub agent |
| ED-M1-37 | `kod_search`: kaydedilmemiş tampon katmanıyla proje araması, akışlı sonuç | M | P2 | ED-M1-02 | Fixture tree: results equal `rg` output. A dirty buffer's text wins over disk. Cancellation ≤ 50 ms |
| ED-M1-38 | Değiştir: önizleme planı, dosya başına transaction, geri alma | M | P2 | ED-M1-37, ED-M1-14 | Unit test: replace in 20 files is undoable per file. Closed files are written atomically |
| ED-M1-39 | Editör ve inceleme için Link ops şeması ve yetkiler (`edit`, `changes`, `changesDecide`) | S | P1 | — | The rows from §4.4 (as `changes.*`, plan/12 §6) are in the ops schema and generated to the hub, the CLI and MCP. A test proves agents lack `changesDecide` by default |
| ED-M1-40 | `faustian diff` (hub gerekmez): patch, stat, JSON | M | P2 | ED-M1-28, ED-M1-39 | Contract tests: the output applies cleanly with `git apply --check`; JSON golden; `--exit-code` semantics; runs with no hub |
| ED-M1-41 | `faustian changes list/show/watch` | M | P2 | ED-M1-34, ED-M1-39 | JSON matches the §6.2 schema (golden). Works with the hub down (direct ledger read). `watch` streams NDJSON events from the stub agent |
| ED-M1-42 | `faustian changes accept/reject/ask`: dry-run, çıkış kodları, kiralama | M | P2 | ED-M1-35, ED-M1-41 | F-REV-7 (new, §9) passes. Exit 11 on K11 with conflicts listed. Exit 5 from an agent without the grant. `--dry-run` writes nothing (hash check) |
| ED-M1-43 | `faustian open yol:satır:sütun --wait --diff --viewer` | S | P2 | ED-M1-39 | E2E: `git commit` with `core.editor="faustian open --wait"` completes when the tab closes. `--diff head` opens the diff view |
| ED-M1-44 | `faustian changes record` ve `changes wait` (CI) | M | P2 | ED-M1-41 | Contract test: `changes record -- ./gen.sh` creates one change set with the expected hunks. `wait --until idle` returns when the stub chats go idle and exits 124 on timeout with pending hunks |
| ED-M1-45 | CLI sözleşme testleri: JSON altın dosyaları, çıkış kodları | M | P2 | ED-M1-40…44 | Every editor/review command × `--json` × each exit code has a black-box test with a scratch `FAUSTIAN_HOME` (10 §7.1). It runs in the PR full lane |
| ED-M1-46 | Görüntü haritası: sekmeler → katlamalar → artımlı sarma | L | P2 | ED-M1-02, ED-M1-17 | proptest: display ↔ buffer point mapping round-trips. Re-wrap touches only edited rows (counter in test). Width change re-wraps in the background |
| ED-M1-47 | Inlay ve blok haritası: silinen satırlar, inceleme düğmeleri | M | P2 | ED-M1-46 | Screen-grid snapshot with deleted-line blocks and hunk buttons. Anchor-stable when edits happen above |
| ED-M1-48 | Editör görünümü (GPUI): imleçler, seçimler, kaydırma, satır numaraları | L | P2 | ED-M1-46, ED-M1-10 | View tests. B7 `scroll_100k`: 0 dropped frames on R-mac nightly. B4a ≤ 2 ms CPU (instruction-count gate) |
| ED-M1-49 | Satır içi inceleme arayüzü: ajan rengi, Kabul / Reddet / Sor, klavye | M | P2 | ED-M1-47, ED-M1-34 | F-REV-1, F-REV-2 and F-REV-5 pass. Each button has a `test_id` |
| ED-M1-50 | Tümünü incele çoklu tampon görünümü (tembel yükleme) | M | P2 | ED-M1-13, ED-M1-49 | F-REV-4 passes. B22 bench: 500 files and 10,000 hunks give a first frame ≤ 200 ms and 0 dropped frames while scrolling |
| ED-M1-51 | Yan yana diff görünümü | M | P2 | ED-M1-27, ED-M1-48 | View snapshot for each `DiffBase`. Scrolling is synchronised. Word diff is shown on screen only |
| ED-M1-52 | Kaydırma çubuğu ajan işaretleri ve dosya ağacı rozetleri | S | P2 | ED-M1-34 | Snapshot: markers at hunk rows in the agent's colour; badges show initials as in v2 `agentmarks.js` |
| ED-M1-53 | K2 satır içi 3 yollu çakışma bloğu: benimkini tut / ajanınkini al / ikisi | M | P2 | ED-M1-49, ED-M1-25 | E2E: unsaved user edit + agent write on the same line → block shown; each choice gives the expected bytes; the save prompt appears while the conflict is open |
| ED-M1-54 | Dosya içi bul/değiştir ve dosya bulucu (nucleo) | M | P2 | ED-M1-37 | View tests. The finder returns results for a 100k-file index in ≤ 16 ms per keystroke (bench). The watcher keeps the index current |
| ED-M1-55 | Bench senaryoları: B4/B5/B7/B9–B12 ve B20–B24, `faustian --bench` içinde | M | P2 | ED-M1-48, ED-M1-50, ED-M1-22 | Each scenario in §9 "Perf" runs headless with OS timestamps and writes `--bench-out` JSON. Nightly T2 on the three reference machines |
| ED-M1-56 | PR'da komut sayımı mikro ölçümleri: rope, diff, anchor, yazma yolu | S | P2 | ED-S4-11 | T1 lane fails at +5% instructions (09 §4). The baseline is stored per main commit |
| ED-M1-57 | Özellik testleri: seçmeli geri alma, hunk kabul/red, `apply_at`, replay | M | P2 | ED-M1-34 | 10 T-2.3 is met. Each property runs 10,000 cases in the nightly lane and 500 on PRs |
| ED-M1-58 | Gece fuzz hedefleri: rope, kodlama algılayıcı, diff, defter okuyucu | S | P2 | ED-M1-29, ED-M1-26, ED-M1-06 | 4 targets in the nightly lane, 60 s per changed crate on PRs, corpus checked in |
| ED-M1-59 | `kod_lsp` taşıma katmanı: async-lsp + sabitlenmiş LSP tipleri çatalı | M | P3 | ED-M1-02 | The fake server round-trips initialize and shutdown. No LSP work runs on the main thread (watchdog) |
| ED-M1-60 | Sunucu kayıt defteri: `servers.toml` şeması, PATH keşfi, proje bazlı geçersiz kılma | M | P3 | ED-M1-59 | Merge tests: bundled ⊕ user ⊕ project. A missing binary gives an actionable error with the install hint |
| ED-M1-61 | Yaşam döngüsü: başlatma, initialize, yetenekler, kapatma, çökmede geri çekilmeli yeniden başlatma | M | P3 | ED-M1-60 | Fake-server tests: crash → backoff 1/2/4/8/16 s (fake clock) → `Failed` after 5 crashes in 3 minutes. Shutdown kills after 2 s |
| ED-M1-62 | Belge eşitleme: artımlı değişiklik, konum kodlaması pazarlığı, iptal | M | P3 | ED-M1-61 | Fake-server tests: UTF-8 is chosen when offered, else UTF-16. Ranges are correct with emoji and CJK. Stale requests are cancelled |
| ED-M1-63 | Tanılar (push + pull) anchor'lara bağlı | M | P3 | ED-M1-62 | Diagnostics follow edits above them. A dead server's diagnostics are greyed, not deleted |
| ED-M1-64 | Hover, tanıma git, referanslar, semboller | M | P3 | ED-M1-62, ED-M1-13 | F-KOD-4 subset against rust-analyzer and typescript-language-server in nightly. References open in a multibuffer |
| ED-M1-65 | Tamamlama, snippet'ler ve imza yardımı | L | P3 | ED-M1-62 | Typing never waits for completion (B4a gate holds with the server attached). Snippet tab stops work in view tests |
| ED-M1-66 | Yeniden adlandırma, biçimlendirme, kod eylemleri (`Author::Lsp`) | M | P3 | ED-M1-62, ED-M1-14 | A workspace edit across 5 files gives one transaction per buffer, undoable with Cmd-Z. Format on save is optional |
| ED-M1-67 | Inlay ipuçları ve semantik token katmanı | M | P3 | ED-M1-62, ED-M1-17 | Snapshot: semantic tokens layered over tree-sitter. Inlays shift correctly on edit |
| ED-M1-68 | `faustian check` (başsız tanılar) ve ajanlar için MCP araçları | M | P3 | ED-M1-63 | Contract test: `faustian check src/ --json` returns diagnostics without the app (exit 1 if there are errors). MCP `diagnostics`, `definition` and `references` tools work for a stub agent |
| ED-M1-69 | 5 gerçek sunucuyla ve sahte sunucuyla LSP testleri | M | P3 | ED-M1-61…66 | 10 T-3.x is met: rust-analyzer, typescript-language-server, basedpyright, gopls and clangd pinned in nightly, plus the scripted fake server on PRs |
