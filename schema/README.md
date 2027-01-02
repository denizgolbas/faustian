# schema/: the one source of the hub protocol

plan/12 §6: one source, in the repository, with code generated from it. Hand-written copies are not allowed.

## Files

| Path | What | Written by |
|---|---|---|
| `hub/envelope.json` | `Msg` (hello, welcome, auth, call, result, event, cancel, ack, bye, chunk), `ErrorCode` with each code's CLI word and exit (`x-codes`, plan/11 §4.4); at the root: the codes a `bye` carries (`x-byeCodes`), client states with a word and exit but no hub error (`x-clientCodes`: not-running, disconnected, wrong-owner, interrupted) and the wire format's constants (`x-wire`, plan/05-deep §3.1) | hand |
| `hub/events.json` | event fields: `chat.delta`, `chat.list`, `chat.update`, `chat.gone` | hand |
| `hub/ops/<area>.json` | every op: `name, grant, tool, agents, agentsIf, agentGrant, readOnly, destructive, confirm, routable, since, feature, cli, description, args, data, events` | v2 rows: `tools/export-v2-ops.js` once, then hand |
| `chat-items.json` | chat items, items-ui 2, light and full forms; `ChatPage`, `DeltaOp` | hand |
| `item-run.json`, `item-run.cases.json` | the item runner contract (7yk7kf) | hand |
| `review-ledger.json` | the review ledger v 1 (plan/04-deep §4): its records as `$defs` like any other, plus `x-ledger` (constants) and `x-formats` (the shapes of ids, hashes and paths; a field names one with `x-format`) | hand |
| `hub/grants.json` | every grant an op names, and whether agents hold it: `default`, `byUser` or `never` | hand |
| `ops.json` | every op in one table; `welcome.schema` is its sha256 | `cargo xtask schema` |
| `gen/proto.js` | the hub's validators and a table in v2's `link/ops.js` shape | `cargo xtask schema` |
| `gen/protocol.ts` | the phone's types and the same validators | `cargo xtask schema` |
| `gen/protocol.md` | the tables, for people and agents | `cargo xtask schema` |
| `../crates/faustian-proto/src/generated/` | Rust types, op table, exit table (`ErrorCode`, `ClientCode`, `BYE_CODES`), wire constants (`wire.rs`), validator tables | `cargo xtask schema` |
| `gen/review-ledger.js`, `../crates/faustian-review-ledger/src/generated.rs` | the ledger's constants, string shapes and field order, for the hub's writer (`../hub/review-ledger`) and the Rust reader | `cargo xtask schema` |
| `tests/golden.json`, `tests/samples.json` | cases every validator must answer the same way | `tools/golden.js` |
| `cli-output.v1.json` | every JSON document the `faustian` command prints (plan/11 §4.3): the envelope (`v`, `type`, `ok`) and one `$defs` entry per `type`. Not part of the hub protocol: `cargo xtask schema` does not read it | `faustian schema > schema/cli-output.v1.json`, from `crates/faustian-cli/src/docs.rs`; a test there fails when it is stale |
| `update-feed.v1.json`, `update-keys.v1.json`, `update-progress.v1.json` | the signed update feed, `keys.json` and the `faustian update apply --json` lines (6z0rqg). Not part of the hub protocol: `cargo xtask schema` does not read them; `crates/faustian-update` is the reader and `cargo xtask feed` the writer; checked in `.github/workflows/update.yml` | hand |
| `island-bridge.json`, `tests/island-bridge.golden.json` | the island bridge v1 (3d71k6, plan/03 §4.4): envelope constants (`x-bridge`), each kind's allowed areas (`x-kinds`), the automation-only areas, and one row per message type (`x-messages`: direction, request/reply, body, size cap, whether v0 had it). Not part of the hub protocol: `cargo xtask schema` does not read it | hand |
| `gen/island-bridge.md`, `../islands/shared/bridge-catalogue.js`, `../islands/shared/bridge.d.ts`, `../crates/fa-island-proto/src/generated.rs` | the bridge's table for people, the page-side catalogue and checker, its types, and the Rust catalogue and body types | `cargo xtask bridge` |
| `tests/review-ledger/` | ledger fixtures: golden segments, the torn-line corpus, newer versions (see its README) | `../hub/review-ledger/tools/fixtures.js` |

## Commands

```sh
cargo xtask schema            # regenerate after editing a schema file
cargo xtask schema --check    # CI: fails when a generated file differs (drift)
cargo xtask bridge [--check]  # the same for island-bridge.json
node --test schema/tools/island-bridge.test.mjs                 # bridge golden cases in JS, and a v0 page reading v1
node schema/tools/golden.js [--check] <v2 extension dir>        # golden cases; args answered by v2's own check()
FAUSTIAN_V2=<v2 extension dir> node --test schema/tools/ops-parity.test.js   # the table is still v2's
node --test schema/tools/golden-ts.test.mjs                     # golden cases against gen/proto.js and gen/protocol.ts
cargo test -p faustian-proto                                    # golden cases, round trips, both codecs in Rust
cargo build -p faustian-proto --example v2_link_hub && FAUSTIAN_V2=<v2 extension dir> node --test crates/faustian-proto/tests/v2-link.test.js   # v2's Link client against the codecs
cd crates/faustian-proto/fuzz && cargo fuzz run ndjson -- -max_total_time=60   # and `frame`; seeds: cargo run -p faustian-proto --example fuzz_seeds -- crates/faustian-proto/fuzz/corpus
node --test schema/tools/changes-ops.test.mjs                   # the changes.* and editor.* rows and their grants (ED-M1-39)
```

## The JSON Schema subset

`xtask/src/ir.rs` understands a fixed part of JSON Schema 2020-12 and refuses the rest, so no generator can honour something another ignores: `type` (one word), string `maxLength` (UTF-16 units) and `enum` (with `x-open-enum`: the values known today, any other string is valid), number `minimum`/`maximum`, array `items`/`maxItems`, object `properties`/`required`/`additionalProperties: false`, `$ref` into `$defs`, unions as `x-tag` + `oneOf` of `$ref`s whose defs carry the tag as `const`. Extra words: `x-maxJson` (JSON.stringify length), `x-cli` (a terminal-only argument), `x-extra` (Rust keeps unknown fields in that map). `null` is the same as absent.

Readers ignore unknown fields; the Rust types read an unknown tag or enum value as `Unknown`. The validators are strict: they are for the side that sends.

## Known differences from v2's `check()`

The generated checkers give v2's own messages for every op argument case in `tests/golden.json`, except two, kept in the file with v2's answer beside the new one:

- `inherited`: v2 looks an argument up with `!op.args[name]`, so `toString`, `constructor`, `__proto__`, … pass as known arguments. v3 refuses them as unknown.
- `notObject`: v2 reads a string or a list given as args by its indices. v3 says the args must be an object.
