# Review ledger fixtures (ED-M1-29)

What the Node writer (`hub/review-ledger`) and the Rust reader (`crates/faustian-review-ledger`) must agree on. `.gitattributes` keeps every file here byte-exact on every checkout.

| Path | What | Made by |
|---|---|---|
| `records.json` | the batches the writer is given to make `golden/`: every record type, every optional field, text that is easy to get wrong | hand |
| `formats.json` | strings each `x-format` must take and must refuse | hand |
| `golden/review/` | the ledger the writer makes of `records.json` (4 segments), byte for byte | `tools/fixtures.js` |
| `golden/expect.json` | the same records as the writer returned them: what the reader must read back | `tools/fixtures.js` |
| `torn/<case>/`, `torn/cases.json` | the torn-line corpus: cut, padded and broken ends, and damage; what a reader and the writer must make of each | `tools/fixtures.js` |
| `newer/<case>/`, `newer/cases.json` | ledgers a newer major version wrote, wholly or in part: read-only on both sides | `tools/fixtures.js` |

`node hub/review-ledger/tools/fixtures.js` rewrites the generated ones; `--check` (run by `hub/review-ledger/ledger.test.js`, so by CI) fails when the writer would make anything else.

The answers in `torn/cases.json` come from how each case is put together in the tool (which pieces are whole records), not from running the reader or the writer.

Who runs what:

- `crates/faustian-review-ledger/tests/fixtures.rs`: golden (JS wrote, Rust reads), every prefix of the golden segments, `torn/`, `newer/`, `formats.json`.
- `hub/review-ledger/ledger.test.js`: the fixtures are current, `torn/` (what the writer repairs and what it refuses), `newer/`, `formats.json`.
- `hub/review-ledger/cross.test.js`: `torn/` and `newer/` end to end through both, plus ledgers written on the spot.
- `schema/tools/golden.js`: takes its `LedgerRecord` samples from `golden/expect.json`.
