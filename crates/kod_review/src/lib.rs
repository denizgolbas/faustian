//! `kod_review` (spike subset): rebuild a buffer with its agent history by replaying the review
//! ledger, and reject a hunk without the app (ED-S4-12, plan/04-editor-core-deep.md §3.5, §4).
//!
//! The ledger is the hub's append-only record of what agents wrote: change sets, the file each
//! one observed before and after (as content-addressed blobs), and the decisions taken. This
//! crate reads it and *replays* one file's chain into a [`kod_text::Buffer`]:
//!
//! 1. the buffer starts as the first observation's `before` text;
//! 2. every `file.observed` becomes one transaction by that change set's agent:
//!    `apply_at(diff_texts(before, after))`, one operation per hunk;
//! 3. every `hunk.decided` is applied where it stands in the ledger: a reject is `undo_ops`;
//! 4. what the disk holds now is compared with the result; a difference is applied as an edit
//!    from disk and the pending hunks it touches are marked diverged.
//!
//! Hunk ids are `(change set, file index, index in diff_texts(before, after))`, so they are
//! stable exactly as far as the diff is deterministic.
//!
//! The app (on opening a tracked file) and the `faustian` CLI (for `changes reject` with the app
//! closed) are meant to run this same code; here it is driven by tests and by
//! `examples/replay.rs`.
//!
//! # Limits of the prototype
//!
//! - Text files with `\n` line ends only; observations of kind `deleted`, `binary` and
//!   `too-large`, renames (`path.moved`) and folded chains are refused.
//! - Blobs are read raw. Their names are not checked against their content, and compressed blobs
//!   are not read (the real reader is ED-M1-29).
//! - The content hash of a hunk is FNV-1a here (the plan names xxh3); it only has to be stable.
//! - Nothing is written: the hub is the ledger's only writer. A reject returns the record the
//!   hub would append.

use std::collections::HashMap;
use std::fmt;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::sync::Arc;

use kod_diff::{DIFF_ALGO, TextHunk, diff_texts};
use kod_text::{
    AgentRef, Anchor, Author, AuthorId, Bias, Buffer, BufferId, Cause, ChangeSetId, ChatId, OpId,
    OverlapPolicy, RejectMode, Rope, UndoError,
};
use serde_json::{Value, json};

/// The ledger version this reader understands (§4.3).
pub const LEDGER_VERSION: u64 = 1;

/// Names one hunk: change set, file index inside it, hunk index inside the file's diff.
/// Written `"<change set>:<file>:<index>"`.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct HunkId {
    pub change_set: Arc<str>,
    pub file: u16,
    pub index: u16,
}

impl fmt::Display for HunkId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}:{}", self.change_set, self.file, self.index)
    }
}

impl FromStr for HunkId {
    type Err = ReviewError;

