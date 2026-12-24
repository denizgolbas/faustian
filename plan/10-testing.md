# 10 · Testing, including functional tests

*Planning only. Nothing here is built. It fits the stack in 00: a Rust + GPUI app, web islands for the shell areas and chats, the Node hub (`faustiand`) kept in v3.0, and the phases and gates G0–G4 of 00 §5 and 08 §9.*

## Summary (5 lines)

1. **Pyramid:** Rust unit tests with property tests and fuzzing for the buffer; integration tests that keep v2's hub tests running against `faustiand`; GPUI view tests on GPUI's own deterministic test executor, with text snapshots as the PR gate and pixel goldens only nightly; and a small end-to-end functional suite that drives the real app.
2. **How to drive the app: a test-only automation socket** (`faustian-driver`, compiled only with an `automation` feature, never in shipped builds). It queries native elements by test id, sends input through GPUI's own event path, and reaches the web islands through the `postMessage` shim. The accessibility tree and OS-level input are kept for the few things only they can prove (screen readers, IME, focus, dialogs, installers).
3. **v2 is the acceptance suite.** The hub-level tests in `extension/test/` (59 files) run almost unchanged because the hub stays Node; the stub agent and its scenario files become the one shared agent stand-in; the phone's jest tests and six Maestro flows run against the v3 hub. A written **"every v2 feature still works" checklist** (`acceptance/v2-parity.yaml`) gates G2 (day-one rows) and G3 (all rows) before v3 may replace v2.
4. **Performance and platforms:** every budget B1–B18 in 09 gets a named scenario that uses the same driver and stub agent; the platform matrix covers six targets plus MSIX, snap and deb installs; crash-free rate counts only above a minimum number of sessions.
5. **Agents and flakes:** a change without a test is not merged; a test must be shown failing first; no fixed sleeps (a lint blocks them); every test waits on a condition or runs on a fake clock; flaky tests are detected by retries, quarantined with an owner and a 7-day limit, and may never cover a gate item.

**Recommendation:** build the driver socket, the Rust port of the stub agent and the parity checklist in **P0–P1**, before feature work, with one named owner. They are shared by functional tests, performance tests (09 §4) and demos. Budget about 12–15% of all effort for tests and their tooling.

---

## 1. What v2 has today

Read in the v2 repo (read only):

| What | Where | Facts |
|---|---|---|
| Unit and integration tests | `extension/test/*.test.js`, run by `extension/test/run.js` | 59 test files, about 13,200 lines with helpers. Plain Node, no framework: each file prints `PASS`/`FAIL` lines; the runner starts one process per file with a 5-minute limit and skips `*-live` tests |
| Stub agent | `extension/test/stub-agent.js` | An ACP agent with no account and no model. A turn is scripted line by line (`REPLY`, `PERMIT`, `SLEEP`, `HANG`, `USAGE`, `FAIL`, `UPDATE`, `SPAWN`, `TOOL`, `SCHEDULE`, `CRASH`, `LATER`, `SHELL`). `STUB_AGENT_SCENARIOS` names a JSON file that maps message text to a script, so scenes read like real chats. It also does resume/load, MCP child servers and a log file |
| Fakes | `extension/test/fakes.js`, `machines-fakes.js` | A real hub in a scratch home; windows that speak the window protocol by hand, or the real window code over a stand-in `vscode` module; **two or three real hubs** linked over 127.0.0.1 (`FAUSTIAN_MACHINES_LOOPBACK`) |
| Fake phone | `phone-*.test.js`, `pair-method.test.js` | A phone that speaks the page's protocol with the page's own crypto against a real hub |
| Crypto vectors | `extension/test/remote-vectors.json` | Shared by the hub, the phone's jest tests and the iOS self-test (05 §"Tests to keep") |
| Scenes | `extension/test/fixtures/pano-scene`, `kod-scene`, `isler-scene` | Scripted worlds (chats, jobs, changed files) used for screenshots and tests |
| Live tests | `devices-live.test.js`, `docker-live.test.js` | Need a real simulator or Docker; skipped unless asked for |
| Built-app smoke tests | `build/windows/smoke.js`, `build/linux/snap-smoke.sh`, `snap-smoke-cdp.js` | Start the built app, check over the **Chrome DevTools Protocol** that the workbench loaded and the extension is live, that the hub answers, that `faustian status` sees the window; screenshot. `--command` mode does the same for an installed MSIX |
| CI | `.github/workflows/windows.yml`, `snap.yml`, `mobile.yml`, `release.yml`, `retry.yml` | Unit tests on Windows, build, smoke launch, installer install/uninstall, MSIX signed with a throwaway certificate and installed; snap smoke; a workflow that reruns jobs no runner picked up |
| Phone app | `mobile/src/**/__tests__/` (14 jest files), `mobile/.maestro/` (6 flows: pair, chat, permission, new agent, files, camera refused) | The flows run on an iOS simulator against `mobile/scripts/fake-computer.js` (a real hub, one hand-made window, stub chats), driven by `mobile/scripts/e2e.js` |

**What v2 does not have:** no test drives the real editor window like a user, beyond the smoke checks. UI logic is tested over a stand-in for the editor API.

**The flake problem, measured:** the test files contain 239 `await sleep(…)` calls and 138 `until(…)` polls (`grep` over `extension/test/*.test.js`). `until` in `machines-fakes.js` polls every 50 ms with a 5 s default limit. Under load these time out. This is the cause of the timing flakes, and §7.3 removes it by rule.

## 2. The test pyramid for v3

```
            ▲  few, slow     E2E functional (real app + real hub + stub agents)      ~40 scenarios
            │                Package and install smoke tests (per artifact)           ~8 per target
            │                GPUI view tests (deterministic executor, snapshots)      hundreds
            │                Integration (hub protocol, ACP, MCP, LSP, updater)       v2's 59 files + new
            ▼  many, fast    Unit (Rust crates, web island JS, hub modules)           thousands
```

### 2.1 Unit tests

- **Runner:** `cargo nextest` for the Rust workspace (one process per test, so a hang or crash hits one test; per-test time limits) [N1]. Web island JS and hub modules keep Node's built-in runner; new JS tests use `node:test` so fake timers are available.
- **Buffer and rope (04):** the highest-risk code gets the most methods.
  - *Property tests* with `proptest` [P1]: a random list of edits by random authors is applied to the rope and to a plain `String` model; text, line index, anchors and UTF-16/byte offsets must agree. Undo then redo returns the same text. Selective undo of one author's edits never changes another author's text. Rejecting every hunk of a change set gives back the base text.
  - *Fuzzing* with `cargo-fuzz` [P2] on: rope edit sequences, the encoding and line-ending detector, the diff engine, the hub message parser in Rust, the ACP and MCP JSON readers, the updater manifest reader. A short run (60 s per target) on every PR for changed crates, a long run nightly; the corpus is checked in.
  - *Snapshot tests* with `insta` [P3]: syntax highlighting of fixture files, hunk lists, chat-item rendering models, settings import reports, the CLI's output.
