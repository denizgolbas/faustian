//! The review ledger, read side (plan/04-deep §4, plan/12 §4 R2-4; ED-M1-29).
//!
//! Agent change sets and the decisions on them live in the hub's ledger: one folder per project
//! under `<data root>/review/`, append-only JSON lines in numbered segments. The hub (Node,
//! `hub/review-ledger`) is the only writer. The app and the `faustian` CLI read it with this
//! crate: through the hub's events while it runs, straight from the files when it does not.
//!
//! ```text
//! <data root>/review/
//!   format.json                 {"format":"faustian-review","v":1,...}
//!   <project key>/              first 16 hex of sha256(canonical project root): [`project_key`]
//!     project.json
//!     ledger/000001.jsonl       one record per line; the last line may be torn
//!     ledger/.lock              the writer's
//! ```
//!
//! The format has one source, `schema/review-ledger.json`. `cargo xtask schema` generates from
//! it the record types and their validator (`faustian_proto::LedgerRecord`,
//! `faustian_proto::validate`), `generated.rs` here and `schema/gen/review-ledger.js` for the
//! writer; CI fails when any of them drifts.
//!
//! What a reader does with what it finds (§4.3):
//!
//! - **A torn end.** The last line of the last segment may lack its `\n` or not be JSON: a write
//!   that was cut off, or one in flight. It is ignored and reported ([`Ledger::torn`]); the hub
//!   cuts it off when it next opens the ledger. A reader beside a running hub therefore always
//!   sees a whole prefix of the ledger. A batch is one write but not one unit: a cut can leave
//!   its first records without its last.
//! - **Damage.** A broken line with records after it, a broken end of an earlier segment, a
//!   record of a known type that does not fit the schema, a `seq` that does not rise: nothing is
//!   read ([`LedgerError::Damaged`]). Review state must not be guessed.
//! - **Unknown types and fields** of this version are skipped ([`Body::UnknownType`]); `seq`
//!   gaps are tolerated and listed ([`Ledger::gaps`]).
//! - **Enums.** The ones for display are open (`source`, `eol`, `by.kind`, `verb`, `reason`,
//!   `attribution`; [`generated::OPEN_ENUMS`]): a value this build does not know reads as the
//!   type's `Unknown`, "other", and is no damage. `attribution: "unknown"` reads as left out.
//!   The ones a reader acts on are closed (`kind`, `state`, `mode`, `diffAlgo`): another value
//!   needs `v` 2 and is damage under `v` 1.
//! - **Paths** are held to their shape only ([`RelPath`]): a `\` is part of a name and a path
//!   need not be NFC (the writer refuses to append one that is not). What a system would read
//!   otherwise is refused where a path becomes a file name ([`RelPath::under`]).
//! - **A higher `v`**, in `format.json` or on a record, makes the ledger read-only for this
//!   build ([`Ledger::access`], [`Ledger::check_writable`]): what it understands it still shows,
//!   the newer records it does not interpret ([`Body::Newer`]).
//!
//! Not here: blobs (the store is ED-M1-30), replay into buffers (ED-M1-33) and the review store
//! (ED-M1-34). The spike `spikes/s4/crates/kod_review` shows the replay this reader is for.

pub mod format;
#[rustfmt::skip]
pub mod generated;
pub mod ids;
mod key;
mod read;

pub use faustian_proto::{
    LedgerActor, LedgerActorKind, LedgerAskSent, LedgerAskVerb, LedgerAttribution,
    LedgerChainFolded, LedgerCsClosed, LedgerCsOpen, LedgerDecision, LedgerDiffAlgo, LedgerEol,
    LedgerFileKind, LedgerFileObserved, LedgerFormat, LedgerHunkDecided, LedgerPathMoved,
    LedgerProject, LedgerRecord, LedgerRejectMode, LedgerSource, LedgerStaleMarked,
    LedgerStaleReason,
};
pub use generated::{FORMAT, LOCK_FILE, SEGMENT_BYTES, VERSION};
pub use ids::{BlobRef, ChangeSetId, ContentHash, HunkId, NotA, RelPath, Sha256};
pub use key::{canonical_root, project_key};
pub use read::{
    Access, Body, Entry, Ledger, LedgerError, Segment, Torn, segment_name, segment_number,
};