    fn from_str(text: &str) -> Result<Self, ReviewError> {
        let bad = || ReviewError::BadHunkId(text.to_string());
        let mut parts = text.split(':');
        let (Some(change_set), Some(file), Some(index), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return Err(bad());
        };
        Ok(HunkId {
            change_set: change_set.into(),
            file: file.parse().map_err(|_| bad())?,
            index: index.parse().map_err(|_| bad())?,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HunkState {
    Pending,
    Accepted,
    Rejected,
    /// The disk no longer has what the ledger expects around this hunk (K11).
    DiskDiverged,
}

impl HunkState {
    pub fn as_str(&self) -> &'static str {
        match self {
            HunkState::Pending => "pending",
            HunkState::Accepted => "accepted",
            HunkState::Rejected => "rejected",
            HunkState::DiskDiverged => "disk-diverged",
        }
    }
}

/// One hunk of one observed file, with its place in the replayed buffer.
#[derive(Clone, Debug)]
pub struct ReviewHunk {
    pub id: HunkId,
    /// Lines of the observation's `before` text that the hunk replaces, and of its `after` text
    /// that replace them.
    pub before_rows: Range<u32>,
    pub after_rows: Range<u32>,
    pub before_text: Arc<str>,
    pub after_text: Arc<str>,
    /// Stable hash of `before_text` and `after_text`. A decision names the hash it was made
    /// for, so a decision for a hunk that has changed is refused (K17).
    pub content_hash: u64,
    pub state: HunkState,
    /// The buffer operation that wrote the hunk; rejecting the hunk undoes it.
    pub op: OpId,
    /// Where the hunk's text is in the buffer.
    pub range: Range<Anchor>,
}

impl ReviewHunk {
    /// The hash as the ledger writes it: 16 hex digits.
    pub fn content_hash_hex(&self) -> String {
        format!("{:016x}", self.content_hash)
    }

    /// One line for listings and for the golden file.
    pub fn line(&self) -> String {
        format!(
            "{} {} -{}..{} +{}..{} {}",
            self.id,
            self.state.as_str(),
            self.before_rows.start,
            self.before_rows.end,
            self.after_rows.start,
            self.after_rows.end,
            self.content_hash_hex()
        )
    }
}

#[derive(Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ReviewError {
    Io(String),
    /// A ledger line that is not the last one is not JSON, or lacks a required field.
    BadRecord {
        line: usize,
        why: String,
    },
    /// The ledger was written by a newer version; it must not be acted on.
    NewerLedger {
        v: u64,
    },
    /// An observation this prototype does not handle (see the crate docs).
    Unsupported {
        seq: u64,
        why: String,
    },
    MissingBlob(String),
    /// The ledger has no observation of this path.
    UnknownPath(String),
    /// An observation's `before` text is not what the chain had arrived at.
    ChainBroken {
        seq: u64,
    },
    BadHunkId(String),
    UnknownHunk(HunkId),
    /// The decision names another content hash than the hunk has (K17).
    HunkChanged(HunkId),
    /// The hunk is not pending.
    NotPending(HunkId, HunkState),
    /// Other pending hunks were written on top of this one (K5); exit code 11 in the CLI.
    DependsOnLater(Vec<HunkId>),
    /// A decision in the ledger could not be applied again.
    DecisionDoesNotReplay {
        seq: u64,
        why: String,
    },
}

impl fmt::Display for ReviewError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ReviewError::Io(why) => write!(f, "{why}"),
            ReviewError::BadRecord { line, why } => write!(f, "ledger line {line}: {why}"),
            ReviewError::NewerLedger { v } => write!(f, "the ledger has version {v}"),
            ReviewError::Unsupported { seq, why } => write!(f, "record {seq}: {why}"),
            ReviewError::MissingBlob(hash) => write!(f, "blob {hash} is missing"),
            ReviewError::UnknownPath(path) => write!(f, "no change to {path} in the ledger"),
            ReviewError::ChainBroken { seq } => {
                write!(
                    f,
                    "record {seq}: its before text is not where the chain stood"
                )
            }
            ReviewError::BadHunkId(text) => write!(f, "{text:?} is not a hunk id"),
            ReviewError::UnknownHunk(id) => write!(f, "no hunk {id}"),
            ReviewError::HunkChanged(id) => write!(f, "hunk {id} has changed; review it again"),
            ReviewError::NotPending(id, state) => write!(f, "hunk {id} is {}", state.as_str()),
            ReviewError::DependsOnLater(ids) => {
                let ids: Vec<String> = ids.iter().map(HunkId::to_string).collect();
                write!(f, "later hunks depend on it: {}", ids.join(", "))
            }
            ReviewError::DecisionDoesNotReplay { seq, why } => {
                write!(f, "record {seq} does not replay: {why}")
            }
        }
    }
}

impl std::error::Error for ReviewError {}

/// The records of one project's ledger and its blobs.
#[derive(Clone, Debug, Default)]
pub struct Ledger {
    records: Vec<Value>,
    blobs: HashMap<String, Arc<str>>,
    blob_dir: Option<PathBuf>,
    /// The last line was cut off or is not JSON: a torn write, ignored (§4.3).
    pub torn_tail: bool,
}

