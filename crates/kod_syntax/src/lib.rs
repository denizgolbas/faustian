//! `kod_syntax` (S4 spike, ED-S4-08): tree-sitter over a `kod_rope` snapshot.
//!
//! - [`parse`] reads the rope chunk by chunk (no flat copy), can stop on a [`CancelFlag`] or a
//!   deadline through tree-sitter's progress callback, and can parse only a window of rows
//!   ([`ParseScope::Window`]) through included ranges.
//! - [`BackgroundParser`] is the "one parse task per buffer, latest wins" rule of
//!   plan/04-editor-core-deep.md §2.5: a worker thread owns the parser and the last tree; a new
//!   submit cancels the running parse, and edits are replayed onto the old tree so the next parse
//!   stays incremental.
//!
//! The snapshot is a `kod_rope::Rope` clone (O(1)). The plan's `BufferSnapshot` / `Patch` come
//! from `kod_text` (ED-S4-04, item vpqs1k, not merged yet); here an edit is a plain byte range +
//! new text. Highlight queries, injections and the `SyntaxMap` layer tree are out of scope.

use std::ops::{ControlFlow, Range};
use std::sync::mpsc;
use std::thread;
use std::time::Instant;

pub use kod_rope::{CancelFlag, Rope};
use tree_sitter::{InputEdit, Language, ParseOptions, Parser, Point as TsPoint, Tree};

pub mod fixture;

static CLEANUP_THREADS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// How many threads this crate has started to free halted parsers (process-wide). With the
/// reaper this is at most 1.
pub fn cleanup_threads_started() -> usize {
    CLEANUP_THREADS.load(std::sync::atomic::Ordering::Relaxed)
}

/// One long-lived thread that frees halted parsers, started on first use. `None` if the thread
/// could not be started; callers then free on their own thread (slower cancel, no panic).
fn reaper() -> Option<&'static std::sync::Mutex<mpsc::Sender<Parser>>> {
    static REAPER: std::sync::OnceLock<Option<std::sync::Mutex<mpsc::Sender<Parser>>>> =
        std::sync::OnceLock::new();
    REAPER
        .get_or_init(|| {
            let (tx, rx) = mpsc::channel::<Parser>();
            let started = thread::Builder::new()
                .name("kod-syntax-reaper".into())
                .spawn(move || {
                    for halted in rx {
                        drop(halted);
                    }
                });
            match started {
                Ok(_) => {
                    CLEANUP_THREADS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    Some(std::sync::Mutex::new(tx))
                }
                Err(_) => None,
            }
        })
        .as_ref()
}

/// Frees a halted parser off the calling thread when the reaper runs, on it otherwise.
fn dispose(halted: Parser) {
    let Some(tx) = reaper() else {
        drop(halted);
        return;
    };
    let unsent = match tx.lock() {
        Ok(tx) => tx.send(halted).err().map(|e| e.0),
        Err(_) => Some(halted),
    };
    drop(unsent); // reaper gone: free here
}

/// The bundled TypeScript grammar (tree-sitter-typescript, MIT).
pub fn typescript() -> Language {
    tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into()
}

pub fn new_parser(lang: &Language) -> Parser {
    let mut p = Parser::new();
    p.set_language(lang)
        .expect("grammar ABI matches tree-sitter");
    p
}

/// What to parse.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ParseScope {
    Full,
    /// The rows of a viewport. The start is snapped back to a top-level line (see
    /// [`window_bytes`]) so the window starts at a declaration, not inside one.
    Window {
        rows: Range<u32>,
    },
}

#[derive(Debug)]
pub enum ParseOutcome {
    Done(Tree),
    /// A windowed parse: the tree covers `bytes` only.
    Partial {
        tree: Tree,
        bytes: Range<usize>,
    },
    Cancelled,
}

fn ts_point(p: kod_rope::Point) -> TsPoint {
    TsPoint::new(p.row as usize, p.column as usize)
}

/// Rows scanned backwards at most when snapping a window start.
pub const WINDOW_SNAP_ROWS: u32 = 2000;

