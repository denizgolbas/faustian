# 12 · Round 2 decisions: one answer for each conflict

*Synthesis of round 2 (plan/11-cli-deep.md, 04-editor-core-deep.md, 05-agents-terminal-hub-deep.md, 03-ui-stack-deep.md, 08-platforms-release-deep.md) against round 1 (00, 01–10). Planning only: nothing here is built, and nothing starts before the owner's go at G0. The owner questions are in simple Turkish in §10.*

## Summary (5 lines)

1. **One exit-code table, owned by 11 §4.4.** The other docs now point at it. Codes 9 (`no-window`), 10 (`protocol`) and 11 (`conflict`) keep 11's meanings. The hub's account limit and sign-in codes move to **12 `limit`** and **13 `auth`**. A review wait that times out is **124**, and there is no separate "pending" code. The UI doc's own numbering (4 = no UI) is gone.
2. **Budgets:** B4 and B5 split into **a/b/c** (CPU ≤ 2 ms; ≤ 10 ms presented at 120 Hz; ≤ one refresh + 2 ms at 60 Hz). **B19** is the CLI, the editor's diff and review budgets become **B20–B24**, and the hub's paging budgets become **B25–B29**. 09 is updated. B19, B22, B23 and B27 are new G2 gates.
3. **Seven round-1 decisions change:**
   - one web view per visible chat pane (max 6);
   - terminals in the hub's `faustian-term`;
   - one shared Rust `faustian-mcp`;
   - change sets and the review ledger in `faustiand`;
   - `pread` instead of mmap for huge files;
   - per-platform release lanes with three Mac pools;
   - a V2G guard release before any public v3 build.

   **Snap:** Preview stays on the tarball until P4, and there is no second snap name.
4. **One protocol source:** `schema/hub/` (envelope, per-area op files, events) plus `schema/chat-items.json`. It is generated into the hub, the CLI, `faustian-mcp`, the phone and the islands, and every op carries a `cli` block. The new ops are listed in §6, with name clashes settled: `changes.*` (not `review.*`), `ui.open`, `accounts.signin`, `mcp.clients.*`, `faustian-link`.
5. **The CLI is a first-class stream** with its own owner, gates and ~6.5 PM. The round-2 detail moves the plan: **~65 PM, ≈ 21–22 months with 3 engineers, or ≈ 17 months with 4.** We recommend a 4th engineer for the CLI and hub-client stream from P1. 259 round-2 tasks became **56 new draft items, and 28 existing items took tasks** (§9). There are 45 owner questions (§10).

---

## 1. Exit codes: one table, owned by 11

**Decision:** `plan/11-cli-deep.md` §4.4 is the only exit-code table for every `faustian` command, including `ui`, `changes`, `term`, `daemon`, `migrate`, `update` and `crash`. The hub's `ErrorCode` enum in `schema/hub/envelope.json` carries each code's CLI word (`x-cli-word`) and exit (`x-exit`), and the CLI's `exit.rs` is **generated** from it. So the hub, CLI and MCP cannot drift.

### The table (as now written in 11 §4.4)