impl Ledger {
    /// Reads `<dir>/ledger/*.jsonl` in name order; blobs are read from `<dir>/blobs` on demand.
    pub fn open(dir: &Path) -> Result<Ledger, ReviewError> {
        let io = |err: std::io::Error, path: &Path| {
            ReviewError::Io(format!("{}: {err}", path.display()))
        };
        let segments_dir = dir.join("ledger");
        let mut segments: Vec<PathBuf> = std::fs::read_dir(&segments_dir)
            .map_err(|err| io(err, &segments_dir))?
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|path| path.extension().is_some_and(|ext| ext == "jsonl"))
            .collect();
        segments.sort();
        let mut text = String::new();
        for segment in &segments {
            text.push_str(&std::fs::read_to_string(segment).map_err(|err| io(err, segment))?);
        }
        Ok(Ledger::parse(&text)?.with_blob_dir(&dir.join("blobs")))
    }

    /// Parses ledger text: one JSON object per line. A last line without its `\n`, or one that is
    /// not JSON, is a torn write and is dropped; anything else that is wrong is an error.
    pub fn parse(text: &str) -> Result<Ledger, ReviewError> {
        let mut ledger = Ledger::default();
        let mut lines = text.split_inclusive('\n').enumerate().peekable();
        while let Some((index, line)) = lines.next() {
            let last = lines.peek().is_none();
            if line.trim().is_empty() {
                continue;
            }
            let complete = line.ends_with('\n');
            let record = match serde_json::from_str::<Value>(line) {
                Ok(record) if complete && record.is_object() => record,
                _ if last => {
                    ledger.torn_tail = true;
                    break;
                }
                Ok(_) => {
                    return Err(ReviewError::BadRecord {
                        line: index + 1,
                        why: "not an object".into(),
                    });
                }
                Err(err) => {
                    return Err(ReviewError::BadRecord {
                        line: index + 1,
                        why: err.to_string(),
                    });
                }
            };
            match record.get("v").and_then(Value::as_u64) {
                Some(LEDGER_VERSION) => {}
                Some(v) if v > LEDGER_VERSION => return Err(ReviewError::NewerLedger { v }),
                _ => {
                    return Err(ReviewError::BadRecord {
                        line: index + 1,
                        why: "no version".into(),
                    });
                }
            }
            ledger.records.push(record);
        }
        Ok(ledger)
    }

    /// Reads blobs from `<dir>/ab/cdef…` on demand.
    pub fn with_blob_dir(mut self, dir: &Path) -> Ledger {
        self.blob_dir = Some(dir.to_path_buf());
        self
    }

    /// Adds a blob held in memory (tests, and callers that fetched it elsewhere).
    pub fn insert_blob(&mut self, hash: &str, text: &str) {
        self.blobs.insert(hash.to_string(), text.into());
    }

    pub fn records(&self) -> &[Value] {
        &self.records
    }

    /// The project-relative paths the ledger has observations of, in order of first appearance.
    pub fn paths(&self) -> Vec<String> {
        let mut paths: Vec<String> = Vec::new();
        for record in &self.records {
            if record["type"] == "file.observed"
                && let Some(path) = record["path"].as_str()
                && !paths.iter().any(|known| known == path)
            {
                paths.push(path.to_string());
            }
        }
        paths
    }

    fn blob(&self, hash: &str) -> Result<Arc<str>, ReviewError> {
        if let Some(text) = self.blobs.get(hash) {
            return Ok(text.clone());
        }
        // `blobs/ab/cdef…`, content-addressed (§4.1). Only hex names are looked up, so a record
        // cannot point outside the blob directory.
        let missing = || ReviewError::MissingBlob(hash.to_string());
        let dir = self.blob_dir.as_ref().ok_or_else(missing)?;
        if hash.len() < 3 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(missing());
        }
        let path = dir.join(&hash[..2]).join(&hash[2..]);
        std::fs::read_to_string(path)
            .map(Arc::from)
            .map_err(|_| missing())
    }
}

/// What a reject did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RejectOutcome {
    /// The hunks that are rejected now: the one asked for, and with `Cascade` the pending hunks
    /// that stood on it.
    pub rejected: Vec<HunkId>,
    /// `KeepLater`: the hunk was replaced entirely by later hunks and nothing of it was left to
    /// take away; the text is unchanged.
    pub kept: bool,
    /// The `hunk.decided` records for the hub to append, one JSON object per entry, without
    /// `seq` and `t` (the hub numbers and stamps them).
    pub records: Vec<Value>,
}