/// The byte range a windowed parse covers for `rows`: from the last line at or above
/// `rows.start` that starts at column 0 with a letter or `@` (a top-level declaration in
/// TS/JS/Rust/Go-like languages; at most `WINDOW_SNAP_ROWS` back), to the next such line after
/// `rows.end - 1` (at most `WINDOW_SNAP_ROWS` forward).
pub fn window_bytes(rope: &Rope, rows: Range<u32>) -> Range<usize> {
    let max = rope.max_point().row;
    let last = rows.end.saturating_sub(1).min(max);
    let top_level = |row: u32| {
        let at = rope.point_to_offset(kod_rope::Point::new(row, 0));
        rope.chars_at(at)
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '@')
    };
    let mut start = rows.start.min(last);
    let floor = start.saturating_sub(WINDOW_SNAP_ROWS);
    while start > floor && !top_level(start) {
        start -= 1;
    }
    // The end moves forward to the next top-level line, so the window holds whole declarations.
    let mut end = last + 1;
    let ceil = end.saturating_add(WINDOW_SNAP_ROWS).min(max + 1);
    while end < ceil && !top_level(end) {
        end += 1;
    }
    let from = rope.point_to_offset(kod_rope::Point::new(start, 0));
    let to = if end > max {
        rope.len()
    } else {
        rope.point_to_offset(kod_rope::Point::new(end, 0))
    };
    from..to
}