- **Deterministic by default:** GPUI's `#[gpui::test]` gives a `TestAppContext` with a seeded, single-threaded executor; `run_until_parked()` runs all foreground and background work until nothing is left, and timers are advanced by the test, not the wall clock [G1]. Rule: code that waits uses GPUI's executor timers (or `tokio` time behind a trait), never `std::thread::sleep` or a timer the test executor cannot see [G2].
- **Schema tests:** `schema/chat-items.json` and the ops table (00 §2) generate JS, Rust and TypeScript. One golden file of sample messages is decoded and re-encoded by all three and must match byte for byte.
- **Coverage and mutation, as signals not gates:** `cargo llvm-cov` on changed lines is shown in the PR; `cargo-mutants` runs weekly on the buffer, diff and updater crates and files a list of surviving mutants [P4].

### 2.2 Integration tests

| Area | How | Carried from v2 |
|---|---|---|
| **Hub protocol** (`hub.sock`, UI protocol v4, role `ui`) | A real `faustiand` in a scratch home; clients by hand in Node (today's fakes) and in Rust (the app's own client crate). Both directions of every message in the schema | `fakes.js`, `machines-fakes.js`, `link-hub`, `workitems-hub`, `jobs-hub`, `devices-hub` |
| **ACP sessions** | The stub agent with scenario files. Add a **recorded transcript suite per real tool** (05): one captured ACP session each for Claude Code, Codex, Gemini CLI, OpenCode, Antigravity and Grok, replayed by the stub, refreshed when an adapter version changes | `stub-agent.js`, `stub-agent.test.js`, `session-crash`, `session-exit`, `sleep`, `tool-output` |
| **MCP tools** | The Rust `faustian-mcp` binary as a black box: an MCP client starts it over stdio against a real hub. The v2 test flows are the specification (00 P0 spike S5) | `mcp-server.test.js`, `mcp-agents.test.js`, `link-hub.test.js`, `agent-browser.test.js` |
| **CLI** | The Rust `faustian` binary as a black box, output compared with `insta` | `cli.test.js`, `machines-cli.test.js` |
| **Phone link** | The fake phone (handshake v1, page crypto) against the v3 hub; the vectors file; the phone app's jest link test against a real hub | `phone-*.test.js`, `pair-method`, `remote-crypto`, `remote-vectors.json`, `mobile/src/link/__tests__/hub.test.ts` |
| **Computer link** | Two and three real hubs over loopback; one of them may be a **v2 hub at a pinned tag** (compatibility matrix, 05 M2) | `machines*.test.js`, `computers-tree` |
| **LSP client** | Real servers, pinned versions, on small fixture projects: rust-analyzer, typescript-language-server, basedpyright, gopls, clangd first (00 R10). Each test opens a file, waits for the server's own "ready" signal, then checks diagnostics, hover, go-to, completion, rename and format. Plus a **scripted fake server** for the hard cases: slow answers, crash and restart, bad JSON, out-of-order replies | new |
| **Terminal and PTY** | `portable-pty` + `alacritty_terminal` with a scripted child program on all three OSes; escape-sequence fixtures compared as grid snapshots | `link-terminal.test.js` (idea) |
| **Agent browser** | Hub-owned Chromium over CDP against local fixture pages; all 8 tools | `agent-browser.test.js`, `preview-browser.test.js` |
| **Updater** | A local HTTP server with a signed manifest: good update, bad signature, truncated download, rollback, "no cross-major from v2" | `mac-update.test.js`, `msstore.test.js` (logic ported, per 08 §5) |
| **Import from v2** | A fixture `~/.faustian` (made from v2's own code at a pinned tag) is imported; every v2 file's hash is unchanged afterwards (G1's hash check, automated) | new |
| **Jobs run-once** | v2 hub and v3 hub on one machine with one job; a fake clock passes the schedule; the job runs exactly once (00 R5, G2) | `jobs-schedule.test.js` (pattern) |
| **Usage readers** | Contract tests on recorded fixtures (00 Q41) | new |
| **Live** (opt-in, nightly on a Mac runner) | Real simulator, real Docker, one real agent CLI with a test account if the owner provides one (Q4) | `devices-live`, `docker-live` |

### 2.3 UI tests for GPUI views

Three layers, cheapest first:

1. **View logic on the test executor.** `cx.add_window_view(...)` gives a `VisualTestContext`; `simulate_keystrokes("cmd-p escape")`, `simulate_click`, `dispatch_action` drive the view, and the test asserts on the view's state [G1]. No GPU, no window server, same result on every OS. Most UI tests live here: tabs and splits, the command bar, key map resolution, the editor's cursor and selection logic, the review bar's hunk states.
2. **Text snapshots of the drawn frame (the PR gate).** The test draws one frame on GPUI's test platform and dumps the element tree: test id, role, text, bounds in logical pixels, and a few style facts (colour token names, not RGB). The dump is an `insta` snapshot. It catches layout breaks and lost text, is readable in review, and does not depend on fonts' anti-aliasing or the GPU. For the editor: a "screen grid" dump (visible lines, highlight class per span, gutter marks, hunk markers), like a terminal snapshot.
3. **Pixel goldens (nightly and before tags, not on PRs).** Zed has screenshot tests that render real windows to a texture and compare with baselines, but its docs say they need macOS and Screen Recording permission, and baselines are generated locally rather than checked in [G3]. So: pixel goldens run on the **self-hosted reference machines** (09 §3) per OS, with bundled fonts, fixed scale factors (1×, 2×, and 1.5× on Windows), light and dark, and a small tolerance (perceptual diff, not exact bytes). Baselines live in a separate storage bucket keyed by commit, not in git. About 60 images: each top-level view in two themes, plus editor cases (wrap, CJK, emoji, ligatures, RTL, a 4-way multi-cursor, inline hunks).
   - **P0 check (T-0.2, answered in `spikes/615h7m/RAPOR.md`):** can GPUI render to an image on GitHub-hosted runners (no GPU on Linux and Windows hosts; a software renderer)?
     - Layers 1 and 2 need no GPU and no window. They run on GPUI's test platform with a no-op text system, so one snapshot file serves all three OSes. **They are the PR gate on all three.**
     - Layer 3 in gpui 0.3.0 uses `HeadlessAppContext` with `current_headless_renderer()`:
       - **macOS:** Metal, no window. Measured.
       - **Linux:** wgpu on Mesa llvmpipe (CPU Vulkan), no X server. Measured on ubuntu-24.04 at ~2 ms per image.
       - **Windows:** no headless renderer in 0.3.0. On windows-2025, gpui's wgpu path finds no adapter (the only one is DX12 WARP, which gpui doesn't enable). A never-shown window gets no frame callback, so it must be drawn by hand. Upstream added a D3D11 headless renderer after the release (gpui #282) and renders with it daily on windows-2022.
     - **Chosen:** the 10-image subset joins the PR gate on macOS and Linux. On Windows it waits for the GPUI bump that brings the D3D11 headless renderer. Until then, Windows pixels run nightly through a never-shown real window, drawn by hand and read back with D3D11 `render_to_image`; that path has not run in CI yet.
     - Baselines are kept per OS, with bundled fonts. Images are never compared across OSes.

**Web islands** (shell areas, chats) are HTML and keep web tools: their page scripts are tested in Node with a DOM stand-in as today, and a Playwright run loads each island page in WebKit and Chromium (the two engine families of the system web views) against a mock of the `postMessage` shim, with screenshots. WebKitGTK is covered only by the Linux E2E run, which is why that run is a G2 blocker (00 R4).

### 2.4 End-to-end functional tests

These start the **real app binary** and a **real `faustiand`** in a scratch home, with stub agents, and act like a user.

#### How to drive a GPUI app: three ways compared

| Way | What it is | Good | Bad | Use |
|---|---|---|---|---|
| **A. Test-only automation socket** | The app, built with a cargo feature `automation`, opens a local socket (or named pipe) and answers JSON-RPC: `query`, `click`, `type`, `key`, `wait_for`, `screenshot`, `island.eval` | Same on all three OSes; fast; exact waits on app events instead of polling; works headless; can reach web islands; we control it | It is our code to write (about 2–3 engineer-weeks) and keep; it tests a build with one extra feature, not the exact shipped binary; input enters at GPUI's event layer, not the OS | **Main way. ~90% of functional tests** |
| **B. Accessibility tree** | AccessKit nodes read through the OS: AX API (macOS), UI Automation (Windows), AT-SPI (Linux) [A1] | Tests the shipped binary; proves screen-reader support at the same time; standard tools exist (XCUITest, FlaUI/WinAppDriver, dogtail) | GPUI's accessibility is unproven (00 R3, spike S2); three different toolchains; slow and flaky focus-dependent runs; web islands expose a second, separate tree | **A small accessibility suite** (10–15 checks), only if S2 passes |
| **C. OS-level input** | Synthetic keys and mouse from outside (CGEvent, SendInput, uinput/`ydotool`), and screenshots | Exercises the true input path: IME, dead keys, focus between native and web view, OS dialogs, notifications, drag and drop | Needs a real desktop session and focus; slowest; most flaky; coordinates instead of elements | **Only what A cannot prove** (about 10 checks), on the self-hosted machines, nightly |

**Decision: A as the main driver, B and C as small, separate suites.** Reasons: v2's lesson is that tests which poll a real window under load are the flaky ones; a driver that answers "this event happened" removes the polling. And the web islands rule out one OS tool for everything: WebView2 can speak CDP, WKWebView and WebKitGTK cannot in the same way, so the only uniform path into the islands is our own shim.

#### The driver (`faustian-driver`) in outline

- **Build:** cargo feature `automation`. Release artifacts are built **without** it; a CI check greps the shipped binary for the driver's marker string and fails if found. Functional tests run a release-profile build *with* the feature. The exact shipped artifact is covered by the package smoke tests (§5) through the hub socket and the CLI, as v2's `smoke.js` does today.
- **Start:** `faustian --automation <socket path>`; the socket is in the scratch home, owner-only, and refuses to start outside a scratch `FAUSTIAN_HOME`.
- **Elements:** every interactive native element gets a stable `test_id` (the same id is used as the AccessKit node name source, so A and B share ids). Rule for agents: a new control without a `test_id` fails lint.
- **Calls:**
  - `query({test_id | role | text})` → nodes with text, bounds, state (focused, enabled, selected);
  - `click`, `type`, `key`, `scroll`, `drag` (sent through the window's input dispatch, the same path as OS events after translation);
  - `wait_for(condition, timeout)`: conditions are app events (element appears, text equals, chat state is `idle`, frame presented, hub message of a kind seen). The app pushes the event; nothing polls;
  - `island.query(selector)` / `island.click` / `island.type` / `island.eval(js)`: forwarded over the `postMessage` shim to a small test script that only test builds inject into island pages;
  - `screenshot(window | element)`, `tree()` (the layer-2 dump of §2.3), `clock.advance(ms)` (the app's and the hub's fake clock, §7.3), `quit`.
- **Test language:** Rust (`tests/e2e/`), one `Harness` type: `Harness::start(scene)` makes the scratch home, starts `faustiand` and the app, loads a **scene** (v2's `pano-scene`, `kod-scene`, `isler-scene` and `STUB_AGENT_SCENARIOS` files carried over), and returns `app`, `hub`, `phone()`, `second_computer()`.
- **Also used by:** the performance scenarios of 09 §4 (`faustian --bench` drives the same calls), store screenshots, and agents who want to see their change working.
- **Assertions come from two sides:** what the user sees (driver) **and** what the system did (the hub's log and socket, the stub agent's `STUB_AGENT_LOG`, files on disk). A permission test passes only if the card showed *and* the stub agent logged the right answer.

#### The functional scenarios (first set, about 40)

| Id | Area | Scenario (each is one test; all use stub agents) |
|---|---|---|
| F-CHAT-1..6 | Chats | New agent with a picked account → message → streamed reply drawn · stop a hanging turn (`HANG`) · agent crash mid-turn shows "Process ended" and restart works (`CRASH`) · sleep and wake keeps the log, no item twice · six chats side by side, each with its own account · history reopen after app restart (hub keeps running) |
| F-PERM-1..5 | Permission cards | `PERMIT` shows a card; Allow reaches the agent · Deny · "always allow" is remembered · the card also arrives as an OS notification and on the fake phone; answering on one removes it from the others · a card whose turn ended disappears |
| F-PROJ-1..4 | Projects | Create a project and a work item · start an agent from a work item on a new worktree · review state moves when the agent finishes · two windows, two projects, no leak of chats between them |
| F-JOB-1..4 | Jobs | Create a scheduled job; fake clock passes the time; it runs once and the run is listed · a failing run (`FAIL`) shows as failed · "Move this job to Faustian Preview" from a v2 store; runs once in total · a job run while the app is closed (hub only) is there on reopen |
| F-REV-1..6 | Review / diff accept | Stub agent sends `UPDATE` with a diff and writes the file → inline hunks appear with the agent's mark · Accept one hunk, Reject another: file on disk equals the expected text · Ask on a hunk sends the lines to the right chat · review-all across 3 files, accept all · the user types inside a pending hunk, then rejects: only the agent's text goes (selective undo) · external change on disk while hunks are pending |
| F-KOD-1..4 | Kod | File tree changed-only filter · open, edit, save, undo across save · find/replace · LSP: diagnostics appear and go-to works (real rust-analyzer on a tiny fixture) |
| F-PHONE-1..4 | Phone pairing, fake phone | Pair by code: the app shows the pairing page, the fake phone (handshake v1, vectors) connects, the app asks to approve, chats appear on the phone · the phone sends a message; it shows in the app's chat · unpair in the app; the phone is refused · app closed, hub alive: the phone still works |
| F-LINK-1..4 | Computer-to-computer, **two hubs** | Computer A lets B in (two apps, two hubs, two scratch homes, loopback) · B opens A's chat in a tab, sends, sees the reply · A goes offline: B shows offline and queues to the outbox; A returns and the message is delivered · New Agent "Where?" starts an agent on the other computer. One variant runs with **A = v2 hub at a pinned tag** |
| F-PREV-1..3 | Preview and agent browser | An agent's HTML file opens in the preview · the agent browser's `read_page` and `click_element` on a fixture page, frames shown · the user's "Stop agent" ends the agent's page |
| F-ACC-1..2 | Accounts | Add an account through the PTY sign-in card with a scripted fake login program · account group switch on limit |
| F-LIFE-1..4 | Life cycle | First launch on an empty home · import from a v2 fixture home, v2 files unchanged · update to the next build and restart with chats still running (hub survives) · quit and reopen restores layout |

The same Maestro flows that test the phone app today (`mobile/.maestro/01`–`06`) run a second time with `fake-computer.js` replaced by a **real v3 hub plus the headless app** from the harness (F-PHONE with the real phone app, iOS simulator, macOS runner, nightly).

#### The small B and C suites

- **Accessibility (B), if S2 passes:** VoiceOver, NVDA and Orca are not scripted; instead the tree is read through the OS API and checked: every `test_id` control has a role and a name; focus order of the top bar; the editor exposes the current line's text; a permission card is announced as an alert. A manual screen-reader pass (a written script, 30 minutes per OS) is a gate item for G2 and G4.
- **OS input (C):** Turkish Q layout and dead keys; Japanese and Chinese IME in the editor and in the chat composer (web island); focus moves native → island → native with Tab and with the mouse; OS file dialog opens a folder; an OS notification's "Allow" button answers a permission card; drag a file from the OS into a chat; `faustian://` (or `faustian-preview://`) link opens the app.

## 3. From v2's tests to the v3 acceptance suite

### 3.1 What happens to each group

The mapping below is by file name and header comment; each file is re-checked when it is ported (P1).

| v2 tests | In v3 | When |
|---|---|---|
| **Hub-level, no editor:** `link-hub`, `link-terminal`, `phone-ask/jobs/language/open/previews/projects`, `pair-method`, `remote-crypto`, `tunnel-publish`, `tunnel-watch`, `jobs`, `jobs-hub`, `jobs-schedule`, `workitems`, `workitems-hub`, `devices`, `devices-hub`, `device-shims`, `docker`, `machines`, `machines-hub`, `computers-tree`, `report-groups`, `stub-agent` | **Kept as they are, in Node, in the hub's folder.** They run on every PR against `faustiand` on the shipped Node version. Their sleeps are replaced as files are touched (§7.3). They stay until that hub module moves to Rust (P5); then the same test runs against the Rust module first, and is ported last | P1 |
| **Sessions:** `session-crash`, `session-exit`, `sleep`, `tool-output`, `ghost-tabs`, `workitems-agents`, `machines-agents`, `mcp-agents` | Kept in Node, re-pointed: sessions move from the window into the hub (05 §2), so the test talks to the hub in the `ui` role instead of creating `AgentSession` in-process | P1 |
| **Black-box contracts:** `mcp-server`, `cli`, `machines-cli` | Same checks against the **Rust** `faustian-mcp` and `faustian` binaries. This is spike S5's pass condition | P0–P1 |
| **UI logic over the `vscode` stand-in:** `shell`, `shell-ajanlar`, `shell-isler`, `shell-kod`, `shell-notes`, `shell-panels`, `shell-preview`, `shell-projeler`, `shell-theme`, `shell-welcome`, `shell-fixes`, `machines-ui`, `html-preview`, `preview-browser`, `agent-browser` | Split in two. The **page side** (what `media/shell` shows for a given message) stays as Node tests against the new `postMessage` shim. The **host side** (what the editor API was asked to do) is rewritten as GPUI view tests (§2.3) and as F-scenarios; each old check is listed in the parity file so none is dropped silently | P1–P2 |
| **VSCodium-specific:** `mac-update`, `msstore`, `snap`, `platform`, `build/windows/smoke.js`, `snap-smoke*.sh/js` | The logic they protect is ported with the code (updater rules, Store detection, snap paths); the tests are rewritten for the Rust updater and the new packages. The smoke scripts keep their shape but ask the hub and the CLI instead of CDP | P0 (S8), P1 |
| `deepseek` and other per-tool adapters | Kept with the adapter code in the hub | P1 |
| `*-live` | Kept, nightly, opt-in | P2 |
| `mobile/` jest (14 files) | Unchanged; the link test (`link/__tests__/hub.test.ts`) gains a second target: the v3 hub | P1 |
| `mobile/.maestro` (6 flows) | Unchanged against `fake-computer.js`; a second nightly run against the real v3 hub and app | P2–P3 |
| `remote-vectors.json` | The one source of truth for handshake v1 and v2 crypto, used by Node, Rust (when crypto is ported), TypeScript and iOS | P0 |
| `stub-agent.js` + scenes | Kept as is for hub tests (it is a Node program and the hub starts it). A **Rust build of the same script language** follows only when the perf harness needs a stand-in with no Node start cost (09 §4). One spec file for the script language, tested against both | P0–P1 |

### 3.2 The "every v2 feature still works" checklist

A file in the v3 repo, `acceptance/v2-parity.yaml`, is the gate before v3 replaces v2.

- **Rows come from three places:** `docs/features.md` in the v2 repo (what users are told), 01 §6 (the day-one list) with 01 §2–3 (what the extension asks of VS Code), and **every `PASS` name printed by `node test/run.js` at the v2 tag frozen at P2** (00 R9 freezes v2 features at P2). A script lists those names so no check is forgotten.
- **Each row:** `id`, `feature` (one sentence a user would say), `v2 evidence` (test file or doc line), `v3 proof` (test ids: unit / integration / F-scenario / manual script), `phase` (P2 day one, P3, or cutover), `status` (`auto-green`, `manual-pass` with date and build, `dropped`).
- **`dropped` needs the owner's name and a reason** in the row (for example the old activity-bar trees, 00 §1 "Shell"). An agent may propose a drop; only the owner sets it.
- **CI computes the status:** a job reads the file, checks that every named v3 test exists and passed in this run, and prints the table. A row whose test was deleted or quarantined turns red.
- **Gates:** G2 needs every `phase: P2` row `auto-green` or `manual-pass`. G3 needs **every** row green or `dropped`, with at most 5% `manual-pass`. G4 re-runs the manual rows on the release candidate on all three OSes.
- **Size guess:** 250–350 rows (v2's files print a few thousand `PASS` lines; most group under one feature row).

The acceptance suite is therefore: the kept v2 hub tests + the ported contract tests + the F-scenarios + the phone flows + the manual scripts, tied together by this file.

## 4. Performance tests

09 owns the budgets and the CI tiers; this section says how they join the test system.

- **Same tools:** each scenario in 09 §4 (`start-cold`, `start-restore`, `first-launch`, `type-200`, `scroll-100k`, `scroll-chat-5000`, `open-1gb`, `open-50mb`, `chats-5`, `idle-cpu`) is a driver script plus a scene plus stub agents. One harness, two uses: a functional test asserts *what* happened, a bench run records *when*.
- **Budget → scenario → tier:**

| Budget (09 §3) | Scenario | T1 (every PR, hosted) | T2 (nightly, reference machines) | T3 (before each gate) |
|---|---|---|---|---|
| B1–B3 start | `start-cold`, `start-restore`, `first-launch` | `start-cold` smoke, fail at +50% | all, 20 runs, budget and +10% vs 7-day baseline | — |
| B4–B6 typing | `type-200` × small file, 100k lines, composer | small file smoke | all | key-to-photon next to Zed, VS Code, v2 |
| B7–B8 scrolling | `scroll-100k`, `scroll-chat-5000` | — (hosted runners have no real GPU) | all, 60 and 120 Hz | — |
| B9–B12 large files | `open-1gb`, `open-50mb`, jump, search | `open-1gb` smoke | all | — |
| B13–B16 memory, idle CPU | `idle`, `chats-5`, `idle-cpu` | `idle` smoke | all, memory read from outside the process | — |
| B17 UI-thread stall | the watchdog, on in **every** debug E2E run | report only (noisy hosts) | **fail** at > 50 ms | — |
| B18 download size | a size check on each built artifact | **fail** over budget | — | — |
| micro | `cargo bench` by instruction count: rope, layout, highlight, line index, hub parse | fail at +5% | — | — |

- **Soak test (new, nightly on R-mac and R-linux):** 8 hours, 6 stub chats that stream, sleep and wake on a script, files changing on disk. Pass: no crash, memory growth under 10% after the first hour, no file-handle or process leak (counted from outside), hub and app still answer.
- **Rule from 09 kept:** a T2 budget breach blocks the next tag; G2 needs all gate values met on all three reference machines for 7 nights in a row.
- **Not yet measured in v2** (09 marks B6, B8, B10, B16 as "not measured"): the v2 baseline for these is taken in P0 with the same scenarios over CDP, so the comparison in the G2 report is complete.

## 5. Platform matrix

| Target | PR (hosted) | Nightly | Before each gate |
|---|---|---|---|
| **macOS arm64** | unit, integration, GPUI view tests, E2E (driver) | pixel goldens, perf T2 on R-mac, soak, Maestro vs v3 hub, live simulator tests | notarized DMG installed on a clean VM; manual a11y and IME script |
| **macOS x64** | cross-build only | unit + E2E under Rosetta 2 on the arm64 runner | one run on a real Intel Mac (00 Q26 keeps Intel for 3.0) |
| **Windows x64** | unit, integration, view tests, E2E (driver) | pixel goldens at 1×/1.5×/2×, perf T2 on R-win, **MSIX install** (below) | Store flight install on a clean Windows 11 VM; Windows 10 only if 00 Q27 says so |
| **Windows arm64** | build + unit on the hosted arm64 runner (08 §4: tests must run on arm64, not only cross-build) | E2E | MSIX arm64 install on a real arm64 device |
| **Linux x64** | unit, integration, view tests, E2E under a headless Wayland compositor **and** under Xvfb (X11) | perf T2 on R-linux (Intel iGPU, Wayland), tarball/snap/deb installs | NVIDIA and AMD machines by hand until P3 (00 Q28), then a self-hosted NVIDIA runner |
| **Linux arm64** | build + unit on the hosted arm64 runner | E2E, snap arm64 smoke | — |

**Package and install smoke tests** (one per artifact, the shape of v2's `smoke.js`): install → start → hub answers on its socket → `faustian status` sees the window → open a stub chat through the CLI → update to the next build → still running → uninstall → nothing left outside the data root.

- **MSIX / Store:** build the package; run the Windows App Certification Kit; sign with a throwaway certificate and install (as `.github/workflows/windows.yml` does today); start through the app execution alias; run the **breakaway checks** (spike S9: `npm i -g`, `setx`, a child through ConPTY sees the real file system); read and write the virtualized app data; upgrade a 2.x test package to 3.x and check the data is still there (08 §6). Before G3 and G4: a manual install from a **Store package flight**, because only the Store's own signing and delivery are the real path.
- **Snap:** classic snap built and smoke-tested on amd64 and arm64 as `snap.yml` does today; **deb:** install in clean Ubuntu LTS and Debian stable containers and in a VM for the desktop start; **tarball:** on the oldest supported glibc.
- **Web view presence:** tests on a Windows image without the WebView2 runtime and a Linux image without WebKitGTK: the app must explain, not crash.
- **Locale and input:** the E2E suite runs once nightly with the OS locale set to Turkish (dotted/dotless i in searches, sorting and key maps) and once in English.

**Crash-free rate in betas** (gates G2 and G4 ask for ≥ 99.5% of sessions):
- *Definition:* a session is one app start to exit; it is crash-free if no panic, no minidump and no hang report (UI thread blocked > 2 s, 08 §7) was recorded. Hub crashes are counted separately, per hub day.
- *Source:* the opt-in crash reporter (on by default only in Preview and internal builds, 00 Q30). The reporter sends an anonymous "session ended cleanly" count with no other data, or the rate cannot be computed; this needs the privacy page updated first (08 §7) and the owner's yes (Q3).
- *Minimum sample:* the number counts for a gate only with **≥ 1,000 sessions from ≥ 30 installs per OS** in the window. Below that, the gate uses: zero open crash bugs seen more than once, plus 7 green nights of the soak test.
- *Test of the reporter itself:* a hidden test action panics the app, kills the hub, and blocks the UI thread; an E2E test checks that each produces a report with symbols on all three OSes (G1 item "crash reports work end to end").

## 6. CI layout and time budget

| Lane | Trigger | Contents | Time budget |
|---|---|---|---|
| **PR fast** | every push | fmt, clippy, licence check (`cargo-deny`), sleep lint, unit + view tests on Linux; hub Node tests for changed hub folders | ≤ 8 min (08 §8 expects 5–8 min) |
| **PR full** | before merge | unit, integration, view tests, E2E driver suite on macOS arm64, Windows x64, Linux x64; T1 perf; short fuzz for changed crates; parity file check | ≤ 25 min, sharded |
| **Nightly** | main, each night | everything in §5 "Nightly", pixel goldens, T2 perf, soak, long fuzz, live tests, Maestro, compatibility matrix (v2 hub, phone vectors), flake stress run (§7.3) | ≤ 3 h |
| **Release** | each tag | nightly set on the tagged commit + package smoke tests on the exact artifacts | — |
| **Gate** | before G1–G4 | release set + T3 photon + manual scripts + parity report signed by the owner | — |

Rust build time is the risk to these budgets (00 R9): a shared build cache, test binaries built once per lane and reused by shards (`nextest archive` [N1]).

## 7. Testing done by coding agents

Most code will be written by agents (00 §5). These rules go into the v3 repo's agent instructions file from the first commit, next to the "no GPL/AGPL copying" rule (00 Q23).

### 7.1 Rules for writing tests with every change

1. **No behaviour change without a test in the same PR.** A bug fix adds a test that fails before the fix; the PR text shows the failing output, then the passing output. A CI job enforces the cheap part: a PR that changes `src/` in a crate and no test file fails unless it carries a `no-test-needed` label, which only a human can set, with a reason.
2. **Put the test at the lowest level that can fail for this bug.** Unit before integration before E2E. A new E2E test needs a sentence in the PR on why a lower test cannot cover it.
3. **A new user-visible feature adds or updates a row in `acceptance/v2-parity.yaml`** (or the v3 feature list after cutover) and at least one F-scenario step.
4. **Every new native control has a `test_id`.** Every new hub message is in the schema with a sample in the golden file.
5. **Never weaken a test to make it pass.** Deleting a test, loosening an assertion, raising a timeout, adding a retry, or marking `#[ignore]` is listed under a "Test changes" heading in the PR and needs a human's approval.
6. **Snapshots are reviewed, not accepted in bulk.** An agent may update `insta` snapshots only for the tests its change is meant to affect, and names them in the PR. Pixel baselines change only with a `golden-update` label set by a human who looked at the before/after images.
7. **No network, no real accounts, no real home folder.** Every test gets a scratch `FAUSTIAN_HOME`; a test that touches `~/.faustian` or `~/.faustian-preview` fails (the harness checks). Agents run tests on their own worktree and scratch ports (the harness picks free ports; nothing is fixed).
8. **Run what you changed before asking for review:** the crate's tests, plus the E2E scenarios tagged with the area. The PR lists the commands run and their result lines. Claims without output are not accepted.
9. **`unsafe`, crypto, the updater, migration and import code:** tests are required at two levels (unit + integration), and a property or fuzz target where the input comes from outside.

### 7.2 Review rules

- **Author ≠ reviewer.** An agent's PR is reviewed by a different agent session (a different model or account where possible) with a fixed checklist, then by a human for the classes below. The reviewing agent gets the diff and the task text, not the author's reasoning.
- **A human must review:** anything under `unsafe`; crypto and handshake; updater and signing; import, migration and anything that writes into the data root; permission-card logic; changes to CI, lints, the parity file's `dropped` rows, quarantine lists and budgets; any PR over ~600 changed lines of non-generated code (00 R6: large additions are also checked for copied GPL code).
- **Reviewer checklist (tests):** does the new test fail without the change (the reviewer agent reverts the `src/` part locally and runs it)? Does it wait on a condition? Does it assert on outcomes a user or another system would see, not on private fields? Are there "Test changes"? Is the lowest level used?
- **Weekly test review by a human (30 minutes):** the flake report, the quarantine list, surviving mutants, the slowest 20 tests, coverage of changed lines by crate.

### 7.3 Flaky-test policy

v2's flakes came from fixed sleeps and 50 ms polls with short limits, under load (§1). The rules:

1. **No fixed sleeps in tests.** A lint fails the PR on `thread::sleep`, `tokio::time::sleep`, GPUI timers with a literal in test code, and `setTimeout`/`sleep(` with a number in JS tests, outside one reviewed helper module per language. v2 tests that are carried over are exempt file by file through an allow-list that may only shrink; a file leaves the list when it is next touched.
2. **Wait on conditions that are pushed, not polled.** In Rust view tests: `run_until_parked()` [G1]. In E2E: the driver's `wait_for` on an app event. In hub tests: a `waitFor(event)` helper on the hub's event stream or log line; polling is the last resort and then uses one helper with a single generous limit (60 s) that scales with a `CI_SLOWNESS` factor.
3. **Fake clocks for everything time-based.** Rust: GPUI's test executor clock and `tokio`'s paused time [T1], reached through one `Clock` trait in app code. Hub (Node): `node:test` mock timers in-process, and for a hub in its own process a test-only `clock.advance` message on the socket (only with `FAUSTIAN_TEST_CLOCK=1` in a scratch home). The env knobs v2 already has (`FAUSTIAN_HUB_IDLE_MS`, `FAUSTIAN_MACHINES_PING_MS`) stay. Jobs schedules, sleep/wake rules, pings, reconnect back-off, tunnel watch and update checks are all tested with the fake clock; the stub agent's `SLEEP` and `LATER` obey it too.
4. **Seeds are printed and replayable.** Property tests, GPUI's randomized executor order and the stub agent's timing all log their seed; a failure message includes the one command that replays it.
5. **Isolation:** scratch home, free ports, its own hub and socket per test; no shared global state; tests run in random order nightly.
6. **Detection:** CI runs with 2 retries [N2]. A test that passes only on retry is **reported as flaky**, the run stays green, and an issue is opened automatically with the logs, seed and machine load. Retries exist to find flakes, not to hide them.
7. **Stress before merge:** new and changed tests run 30 times in PR full, half of them while a CPU-load tool keeps all cores busy. One failure blocks the merge.
8. **Quarantine:** a flaky test is fixed within 2 working days or moved to `quarantine.toml` with an owner and a date. Quarantined tests still run nightly but do not block. Limits: at most 10 at a time; 7 days each, then fix or delete with a human's approval; **a quarantined test cannot be the proof of a parity row or a gate item**, so the row turns red.
9. **Target:** under 1 flaky failure per 200 PR-full runs. Above that, feature merges stop until the rate is back (a "stop the line" rule the owner can waive in writing).

## 8. Test items per phase: what must exist before each gate

### Before G0 (end of P0, spikes)
- T-0.1 **Driver spike:** a GPUI window with a web island; the automation socket does `query`, `click`, `type`, `wait_for`, `island.eval` on macOS, Windows and Linux (joins spike S1).
- T-0.2 **Headless rendering answer:** can GPUI view tests and render-to-image run on hosted runners of all three OSes? Written result, with the fallback chosen (§2.3).
- T-0.3 **Buffer spike tests (S4):** the proptest model test and one fuzz target exist with the spike; numbers for 04 §8's list.
- T-0.4 **Rust `faustian-mcp` passes the `link-hub` flows (S5)**; v2's hub tests run green against the hub as a Node SEA.
- T-0.5 **Stub agent spec:** the script language written down; the Node stub passes it.
- T-0.6 **Perf harness + v2 baseline** for all B-budgets, including the four not measured (09).
- T-0.7 **Release plumbing checks (S8, S9):** install smoke script per artifact; WACK run; breakaway checks scripted.
- T-0.8 **Accessibility probe (S2):** the OS tree read by script on a list, button and text field; decides whether suite B exists.
- T-0.9 **Parity file skeleton:** the script that lists v2's `PASS` names; first draft of rows from `docs/features.md` and 01 §6.
- *G0 adds:* the owner accepts this test plan and its cost (Q1).

### Before G1 (end of P1, internal)
- T-1.1 CI lanes of §6 running: PR fast ≤ 8 min, PR full ≤ 25 min, nightly.
- T-1.2 Agent rules, sleep lint, "no test, no merge" check, quarantine file and flake report live from the first product commit.
- T-1.3 v2 hub and session tests re-pointed to `faustiand` with the `ui` role; schema golden test across JS, Rust, TypeScript.
- T-1.4 `Harness` + scenes; F-CHAT-1..6, F-PERM-1..3, F-ACC-1, F-LIFE-1..4 green on three OSes.
- T-1.5 Import test with the v2-file hash check; updater tests (good, bad signature, rollback, three releases in a row on macOS, Windows zip, Linux).
- T-1.6 Crash reporter test (panic, hub kill, hang) on three OSes.
- T-1.7 Text-snapshot tests for every native view that exists; island pages under Playwright (WebKit, Chromium).
- T-1.8 T1 and T2 perf running; B1–B3 and B13 measured nightly (G1 asks for start and idle memory).
- T-1.9 Terminal/PTY tests; sign-in card with the fake login program.

### Before G2 (end of P2, closed beta)
- T-2.1 **Parity file: every `phase: P2` row green.** v2 frozen; its `PASS` list imported.
- T-2.2 All F-scenarios of §2.4 except F-KOD-4 (LSP) and the v2-hub variant of F-LINK: review/diff accept (F-REV-1..6), projects, jobs, phone with the fake phone, two v3 hubs, preview and agent browser.
- T-2.3 Buffer: property tests for selective undo and hunk accept/reject; fuzz targets nightly; encoding and line-ending round-trip corpus; files to 50 MB and 1 GB.
- T-2.4 **Jobs run-once test** (v2 + Preview on one machine).
- T-2.5 Pixel goldens nightly on the three reference machines; Linux E2E on X11 and Wayland (web islands are a G2 blocker).
- T-2.6 All budgets measured; 7 green nights on R-mac, R-win, R-linux; soak test green 7 nights.
- T-2.7 Package smoke tests for DMG, zip, MSIX (throwaway cert), tarball, snap; Turkish-locale run.
- T-2.8 OS-input suite C (IME, focus, notifications); accessibility suite B or the written manual script.
- T-2.9 Crash-free rate computed with the minimum-sample rule; live tests (simulator, Docker) nightly.

### Before G3 (end of P3, open beta)
- T-3.1 **Parity file: every row green or `dropped` by the owner; ≤ 5% manual.**
- T-3.2 LSP tests against the five real servers plus the fake server; F-KOD-4; WASM grammar loading tests.
- T-3.3 **Compatibility matrix in CI:** the current store phone build's protocol (handshake v1 vectors, `PHONE_API` 3 and older) against the v3 hub; a v2 hub at a pinned tag as the other computer (F-LINK variant); Maestro flows against the real v3 hub.
- T-3.4 Import wizard tests on fixture VS Code, Cursor, VSCodium, Windsurf and v2 profiles, with the coverage report as a snapshot.
- T-3.5 **Cutover rehearsal as a scripted test:** VM with real-shaped v2 data → update to v3 → checks → rollback to v2 → checks, on three OSes; MSIX 2.x → 3.x upgrade keeps app data; the "v2 writes outside `~/.faustian`" list (08 risk 4) each has a check.
- T-3.6 deb install tests; Store flight install by hand; NVIDIA runner.
- T-3.7 MCP, CLI and URL scheme under Preview names (contract tests + one OS-input check).

### Before G4 (during P4, cutover)
- T-4.1 The full release lane on each rollout build; the parity report re-run on the release candidate; manual rows re-done on three OSes.
- T-4.2 **Identity takeover tests:** phones keep their pairing with the adopted hub key (fake phone with a v2 pairing fixture, and one real phone by hand); jobs alarm moves and runs once; `owner.json` guard makes a left-over v2 window stand down.
- T-4.3 **Kill switch and staged rollout** tested against a staging update feed: 10% → 50% → 100% buckets, stop, and restore-v2 path.
- T-4.4 Crash-free ≥ 99.5% at each step with the minimum sample; T3 photon report; no P0 bug open.

## 9. Effort and owner

| Item | When | Rough effort |
|---|---|---|
| Driver socket + island test script + `Harness` + scenes | P0 spike, P1 | 3–4 engineer-weeks, then upkeep |
| Re-pointing v2 hub and session tests; contract tests for the Rust MCP helper and CLI | P0–P1 | 3 weeks |
| CI lanes, lints, flake tooling, parity tooling | P1 | 3 weeks |
| F-scenarios (about 40), view snapshots, pixel goldens | P1–P3, with the features | part of each feature's work (about 15% of it) |
| Buffer property tests and fuzzing | P0–P2 | part of the editor stream |
| Platform and install tests, cutover rehearsal | P2–P3 | 4 weeks |
| Reference machines (shared with 09) | P0 | hardware + 1 week set-up |

Total: about **12–15% of the ~36 engineer-months** in 00 §5, most of it inside feature work. These are unmeasured estimates. One engineer is the named owner of the test system and the flake report; the perf harness owner (09) may be the same person.

## 10. Open questions for the owner

1. **Is 12–15% of effort for tests accepted, with the driver, stub agent and parity file built in P0–P1 before features?** → Recommended: yes. It is what makes agent-written code safe to merge.
2. **The parity checklist as a hard gate:** may v3 replace v2 only when every row is green or dropped by you personally? → Recommended: yes; drops are your decision alone.
3. **Crash-free rate needs a count of clean sessions.** May opted-in builds send an anonymous "session ended cleanly" counter (no other data), and may the privacy page say so? → Recommended: yes for Preview; without it G2/G4 fall back to "no repeated crash open + soak test".
4. **A test account for real agent CLIs** (one paid seat per tool) for a small nightly live suite? → Recommended: one Claude Code and one Codex account at P2; stubs and recorded transcripts cover the rest.
5. **Self-hosted machines:** 09 asks for R-mac, R-win, R-linux. This plan also uses them for pixel goldens, OS-input tests and soak runs; from P3 an NVIDIA Linux box and a Windows arm64 device. Approve the hardware? → Recommended: the three at P0, the two more at P3.
6. **Screen-reader bar for tests:** scripted tree checks plus a 30-minute manual script per OS at G2 and G4, instead of automated VoiceOver/NVDA runs? → Recommended: yes (00 Q17 sets the product bar).
7. **Stop-the-line rule:** when flakes pass 1 per 200 runs, feature merges stop until fixed. Accept? → Recommended: yes, with your written waiver as the only exception.
8. **Human review load:** the list in §7.2 means a person reads every crypto, updater, migration, `unsafe` and large PR. Is the Rust reviewer of 00 Q15 also this person? → Recommended: yes, plus one more engineer for the non-Rust parts.
9. **Should v2's own tests be cleaned of sleeps now**, in the v2 repo, so the carried-over suite starts stable? → Recommended: only for files that flake today; the rest are fixed when re-pointed in P1.
10. **Mobile store builds:** the gate "today's phone app works against the v3 hub" (G3) is tested by protocol vectors and simulator flows. Do you also want a manual check with the real store/TestFlight build on a real phone at G3 and G4? → Recommended: yes, 15 minutes each.

## Sources

v2 files read (read only): `extension/test/run.js`, `stub-agent.js`, `fakes.js`, `machines-fakes.js`, the header comments of `shell.test.js`, `shell-kod.test.js`, `machines-ui.test.js`, `sleep.test.js`, `session-crash.test.js`, `phone-ask.test.js`, `agent-browser.test.js`, `pair-method.test.js`, the file list of `extension/test/` and `extension/test/fixtures/`; `build/windows/smoke.js`, `build/linux/snap-smoke-cdp.js`; `.github/workflows/windows.yml`, `mobile.yml`, `retry.yml`; `mobile/package.json`, `mobile/.maestro/01-pair.yaml`, `mobile/scripts/e2e.js`, `mobile/scripts/fake-computer.js`; `docs/features.md`. Counts (59 test files, 239 sleeps, 138 `until` polls) are from `ls` and `grep` on 23 Dec 2026.

Plan files: 00 (§2, §5 gates, R3–R10, Q15–Q41), 01 §6, 04 §8, 05 (§2, §4, "Tests to keep or add"), 08 (§4–§9), 09 (§3–§4).

External:
- [G1] GPUI test contexts (`TestAppContext`, `VisualTestContext`, `simulate_keystrokes`, `run_until_parked`): https://docs.rs/crate/gpui/0.2.2/source/src/app/test_context.rs · https://git.secluded.site/zed/blob/v0.219.5/crates/gpui/src/app/visual_test_context.rs
- [G2] Community note that GPUI's test scheduler tracks its own timers but not `smol::Timer`: https://skills.sh/cnwzhu/gpui-skills/gpui-testing (secondary source; verify in P0)
- [G3] Zed's screenshot tests (render to a Metal texture, baselines, macOS and Screen Recording permission): https://git.secluded.site/zed/commit/8c0b088366545e5050711066a4be666266f28110 · https://zed.dev/docs/development/macos
- [A1] AccessKit (accessibility tree for Rust UI toolkits; AX, UI Automation, AT-SPI adapters): https://accesskit.dev
- [N1] cargo-nextest: https://nexte.st/ · [N2] retries and flaky reporting: https://nexte.st/book/retries
- [P1] proptest: https://proptest-rs.github.io/proptest/ · [P2] cargo-fuzz, Rust Fuzz Book: https://rust-fuzz.github.io/book/ · [P3] insta: https://insta.rs · [P4] cargo-mutants: https://mutants.rs
- [T1] tokio paused time for tests: https://docs.rs/tokio/latest/tokio/time/fn.pause.html
- Maestro (mobile UI flows): https://docs.maestro.dev
- Node test runner mock timers: https://nodejs.org/api/test.html#timers

Not verified here and marked as P0 checks in the text: GPUI rendering to an image on GitHub-hosted runners (since answered by T-0.2, §2.3); the state of GPUI's AccessKit support (00 R3); whether GitHub keeps offering Intel macOS runners (the plan uses Rosetta 2 plus one real Intel machine either way).