/// One file's buffer rebuilt from the ledger, with its hunks.
pub struct Replay {
    buffer: Buffer,
    hunks: Vec<ReviewHunk>,
    reviewer: AuthorId,
    /// Hunks of the difference between what the ledger leads to and the disk text, if any.
    disk_delta: Vec<TextHunk>,
}

impl Replay {
    /// Replays the chain of `path`. `disk_now` is the file's current content, if the caller has
    /// it; see step 4 in the crate docs.
    pub fn new(ledger: &Ledger, path: &str, disk_now: Option<&str>) -> Result<Replay, ReviewError> {
        let mut state: Option<Replay> = None;
        let mut agents: HashMap<String, Author> = HashMap::new();
        for record in ledger.records() {
            let seq = record["seq"].as_u64().unwrap_or(0);
            let field = |name: &str| -> Result<&str, ReviewError> {
                record[name].as_str().ok_or_else(|| ReviewError::BadRecord {
                    line: seq as usize,
                    why: format!("no {name}"),
                })
            };
            match record["type"].as_str() {
                Some("cs.open") => {
                    let cs = field("cs")?;
                    agents.insert(
                        cs.to_string(),
                        Author::Agent(AgentRef {
                            chat: ChatId(field("chat")?.into()),
                            tool_call: record["toolCall"].as_str().map(str::to_string),
                            change_set: Some(ChangeSetId(cs.into())),
                            machine: record["machine"].as_str().map(str::to_string),
                        }),
                    );
                }
                Some("file.observed") if record["path"] == path => {
                    let cs = field("cs")?;
                    let unsupported = |why: &str| ReviewError::Unsupported {
                        seq,
                        why: why.to_string(),
                    };
                    let kind = field("kind")?;
                    if kind != "modified" && kind != "created" {
                        return Err(unsupported(&format!("kind {kind}")));
                    }
                    if field("diffAlgo")? != DIFF_ALGO {
                        return Err(unsupported("another diff algorithm"));
                    }
                    let before = match field("before")? {
                        "absent" => Arc::from(""),
                        "unknown" => return Err(unsupported("unknown before text")),
                        hash => ledger.blob(hash)?,
                    };
                    let after = ledger.blob(field("after")?)?;
                    let author = agents
                        .get(cs)
                        .cloned()
                        .ok_or_else(|| unsupported("change set was never opened"))?;
                    let file = record["file"].as_u64().unwrap_or(0) as u16;
                    let replay = state.get_or_insert_with(|| Replay::start(&before));
                    if replay.buffer.text() != *before {
                        return Err(ReviewError::ChainBroken { seq });
                    }
                    replay.observe(cs, file, author, &before, &after);
                }
                Some("hunk.decided") => {
                    let Some(replay) = state.as_mut() else {
                        continue;
                    };
                    let id: HunkId = field("hunk")?.parse()?;
                    if replay.hunk(&id).is_none() {
                        // A decision about another file.
                        continue;
                    }
                    let does_not_replay =
                        |why: String| ReviewError::DecisionDoesNotReplay { seq, why };
                    if replay.hunk(&id).is_some_and(|hunk| {
                        record["contentHash"].as_str() != Some(hunk.content_hash_hex().as_str())
                    }) {
                        return Err(ReviewError::HunkChanged(id));
                    }
                    match field("state")? {
                        "accepted" | "superseded-final" => {
                            replay.set_state(&id, HunkState::Accepted)
                        }
                        // A cascade writes a record for every hunk it took along; those are
                        // rejected already when their own record comes.
                        "rejected"
                            if replay
                                .hunk(&id)
                                .is_some_and(|hunk| hunk.state == HunkState::Rejected) => {}
                        "rejected" => {
                            let mode = match record["mode"].as_str() {
                                Some("cascade") => RejectMode::Cascade,
                                Some("keep-later") => RejectMode::KeepLater,
                                _ => RejectMode::Refuse,
                            };
                            replay
                                .reject(&id, mode)
                                .map_err(|err| does_not_replay(err.to_string()))?;
                        }
                        "reopened" => {
                            let op = replay.hunk(&id).map(|hunk| hunk.op).expect("checked above");
                            replay
                                .buffer
                                .redo_ops(replay.reviewer, &[op])
                                .map_err(|err| does_not_replay(err.to_string()))?;
                            replay.set_state(&id, HunkState::Pending);
                        }
                        other => return Err(does_not_replay(format!("state {other}"))),
                    }
                }
                // Other files' observations, and record types this reader does not know (§4.3:
                // readers skip them).
                _ => {}
            }
        }
        let mut replay = state.ok_or_else(|| ReviewError::UnknownPath(path.to_string()))?;
        if let Some(disk_now) = disk_now {
            replay.meet_disk(disk_now);
        }
        Ok(replay)
    }