/// Parses `rope`. Pass the previous tree, already [`Tree::edit`]ed, for an incremental parse.
/// Stops with `Cancelled` as soon as `cancel` is set or `deadline` passes; tree-sitter calls the
/// progress callback every few hundred bytes of input, so the stop is prompt.
pub fn parse(
    parser: &mut Parser,
    rope: &Rope,
    old: Option<&Tree>,
    scope: &ParseScope,
    cancel: &CancelFlag,
    deadline: Option<Instant>,
) -> ParseOutcome {
    let len = rope.len();
    let window = match scope {
        ParseScope::Full => None,
        ParseScope::Window { rows } => Some(window_bytes(rope, rows.clone())),
    };
    let ranges = match &window {
        None => Vec::new(), // empty = whole document
        Some(b) => vec![tree_sitter::Range {
            start_byte: b.start,
            end_byte: b.end,
            start_point: ts_point(rope.offset_to_point(b.start)),
            end_point: ts_point(rope.offset_to_point(b.end)),
        }],
    };
    parser
        .set_included_ranges(&ranges)
        .expect("one sorted range");
    let mut read = |byte: usize, _: TsPoint| -> &str {
        if byte >= len {
            return "";
        }
        rope.chunks_in_range(byte..len).next().unwrap_or("")
    };
    let mut progress = |_: &tree_sitter::ParseState| {
        if cancel.is_cancelled() || deadline.is_some_and(|d| Instant::now() >= d) {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    };
    let opts = ParseOptions::new().progress_callback(&mut progress);
    // A windowed parse must not reuse a full tree (and the reverse): their ranges differ.
    let old = if window.is_some() { None } else { old };
    match parser.parse_with_options(&mut read, old, Some(opts)) {
        Some(tree) => match window {
            None => ParseOutcome::Done(tree),
            Some(bytes) => ParseOutcome::Partial { tree, bytes },
        },
        None => {
            // A halted parse would resume on the next call, so the parser must not be reused
            // as is. Resetting it frees the half-built stack, which takes ~10 ms after a few
            // hundred ms of parsing; that would delay the cancel. Swap in a fresh parser and
            // hand the old one to the reaper thread instead.
            let lang = parser.language().map(|l| (*l).clone());
            let mut fresh = Parser::new();
            if let Some(l) = lang {
                fresh.set_language(&l).expect("same grammar");
            }
            let halted = std::mem::replace(parser, fresh);
            dispose(halted);
            ParseOutcome::Cancelled
        }
    }
}

/// The tree-sitter edit for replacing `range` of `before` with `text`.
pub fn input_edit(before: &Rope, range: Range<usize>, text: &str) -> InputEdit {
    let start = before.offset_to_point(range.start);
    let old_end = before.offset_to_point(range.end);
    let mut new_end = start;
    for line in text.split_inclusive('\n') {
        if line.ends_with('\n') {
            new_end.row += 1;
            new_end.column = 0;
        } else {
            new_end.column += line.len() as u32;
        }
    }
    InputEdit {
        start_byte: range.start,
        old_end_byte: range.end,
        new_end_byte: range.start + text.len(),
        start_position: ts_point(start),
        old_end_position: ts_point(old_end),
        new_end_position: ts_point(new_end),
    }
}

/// Applies an edit to the rope and returns the matching tree-sitter edit. A range the rope
/// refuses ([`kod_rope::Rope::replace`]) leaves the rope as it was and comes back as the error.
pub fn apply_edit(
    rope: &mut Rope,
    range: Range<usize>,
    text: &str,
) -> Result<InputEdit, kod_rope::RangeError> {
    rope.check_range(range.clone())?;
    let e = input_edit(rope, range.clone(), text);
    rope.replace(range, text)?;
    Ok(e)
}

// ---------------------------------------------------------------------------------------------
// Background parser
// ---------------------------------------------------------------------------------------------

struct Job {
    version: u64,
    rope: Rope,
    /// Edits since the previous job, in order.
    edits: Vec<InputEdit>,
    scope: ParseScope,
}

/// A finished parse.
pub struct Parsed {
    pub version: u64,
    pub tree: Tree,
    pub complete: bool,
    pub parse_ms: f64,
    pub incremental: bool,
}

/// One worker per buffer. `submit` cancels the parse in flight; only the newest job is parsed.
pub struct BackgroundParser {
    jobs: Option<mpsc::Sender<(Job, CancelFlag)>>,
    done: mpsc::Receiver<Parsed>,
    running: CancelFlag,
    worker: Option<thread::JoinHandle<()>>,
}

impl BackgroundParser {
    pub fn new(lang: Language) -> Self {
        let (jtx, jrx) = mpsc::channel::<(Job, CancelFlag)>();
        let (dtx, drx) = mpsc::channel();
        let worker = thread::spawn(move || {
            let mut parser = new_parser(&lang);
            let mut tree: Option<Tree> = None;
            while let Ok(first) = jrx.recv() {
                // Take everything queued; replay all edits, parse only the newest text.
                let mut latest = first;
                let mut edits = std::mem::take(&mut latest.0.edits);
                while let Ok(next) = jrx.try_recv() {
                    latest = next;
                    edits.append(&mut latest.0.edits);
                }
                if let Some(t) = tree.as_mut() {
                    for e in &edits {
                        t.edit(e);
                    }
                }
                let (job, cancel) = latest;
                let t0 = Instant::now();
                let out = parse(
                    &mut parser,
                    &job.rope,
                    tree.as_ref(),
                    &job.scope,
                    &cancel,
                    None,
                );
                let parse_ms = t0.elapsed().as_secs_f64() * 1e3;
                let incremental = tree.is_some() && job.scope == ParseScope::Full;
                let parsed = match out {
                    ParseOutcome::Done(t) => {
                        tree = Some(t.clone());
                        Parsed {
                            version: job.version,
                            tree: t,
                            complete: true,
                            parse_ms,
                            incremental,
                        }
                    }
                    ParseOutcome::Partial { tree: t, .. } => Parsed {
                        version: job.version,
                        tree: t,
                        complete: false,
                        parse_ms,
                        incremental: false,
                    },
                    // Cancelled: a newer job is queued; the edited old tree stays for it.
                    ParseOutcome::Cancelled => continue,
                };
                if dtx.send(parsed).is_err() {
                    return;
                }
            }
        });
        Self {
            jobs: Some(jtx),
            done: drx,
            running: CancelFlag::default(),
            worker: Some(worker),
        }
    }

    /// Queues a parse of `rope` (version `version`), cancelling the one in flight. `edits` are
    /// the edits since the previous submit.
    pub fn submit(&mut self, version: u64, rope: Rope, edits: Vec<InputEdit>, scope: ParseScope) {
        self.running.cancel();
        self.running = CancelFlag::default();
        let job = Job {
            version,
            rope,
            edits,
            scope,
        };
        if let Some(tx) = &self.jobs {
            let _ = tx.send((job, self.running.clone()));
        }
    }

    /// Cancels the parse in flight without queueing another.
    pub fn cancel(&self) {
        self.running.cancel();
    }

    pub fn try_recv(&self) -> Option<Parsed> {
        self.done.try_recv().ok()
    }

    pub fn recv(&self) -> Option<Parsed> {
        self.done.recv().ok()
    }

    pub fn recv_timeout(&self, d: std::time::Duration) -> Option<Parsed> {
        self.done.recv_timeout(d).ok()
    }
}

impl Drop for BackgroundParser {
    fn drop(&mut self) {
        self.running.cancel();
        self.jobs.take();
        if let Some(w) = self.worker.take() {
            let _ = w.join();
        }
    }
}
