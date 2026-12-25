# hub/review-ledger: the review ledger's writer

ED-M1-29 (item `kzejng`; plan/04-editor-core-deep.md §4, plan/12 §4 R2-4). Agent change sets and the decisions on them are kept by the hub in an append-only, versioned ledger, one folder per project. **The hub is the only writer.** The app and the `faustian` CLI read the same files with the Rust crate `crates/faustian-review-ledger`.

There is no production hub in v3 yet. This is the module it will load; until then it is driven by its tests.

```
<data root>/review/
  format.json                      {"format":"faustian-review","v":1,"created":"..."}
  <project key>/                   first 16 hex of sha256(canonical project root)
    project.json                   {"v":1,"root":"...","gitDir":"..."}
    ledger/000001.jsonl            one record per line, \n after each; closed at 16 MB
    ledger/000002.jsonl
    ledger/.lock                   {"pid","started","token"}: the one writer
```

## One source

`schema/review-ledger.json` is the format. `cargo xtask schema` generates from it:

| What | Where | Used by |
|---|---|---|
| record types and their validator | `schema/gen/proto.js` (`validate('LedgerRecord', r)`), `crates/faustian-proto` (`LedgerRecord`, `validate`) | writer, reader |
| constants, string shapes (`x-formats`), field order | `schema/gen/review-ledger.js`, `crates/faustian-review-ledger/src/generated.rs` | writer, reader |

The shared validators know types, lengths and enums but no patterns. The shapes of ids, hashes and paths are therefore checked beside them: in JavaScript with the schema's own patterns, in Rust by hand (`src/format.rs`, `src/ids.rs`). `schema/tests/review-ledger/formats.json` holds the two to the same answers.

## Use

```js
const { openLedger, cutSaid } = require('./hub/review-ledger');

const ledger = openLedger({ reviewRoot: path.join(dataRoot, 'review'), projectRoot: '/path/to/project' });
if (ledger.readOnly) { /* a newer Faustian wrote it (ledger.v): show, do not change */ }

// One batch is one write. v and seq are the writer's; t is now unless given.
const [open, file] = ledger.append([
  { type: 'cs.open', cs, chat, agentName, color, source: 'acp-diff', said: cutSaid(prompt) },
  { type: 'file.observed', cs, file: 0, path: 'src/a.rs', before, after, kind: 'modified', diffAlgo: 'histogram-v1' },
]);
// A decision is on disk before append() returns: answer the caller after it.
ledger.append({ type: 'hunk.decided', hunk: `${cs}:0:1`, state: 'rejected', mode: 'refuse', by: { kind: 'user' }, contentHash });
ledger.close();
```

`append()` throws `LedgerError` with a `code`:

| code | When | What was written |
|---|---|---|
| `bad-record` | a record does not fit the schema: unknown type or field, wrong type, a value an enum does not list (open or closed), an id, hash or path of the wrong shape, a path that is not NFC, text that is not well-formed UTF-16, `v` or `seq` given | nothing of the batch |
| `ledger-newer` | the ledger is read-only (`detail.v`) | nothing |
| `io` | the write failed (`detail.cause`, for one `ENOSPC`) | nothing: the part of the batch that reached the file is cut off again. If even that fails, every later `append()` throws `io` until the ledger is opened again |
| `io` with `detail.written` | the write went through but the sync to disk failed | **not known.** The records in `detail.written` are in the file and may or may not be on disk. Do not write the decision again (it would get a new `seq`): open the ledger again and read what is there. Every later `append()` throws `io` until then. The same after a failed sync from the 100 ms timer, which has no caller to tell |
| `io` with `detail.segment` | the next segment's file is already there (`detail.cause` `EEXIST`) or cannot be made | nothing; the ledger stays in its segment and the next `append()` tries again |
| `closed` | after `close()` | nothing |

`openLedger()` throws `locked` (another live process writes it; `detail.pid`), `damaged` (see below; nothing is changed), `bad-format` (`format.json` or `project.json` is not this ledger's).

## Rules it keeps (plan/04-deep §4.3)

- **Single writer.** The lock is made with `link()`, so it is absent or whole. It is stale, and taken over, when its process is gone or when a process with that pid started at another time (the pid was reused). A live process whose start time cannot be read keeps its lock. Taking a stale lock over moves it aside first and checks that it is the one that was judged.
  Known limit: three processes racing for one stale lock within the same instant can end with two holders. The hub's own single-instance rule is the first guard; this lock is the second.
- **`seq`** rises by one per record within a project, across segments and restarts.
- **Crash safety.** One `write` per batch. A batch with a `hunk.decided` is synced before `append()` returns; any other within 100 ms (`flush()` syncs now). A batch is not one unit on disk: a cut can leave its first records without its last, so a `cs.open` may be read without its `file.observed`.
- **Torn end.** A last line without `\n`, or lines that are not JSON objects with no record after them, are a torn write: cut off when the ledger is opened (`ledger.repaired` says where), and the cut is synced before anything is appended.
- **Damage is not repaired.** A broken line with records after it, a broken end of a segment that is not the last, a record of a known type that does not fit the schema, a `seq` that does not rise: `openLedger()` throws `damaged` and changes nothing.
- **A higher `v`**, in `format.json` or on a record, opens the ledger read-only: nothing is made (`format.json` neither), locked, cut off or appended.
- **How far back the writer looks.** Only to the last segment that holds records, where it finds the last `seq`; the Rust reader checks every segment. So damage, or a record with a higher `v`, in an earlier segment is seen by every reader and not by the writer, which would go on appending to a ledger they refuse or hold read-only. This writer never leaves such a ledger behind; a hub service that wants to be sure runs the reader's check once when it opens a project (ED-M1-34).
- **What is held to the reader's rules and what to the writer's.** What is already in a ledger is checked as a reader checks it. Two things only a writer refuses, and only for what it appends: a path that is not NFC, and a value an open enum does not list.
- **Enums** (plan/13). For display, open: `source`, `eol`, `by.kind`, `verb`, `reason`, `attribution`. A later value in a ledger reads as "other" on both sides. Acted on, closed: `kind`, `state`, `mode`, `diffAlgo`. Another value there is damage under `v` 1. `attribution` left out means not known; the value `"unknown"` is read as left out and never written.
- **Paths** are project-relative with `/` between parts, no empty, `.` or `..` part and no control character. A `\` is part of a name, as on Unix; whoever turns a path into a file name on Windows refuses it there (`RelPath::under` in the Rust crate), like `:` and device names.
- **Segments** are closed when the next batch would take them past 16 MB (a batch larger than that gets a segment of its own) and a new one is never opened over an existing file.
- **Privacy.** Folders are made `0700`, files `0600` (Unix). The ledger holds prompt excerpts (`said`).

## Not here

Blobs, their compression and collection (ED-M1-30); observations from ACP tool calls (ED-M1-31); claims and leases (ED-M1-35); `state.json`; the `changes.*` ops themselves (their rows are in `schema/hub/ops/changes.json`, ED-M1-39).

## Tests

```sh
node --test hub/review-ledger/ledger.test.js      # the writer alone
cargo build -p faustian-review-ledger --example ledger_dump
node --test hub/review-ledger/cross.test.js       # this writer against the Rust reader, live
node hub/review-ledger/tools/fixtures.js [--check]   # schema/tests/review-ledger/: golden, torn, newer (npm run fixtures)
```

After a change to the writer or the schema: `cargo xtask schema`, then `tools/fixtures.js`, then `node schema/tools/golden.js <v2 extension dir>` (its ledger samples are read from the golden fixture).