    fn start(base: &str) -> Replay {
        let mut buffer = Buffer::new(BufferId(1), Rope::from_str(base), Author::Replay)
            .expect("a reviewed file is under 4 GiB");
        let reviewer = buffer
            .intern_author(Author::Cli {
                client: "replay".into(),
            })
            .expect("a new buffer has room for authors");
        Replay {
            buffer,
            hunks: Vec::new(),
            reviewer,
            disk_delta: Vec::new(),
        }
    }

    /// Step 2: one observed write. The buffer's text is `before`.
    fn observe(&mut self, cs: &str, file: u16, author: Author, before: &str, after: &str) {
        let author = self
            .buffer
            .intern_author(author)
            .expect("a ledger names fewer than 65,536 authors per file");
        let hunks = diff_texts(before, after);
        let edits = hunks
            .iter()
            .map(|hunk| (hunk.before.clone(), Arc::from(&after[hunk.after.clone()])))
            .collect();
        let base = self.buffer.snapshot();
        let outcome = self
            .buffer
            .apply_at(&base, edits, author, Cause::Replay, OverlapPolicy::Apply)
            .expect("edits from a diff of the buffer's own text are well-formed");
        debug_assert_eq!(self.buffer.text(), after);
        for (index, (hunk, op)) in hunks.iter().zip(outcome.ops).enumerate() {
            let op = op.expect("a diff hunk always changes something");
            let (before_text, after_text) =
                (&before[hunk.before.clone()], &after[hunk.after.clone()]);
            // The buffer's text is `after` now, so the hunk's bytes in `after` are its place.
            let range = if hunk.after.is_empty() {
                let at = self.buffer.anchor_at(hunk.after.start, Bias::Right);
                at..at
            } else {
                self.buffer.anchor_at(hunk.after.start, Bias::Right)
                    ..self.buffer.anchor_at(hunk.after.end, Bias::Left)
            };
            self.hunks.push(ReviewHunk {
                id: HunkId {
                    change_set: cs.into(),
                    file,
                    index: index as u16,
                },
                before_rows: hunk.before_rows.clone(),
                after_rows: hunk.after_rows.clone(),
                before_text: before_text.into(),
                after_text: after_text.into(),
                content_hash: content_hash(before_text, after_text),
                state: HunkState::Pending,
                op,
                range,
            });
        }
    }

    /// Step 4: the file as it is on disk now.
    fn meet_disk(&mut self, disk_now: &str) {
        let expected = self.buffer.text();
        let delta = diff_texts(&expected, disk_now);
        if delta.is_empty() {
            return;
        }
        // Pending hunks that the outside change touches can no longer be decided safely.
        for hunk in &mut self.hunks {
            let range =
                self.buffer.resolve(&hunk.range.start)..self.buffer.resolve(&hunk.range.end);
            let touched = delta
                .iter()
                .any(|d| d.before.start <= range.end && range.start <= d.before.end);
            if touched && hunk.state == HunkState::Pending {
                hunk.state = HunkState::DiskDiverged;
            }
        }
        let author = self
            .buffer
            .intern_author(Author::Disk {
                attributed_to: None,
            })
            .expect("a ledger names fewer than 65,536 authors per file");
        let edits = delta
            .iter()
            .map(|hunk| {
                (
                    hunk.before.clone(),
                    Arc::from(&disk_now[hunk.after.clone()]),
                )
            })
            .collect();
        let base = self.buffer.snapshot();
        self.buffer
            .apply_at(
                &base,
                edits,
                author,
                Cause::DiskReload,
                OverlapPolicy::Apply,
            )
            .expect("edits from a diff of the buffer's own text are well-formed");
        debug_assert_eq!(self.buffer.text(), disk_now);
        self.disk_delta = delta;
    }