| Code | `error.code` words | Meaning | Where the conflict was |
|---|---|---|---|
| 0 | — | done | — |
| 1 | `failed`, `not-available`, `gone`, `io`, `unknown-op`, `rate-limited`, `too-large`, `internal`, `stalled`, `bad-signature`, `no-space` | failed. Also "differences found" for `diff --exit-code` and `changes list --exit-code` (git's convention) | — |
| 2 | `usage` | wrong usage | 04 used 2 for an ambiguous hunk target → now 4 |
| 3 | `not-running`, `disconnected`, `draining` | hub not reachable, gone, or upgrading | — |
| 4 | `no-…` (chat, account, folder, job, run, device, container, machine, card, option, choice, file, item, hunk, term, pane, action), `ambiguous` | not found / several match | 03 used 5 for "not found" → now 4 |
| 5 | `not-allowed`, `needs-confirmation`, `refused`, `unauthenticated`, `needs-terminal-there`, `managed`, `fs-denied`, `ledger-newer`, `no-before-blob` | not allowed / not confirmed | 03 used 6 for "denied"; 04 used 6 for a read-only file → now 5 |
| 6 | `permission` | a permission card is waiting | — |
| 7 | `skipped` | job run skipped | 03 used 7 for timeout → now 124 |
| 8 | `offline` | other computer offline | 03 used 8 for protocol → now 10 |
| **9** | `no-window` | needs the app; also `ui …` with no app attached | 03 used **4**; 05 used 9 for `limit`; 04 used 9 for `conflict` |
| **10** | `protocol` | CLI and hub versions cannot talk | 05 used 10 for `auth`; 04 used 10 for `pending` |
| **11** | `conflict` | someone acted first; a file changed under a hunk; a run is in progress | 04 used 9 |
| **12** | `limit` | account usage limit or balance; `error.detail.resetsAt` | 05 used 9 |
| **13** | `auth` | the account must sign in again | 05 used 10 |
| 124 | `timeout` | timed out; `changes wait` reports `error.detail.pending` | 04's "pending = 10" and 03's 7 |
| 130 | `interrupted` | Ctrl+C during a wait | — |
| child's code | — | `daemon run -- cmd`, `term wait`, `account login` pass the child's code through; with `--json` the last document says `"source":"child"` | new rule |

**Also settled:**
- **JSON shape:** every document is `{"v":1,"type":…,"ok":…}` (11 §4.1). 03's `{"ok":true,"data":…}` and 05's `"v": 2` for new commands are replaced. Additive changes keep `v` at 1 (11 §4.2).
- **Words are kebab-case** (`no-window`, not `no_ui`). On the wire the hub keeps SCREAMING_SNAKE (`NO_WINDOW`, `LIMIT`, `AUTH`, `CONFLICT`, `PROTOCOL`, `MANAGED`), and the generated table maps them.
- **`faustian open` without the app:** exit 3 if no hub runs, 9 if the hub runs but no app is attached; `--launch` opens it (04 said 3, 11 said 9).

**Docs fixed in this round:**
- 03-deep §9 and §7.4;
- 04-deep summary, §0, §3.6, §3.8, §6, §7, Q5 and tasks ED-M1-39/41/42/44;
- 05-deep §3.2, §3.4, §8, §10 and tasks HUB-26/36;
- 11-deep §4.4 (rows 12 and 13 and the extra words);
- 08-deep already pointed at 11.

## 2. Command names (11 owns the tree)

The docs named the same commands differently. 11's noun–verb tree wins, and the other names stay as aliases where they do no harm.

| Area | Canonical (11) | Other names | Why |
|---|---|---|---|
| Agent code changes | `faustian changes list\|show\|diff\|watch\|accept\|reject\|ask\|wait\|record\|gc` | 04's `faustian review …`, `accept`, `reject`, `ask` | v2's `faustian reject` already rejects a **permission card**, and v2's `review.*` ops review **project items**. Top-level `accept` / `reject` stay card verbs. |
| Diff | `faustian diff` (top level, no hub needed) | — | 04 and 11 agree |
| Daemon | `faustian daemon start\|stop\|restart\|upgrade\|status\|logs\|run\|service install\|tick` | 05's `faustian hub …` (alias group); `hub autostart` → `daemon service install`; `hub doctor` → `doctor` | 11 §2 |
| Cards | `faustian perm list\|allow\|reject\|decide\|wait\|watch\|answer` | v2's `permissions`, `allow`, `reject`, `decide`; 05's `asks` → `perm watch`, `answer` → `perm answer` | |
| Accounts | `faustian account login` | 05's `account signin` (alias) | |
| Chats | `faustian chat …` incl. 05's `find`, `body`, `queue`, `sleep\|wake\|restart`, `handover` | v2 verbs (`chats`, `show`, `follow`, `send`, `stop`, `start`) as permanent aliases | 11 Q6 |
| Terminals | `faustian term ls\|open\|attach\|send\|resize\|kill\|wait` (05) | — | 11's feature table lacked it; added |
| MCP | `faustian mcp serve\|stdio\|status\|clients\|servers\|config`; argv0 `faustian-mcp` = `faustian mcp` | 05's `faustian-mcp stdio` | one binary (11 Q7) |
| App and UI | `faustian open`, `faustian ui status\|tree\|focus\|close\|layout\|run\|actions\|keymap\|theme\|screenshot\|wait`, `faustian preview open\|back\|reload\|screenshot\|close` | 03's `faustian ui preview …` and `ui open` (aliases); 11's `chat reveal` = `ui open chat` | |
| Introspection | `faustian schema [ops\|cli\|events\|items]`, `faustian call`, `faustian events` | 05's `faustian ops` → `schema ops` | |

## 3. Budget numbering

The CLI doc proposed B19, and the editor doc separately proposed B19–B23. **The CLI keeps B19, the editor's budgets become B20–B24, and the hub's H-B1…H-B5 become B25–B29.** B4 and B5 are split as 04-deep §5.1 asks. All of this is written into `plan/09-performance-budgets.md` §3. 04-deep was renumbered in place, and 11-deep and 05-deep note the change.

| # | Budget (R-mac) | Win / Linux | Gate or target |
|---|---|---|---|
| **B4a** | typing, input → GPU submit, p95 ≤ 2 ms CPU (drawn on input) | same | **G2 gate**; instruction-count check on every PR |
| **B4b** | typing, input → presented, p95 ≤ 10 ms **at 120 Hz**, max ≤ 25 ms | — (no 120 Hz panel) | **G2 gate** |
| **B4c** | typing at 60 Hz: p95 ≤ one refresh + 2 ms = 18.7 ms | p95 ≤ 18.7 ms | **G2 gate** |
| B5a/b/c | the same three in a 100k-line file | same | G2 gate |
| **B19** | CLI: binary ≤ 6 MB; `--version` ≤ 5 ms; `chat list --json` p95 ≤ 30 ms (R-win 50 ms); `mcp serve` + relays ≤ 25 MB for 5 chats | as stated | **G2 gate** (size, `chat list`); the rest are targets |
| B20 | keystroke hunk bookkeeping ≤ 0.05 ms; gutter ≤ 50 ms later | same | target |
| B21 | full diff, 100k lines, 1,000 hunks ≤ 100 ms | same | target |
| **B22** | review-all, 500 files / 10,000 hunks: first frame ≤ 200 ms, 0 dropped frames at 120 Hz, ≤ 150 MB | 0 dropped at 60 Hz | **G2 gate** |
| **B23** | ACP edit event → hunk visible ≤ 100 ms | same | **G2 gate** |
| B24 | `changes list --json` 10k hunks ≤ 150 ms; `diff --stat` 10k files ≤ 300 ms | same | target |
| B25 | 1,800-item chat: first `chat.subscribe` result ≤ 64 KB compressed | same | target |
| B26 | same: hub CPU ≤ 20 ms | same | target |
| **B27** | same: **phone first frame ≤ 1.0 s on LAN, ≤ 2.0 s through a tunnel** (today 15–20 s) | same | **G2 gate** (recommended; owner question 44) |
| B28 | streaming: bytes per subscriber ≤ 2 × the text rate | same | target |
| B29 | hub event-loop block ≤ 20 ms | same | target |

**Why B4 changes:** drawing immediately on input with CPU time `c` gives p95 ≈ c + 7.9 ms at 120 Hz and ≈ c + 15.8 ms at 60 Hz (04-deep §5.1). The old "p95 ≤ 10 ms" can therefore hold only at 120 Hz with c ≤ 2 ms. The old Win/Linux value (≤ 16 ms at 60 Hz) and the stretch value (≤ 6 ms) were below the physical floor, so they are replaced.

## 4. Round-1 decisions that change (the master plans now say this)

| # | Change | From | What it replaces | Where it lands |
|---|---|---|---|---|
| R2-1 | **One web view per visible chat pane, at most 6 live** (warm ≤ 2, the rest frozen snapshots), each a top-level document with no nested frames; island budget 195 MB inside B14 | 03-deep §4.8 (measured: 6th chat ≈ 28 MB in its own view against ≈ 15 MB as an iframe) | "One shared web view for all chats" (00 §2, §4, S3; 09 R2) | S3 measures the per-pane model on 3 OSes; G0 needs ≤ 35 MB per real chat island on R-mac, or the native chat log as the fallback. This also fixes v2's copy/paste. |
| R2-2 | **Terminals move into the hub's `faustian-term`** (a Rust sidecar run by `faustiand`). The app only draws them. CLI `faustian term …`; phone and peers read-only in P3; terminals survive an app crash and a hub upgrade | 05-deep D1 | "Terminals stay in the app in v3.0" (05 r1 §2.4; 00 Q39 "no terminals on the phone in 3.0") | P1 item "faustian-term: terminaller hub'da…"; P0 S6 proves a PTY survives its owner's restart |
| R2-3 | **One shared Rust `faustian-mcp`** (`faustian mcp serve`) for every chat, reached by MCP-over-ACP, Streamable HTTP on loopback, or a thin `stdio` relay; it is the same binary as the CLI | 05-deep D2, 11 §5.1 | "One tiny helper per chat" (00 §2 diagram) | S5 spike; P1 item "Ortak faustian-mcp (Rust) ve tek ikili" |
| R2-4 | **Agent change sets and the review ledger live in `faustiand`**: an append-only, versioned ledger whose only writer is the hub. Buffers replay the ledger plus the disk delta (one code path for the app, the headless CLI and restart). Ledger v1 and the `changes.*` ops land in **P1** | 04-deep §3–4, 11 §9, 11 Q1 | "Change sets persisted in M2" (00 P5 bullet); review only inside the app | P1 item "İnceleme defteri v1…"; P2 CLI `faustian changes …` |
| R2-5 | **`pread` with a block cache, not mmap, for files over 50 MB** (same speed; no 1 GB of resident pages, no SIGBUS on truncation, no Windows log-rotation lock) | 04-deep §5.2 (prototype numbers) | "mmap read-only viewer" (09 B11; 00 P5 "mmap for huge files") | S4-c spike; P2 "Büyük dosya görüntüleyici (pread)" |
| R2-6 | **Per-platform release lanes.** Each target is published to the feed on its own (Preview: when its smoke test is green). macOS builds on **three pools at once** (hosted arm64, hosted Intel until 2027, one self-hosted Mac), and the first to finish uploads; sign and notarize on Linux with `rcodesign` as the fallback. **Resumable chunked updater with progress and per-file deltas**; two-level update keys | 08-deep §3 (D3–D6) | One release job that waits for every runner; "no deltas in 3.0" | S8 spike (REL-0.1/0.2/0.7), P0 updater spike, P1 pipeline, swap and delta items; owner questions 37–40 |
| R2-7 | **V2G, the v2 guard release** (v2 work, not gated by G0): never cross a major, honour `owner.json`, export hook, job ownership, wider account roots, **progress and resume in v2's own updater**. It must be live before the first public v3 build, and we plan it for G1 | 08-deep §2.9 (V2G-1…5) | "Guard release, P1 deliverable 9" (no updater fix, no job ownership) | Item "v2 koruma sürümü V2G" moved under P0; G1 still waits for it |

**Smaller round-2 decisions the master plans also take in:**
- **The hub owns a transcript store with paging from day one** (05-deep D3). A client gets the last 50 items in light form and then only deltas. This fixes the phone's 15–20 s open of a big chat (B25–B29).
- **Upgrade in place** means drain → sleep → journal → hand over. Agent processes do not survive a hub restart in v3.0; terminals do (05-deep D7).
- **The migration is additive-only until P5.** v3 changes files that v2 also reads only by adding to them, and v3-only data goes into new files. **Account folders are referenced, never copied**, because the Claude keychain item name is a hash of the folder path (08-deep D1, D2).
- **MSIX flag semantics corrected:** `ENABLE_PROCESS_TREE` lets children run outside the package (08-deep D8).
- **Linux on Wayland** runs XWayland while islands are open in v3.0. A WPE-to-texture probe in S1 decides the native path (03-deep §5.4).

## 5. Snap or tarball for Preview

**Recommendation: tarball only until P4, with no `faustian-preview` snap.** 08-deep wins over 11-deep's CLI-1.22.

- **PATH is covered without a snap:**
  - `install.sh` links `~/.local/bin/faustian-preview` (P1);
  - the deb puts `faustian-preview` in `/usr/bin` (P3);
  - `faustian-server` has its own tarball, deb and container (11 §14).
- **The snap stands our updater down** (`$SNAP`). Preview's fast cadence, per-platform publish and deltas (R2-6) would not reach snap users, who would get only the Snap Store's whole-snap refreshes.
- **A second classic snap name** needs registration and a classic-confinement review by the Snap Store ([snapcraft: classic confinement](https://snapcraft.io/docs/classic-confinement)). That is time and risk for a beta audience the tarball already serves.
- **Risk control for P4:**
  - the `snap` CI job builds the classic snap from the tarball and installs it with `--dangerous` on every Preview tag from P3, so packaging bugs show up before cutover;
  - at P4 v3 takes over v2's existing `faustian` snap name and its users (00 P4).
- **Changed:**
  - 11-deep §14 (snap row → P4);
  - CLI-1.22's title;
  - 08-deep Q6 (marked);
  - item "Deneme S8" (snap built in CI only);
  - "Test T-2.7" (note);
  - master plan Q28.

## 6. Protocol: one schema source for hub, CLI and MCP

**Decision:** one source, in the repo, with code generated from it. Hand-written copies are not allowed.

```
schema/
  hub/envelope.json      Hello, Welcome, Call, Result, Event, Ack, Bye, Chunk, ErrorCode (+ x-cli-word, x-exit)
  hub/ops/<area>.json    one file per area; every op: name, grant, agents, agentsIf, tool (MCP name),
                         cli (command path | {"none": reason} | {"local": true}), args, data, events, errors, since, feature
  hub/events.json        chat.delta, chat.list, ask, askDone, term.output, term.exit, changes.updated, update.progress, …
  chat-items.json        item kinds, light/full forms, items-ui version
  cli-output.v1.json     generated from the CLI's Rust output types (schemars), checked in
  review-ledger.json     ledger records (04-deep §4)
  island-bridge.json     app ↔ island messages (03-deep §4; not a hub protocol, same generator)
  update-feed.v1.json    the signed feed (08-deep §3.8)
```

- **Generation (`cargo xtask schema`)** produces:
  - `faustian-proto` (Rust: app, CLI, `faustian-mcp`, `faustian-term`);
  - the hub's JS validators;
  - the phone's TypeScript;
  - the islands' `.d.ts`;
  - the MCP tool list (from `tool`);
  - the CLI's generated commands (from `cli`);
  - `exit.rs` (from `ErrorCode`);
  - `docs/protocol.md`.
- **CI checks:**
  - `xtask schema --check` (no drift);
  - `ops_coverage` (every op has a `cli` block, 11 §1);
  - `schema-compat` (no op or field removed or retyped while `v` / `protocol` stays; ops are removed only after 2 minor releases deprecated, and never ops a phone or v2 peer sends);
  - the JS/Rust/TS golden decode test (T-1.3);
  - during P1, a diff of `link/ops.js` against the JSON.
- **Versioning:** `protocol` = 4 and rises only when an existing message changes meaning; `features` gate optional areas; CLI output `v` = 1.
- **Naming settled here:**
  - **`changes.*`** for agent change sets: `changes.list`, `changes.get`, `changes.diff`, `changes.watch`, `changes.decide`, `changes.lease`, `changes.release`, `changes.observe`, `changes.record.begin`, `changes.record.end`. 04-deep called them `review.*`, but v2's `review.start` and `review.submit` already exist for project items.
  - Grants **`changes`** (read; agents have it) and **`changesDecide`** (agents do not, by default).
  - **`ui.open`** replaces 04's `editor.open` and 11's `chat.reveal`.
  - **`accounts.signin`** (returns a `faustian-term` terminal) replaces 11's `account.loginCommand`.
  - **`usage.get`** and **`usage.history`** replace 11's `usage.query`.
  - **`agent.sessions`** replaces 11's `chats.history`.
  - **`mcp.clients.*`** replaces 11's `mcpClients.*`.
  - **`hub.config.*`** folds into `settings.*` as `hub.*` keys.
  - **`docker.execCommand`** is dropped; `docker shell` = `term.open{purpose:"docker"}`.
  - The **`ask` / `askDone`** events carry permission cards and questions, and the CLI's `permission.opened` / `.closed` are filter aliases.
  - **Crates:** `faustian-link` is the one client library (05's `faustian-hub-client`).
  - **Sequence numbers:** `seq` is per subscription with a hub `epoch` (05 §3.7); the CLI prints that `seq` and resumes with `--since EPOCH:SEQ`.
- **Local commands** (`diff`, `migrate *`, `version`, `completion`, and `update check` when no hub runs) are rows with `cli.local: true`, so the coverage test still sees them.

### New ops asked for by the round-2 docs

| Area | New ops (grant) | Asked by | CLI |
|---|---|---|---|
| Hub | `hub.ops` (read), `hub.upgrade`, `hub.stop`, `hub.restart`, `hub.logs`, `hub.metrics` (hub); `hub.status` widened; `events.subscribe` (read) | 05 §3.5, 11 §7.3 | `daemon …`, `schema ops`, `events` |
| Chats | `chats.subscribe`, `chat.subscribe`, `chat.unsubscribe`, `chat.page`, `chat.body`, `chat.find` (read); `chat.queue.list/remove/steer`, `chat.upload` (message); `chat.sleep/wake/restart`, `chat.close`, `chat.rename` (control); `chat.handover` (start); `chat.export`, `chat.link` (read/control); `agent.sessions` (read); `permissions.list` (read); `ask.answer` (permissions) | 05, 11 | `chat …`, `perm …` |
| Accounts and agents | `accounts.signin` (control); `account.add/remove/update/logout` (control); `usage.get`, `usage.history` (read); `agents.tools`, `agents.install`, `agents.doctor` | 05, 11 | `account …`, `usage`, `agent …` |
| Terminals | `term.open`, `term.list`, `term.attach`, `term.input`, `term.resize`, `term.signal`, `term.close`, `term.wait` (terminal; read-only attach: read) | 05 §6 | `term …` |
| MCP | `mcp.status` (read); `mcp.clients.list/add/change/remove` (hub); `mcp.servers.list/set` (control) | 05 §5, 11 | `mcp …` |
| Phones | `phone.pair`, `phone.list`, `phone.revoke`, `phone.rename`, `phone.access`, `phone.addresses`, `phone.config` | 05, 11 §11 | `phone …` |
| Settings | `settings.list/get/set/unset/schema/import/export` | 11 | `settings …` |
| Change sets | `changes.*` (above), `editor.apply` (`edit`), `editor.claim/release` (ui role) | 04 §4.4 | `changes …`, `diff` |
| UI | `ui.status`, `ui.actions`, `ui.wait` (read); `ui.tree` (`ui.read`); `ui.open`, `ui.focus`, `ui.close`, `ui.layout`, `ui.run`, `ui.keymap`, `ui.preview.open/back/reload` (`ui`); `ui.screenshot`, `ui.preview.shot` (`ui.screen`) | 03 §9 | `open`, `ui …`, `preview …` |
| Migration, updates, crashes | `migrate.plan/import/status/adopt/rollback` (local + hub); `jobs.move`; `update.status/check/apply/pause/resume/cancel/channel` (+ `update.progress` events); `crash.list/show/send/delete` | 08 §4.4 | `migrate …`, `job move`, `update …`, `crash …` |
| Browser | the existing `browser.*` ops get a terminal grant `browser` with `--chat` | 11 Q8 | `browser …` |
| v2 side | `v2.export` (in the V2G release) | 08 §2.9 | — |

New grants: `ui`, `ui.read`, `ui.screen` (03); `terminal`, `hub` (05); `edit`, `changes`, `changesDecide` (04, renamed); `browser` for terminal callers (11). New `ErrorCode`s: `NO_WINDOW`, `PROTOCOL`, `CONFLICT`, `LIMIT`, `AUTH`, `MANAGED` and `DRAINING`, each with its CLI word and exit (§1).

## 7. The CLI as a first-class stream

The owner asked us to put great weight on the CLI ("cliye çok önem ver"). In the master plans and the project, the CLI is now its own stream, beside D (design) and the phases:

- **Rules (11 §1):**
  - every op has a CLI form or a written reason, checked in CI;
  - the CLI never does the hub's work;
  - a new op lands in one PR with its schema row, the hub handler, the CLI command, a golden test and a parity row;
  - a window is needed only for `open`, `preview`, `ui`, `driver` and `bench`.
- **Owner:** one named engineer, the 4th if the owner agrees (owner question 44). They also own `faustian-link` and `faustian-mcp`.
- **By phase:**
  - **P0:** the Rust client spike, the v2 golden corpus, the Windows pipe and the cookie, and the schema export (with the hub).
  - **P1:** every v2 command, headless `faustiand` (`daemon run --ephemeral`), service install, `term`/`mcp`/`call`/`events`, accounts, settings, updates, completions, the PATH install, the v2 contract suite and the headless E2E lane on three OSes.
  - **P2:** `changes`, `diff`, projects, devices, Docker, browser, preview, phone pairing by QR, the driver, B19 and `faustian-server` with a container.
  - **P3:** Homebrew, winget and apt, Turkish messages and schema-compat in the release lane.
  - **P4:** the `faustian` name takeover.
- **Gates now include CLI rows:**
  - G0: the Rust CLI talks to the SEA hub on 3 OSes;
  - G1: the v2 CLI suites pass against the Rust binary, the headless lane is green and `ops_coverage` is green;
  - G2: every P2 feature works headless from the CLI, and B19 holds;
  - G3: package-manager installs work, plus schema-compat;
  - G4: the name takeover is tested.
- **Effort:** the CLI task tables come to ~28 person-weeks (11-deep), so about **6.5 PM** with integration. Round 1 had priced the CLI as part of one small P1 item.

## 8. Effort and timeline

The round-2 task tables alone add up to ~186 person-weeks (≈ 43 PM) for these five areas. That is before integration, the phone app, the jobs, Docker and devices screens, the agent browser, Store work and parity testing. Two comparisons show the plan moved:
- the **P0 tables come to ~38 person-weeks (≈ 9 PM)** against round 1's 6 PM for the whole of P0;
- the **P1 tables come to ~85 person-weeks (≈ 20 PM)** against 18 PM for all of P1.

| Phase | Round 1 | Round 2 | Why |
|---|---|---|---|
| P0 | 2.5–3 months, ~6 PM | **3–3.5 months, ~9 PM** | S1–S3 detailed into 23 UI tasks; S4 into 14; CLI, hub and release spikes added. The WPE probe and the delta spike do not block G0 and may slip to early P1 |
| D | 6–8 weeks, ~2 PM | same | — |
| P1 | ~6 months, ~18 PM | **~7.5 months, ~22 PM** | CLI stream (~4 PM in P1), paging and transcript store, `faustian-term`, shared MCP, ledger v1, migration spec, release pipeline |
| P2 | ~5 months, ~16 PM | **~5.5 months, ~17.5 PM** | CLI P2 commands and `faustian-server` |
| P3 | ~3.5 months, ~10 PM | ~3.5 months, ~10.5 PM | CLI distribution |
| P4 | ~1.5 months, ~3.5 PM | same | — |
| **To 3.0** | ≈ 18–20 months (3 eng.), ~60 PM | **≈ 21–22 months with 3 engineers; ≈ 17 months with 4; ~65 PM (range 50–80)** | |

The fastest honest lever is still scope (00 C9). Each of these would save time if the owner accepts it:
- defer the WPE probe;
- ship deltas after GA (owner question 38);
- leave Homebrew and winget for after 3.0;
- keep the native composer out.

## 9. How the 259 tasks went into the project

Faustian's work-item code has **no cap on items per project** (`extension/workitems/service.js`). An agent's create call is limited only by soft limits that ask the user: **50 items per call and 200 per chat** (`MAX_PER_CALL`, `MAX_PER_CHAT`). The Projeler screen shows at most 30 acceptance criteria and 50 `blockedBy` entries per item (`shell/areas/projeler.js`). The project now has 132 items (76 before plus 56 new); no item has more than 30 criteria, and no gate has more than 50 blockers.

- **Epics:** each new item is a draft of about 1–3 person-weeks. Its body lists the round-2 subtasks (id, Turkish title, size, phase, dependencies), and its `## Acceptance` checklist holds each subtask's acceptance criteria, copied from the doc's table. Most of those criteria are in English, as the docs wrote them.
- **Labels:** each item's `flags` carry its phase (`p0`…`p5`) and stream (`cli`, `hub`, `editor`, `ui`, `release`, `test`).
- **Dependencies:** `blockedBy` holds dependencies within the same phase, taken from the task tables. Cross-phase order comes from the gates: each new item blocks its phase's gate, and CLI-stream items wait for the previous gate.
- **Status:** every item is `draft: true` and `todo`; nothing starts.

**New items (56):**

| Item | Title | Phase | Size | Round-2 tasks |
|---|---|---|---|---|
| `gwwwkc` | CLI · `faustian` komutu: her özellik komut satırından (birinci sınıf akış) | stream | L | — (stream item) |
| `nf7db4` | CLI denemeleri: Rust istemci, v2 altın derlemi, Windows borusu ve yerel kimlik çerezi | P0 | S | CLI-0.1, CLI-0.3, CLI-0.4, CLI-0.5 |
| `egt6g1` | CLI çekirdeği: komut ağacı, çıktı katmanı, çıkış kodları ve altın test düzeneği | P1 | M | CLI-1.2, CLI-1.3, CLI-1.19 |
| `b5s5ej` | CLI v2 eşliği I: okuma, follow, gönderme/bekleme ve sohbet seçenekleri | P1 | L | CLI-1.4, CLI-1.5, CLI-1.6, CLI-1.8, HUB-35 |
| `zzn1p8` | CLI v2 eşliği II: izin kartları, işler ve bilgisayarlar (-m, ssh://) | P1 | M | CLI-1.7, CLI-1.9, CLI-1.10 |
| `460n92` | CLI daemon ve hub komutları: başsız kip, servis kurulumu, term/mcp/call/events | P1 | M | CLI-1.11, HUB-36 |
| `gw19d6` | CLI yönetim komutları: hesaplar ve kullanım, ayarlar, güncelleme, doctor/whoami/schema | P1 | L | CLI-1.12, CLI-1.16, CLI-1.17, CLI-1.18 |
| `3j15ct` | CLI uygulamayı açma, kabuk tamamlama, man sayfaları ve PATH kurulumu | P1 | M | CLI-1.14, CLI-1.15, CLI-1.22 |
| `ap8j9e` | CLI güvencesi: v2 sözleşme takımı, başsız işlevsel hat, yerel soket sertleştirme | P1 | M | CLI-1.20, CLI-1.21, CLI-1.23 |
| `e5c8ag` | faustian changes: ajan değişikliklerini CLI'den listele, kabul et, reddet, sor, bekle | P2 | L | CLI-2.1, ED-M1-41, ED-M1-42, ED-M1-44 |
| `hsshy9` | faustian diff, open --wait, proje maddesi komutları ve editör CLI sözleşme testleri | P2 | L | ED-M1-40, ED-M1-43, ED-M1-45, CLI-2.2 |
| `rc0bns` | CLI cihaz, Docker, ajan tarayıcısı ve önizleme komutları | P2 | M | CLI-2.3, CLI-2.4, CLI-2.5 |
| `t76b31` | CLI telefon eşleme (QR), sürücü, ajan rehberi ve B19 bütçesi | P2 | M | CLI-2.6, CLI-2.7, CLI-2.8, CLI-2.9 |
| `5xfp0y` | faustian-server paketi, imzalı kurulum betikleri ve konteyner imajı | P2 | M | REL-1.13, CLI-2.10 |
| `5h9ca0` | CLI dağıtımı ve olgunluk: Homebrew, winget, Türkçe mesajlar, şema uyumluluk kontrolü | P3 | S | CLI-3.1, CLI-3.2, CLI-3.4, CLI-3.5 |
| `vs799w` | Deneme: sohbet sayfalama prototipi ve tek protokol şeması hattı | P0 | M | HUB-04, HUB-06, CLI-0.2 |
| `vbcdsh` | Protokol crate'leri ve faustiand yaşam döngüsü: faustian-proto, faustian-link, tek kopya | P1 | L | HUB-10, HUB-11, HUB-12, CLI-1.1 |
| `zzweap` | faustiand tel katmanı ve gözlem: çerçeveler, şeritler, parçalama, hub doctor | P1 | M | HUB-13, HUB-39 |
| `srhsf7` | Transkript deposu ve sayfalama: chat.subscribe/page/body/find, deltalar, devam | P1 | L | HUB-16, HUB-17, HUB-18, HUB-19 |
| `vax89e` | Sayfalama istemcilerde: telefon, sohbet adası, eski telefon yolu, geri basınç | P1 | L | HUB-20, HUB-21, HUB-22, HUB-37, HUB-40 |
| `ptvskp` | Oturum durum makinesi, izin kartları v3, kalıcı kuyruk ve limit/bakiye | P1 | L | HUB-23, HUB-24, HUB-25, HUB-26 |
| `nn6yff` | Hesap devri, çökme kurtarma ve yerinde güncelleme | P1 | M | HUB-27, HUB-28, HUB-29 |
| `mnn733` | Deneme S4-b: seçmeli geri alma, apply_at, defter yeniden oynatma ve fuzz | P0 | L | ED-S4-05, ED-S4-06, ED-S4-10, ED-S4-12 |
| `8s4v35` | Deneme S4-c: tree-sitter, 1 GB görüntüleyici (pread), yazma gecikmesi sondası ve S4 raporu | P0 | L | ED-S4-08, ED-S4-09, ED-S4-11, ED-S4-13, ED-S4-14 |
| `kzejng` | İnceleme defteri v1 (hub yazar) ve changes.* işlemleri şemada | P1 | M | ED-M1-29, ED-M1-39 |
| `bs7gmf` | Tampon dayanıklılığı: geçmiş sıkıştırma, kodlama, atomik kayıt, kurtarma, IME | P2 | L | ED-M1-05, ED-M1-06, ED-M1-07, ED-M1-08, ED-M1-09 |
| `43wc51` | Seçimler ve çoklu imleç komutları | P2 | M | ED-M1-10, ED-M1-11, ED-M1-12 |
| `xk8jwj` | Sözdizimi: dil kaydı, SyntaxMap, vurgulama ve yapı servisleri | P2 | L | ED-M1-15, ED-M1-16, ED-M1-17, ED-M1-19 |
| `dcsbn3` | Paketli 20 dilin gramerleri ve lisans manifesti | P2 | M | ED-M1-18, ED-M1-20 |
| `3j3yhc` | Büyük dosya görüntüleyici (pread) ve boyut kademeleri | P2 | M | ED-M1-21, ED-M1-22, ED-M1-23 |
| `kyppq9` | Dosya izleyici ve DiskSync: diskten yeniden yükleme, çakışma | P2 | M | ED-M1-24, ED-M1-25 |
| `wvqdbr` | kod_diff: belirlenimli diff, artımlı diff ve git tabanları | P2 | M | ED-M1-26, ED-M1-27, ED-M1-28 |
| `z8sqwq` | Hub tarafı inceleme: blob deposu, ACP gözlem kaydı, yol talebi ve kiralama | P2 | L | ED-M1-30, ED-M1-31, ED-M1-35 |
| `avj5r5` | Yeniden oynatma, ReviewStore, atıf ve red bildirimi | P2 | L | ED-M1-32, ED-M1-33, ED-M1-34, ED-M1-36 |
| `p7tnh0` | Yan yana diff, ajan işaretleri ve satır içi çakışma bloğu | P2 | M | ED-M1-51, ED-M1-52, ED-M1-53 |
| `epykpd` | Görüntü haritası ve editör görünümü (GPUI) | P2 | L | ED-M1-46, ED-M1-47, ED-M1-48 |
| `p82967` | Editör ölçüm senaryoları ve PR komut sayımı (B4a–B4c, B20–B24) | P2 | S | ED-M1-55, ED-M1-56 |
| `k848at` | LSP özellikleri I: tanılar, hover, tanıma git, başvurular, tamamlama | P3 | L | ED-M1-63, ED-M1-64, ED-M1-65 |
| `8h49b6` | LSP özellikleri II: yeniden adlandırma, ipuçları, faustian check, gerçek sunucu testleri | P3 | L | ED-M1-66, ED-M1-67, ED-M1-68, ED-M1-69 |
| `p62aa8` | Deneme S1-b: odak devri, IME ve pano matrisi, dondurma, Wayland için WPE ve S1 raporu | P0 | L | UI-S1.5, UI-S1.7, UI-S1.8, UI-S1.9, UI-S1.11 |
| `v57vpn` | Belirteç hattı, zorunlu a11y/test_id'li bileşenler, tema ve i18n | P1 | M | UI-1.1, UI-1.2, UI-1.3, UI-1.29 |
| `9k7wqw` | Ray (Filo) ve tuval: Izgara/Yığın/Odak, 6 bölme kuralı | P1 | M | UI-1.7, UI-1.8 |
| `00fyzh` | Eylem kaydı, VS Code tabanlı kısayol motoru ve keymap.json | P1 | L | UI-1.9, UI-1.10, UI-1.11 |
| `gymy0f` | Komut paleti ve bildirim/onay/seçici bileşenleri | P1 | M | UI-1.12, UI-1.13 |
| `3d71k6` | Ada yöneticisi (canlı/ılık/donuk, bütçe) ve köprü v1 şeması | P1 | M | UI-1.14, UI-1.16, UI-1.31 |
| `3n1by1` | Ada çökme kurtarma ve dondurma hizmeti | P1 | M | UI-1.15, UI-1.20 |
| `n0da5z` | Bekleyenler (⌘I), kullanıcı önizleme bölmesi ve FrameSurface | P1 | M | UI-1.21, UI-1.22, UI-1.23 |
| `p6ps4v` | UiControl, hub'da ui.* işlemleri ve faustian ui komutları | P1 | M | UI-1.24, UI-1.25 |
| `vzc23z` | Erişilebilirlik iskeleti: AccessKit ağacı ve canlı bölgeler | P1 | S | UI-1.28 |
| `wbs1te` | Deneme: sürdürülebilir güncelleyici, dosya başına delta ve çökme yakalama | P0 | M | REL-0.4, REL-0.5, REL-0.6 |
| `gehhva` | Üretim sürüm hattı: hedef başına yayın, üç Mac havuzu, imzalama ve noter | P1 | L | REL-1.1, REL-1.2, REL-1.3 |
| `3r3s9w` | Hazırla-değiştir kurulumu ve delta güncellemeleri | P1 | M | REL-1.7, REL-1.8 |
| `xq2je7` | Çökme raporlama (onaylı, temizlenmiş) ve sembol yükleme | P1 | S | REL-1.9, REL-1.10 |
| `z3gr7n` | Preview paketleri ve sürüm duman testleri: Linux tar, MSIX, altı hedef | P1 | M | REL-1.11, REL-1.12, REL-1.14 |
| `nxx60h` | Taşıma: VS Code durumu ve ayarları, Store ayarları, gizli değerler | P1 | M | MIG-1.4, MIG-1.5, MIG-1.6 |
| `f49pby` | Taşıma güvencesi: iş taşıma, ek-yalnız kural denetimi, migrate komutları, devir provası iskeleti | P1 | L | MIG-1.7, MIG-1.8, MIG-1.9, MIG-1.10 |

**Existing items that took tasks (merged):**

| Item | Title (after the edit) | Round-2 tasks |
|---|---|---|
| `nbhdjh` | Deneme S5: uygulama paketinde Node hub ve Rust faustian-mcp | HUB-01, HUB-02, HUB-05 |
| `cdm56e` | Deneme S6: faustian-term ile PTY ve giriş kartı | HUB-03 |
| `b353bx` | faustiand: oturumlar hub'a taşınır, UI protokolü v4 | HUB-14, HUB-15, HUB-30 |
| `g19yb1` | Ortak faustian-mcp (Rust) ve tek ikili: `faustian mcp` | HUB-31, HUB-32, CLI-1.13 |
| `b02v7z` | faustian-term: terminaller hub'da, giriş kartı ve terminal paneli | HUB-33, HUB-34, UI-1.32 |
| `j66e58` | Test T-1.3: v2 hub ve oturum testleri faustiand'a; şema altın testi | HUB-38 |
| `nyy0ch` | Deneme S4: editör çekirdeği (rope, çapalar, çoklu imleç) | ED-S4-01, ED-S4-02, ED-S4-03, ED-S4-04, ED-S4-07 |
| `3j7e6v` | Editör çekirdeği M1: tampon API'si, kullanıcı geri alma ve seçmeli geri alma | ED-M1-01, ED-M1-02, ED-M1-03, ED-M1-04 |
| `kf6mbg` | Ajan incelemesi: parça parça kabul · ret · sor | ED-M1-13, ED-M1-14, ED-M1-49, ED-M1-50 |
| `npw0wm` | Dosya ağacı, dosya bulucu ve proje araması | ED-M1-37, ED-M1-38, ED-M1-54 |
| `tk0f9a` | Test T-2.3: tampon için özellik testleri ve fuzzing | ED-M1-57, ED-M1-58 |
| `kr8nm0` | LSP istemcisi ve dil sunucusu kaydı | ED-M1-59, ED-M1-60, ED-M1-61, ED-M1-62 |
| `63sd4d` | Deneme S1: GPUI penceresinde web görünümü adası | UI-S1.1, UI-S1.2, UI-S1.3, UI-S1.4, UI-S1.6 |
| `yf99c9` | Test T-0.1: sürücü (driver) denemesi | UI-S1.10 |
| `zna5th` | Deneme S2: GPUI ile ekran okuyucu | UI-S2.1, UI-S2.2, UI-S2.3, UI-S2.4, UI-S2.5, UI-S2.6 |
| `psd1cs` | Deneme S3: bugünkü kabuk ve altı sohbet, bölme başına ayrı web görünümünde | UI-S3.1, UI-S3.2, UI-S3.3, UI-S3.4, UI-S3.5, UI-S3.6 |
| `pwfs1v` | Pencere, üst çubuk, komut çubuğu, ayarlar, tuşlar | UI-1.4, UI-1.5, UI-1.6, UI-1.30 |
| `wzrxzy` | Bugünkü kabuk ve sohbetler web adasında | UI-1.17, UI-1.18, UI-1.19 |
| `amv2br` | Test T-1.4: E2E Harness, sahneler ve ilk işlevsel senaryolar | UI-1.26, UI-1.27 |
| `y92dkr` | Deneme S8: imzalı yayın hattı | REL-0.1, REL-0.2, REL-0.7 |
| `2n1p85` | Deneme S9: MSIX breakaway | REL-0.3, REL-0.8 |
| `xbk5ff` | v2 koruma sürümü V2G (ilk açık v3 derlemesinden önce yayında) | V2G-1, V2G-2, V2G-3, V2G-4, V2G-5, MIG-0.1 |
| `057pss` | Faustian Preview kimliği ve içe aktarıcı | MIG-1.1, MIG-1.2, MIG-1.3 |
| `6z0rqg` | Güncelleyici: imzalı akış, kanallar, sürdürülebilir indirme ve ilerleme | REL-1.4, REL-1.5, REL-1.6 |
| `4htd99` | deb deposu, Store başvurusu ve v2 yuvaları listesi | CLI-3.3 |
| `11vxf7` | İçe aktarma sihirbazı ve kapsam raporu | CLI-3.6 |
| `tcyt4n` | v2 kimliklerini devral | CLI-4.1 |
| `638v8a` | Hub'ı modül modül Rust'a taşı | CLI-5.1 |

## 10. Sahibin kararları (sade Türkçe)

Tur 2'den kalan bütün açık sorular aşağıda tek bir listede. Her sorunun yanında önerdiğimiz yanıt var. ★ işaretli soruların G0'dan önce yanıtlanması gerekiyor. Önerilen yanıtı kabul etmek için "kabul" demeniz yeterli. Bu belgede verilen kararlar da (çıkış kodları, adlar, bütçe numaraları, snap) önerilen yanıtlar olarak bu listede yer alıyor.

**CLI (`faustian` komutu)**
1. ★ **Ajanların kod değişiklikleri (inceleme defteri) uygulamada değil, hub'da (`faustiand`) tutulsun mu?** → **Evet.** Böylece inceleme ve kabul uygulama kapalıyken de yapılabilir: CLI'den, telefondan ya da sunucudan. Hub'da tutulmazsa pencere olmadan inceleme yapılamaz. (11 S1, 04)
2. **Pencere olmadan çalışan sürüm (`faustian-server`) ne zaman herkese açılsın?** → **Tarball ve konteyner P2'de, Homebrew, apt ve winget P3'te.** (11 S2)
3. **Terminalden gelen ve kimsenin onaylayamadığı komutlar için ek bir onay ayarı (`faustian.cli.confirmControl`) olsun mu?** → **Evet. Varsayılanı "hiç sorma" olsun (v2 gibi); ortak makineler için belgelerde "her zaman sor" önerilsin.** (11 S3)
4. **CI için `--on-permission reject` olsun mu? Bilerek "hepsine izin ver" seçeneği olmasın mı?** → **Evet**, "hepsine izin ver" seçeneği olmasın. (11 S4)
5. **Başka bir bilgisayardaki Faustian'a doğrudan bağlanmanın tek yolu SSH mi olsun (CLI için yeni bir ağ kapısı açılmasın)?** → **Evet.** Eşleştirilmiş bilgisayarlarda `-m` bugünkü gibi çalışmaya devam eder. (11 S5)
6. **Komutlar isim–fiil düzeninde olsun mu (`faustian chat send`), v2'deki komutlar da kalıcı takma ad olarak kalsın mı?** → **Evet.** (11 S6)
7. **CLI ile MCP yardımcısı aynı program olsun mu (`faustian mcp` / `faustian-mcp`)?** → **Evet.** Bir derleme, bir imza ve disk alanı kazanılır. (11 S7)
8. **Terminalden bir ajanın tarayıcı sayfası sürülebilsin mi (`browser … --chat`)?** → **Evet**, demo ve testler için. Kartta "terminalden sürülüyor" yazar. (11 S8)
9. **CLI mesajları P3'ten itibaren Türkçe de olsun mu?** → **Evet.** JSON, hata kodları ve çıkış kodları çevrilmez. (11 S9)
10. **Kullanıcılar kendi CI senaryolarını yazabilsin diye sahte ajan dağıtılan sürümde de olsun mu?** → **3.0'da hayır**, yalnız test derlemelerinde olsun. (11 S10)
11. **Bütün komutlar için tek çıkış kodu tablosu (11 §4.4) kabul mü?** → **Evet**: 9 pencere yok, 10 sürüm uyuşmazlığı, 11 çakışma, 12 hesap limiti, 13 yeniden giriş gerekli, 124 zaman aşımı. (bu belge §1)
12. **Ajan değişikliklerinin komutları `faustian changes …` adıyla mı olsun?** v2'deki `faustian reject` komutu izin kartını reddediyor; o yüzden en üst düzeyde `accept` ve `reject` kullanılmaz. → **Evet.** (bu belge §2)

**Editör ve inceleme**
13. ★ **Yazma bütçesi (B4) üçe bölünsün mü?** İşlemci süresi ≤ 2 ms; 120 Hz ekranda ≤ 10 ms; 60 Hz ekranda ≤ 18,7 ms. → **Evet.** Bugünkü "≤ 10 ms" tanımını 60 Hz ekranda hiçbir uygulama tutturamaz. (04 S1)
14. **Yeni bütçelerden B22 (hepsini incele) ve B23 (ajanın yazdığı parçanın ekranda görünmesi) G2'de kesin kapı, B20, B21 ve B24 hedef olsun mu?** → **Evet.** (04 S2)
15. **Ajanlar inceleme kararı veremesin mi (yetki varsayılan olarak kapalı, istenirse sohbet başına açılsın)?** → **Evet.** (04 S3)
16. **Kimin yaptığı bilinmeyen dış değişiklikler (biçimlendirici, git, başka bir editör) kendiliğinden kabul edilip yalnız kaydedilsin mi?** → **Evet**; bunları incelemek isteyen için bir ayar olsun. (04 S4)
17. **Kararı verilmiş değişiklik kümeleri 14 gün saklansın, defter en çok 1 GB olsun, bekleyenler hiç kendiliğinden silinmesin mi?** → **Evet.** (04 S6)
18. **Bir parça reddedilince ajana varsayılan olarak haber verilsin mi (turu bitince kuyruğa giren bir mesajla)?** → **Evet**, kapatmak isteyen için bir ayar olsun. (04 S7)
19. **8–50 MB arası dosyalarda yalnız ekrandaki kısım renklendirilsin mi (bütün dosyanın ana hattı ve katlaması olmadan)?** → **Evet**; sınırı S4'ün ölçtüğü bellek rakamları belirler. (04 S8)
20. **`faustian changes record` (CI'daki ya da Faustian dışındaki araçların değişiklikleri de incelemeye düşsün) ilk sürümde mi gelsin?** → **Evet, M1'de.** Yaklaşık 4 gün sürer. (04 S9)

**Hub, oturumlar ve terminaller**
21. **Çalışan bir tur varken güncelleme gelirse ne olsun?** → **Tur bitene kadar beklensin**, kullanıcıya bir de "Şimdi güncelle" düğmesi sunulsun. (05 S1)
22. **`faustiand` bilgisayar açılınca başlasın mı (telefon ve bildirimler uygulama kapalıyken de çalışsın diye)?** → **Evet, ama isteğe bağlı olsun**: Telefon ayarlarında bir düğme, varsayılanı kapalı. CLI'de karşılığı `faustian daemon service install`. (05 S2)
23. **Telefonlar için barındırılan bir aktarma sunucusu 3.0'da olsun mu?** → **Hayır, 3.0'dan sonra.** Şimdilik yerel ağ ve Cloudflare yeterli. (05 S3)
24. **MCP-over-ACP henüz bir taslak; ajan destekliyorsa kullanılsın, desteklemiyorsa HTTP'ye mi düşülsün?** → **Evet**, bir özellik bayrağının arkasında. (05 S4)
25. **Aynı araçta hesap değiştirmek için oturum dosyası hesaplar arasında kopyalansın mı, yoksa yalnız devir (özet ya da transkript) mi kullanılsın?** → **Yalnız devir.** Dosya kopyalamak belgelenmemiş bir yol ve kolay bozulur. (05 S5)
26. **Telefonda ve diğer bilgisayarlarda terminal olsun mu?** → **P3'te yetkiyle salt okunur görüntüleme olsun, yazma 3.0'dan sonra gelsin.** Bu, tur 1'deki "3.0'da yok" yanıtını değiştiriyor; terminaller artık hub'da. (05 S6)
27. **Hesap limiti sıfırlanınca kuyrukta mesajı olan sohbetler kendiliğinden yeniden denensin mi?** → **Evet**; yeniden deneme olunca bir bildirim gösterilsin. (05 S7)
28. **Sohbetlerin bir kopyası (araç çıktıları dahil) diskte, `~/.faustian` altında tutulsun mu?** → **Evet.** Dosyaları yalnız siz okuyabilirsiniz; sohbet silinince onlar da silinir. Kapalı sohbetler varsayılan olarak 30 gün tutulur, bu süre ayardan değişir. (05 S8)

**Arayüz**
29. ★ **Görünen her sohbet bölmesi kendi web görünümünde açılsın mı (en çok 6), tek ortak görünüm yerine?** Ölçüm: macOS'ta sohbet başına yaklaşık 13 MB daha fazla bellek. → **Evet.** Tasarımdaki ızgara bunu gerektiriyor ve kopyala/yapıştır sorununu çözüyor. Gerçek sohbet R-mac'te 35 MB'ı aşarsa yedek plan yerel sohbet görünümü. (03 S1)
30. **Linux'ta Wayland'de, adalar açıkken uygulama XWayland ile mi çalışsın (v3.0 için)?** → **Evet.** Wayland'e özgü yol (WPE) G0'da S1'in sonucuna göre kararlaştırılır. (03 S2)
31. **En düşük macOS sürümü ne olsun?** → **macOS 13.** macOS 13'te önizleme için ayrı tek bir varsayılan depo kullanılır. (03 S3)
32. **⌘K komut paleti olsun, VS Code'un ⌘K ile başlayan kısayolları da boş paletten tamamlansın mı?** → **Evet.** (03 S4)
33. **Ajanlar (MCP üzerinden) arayüzün ekran görüntüsünü alabilsin ya da arayüz ağacını okuyabilsin mi?** → **Varsayılan olarak hayır**; sohbet başına yetki verilerek açılabilsin. (03 S5)
34. **Diğer bilgisayarlara arayüz yetkisi (`ui`) varsayılan olarak kapalı olsun, her eş için ayrıca açılsın mı?** → **Evet.** (03 S6)
35. **Sohbet yazma kutusu v3.0'da yerel mi olsun?** → **Hayır.** Yalnız S1/S3'teki IME ve pano testleri başarısız olursa yerel yapılsın. (03 S7)
36. **MPL-2.0 lisanslı crate'ler (örneğin palet için `nucleo-matcher`) izin listesine girsin mi?** → **Evet.** MPL yalnız dosya düzeyinde etkili ve MIT ürüne uyuyor; `cargo-deny` listesine yazılsın. (03 S8)

**Yayın, güncelleme ve taşıma**
37. ★ **Sürüm derlemeleri için ayrı bir Apple silikon Mac mini alınsın mı (ölçüm makinesi R-mac'ten ayrı)?** → **Evet, P0'da alınsın.** GitHub'ın Intel Mac makineleri 2027'de kalkıyor ve arm64 kuyruğu saatlerce bekletebiliyor. Kiralık bulut Mac de fiyatlanabilir. (08 S1)
38. **Delta güncellemeler (yalnız değişen parçaları indirmek) P1'de mi gelsin?** → **Evet, P1'de.** İndirmeyi tam boyutun %12–40'ına düşürüyor; yavaş bağlantıda 11 dakika beklemiştiniz. Takvim sıkışırsa 3.0 sonrasına bırakılabilir. (08 S2)
39. **Güncelleme dosyaları yalnız GitHub'da mı dursun?** → **Evet.** Ama dosya biçiminde ikinci bir sunucu (ayna) için yer hazır olsun. (08 S3)
40. **Çevrimdışı kök anahtar nasıl saklansın?** → **Sizde duran bir donanım anahtarında, ayrıca güvenli bir yerde kâğıt yedekle.** (08 S4)
41. **Çökme raporları Sentry'ye gitsin mi (yığın izlerini üçüncü bir taraf görür)?** → **Evet.** Bellek dökümü (minidump) yalnız her rapor için ayrıca onay verilince gider. Raporlar temizlenir: ev klasörü, jetonlar ve sohbet metni çıkarılır. (08 S5)
42. **Linux'ta beta boyunca ayrı bir `faustian-preview` snap'i olsun mu, yoksa P4'e kadar yalnız tarball mı?** → **P4'e kadar yalnız tarball** (P3'ten itibaren deb de var). Snap CI'da derlenip denenir, P4'te v2'nin `faustian` snap adıyla yayımlanır. (08 S6; bu belge §5)
43. **Sunucular ve CI için `install.sh | sh` resmi kurulum yolu olsun mu?** → **Evet**, imza denetimiyle. (08 S7)
44. ★ **Takvim ve ekip:** tur 2'deki ayrıntıyla emek yaklaşık 65 kişi-aya çıkıyor. Bu, 3 mühendisle yaklaşık 21–22 ay, 4 mühendisle yaklaşık 17 ay demek. Ne yapalım? → **P1'den itibaren 4. bir mühendis alalım; CLI ve hub istemcisi akışının sahibi olsun.** Ayrıca **B19 (CLI) ve B27 (telefonda büyük sohbetin ilk ekranı ≤ 1 sn)** G2'de kesin kapı olsun. Daha hızlı bitirmek istersek yol kapsamı küçültmek (bu belge §8). (bu belge §7–8)
45. **Windows zip sürümü "ileri düzey" diye işaretlensin ve kullanıcılar Store'a yönlendirilsin mi? S9 iyi sonuç verirse (A) Store'da Windows 10 geri gelsin mi?** → **İkisine de evet.** Bir de, v2 güncelleyicisine ilerleme çubuğu ve kaldığı yerden sürme (V2G-5) **v3'ü beklemeden, şimdi** yapılsın mı? → **Evet.** Bu, v2'ye yapılacak küçük bir düzeltme. (08 S8, S9; bu belge R2-7)

---

## Sources

This document cites only the plan files. Each of them lists its own primary sources (URLs) and the v2 files it read.
- Round 2: `plan/11-cli-deep.md`, `plan/04-editor-core-deep.md`, `plan/05-agents-terminal-hub-deep.md`, `plan/03-ui-stack-deep.md`, `plan/08-platforms-release-deep.md`.
- Round 1: `plan/00-master-plan.md`, `plan/01`–`plan/10`.
- The item format and the caps on agent item creation were read from v2's `extension/workitems/{frontmatter.js, model.js, service.js}` and `extension/shell/areas/projeler.js` (read only).
- Snap classic confinement review: https://snapcraft.io/docs/classic-confinement