    /// The file's text after everything in the ledger (and the disk, if it was given).
    pub fn text(&self) -> String {
        self.buffer.text()
    }

    pub fn buffer(&self) -> &Buffer {
        &self.buffer
    }

    /// Every hunk of the file, in ledger order.
    pub fn hunks(&self) -> &[ReviewHunk] {
        &self.hunks
    }

    pub fn hunk(&self, id: &HunkId) -> Option<&ReviewHunk> {
        self.hunks.iter().find(|hunk| hunk.id == *id)
    }

    /// How the disk differed from what the ledger leads to (empty if it did not, or was not
    /// given).
    pub fn disk_delta(&self) -> &[TextHunk] {
        &self.disk_delta
    }

    /// The hunk list as text, one line per hunk: what the golden file holds.
    pub fn listing(&self) -> String {
        self.hunks.iter().map(|hunk| hunk.line() + "\n").collect()
    }

    fn set_state(&mut self, id: &HunkId, state: HunkState) {
        if let Some(hunk) = self.hunks.iter_mut().find(|hunk| hunk.id == *id) {
            hunk.state = state;
        }
    }

    /// Rejects a pending hunk: undoes its operation in the buffer. On success [`Replay::text`]
    /// is the file to write, and the outcome holds the records for the hub.
    ///
    /// With `Refuse`, a hunk that other pending hunks were written on is not rejected and those
    /// hunks are named ([`ReviewError::DependsOnLater`]); nothing changes.
    pub fn reject(&mut self, id: &HunkId, mode: RejectMode) -> Result<RejectOutcome, ReviewError> {
        let hunk = self
            .hunk(id)
            .ok_or_else(|| ReviewError::UnknownHunk(id.clone()))?;
        if hunk.state != HunkState::Pending {
            return Err(ReviewError::NotPending(id.clone(), hunk.state.clone()));
        }
        let op = hunk.op;
        let by_op = |hunks: &[ReviewHunk], op: OpId| -> Option<HunkId> {
            hunks
                .iter()
                .find(|hunk| hunk.op == op)
                .map(|hunk| hunk.id.clone())
        };
        let report = match self.buffer.undo_ops(self.reviewer, &[op], mode) {
            Ok(report) => report,
            Err(UndoError::Conflict(conflict)) => {
                return Err(ReviewError::DependsOnLater(
                    conflict
                        .dependants
                        .iter()
                        .filter_map(|(op, _)| by_op(&self.hunks, *op))
                        .collect(),
                ));
            }
            Err(err) => return Err(ReviewError::Io(err.to_string())),
        };
        let mut rejected = vec![id.clone()];
        rejected.extend(
            report
                .cascaded
                .iter()
                .filter_map(|op| by_op(&self.hunks, *op)),
        );
        let mode_name = match mode {
            RejectMode::Refuse => "refuse",
            RejectMode::Cascade => "cascade",
            RejectMode::KeepLater => "keep-later",
        };
        let mut records = Vec::new();
        for id in &rejected {
            self.set_state(id, HunkState::Rejected);
            let hunk = self.hunk(id).expect("just set");
            records.push(json!({
                "v": LEDGER_VERSION,
                "type": "hunk.decided",
                "hunk": id.to_string(),
                "state": "rejected",
                // Replaying a cascade's own records one by one must not cascade again.
                "mode": if *id == rejected[0] { mode_name } else { "keep-later" },
                "by": { "kind": "cli", "client": "replay" },
                "contentHash": hunk.content_hash_hex(),
            }));
        }
        Ok(RejectOutcome {
            rejected,
            kept: !report.kept.is_empty(),
            records,
        })
    }
}

/// FNV-1a over the two texts with a separator that cannot occur in UTF-8.
fn content_hash(before: &str, after: &str) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in before.bytes().chain([0xff]).chain(after.bytes()) {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}
