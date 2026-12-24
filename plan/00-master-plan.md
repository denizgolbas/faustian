# 00 · Faustian v3: the master plan

*Synthesis of plan/01–10. Planning only: nothing here is built yet, and nobody starts building from this document without the owner's go at gate G0.*

## Round 2

Round 2 deepened five topics: [11-cli-deep.md](11-cli-deep.md) (new), [04-editor-core-deep.md](04-editor-core-deep.md), [05-agents-terminal-hub-deep.md](05-agents-terminal-hub-deep.md), [03-ui-stack-deep.md](03-ui-stack-deep.md) and [08-platforms-release-deep.md](08-platforms-release-deep.md). Their conflicts are settled in **[12-round2-decisions.md](12-round2-decisions.md)**, and this plan has taken those decisions in. The main changes:
- the CLI is a first-class stream (§11);
- there is one exit-code table and one protocol schema;
- B4 is split and B19–B29 are new;
- seven round-1 decisions changed (§3 C15–C21);
- the effort is now ~65 PM.

## Summary (5 lines)

1. **Decision:** v3 is a native **Rust** app drawn with **GPUI** (Zed's Apache-2.0 UI framework). Web content stays only as **islands** (system web views): the preview browser, and, in v3.0, today's shell areas and chats, reused almost as they are.
2. **Fork or build:** **build on permissive parts, fork nothing.** Zed's editor crates are GPL-3.0 and would end Faustian's MIT licence. We take GPUI, `gpui_sum_tree`, tree-sitter, `alacritty_terminal`, `portable-pty`, the ACP crate and similar Apache/MIT crates, and we write the editor, the agent review, the shell and the bridge to the hub.
3. **Plugins:** v3.0 has **no third-party plugin system and never a VS Code extension host**. Language support is built in (tree-sitter + LSP + a server registry), agents extend through MCP, and VS Code themes, settings and keymaps are imported as data. A WASM plugin system (Wasmtime + WIT) follows in v3.1.
4. **Process model:** the hub becomes the one long-lived daemon (`faustiand`) that owns every agent session, every terminal, the chat transcripts and the agent change sets. The app is one more client, like the phone and the **`faustian` CLI, which is a first-class client: every feature works from it, with JSON, fixed exit codes and no window** (§11). The alpha and v3.0 hub is the proven **Node hub as a Node SEA** on a pinned, shipped runtime. **A Rust hub is written in parallel from day one** and replaces it in one switch when the oracle suite is 100% green. No mixed (Rust + Node child) hub ever ships (plan/13 "Karar: hub dili"). Three parts are Rust from day one: **one shared `faustian-mcp`**, the **`faustian-term`** PTY sidecar, and the agent browser driver.
5. **Path:** six phases (P0 spikes → P1 skeleton, internal → P2 Kod and closed beta → P3 open beta → P4 cutover to 3.0 → P5 v2 sunset), each behind a written go/no-go gate. v3 ships beside v2 as **"Faustian Preview"** and takes v2's identity only at cutover. Effort (09's estimate, revised with the round-2 task tables, plan/12 §8): **about 65 person-months with coding agents (range 50–80), roughly 21–22 months for 3 engineers or about 17 for 4**, plus 5–8 person-months of v2 upkeep in parallel. **v3 may replace v2 only when an "every v2 feature still works" checklist (`acceptance/v2-parity.yaml`) is green** (10).

---

## 1. The decisions

| Question | Decision | Runner-up (when to switch) | Source |
|---|---|---|---|
| Language | **Rust** for the app, editor, terminal, PTY, updater and every new native helper. TypeScript stays only in the web islands, the phone app and the Node SEA hub until the switch; the Rust hub is built in parallel and switched in one go when the oracle is 100%. No third language of our own (no Go, Zig, C++, Swift beyond OS glue). | C# Native AOT + Avalonia, if GPUI fails its checks **and** the owner prefers one managed language | 02 |
| UI stack | **GPUI** natively for the window, top bar, tabs, editor, terminal, simulator frames; **system web views** (WKWebView, WebView2, WebKitGTK) as islands for the shell areas, chats (**one web view per visible chat pane, at most 6 live**, 03-deep) and the user's preview | **Tauri v2** (same Rust core, all-HTML UI), then Electron + Rust core as the last fallback | 03 |
| Fork / embed / build | **Build** on Apache/MIT parts. Read Zed for design only, never copy GPL or AGPL code. Neovim only as an optional mode later | Fork Zed **only** if the owner accepts GPL-3.0 for good | 07 |
| Editor core | Our own rope on `gpui_sum_tree`, anchors, an **author-tagged operation log** (user / which agent / LSP / disk), per-hunk accept/reject/ask, a review-all multi-buffer. Agent change sets live in a **hub-owned review ledger** (v1 in P1), and buffers replay it, so review works with the app closed. Files over 50 MB are read with **`pread`**, not mmap | Start on Ropey 1.6 behind a `TextStore` trait if M0 is slow | 04, 04-deep |
| Agents and hub | `faustiand` owns sessions, **transcripts with paging**, **terminals (`faustian-term`)** and the review ledger; one shared **`faustian-mcp`**; app joins `hub.sock` in a new `ui` role; ACP stays the only agent transport; today's phone and computer wire protocols are kept unchanged | Hub in Rust from day one (now a parallel track; switch by the oracle criterion) | 05, 05-deep |
| CLI | **First-class client** (Rust, one binary that is also `faustian-mcp`). Every op has a CLI form, checked in CI; every v2 command keeps working; `faustiand` runs headless for servers and CI; one exit-code table (11 §4.4) | — | 11-deep, plan/12 |
| Agent browser | A Chromium (user's Chrome/Edge, else Chrome for Testing) started **by the hub** over CDP, one in-memory profile per chat, frames shown in the preview. The user's own preview is a system web view that agents never drive | Bundled CEF for the preview (≥100 MB more) | 05, 03 |
| Plugins | None in v3.0; WASM (Wasmtime + WIT, capabilities, Git-based registry) in v3.1; never a VS Code extension host | Extism if the core language changes | 06 |
| Release | Side-by-side "Faustian Preview" identity, then in-place cutover. **Per-platform release lanes** (three Mac runner pools; Linux signing as the fallback); our own Ed25519-signed, **resumable updater with progress and deltas**; opt-in crash reports; a **V2G guard release** before any public v3 build; Linux Preview on the tarball until P4 | — | 08, 08-deep |
| Shell | **Settled:** the shell is the interface. It is on by default in v2 since PR #79 (`faustian.shell.enabled` = true, ships in v2.0.0-beta.20). v3 carries only the shell; the old activity-bar trees, status bar items and menus are not ported | — | coordinator; supersedes 01 §7 Q3 |

**Why "fastest" is met:** start, memory and frame time are set by the native app (Rust, no garbage collector, GPU text). The hub is I/O-bound and small (11–15 MB today, 05 §9); the agents' own processes dominate memory and are outside our control. The largest memory win for users is removing the per-chat Node helpers (~50 MB each today) and the per-window extension hosts (05 §1, §9).

## 2. Architecture in one picture

```
                    ┌──────────────────────── Faustian app (Rust, one process, many windows) ────────────────────────┐
                    │  GPUI: window · top bar · tabs/splits · command bar · notices · settings · key map              │
                    │  ┌──────────── Kod (native) ─────────────┐   ┌──────── web islands (system web view) ─────────┐ │
                    │  │ editor view · diff · review-all       │   │ shell areas: Pano, Ajanlar, Projeler, İşler   │ │
                    │  │ buffer = rope(sum-tree)+op log+anchors│   │ chats: one web view per visible pane (≤ 6)    │ │
                    │  │ tree-sitter · LSP client · search     │   │ user's preview browser (agents never drive it) │ │
                    │  │ file watcher with agent attribution   │   └────────────── postMessage shim ───────────────┘ │
                    │  └───────────────────────────────────────┘   terminal view (draws faustian-term's screens)     │
                    │  simulator frames as GPU textures · updater · crash handler                                      │
                    └───────────────────────────────┬──────────────────────────────────────────────────────────────────┘
                                                    │ hub.sock, UI protocol v4 (role "ui"), schemas: chat-items, ops
 phone app (Expo) ── HTTP/WS :47321, handshake v1 ──┤
 other computers ─── handshake v2 / WIRE 1 ─────────┤
 faustian CLI (Rust), MCP clients ──────────────────┤
                    ┌───────────────────────────────┴──────────────────────────────────────────────────────────────────┐
                    │ faustiand (the hub; alpha = Node SEA · Rust hub in parallel, one switch by the oracle)               │
                    │ agent sessions (ACP) · permission cards · transcripts (paging) · review ledger · jobs · docker    │
                    │ devices · usage · phones · peers · Link                                                         │
                    └──────┬──────────────────────┬───────────────────────┬──────────────────────┬─────────────────────┘
                           │ ACP over stdio       │ ACP / HTTP / relay    │ CDP pipe             │ tools, PTYs
                   agent CLIs / npm adapters   faustian-mcp (Rust,     Chromium for the       faustian-term (Rust, every PTY),
                   (claude, codex, gemini, …)   one shared server)      agent browser          cloudflared, simctl/idb, adb, docker
```

Rules that hold the picture together:
- **The buffer and the UI share one process and one thread model** (Xi's lesson, 07 §3.5). Agents, LSP servers and the hub are separate processes.
- **The app never spawns agents.** Only the hub does (05 §2).
- **Everything that points into text is an anchor; every edit has an author** (04 §2).
- **One schema source per protocol**, checked into the repo and generated into JS (hub), Rust (app, `faustian-mcp`, CLI) and TypeScript (phone, islands): `schema/hub/` (envelope, ops per area, events) and `schema/chat-items.json` (plan/12 §6). **Every op has a CLI form**, and the CLI's exit codes come from one table (11 §4.4).
- **Data stays in `~/.faustian`** in the same formats, so v2 and v3 are interchangeable on disk after cutover (05 §7, 08 §6).

## 3. Contradictions between the topic files, and how this plan resolves them

| # | Files disagree | Resolution |
|---|---|---|
| C1 | **Day-one editor scope.** 01 and 07 put a *read-mostly* code view first and the full editor after day one; 04 makes a full editor with LSP its M1 (4–5 months, 2–3 engineers). | Split by gate. **P2 (closed beta)** needs 01's reduced Kod **plus** 04's agent-aware buffer and review (that is the product). **P4 (cutover)** needs 04's M1 LSP core (diagnostics, hover, go-to, completion, rename, format), because v2 users have LSP today through VS Code and would lose it. 04's M2–M3 come after 3.0. "Open in VS Code / Zed" stays as the exit. |
| C2 | **Debugger.** 06 lists a DAP client in v3.0; 04 drops DAP from v3.0. | **No DAP in v3.0** (04). It is a large UI surface, users mostly let agents run code, and the Rust DAP crates are immature. Revisit after 3.0 on demand. |
| C3 | **Grammars and TextMate.** 04 bundles ~20 tree-sitter languages and drops TextMate; 06 bundles ~30, downloads WASM grammars for the rest, and keeps TextMate as a fallback. | **~20 bundled at P2, WASM long-tail grammars before P4** (04's M2 item, pulled forward because 06 is right that users expect breadth). **No TextMate in v3.0**; reconsider with the v3.1 plugin system. |
| C4 | **Preview browser engine.** 03 offers system web views with automation rebuilt on script injection, or CEF; 05 proposes a hub-owned Chromium over CDP for agents. | Take **05's split**: the *agent* browser is hub-owned Chromium over CDP (same on all OSes, automation like today); the *user's* preview is a system web view. No CEF bundle unless WebKitGTK fails on Linux (08 risk 2). |
| C5 | **v2 and v3 on one machine.** 05 has a v3 hub share `~/.faustian/remote/hub.sock` with v2 windows (protocol 4, ignore `quit`); 08 gives Preview its own data root, socket, key, CLI and URL scheme and never shares live data. | **08 wins for P1–P3:** separate `~/.faustian-preview` root and socket, import instead of sharing. 05's protocol-4 rules still apply at cutover and to **remote** v2 peers (phones on handshake v1, computers on WIRE 1). A v2 guard release with `owner.json` handles any v2 window left after P4. |
| C6 | **Shell on or off.** 01 says `faustian.shell.enabled` defaults to `false`. | **Outdated.** PR #79 made it default `true` on main (v2.0.0-beta.20). The shell is the interface; 01's open question 3 is closed. |
| C7 | **Size of the shipped Node.** 05 quotes "233 MB on disk / 100+ MB"; 08 measured 39 MB compressed and 121 MB on disk per arch; 02 cites ~60 MB for Bun. | Use **08's measurement** (39 MB compressed / 121 MB on disk per arch) as the planning number; confirm with Node SEA builds in P0. |
| C8 | **Terminal library.** 02 mentions libghostty-vt (Zig-built), 05 picks `alacritty_terminal`, 07 leaves both open. | **`alacritty_terminal`** (Apache-2.0, stable, used by Zed). No Zig compiler in our build. Revisit libghostty-vt when its API is stable. |
| C9 | **Effort.** 01: 24–42 person-weeks to day one (assuming an *embedded* web editor); 04: M1 alone 4–5 months × 2–3 engineers; 05: ~14 weeks for hub work; 03: 2–4 weeks to rehost the shell; 09: ~55 person-months with agents (40–70), 18–20 months for 3 engineers. A first draft of this plan summed the streams to ~36 em / 12–16 months. | **09's estimate is adopted.** The 12–16-month draft added the topic estimates, which each assume their stream runs alone and count no integration, review, device testing, Store work or perf harness; it also implicitly assumed agents double output. 09 prices all of those, applies a measured 1.25× agent gain (METR, DORA) only to coding-heavy work, and lists v2 upkeep separately. 01's figure assumed Monaco-class embedding, which the GPUI decision replaces with our own editor. **Plan on 18–20 months with 3 engineers (14–16 with 4).** *Round 2 raised this to ~65 PM: 21–22 months with 3, about 17 with 4 (§5, plan/12 §8).* The fastest honest lever is scope, not more agents: ship P2 with the read-mostly code view and move editor M1 to 3.1, saving ~8–10 PM (09 §6). |
| C10 | **Text crate.** 04 recommends our rope on `gpui_sum_tree`, with Ropey as a stop-gap; 07 says "04 decides". | 04 decides: `gpui_sum_tree` + our rope, measured in the P0 editor spike. Ropey only if the spike misses its budgets. |
| C11 | **Windows Store timing.** 03 asks whether the Store is needed for the first v3 release; 08 makes MSIX the main Windows channel. | Store **is** the main Windows channel at cutover (it is the only free signing path for this publisher, 08 §4.2). Before that, a separate "Faustian Preview" Store product. MSIX validation is a P0 gate item. |
| C12 | **Accessibility.** 01 calls it must-have over time; 03 says GPUI's screen-reader support is unproven. | Spike in P0. Web islands keep full support. Native parts (editor, terminal, top bar) must at least announce focus and text before **P4**; full support is a post-3.0 goal unless the owner decides otherwise (Q-UI1). |
| C13 | **Cost of testing.** 10 prices tests at "12–15% of the ~36 engineer-months in 00 §5", which was this plan's first draft; 00 now uses 09's ~55 PM. | 12–15% of 55 PM is **~7–8 PM**, most of it inside feature work (about 15% of each feature, which 09's per-phase numbers already include). The **dedicated test tooling** in 10 §9 (driver and harness, re-pointing v2's tests, CI lanes and flake tooling, platform and install tests, ~13–14 engineer-weeks ≈ 3–4 PM) is only partly in 09's figure (09 counts the perf harness and perf CI). **Add ~3 PM: plan on ~58 PM**, still inside 09's 40–70 range. Calendar is unchanged if the test owner is one of the 3 engineers from P0. |
| C14 | **Stub agent.** 09 §4 asks for a Rust port of the stub agent for the bench harness; 10 keeps the Node stub for hub tests and adds a Rust build only when needed. | **10 wins:** one written script language, the Node stub first, a Rust build of the same language only when the perf harness needs one without Node start cost. Both are tested against the one spec. |
| C15 | **Exit codes (round 2).** 11 used 9/10/11 for no-window/protocol/conflict; 05 used 9/10 for limit/auth; 04 used 9/10 for conflict/pending; 03 had its own table (4 = no UI). | **One table, owned by 11 §4.4:** 9 `no-window`, 10 `protocol`, 11 `conflict`, **12 `limit`, 13 `auth`**, 124 for a timed-out wait (no "pending" code). The other docs now point at it (plan/12 §1). |
| C16 | **Budget numbers (round 2).** 11 proposed B19 for the CLI; 04 proposed B19–B23 for diff and review; 05 named H-B1…H-B5. | **B19 = CLI, B20–B24 = editor, B25–B29 = hub paging; B4 and B5 split into a/b/c** (plan/12 §3, 09). |
| C17 | **Chat web views.** Round 1: one shared web view with iframes. 03-deep: one web view per visible pane (the grid needs it; nested frames broke copy/paste; ~+13 MB per chat). | **03-deep wins:** at most 6 live, warm and frozen states, a 195 MB island budget inside B14; S3 confirms, with the native chat log as the fallback. |
| C18 | **Terminals and MCP.** Round 1: terminals in the app; one small MCP helper per chat. 05-deep: `faustian-term` beside the hub; one shared `faustian-mcp`. | **05-deep wins.** Terminals survive app crashes and hub upgrades and are reachable from the CLI and (read-only, P3) the phone. |
| C19 | **Where change sets live.** Round 1: persisted in M2, app-side. 04-deep and 11-deep: a hub-owned ledger in M1, so review works from the CLI and headless. | **Ledger v1 in the hub in P1** (`changes.*` ops; not `review.*`, which v2 uses for project items). |
| C20 | **Huge files.** Round 1: mmap viewer. 04-deep prototype: `pread` is as fast with ~16 MB and none of mmap's failure modes. | **`pread` block cache**; mmap stays an option behind a trait. |
| C21 | **Snap for Preview.** 11-deep: a `faustian-preview` snap in P1. 08-deep: tarball until P4. | **Tarball until P4** (deb from P3); the snap is built and installed in CI from P3 and published as `faustian` at P4 (plan/12 §5). |

## 4. Performance budgets

*From 09-performance-budgets.md.* The budgets below are **hard gate values at G2** (recommended answer to 09 Q6), measured on the reference machines **R-mac** (MacBook Air M1, 8 GB), **R-win** (4-core x64 laptop, 16 GB, Windows 11) and **R-linux** (same class, Ubuntu LTS, Intel iGPU, Wayland). v2 numbers were measured on a much faster M5.

| # | Metric | v2 today (M5) | v3 gate (R-mac) | Win / Linux gate |
|---|---|---|---|---|
| B1 | Cold start to first full frame with the restored layout | 791 ms workbench / 1294 ms agent UI | **≤ 300 ms** | ≤ 450 ms |
| B2 | Visible chat live (log drawn, composer accepts input; hub running) | ~1.3–1.9 s | ≤ 500 ms | ≤ 700 ms |
| B3 | First launch after install to first frame | 1203 ms | ≤ 600 ms | ≤ 900 ms |
| B4a/B5a | Typing (small / 100k-line file), input event → GPU submit, CPU (drawn on input) | — | **p95 ≤ 2 ms** | same |
| B4b/B5b | Same, input event → frame presented **at 120 Hz** | p95 12 / 15 ms | **p95 ≤ 10 ms**, max ≤ 25 ms | — (60 Hz panels) |
| B4c/B5c | Same at 60 Hz: ≤ one refresh + 2 ms | — | p95 ≤ 18.7 ms | p95 ≤ 18.7 ms |
| B6 | Typing in the chat composer | not measured | p95 ≤ 16 ms | ≤ 16 ms |
| B7/B8 | Scrolling a 100k-line file / a 5,000-item chat | 1 frame > 25 ms; p99 16.6 ms | **0 dropped frames at 120 Hz**, CPU frame p95 ≤ 4 ms | 0 dropped at 60 Hz |
| B9–B11 | 1 GB log (`pread` viewer): first screen / jump to end, full search / memory added | 7.8 s / — / +1.5 GB | **≤ 500 ms** / ≤ 300 ms, ≤ 2 s / **≤ 100 MB** | ≤ 800 ms / same / same |
| B12 | Editable file limit (50 MB) highlighted, first frame | — | ≤ 300 ms, memory ≤ 2× file | — |
| B13 | Idle memory, whole tree incl. hub | 642 MB | **≤ 150 MB** | ≤ 200 MB |
| B14 | 5 awake chats, editor-owned processes only | ~1.4 GB | **≤ 400 MB** | ≤ 500 MB |
| B15 | 5 awake Claude chats, whole tree | ~3.5 GB | ≤ 2.3 GB | — |
| B16 | Idle CPU, 5 idle chats, background | — | ≤ 0.5% of a core, ≤ 10 wakeups/s | same |
| B17 | Longest UI-thread block in any scenario | unbounded (keychain hang) | ≤ 50 ms (≤ 16 ms while typing/scrolling) | same |
| B18 | Download per arch | 210–230 MB | ≤ 130 MB, no CEF | — |
| B19 | CLI: binary size; `chat list --json` with the hub warm (also `--version` ≤ 5 ms, shared MCP ≤ 25 MB for 5 chats as targets) | 0.05–0.13 s per command | **≤ 6 MB; p95 ≤ 30 ms** | p95 ≤ 50 ms |
| B22 | Review-all, 500 files / 10,000 hunks: first frame; scroll; memory | — | **≤ 200 ms; 0 dropped at 120 Hz; ≤ 150 MB** | 0 dropped at 60 Hz |
| B23 | ACP edit event → hunk visible | — | **≤ 100 ms** | same |
| B27 | Phone opens a 1,800-item chat: first frame on LAN / through a tunnel | 15–20 s | **≤ 1.0 s / ≤ 2.0 s** | same |

Targets, not gates (09 §3): B20 (hunk bookkeeping per keystroke ≤ 0.05 ms), B21 (full diff ≤ 100 ms), B24 (`changes list` / `diff --stat`), B25–B26 and B28–B29 (hub paging size, CPU, streaming bytes, event-loop blocks).

How they are enforced (09 §4):
- **One bench harness built into the app** (`faustian --bench <scenario>`), with stub agents and OS-level timestamps, built in **P0 before any product code**, plus the same scenarios as a CDP script against v2 for side-by-side numbers.
- **T1** every PR: instruction-count micro-benchmarks (fail at +5%) and a coarse wall-time smoke on hosted runners (fail at +50%). **T2** nightly on dedicated reference hardware (fail at budget breach or +10% vs a 7-day baseline; a breach blocks the next tag). **T3** key-to-photon check (Typometer or a 240 fps camera) before every gate G1–G4.
- **G2 needs every gate value met on all three reference machines for 7 nights in a row.**
- **Architecture rule from day one:** the UI thread never waits on disk, the keychain, the network or a child process; debug builds carry a watchdog that fails tests at 50 ms (B17). v2 hung forever on a keychain dialog in 09's runs.
- Budgets that matter most for "fastest": B1, B4, B9, B13, B14, B27. The ones at most risk:
  - B14: web islands start helper processes. Round 2 has one web view per visible chat pane, at most 6 live, with warm and frozen states under a 195 MB island budget (03-deep §4.8). S3 measures it, and the native chat log is the fallback.
  - B4 on Windows/Linux iGPUs. B4 is now measured as CPU per keystroke (B4a) plus presented time at 120 Hz and 60 Hz.

## 5. Phases, deliverables, gates and effort

Team assumption: **3 engineers** (one of them a strong Rust reviewer) working with coding agents; the owner signs every gate. Effort is in person-months (PM) **with agents**, from 09 §6 (1.25× gain on coding-heavy work only). Durations overlap where streams run in parallel.

### P0 · Decide and spike (3–3.5 months, ~9 PM, no users)

Throwaway code only, in a separate repository. Each spike records numbers in the plan folder.

| Spike | Proves | From |
|---|---|---|
| S1 GPUI window with a web-view island | resize, focus in/out, IME in the island, mixed DPI, Linux X11 + Wayland | 03 |
| S2 Screen readers in GPUI | VoiceOver, Narrator/NVDA, Orca on a list, button and text field | 03 |
| S3 Today's shell + six chats, **one web view per visible pane** | memory per real chat island (≤ 35 MB on R-mac, else the native chat log), `chats-5` under B14, first paint and frozen → live against v2 | 03-deep |
| S4 Editor core | sum-tree rope + anchors + op log; selective undo and `apply_at`; ledger replay; 100 MB file; 10 cursors; tree-sitter reparse on a snapshot; **1 GB viewer with `pread`**; **typing probe at 120 and 60 Hz (B4a–B4c)**; numbers vs 09 | 04-deep |
| S5 Hub as a Node SEA inside the app bundle (single-instance lock); **one shared Rust `faustian-mcp`** over ACP, HTTP and a stdio relay; the **oracle harness** runs v2's black-box hub tests unchanged with `--hub=node|rust` | v3.0 process model | 05-deep |
| S6 PTY sign-in card in **`faustian-term`** | `portable-pty` + `alacritty_terminal` on all three OSes; a PTY survives its owner's restart | 05-deep |
| S7 CDP agent browser | `read_page` and `click_element` on a hub-owned Chromium | 05 |
| S8 Release plumbing | signed + notarized hello-world for 6 targets from CI, **published per platform**, with **three Mac pools** (first finisher uploads) and Linux `rcodesign` signing as the fallback; MSIX through WACK; classic snap built in CI (not published before P4); updater swap + Ed25519 check | 08-deep |
| S9 MSIX breakaway | `npm i -g` and `setx` from a packaged app with the desktop-app breakaway policy, also through ConPTY | 08 |
| S10 Simulator frames as a GPU texture | CPU at 15 fps against today's preview | 03 |
| S11 Turkish and CJK input | GPUI text field and web island on all three OSes | 03 |
| S12 Bench harness, v2 baseline and reference hardware | `faustian --bench` scenarios, stub agents, OS timestamps; v2 measured by the same scenarios; R-mac/R-win/R-linux set up as self-hosted runners | 09 |
| S13 **Rust CLI** against the SEA hub; v2 CLI golden corpus; Windows pipe, MSIX alias and Ctrl+C; local auth cookie | the CLI stream's base on 3 OSes (`--version` ≤ 5 ms, `chats --json` ≤ 30 ms) | 11-deep |
| S14 **Paging prototype and the one schema pipeline** | a real 1,800-item chat opens with ≤ 64 KB first page; `link/ops.js` exported to `schema/hub/`, generated into Rust, TS and JS | 05-deep, 11-deep |
| S15 **Resumable updater, per-file deltas, crash capture** | resume after a cut losing ≤ 8 MB; progress every 250 ms; deltas ≤ 15–45% of full; minidumps on 3 OSes | 08-deep |

**v2 side, in parallel (not gated by G0):** the **V2G guard release** (never cross a major, honour `owner.json`, export hook, job ownership, **progress and resume in v2's own updater**) and the v2 file inventory for migration. It must be live before any public v3 build, and we plan it for G1 (08-deep §2.9).

**Tests in P0 (10 §8):** the driver spike (a test-only automation socket that queries, clicks, types and waits on events, on all three OSes, joined to S1); the headless-rendering answer for GPUI view tests on hosted runners; proptest and one fuzz target with S4; the oracle harness `--hub=node|rust` (S5); the stub-agent script language written down; the bench harness and v2 baseline (S12); install smoke scripts, WACK and scripted breakaway checks (S8, S9); an accessibility-tree probe (S2); and the skeleton of `acceptance/v2-parity.yaml`.

**Gate G0 (go to build):** S1, S4, S5, S8, S12, S13 and S14 pass on all targets; S3 is under or near B14, with a real chat island ≤ 35 MB on R-mac (or the fallback chosen); S2 has a written answer (and the owner accepts it); the S4 report has go/no-go per budget including B4a/B4b; MSIX passes WACK; the breakaway answer is known; release build time per Mac pool measured; the owner has answered the blocking questions in §7 and plan/12 §10 (marked ★). **No-go →** if GPUI fails S1 or S2 badly, switch to Tauri v2 (same Rust core) and re-plan Kod as a web editor; if the owner wants GPL, re-open the Zed fork option.

### P1 · Skeleton, internal (≈7.5 months, ~22 PM, owner only)

Deliverables:
1. Rust workspace with many small crates, pinned toolchain and GPUI, `cargo-deny` licence allow-list, the "no GPL/AGPL copying" rule in the agent instructions from the first commit (07 §7).
2. App window, native top bar, tabs, command bar, notices/pickers/prompts, settings store with schema, key map, OS file dialogs, light and dark on `tokens.css` (01 §2.1–2.8).
3. Shell areas and chats rehosted in web islands (**one web view per visible chat pane**, island manager with live/warm/frozen states and a budget, bridge v1 schema, freeze service, crash recovery), custom asset scheme and new CSP (03-deep §4).
4. `faustiand`: sessions move into the hub; `ui` role; UI protocol v4; **one schema source** (`schema/hub/`, `schema/chat-items.json`) with code generation; `faustian-proto` and `faustian-link`; **transcript store with paging and deltas**; session state machine, permission cards v3, persistent queue, limit and balance handling; handover, crash recovery and upgrade in place (05-deep).
5. **One shared Rust `faustian-mcp`** (05-deep §5), and the **CLI stream's P1 work**: every v2 command, headless `faustiand`, service install, term/mcp/call/events, accounts, settings, updates, completions, PATH install, the v2 contract suite and the headless E2E lane (§11).
6. **`faustian-term`**: all PTYs beside the hub, the sign-in card and the terminal drawer (05-deep §6).
6a. **Review ledger v1** written by the hub and the `changes.*` ops in the schema (04-deep §4), so P2's review, CLI and MCP build on one format.
7. Preview identity: `dev.faustian.preview`, `~/.faustian-preview`, own socket, CLI `faustian-preview`, URL scheme `faustian-preview://`; importer from `~/.faustian` that never writes v2's files (08 §2, §6.2).
8. **Release pipeline with per-platform publish** and three Mac pools; our own updater with a two-level Ed25519 key chain, **resumable downloads with progress, staged swap and deltas**; opt-in, scrubbed crash reporting with symbol upload; Preview packages (Linux tarball, MSIX) and release smoke tests (08-deep §3).
9. **V2G guard release** (2.x, started in P0): no cross-major updates, honour `owner.json`, export hook, job ownership, v2 updater progress. Must be live **before G1** (08-deep §2.9).
9a. **Migration spec** (08-deep §2): additive-only rule, account folders referenced in place, `faustian migrate plan|import|status`, VS Code state import, job move with run-once, a rehearsal skeleton.
10. **Perf CI tiers T1 and T2** running against §4's budgets; UI-thread watchdog in debug builds (09 §4).
11. **Test system (10 §8, T-1.x):** CI lanes (PR fast ≤ 8 min, PR full ≤ 25 min, nightly ≤ 3 h); agent test rules, sleep lint, "no test, no merge" check and quarantine from the first product commit; the oracle suite (v2 black-box hub tests with `--hub=node|rust`, the headless E2E lane, the CLI column of `v2-parity.yaml`) green on the Node hub and run nightly on the Rust hub; schema golden test across JS, Rust and TypeScript; the E2E `Harness` with scenes and the first functional scenarios (chats, permission cards, accounts, life cycle); text-snapshot view tests and Playwright runs of the island pages; import, updater, crash-reporter and PTY tests.

**Gate G1:** owner uses Preview daily for 2 weeks for real chats; import from a real `~/.faustian` changes nothing in v2's files (hash check); crash reports work end to end; auto-update proven over 3 releases on macOS, Windows zip and Linux, with resume after a cut; budgets B1, B3 and B13 met on R-mac; T3 key-to-photon report written; the P1 test lanes are green and the first functional scenarios pass on three OSes; **v2's `cli.test.js` and `machines-cli.test.js` pass against the Rust CLI on three OSes, the headless CLI lane is green and `ops_coverage` is green**; a terminal survives an app crash and a hub upgrade; the phone opens a 1,800-item chat in ≤ 1 s on LAN; **V2G is live**.

### P2 · Kod and closed beta (≈5.5 months, ~17.5 PM, invited users)

Deliverables:
1. Editor M1 core: buffer, selective undo by author, multi-cursor, files to 50 MB full and to 1 GB degraded, tree-sitter for ~20 languages, find/replace, soft wrap, IME, encoding and line-ending preservation (04 §3).
2. **Agent review:** agent change sets from ACP tool calls and the file watcher, recorded in the hub's ledger and replayed into buffers; inline hunks with Accept · Reject · Ask, review-all view, side-by-side diff against any base, agent marks and scrollbar markers (04 §3.9–3.10, 04-deep §3).
2a. **CLI P2:** `faustian changes …` and `faustian diff` (review with the app closed), project-item commands, devices, Docker, agent browser and preview commands, phone pairing by QR in a terminal, the test driver, B19 in CI, and the `faustian-server` bundle plus a container image (§11).
3. File tree with changed-only filter and agent badges; file finder; project search on ripgrep crates (01 §3.6, §3.11; 04 §3.8).
4. Agent browser complete (all 8 tools, screencast in the preview) (05 §5).
5. Jobs, Docker, Devices and Usage screens on the new host; jobs "move to Preview" flow with the run-once test (05 §4, 08 §6.4).
6. Permission cards as OS notifications (05 §3.4).
7. Closed beta through GitHub prereleases in the Preview repo and a hidden "Faustian Preview" Store listing.
8. **Tests (10 §8, T-2.x):** every `phase: P2` row of the parity file green (v2 frozen, its `PASS` list imported); the functional scenarios for review/diff accept, projects, jobs, the fake phone, two v3 hubs, preview and agent browser; buffer property tests and nightly fuzzing; pixel goldens nightly; Linux E2E on X11 and Wayland; an 8-hour soak test; package smoke tests and a Turkish-locale run; the OS-input suite (IME, focus, notifications) and the accessibility suite or its manual script.

**Gate G2:** the day-one parity list (01 §6, minus the old interface) is done; every P2 feature works headless from the CLI with `--json`; crash-free sessions ≥ 99.5% over 2 weeks; **every §4 gate value met on R-mac, R-win and R-linux for 7 nights in a row**; jobs run-once test passes; no open data-loss report; Linux web islands work on the chosen setups (08 risk 2); **every `phase: P2` parity row green**; soak test green 7 nights; crash-free rate counted only with the minimum sample (≥ 1,000 sessions from ≥ 30 installs per OS), else zero repeated crashes plus 7 green soak nights.

### P3 · Open beta (≈3.5 months, ~10 PM, everyone who opts in)

Deliverables:
1. LSP client with the M1 features (diagnostics, hover, go-to, references, completion, signature help, rename, format, code actions, symbols, inlay hints, semantic tokens) and a server registry (04 §3.6, 06 §4.1).
2. WASM-loaded grammars for the long tail (C3).
3. Import wizard: VS Code, Cursor, VSCodium, Windsurf and Faustian v2 settings, keybindings, snippets, themes (as data), with a coverage report (06 §4.2–4.3).
4. Phone `PHONE_API` 3 and the app reading `api`; compatibility matrix in CI (phone v1 vectors, a v2 computer) (05 §6).
5. deb repository (app and `faustian-server`); Store submission with final capabilities; G3 checklist of every place v2 writes outside `~/.faustian` (08 risk 4).
5a. **CLI distribution and polish:** Homebrew tap (cask and formula), winget manifests, Turkish CLI messages, the `cli-output.v1.json` compatibility check in the release lane, `settings import` from the CLI (§11).
6. **Tests (10 §8, T-3.x):** LSP tests against five real servers plus a scripted fake server; the compatibility matrix in CI (phone vectors, a v2 hub at a pinned tag as the other computer, Maestro flows against the real v3 hub); import-wizard snapshot tests; **the cutover rehearsal as a scripted test** on three OSes (v2-shaped data → v3 → checks → rollback → checks; MSIX 2.x → 3.x keeps app data).

**Gate G3:** **every parity row green or dropped by the owner, at most 5% manual**; 4 weeks with no data-loss or sign-in-loss report; today's phone app works against the v3 hub with no update; MCP, CLI and URL scheme work under Preview names; `faustian` installs from Homebrew, winget and apt and passes the schema-compat check; Store accepts the submission; cutover rehearsal (update and rollback) passes on VMs with real v2 data.

### P4 · Cutover to Faustian 3.0 (≈1.5 months, ~3.5 PM)

Deliverables: v3 takes v2's identities (bundle id, Store product, snap `faustian` (first published here; Preview had no snap), `~/.faustian` with a pre-v3 backup and `schema.json`/`owner.json`, hub key so phones keep their pairing, jobs alarm, MCP launcher, CLI, URL handler); staged rollout 10% → 50% → 100% over at least a week; kill switch tested (08 §6.2, §9). **Tests (10 §8, T-4.x):** the full release lane on each rollout build; **the "every v2 feature still works" acceptance suite re-run on the release candidate**, with the manual rows redone on three OSes; identity-takeover tests (phones keep their pairing, the jobs alarm moves and runs once, a left-over v2 window stands down); staged rollout and kill switch against a staging feed.

**Gate G4:** the parity report on the release candidate is green; crash-free ≥ 99.5% at each step (minimum-sample rule); fewer than 2% restore v2; no P0 bug open.

### P5 · After 3.0 (ongoing)

- v2 gets security fixes for 3 months, then its updater points to v3 (08 §9).
- Editor M2–M3: multiple LSP servers per file, sticky scroll, 3-way merge, minimap, vim mode (opt-in) (04 §4). Persisted change sets moved to M1 (the hub ledger), and the huge-file viewer uses `pread` (C19, C20).
- No module-by-module hub port. The Rust hub runs in parallel from P0 and replaces the Node hub in one switch when the switch criterion holds: oracle 100% on three OSes and headless Linux, an empty forwarding table, H-B5 and memory budgets met, and 3 consecutive Preview releases in shadow on the owner's daily use with zero regressions.
- WASM plugin API v0 in v3.1; sandboxed web panels in v3.2 (06 §5).
- Native chats, then the other shell areas, one at a time and optional (03).

### Effort summary

| Phase | Calendar (3 engineers) | PM with agents (09) | Gate |
|---|---|---|---|
| P0 | 3–3.5 months (round 1: 2.5–3) | ~9 (round 1: ~6) | G0 |
| D (design) | 6–8 weeks after G0, overlapping early P1 | ~2 | D-G |
| P1 | ~7.5 months (round 1: ~6) | ~22 (round 1: ~18) | G1 |
| P2 | ~5.5 months (round 1: ~5) | ~17.5 (round 1: ~16) | G2 |
| P3 | ~3.5 months | ~10.5 (round 1: ~10) | G3 |
| P4 | ~1.5 months | ~3.5 | G4 |
| P5 | 3 months part-time | ~1.5 | — |
| *of which the CLI stream (§11)* | *inside P0–P4* | *~6.5* | |
| **To 3.0** | **≈ 21–22 months with 3 engineers; ≈ 17 with 4** (round 1: 18–20 / 14–16) | **≈ 65 (range 50–80)** with test tooling and the design stream (round 1: ~60) | |
| v2 upkeep in parallel | until P4 | 5–8 | |

The range comes mostly from the editor's scope (R1) and the web islands' memory (R2). This plan places LSP in P3 rather than P2 (C1); that moves ~3–4 PM between the two phases but does not change the total.

**Round 2 moved the numbers** (plan/12 §8). The round-2 task tables alone come to ~38 person-weeks for P0 and ~85 for P1, against round 1's ~26 and ~78 for the whole phases. The growth comes from the CLI stream, paging, `faustian-term`, the shared MCP, the ledger moving to P1 and the release and migration detail.

**Recommended:** a 4th engineer from P1 who owns the CLI and hub-client stream; that brings cutover to about 17 months. Re-estimate at G0 with the spike numbers. Faster means less scope, not more agents (C9). Candidates to cut: the WPE probe, deltas until after GA, and Homebrew and winget until after 3.0.

## 6. Top risks

| # | Risk | Likelihood / impact | Mitigation | From |
|---|---|---|---|---|
| R1 | **The editor takes longer than planned** | High / high | Split by gate (C1); S4 spike first; "Open in VS Code / Zed" exit; keep scope to 04's M1 for 3.0 | 04, 07 |
| R2b | **Web islands miss the memory budget** with one web view per visible chat pane | Medium / high | S3 on 3 OSes; live ≤ 6, warm ≤ 2, frozen snapshots, 195 MB island budget; the native chat log as the fallback (C17) | 03-deep |
| R18 | **Contracts drift** between hub, CLI, MCP, phone and islands (names, exit codes, fields) | Medium / high | One schema source with generated code; `ops_coverage`, `schema-compat` and golden decode tests in CI; one exit-code table (plan/12 §1, §6) | 11-deep, 05-deep |
| R19 | **Mac runners stall releases** (beta.17–20 took 4–6 attempts each) | High / medium | Per-platform publish, three Mac pools, Linux signing fallback, a release Mac mini (08-deep §3.4) | 08-deep |
| R2 | **GPUI breaks its API or its owner changes direction** (Zed's closed Delta competes with us) | High for API breaks / medium | Pin versions, thin widget layer of our own, Apache licence lets us fork GPUI itself; Floem or `warpui` as fallbacks; Tauri as the stack fallback | 03, 07 |
| R3 | **Screen readers silent in the native parts** | Medium / high (could move the choice to Tauri) | S2 spike before G0; owner decides the bar (Q-UI1) | 03 |
| R4 | **Web view islands misbehave** (z-order, focus, IME; WebKitGTK on NVIDIA/AMD) | Medium / medium | S1 spike; overlay rule (nothing native drawn over a web view); CEF fallback for Linux at a size cost | 03, 08 |
| R5 | **v2 and v3 fight over slots** (updater offers v3 to v2 users, hubs kill each other, jobs run twice) | High if ignored / high | v2 guard release before P2; separate Preview identity and root; run-once CI test; G3 checklist of v2 slots | 05, 08 |
| R6 | **GPL code leaks in** (an agent copies from Zed) | Medium / high | Rule in agent instructions from commit one; `cargo-deny` licence check; review large additions | 07 |
| R7 | **Losing the agent browser and Playwright** | Certain / medium | Hub-owned Chromium over CDP (C4), S7 spike | 05 |
| R8 | **MSIX: breakaway does not cover a case, or Store rejects capabilities** | Medium / medium | S9 spike; fall back to today's exclusions (Windows Terminal is a precedent) | 08 |
| R9 | **Rust build times slow the team and agents** | Likely / medium | Many crates, fast debug settings, shared cache, CI budget | 02 |
| R10 | **Losing language quality** that users had from Microsoft extensions | Medium / medium | Tuned defaults for basedpyright, clangd, Roslyn LSP, tested in CI | 06 |
| R11 | **ACP v2 removes client `fs` and `terminal` methods** | Medium / low | Advertise `terminal: false`; rely on tool calls + file watcher | 05 |
| R12 | **"A faster editor" is not a product** (Fleet's lesson) | — / high | Keep v3 centred on what no editor has: one account per tab, phone and multi-machine hub, preview with browser and simulators, Docker, jobs | 07 |
| R13 | **The UI thread blocks** (keychain, disk, spawn, DNS); v2 hung forever on a keychain dialog | Medium / high | Architecture rule + watchdog (B17); keychain and spawn on worker threads; tests with a locked keychain and a slow disk | 09 |
| R14 | **Perf CI is noisy**, so people ignore it | High / medium | Instruction counts on PRs, wall time only on dedicated hardware, rolling baselines, a named owner | 09 |
| R15 | **Agent productivity is lower than hoped; small-team bus factor** | Medium / high | Plan at 1.25× gain, not 2×; tests and perf gates on every agent PR; two people know each core area | 09 |
| R17 | **Flaky tests** (v2's tests hold 239 fixed sleeps and 138 50-ms polls) | High / medium | No fixed sleeps (lint); wait on pushed events; fake clocks; 2 retries only to detect; quarantine ≤ 10 tests, 7 days, never covering a gate item; stop the line above 1 flake per 200 runs | 10 |
| R16 | **Long dual maintenance of v2 and v3** | Medium / medium | Freeze v2 features at P2; guard release; phase gates | 09 |

## 7. Open questions for the owner (from all ten files, deduplicated, each with a recommended answer)

★ = must be answered before G0.

### Product and scope
1. ★ **Licence: must v3 stay MIT (non-copyleft)?** (07 Q1, 04 Q7, 03 Q5) → **Yes, stay MIT.** It keeps paid or closed modules possible (07 Q2) and makes the Store/GPL question (07 Q3) moot. Only "GPL is fine" re-opens the Zed fork.
2. ★ **How much editing must 3.0 have?** (01 Q1) → **Review and edit with tree-sitter at closed beta; LSP core features before cutover; no debugger** (C1, C2).
3. **Debugger in 3.0?** (04 Q1) → **No.** "Open in VS Code / Zed" for debugging.
4. **Vim mode?** (04 Q2, 06 Q2, 07 Q5 Neovim mode) → **After 3.0, opt-in (04's M3).** Measure demand first; Neovim mode later still, only if asked.
5. **Are Docker and simulators day-one features?** (01 Q4) → **Yes, at P2**, because the hub code already exists and only the screens are new.
6. **Is the agent browser a day-one must?** (01 Q5) → **Yes, at P2**, rebuilt on CDP (C4).
7. **Third-party plugins in 3.0?** (06 Q1, 01 Q2) → **No.** Agents + MCP + data import; WASM plugins in v3.1.
8. **Which languages are tier 1?** (06 Q6) → The ~20 in 04 §3.5: Rust, TS/JS/TSX, Python, Go, Java, Kotlin, Swift, C/C++, C#, Ruby, PHP, HTML, CSS, JSON, YAML, TOML, Markdown, Bash, SQL, Dockerfile.
9. **Keep VS Code keybinding and settings names?** (01 Q7) → **Yes for keymaps** (VS Code is the default base keymap) and an import table for settings; v3's own settings get their own names.
10. **Plugin registry now?** (06 Q4) → **Later**, with the v3.1 plugin API.
11. **Fetch `.vsix` data from Open VSX inside the app?** (06 Q3) → **No in 3.0**; accept files and folders the user already has.
12. **Plugin UI panels reuse v2's webview message protocol?** (06 Q7) → **Yes**, in v3.2.

### Language and UI
13. ★ **Is "fastest" about the app the user sees, or the whole product on day one?** (02 Q1) → **The app the user sees; but for "everything works" the alpha ships the proven Node SEA hub.** The Rust hub is written in parallel from day one and switched in one go when the oracle is 100% green; if the criterion holds before the alpha, the alpha ships Rust.
14. ★ **Ship a pinned Node runtime in v3.0?** (02 Q2, 05 Q1, 01 Q6) → **Yes** (~39 MB compressed per arch). It also removes the need for users to install Node for the Claude and Codex adapters. Headless install in the alpha is "one command, two files": the static Rust `faustian` and the signature-checked `faustiand` SEA; the adapters share the same Node. After the switch the hub is static Rust too.
15. ★ **Who reviews Rust?** (02 Q3) → **Hire or contract one experienced Rust reviewer before P1.**
16. ★ **Accept GPUI (pre-1.0, steered by Zed)?** (02 Q4, 07 Q4) → **Yes, pinned**, with Tauri as the stack fallback and the right to fork GPUI.
17. ★ **Screen readers in the native parts for the first release?** (03 Q1) → **Basic (focus and text) by cutover, full after 3.0**, unless the S2 spike shows GPUI can do it cheaply.
18. **Native chats in the first version?** (03 Q4) → **No**, web islands first; chats are the first thing to go native after 3.0.
19. **Preview browser: system web views or bundled Chromium?** (03 Q2, 03 Q3 download size) → **System web view for the user's preview; hub-managed Chromium for the agent browser; no CEF bundle.** Target download ~80–130 MB.
20. **Agent browser when no Chrome/Edge is installed?** (05 Q6) → **Download Chrome for Testing on first use**, with consent.
21. **May the terminal use a Zig-built library?** (02 Q7) → **Not for 3.0** (C8).
22. **Contribute fixes upstream to GPUI?** (07 Q7) → **Yes, small fixes** (Apache, under Zed's CLA); keep local patches minimal.
23. **Add the "no GPL/AGPL copying" rule and `cargo-deny` from the first commit?** (07 Q6) → **Yes.**

### Platforms and release
24. ★ **Separate repository for v3 until cutover, public or private?** (08 Q2) → **Separate repo; private during P0–P1, public from P2** (free CI, and it keeps v2's update feed clean).
25. **A separate "Faustian Preview" Store product?** (08 Q1, 03 Q7) → **Yes.** Use package flights only for release candidates just before cutover.
26. **Is Intel macOS still required?** (02 Q5) → **Yes for 3.0** (Tier 2 Rust, still official), cross-compiled on the arm64 runner; review at P5.
27. **Windows 10?** (08 Q5) → **Only if the breakaway spike succeeds**; otherwise Windows 11 only, as today.
28. **Linux setups and formats for day one?** (03 Q6, 08 Q6) → **X11 and Wayland on Intel/AMD at P2 (XWayland while islands are open); NVIDIA by P3. Tarball for Preview, deb at P3, the classic snap `faustian` at P4 (round 2: no Preview snap, C21), rpm only on demand.**
29. **Windows code-signing certificate later?** (08 Q3) → **Not now**; Store signs MSIX; revisit if an individual-eligible option appears.
30. **Crash reporting backend?** (08 Q4) → **Sentry SaaS free tier, opt-in**, on by default only for Preview and internal builds, reports shown before sending.
31. **Rerun the language benchmarks on an idle machine, on Windows and Linux?** (02 Q6) → **Yes, in P0**, before anyone quotes wall-clock numbers.

### Migration and compatibility
32. ★ **Install over v2 or beside it?** (01 Q8, 05 Q3, 08 Q9) → **Beside it as "Faustian Preview" through P3, in place at cutover, with a consent dialog and backup** (C5).
33. **Phones pair again for Preview?** (08 Q8) → **Yes**, pairings carry over only at cutover.
34. **Automatic one-time migration on first launch?** (06 Q5) → **Offer it** ("Bring over from Faustian 2?"); never write v2's files.
35. **v2 security fixes after cutover: how long?** (08 Q7) → **3 months.**
36. **Keep the phone web page (`media/remote/`)?** (05 Q4) → **Keep through 3.0**, served by the hub with its own copy of `chat.js`; retire when the Expo app covers everyone.
37. **Phones on handshake v2 (forward secrecy)?** (05 Q7) → **Later, optional feature**; never required.
38. **Claude/Codex npm adapters?** (05 Q2) → **Keep them on the bundled Node**; switch when the CLIs speak ACP natively.
39. **Terminals on the phone?** (05 Q5) → *Round 2:* **read-only by grant in P3, input after 3.0**, because PTYs now live in `faustian-term` beside the hub (C18; plan/12 §10 Q26).
40. **ACP `terminal` capability (agents run commands in Faustian terminals)?** (05 Q8) → **No in 3.0** (`terminal: false`); ACP v2 may remove it.
41. **Keep usage readers that use undocumented endpoints?** (05 Q9) → **Yes**, isolated in one module with contract tests and recorded fixtures.

### Editor behaviour
42. **Does "accept hunk" also `git add`?** (04 Q3) → **No by default**, a setting; unreviewed agent changes do not block commit.
43. **May we ask agents to route writes through Faustian's tools?** (04 Q4) → **Prefer it where an agent supports it, but always keep the file watcher path.**
44. **Is "full features to 50 MB, read-only above 1 GB" enough?** (04 Q5) → **Yes.**
45. **Grammars WASM-loaded from day one?** (04 Q6) → **Bundled ~20 at P2, WASM long tail before cutover** (C3).
46. **Review hunks on the phone?** (04 Q8) → **Not in 3.0, but keep the review model serialisable** so it is cheap later.

### Performance and team (from 09)
47. ★ **Reference machines: is an M1 with 8 GB the floor?** (09 Q1) → **Yes, M1 / 8 GB**, plus a 4-core x64 Windows 11 laptop and the same class on Ubuntu LTS (Wayland, Intel iGPU).
48. **Buy dedicated perf hardware (~2,000–3,000 USD) as self-hosted runners?** (09 Q2) → **Yes, in P0**; run them only for `main` and tags, never fork PRs.
49. **What does "start" mean?** (09 Q3) → **Window with the last layout (B1 ≤ 300 ms)**; chat ready (B2 ≤ 500 ms) is a second budget.
50. **Read-only viewer above 50 MB?** (09 Q4, same as Q44) → **Yes.**
51. **Agents' own memory outside the budget?** (09 Q5) → **Yes**; gate only the editor-owned share (B14) and show the per-chat split in the Resources view.
52. **Budgets hard gates or targets?** (09 Q6) → **Hard gates at G2**, with a written waiver signed by the owner for a single budget at a time.
53. ★ **Team plan: how many engineers, from when, how much does the owner build?** (09 Q7) → **3 full-time from P0 (one a Rust reviewer, Q15), plus a 4th from P1 who owns the CLI and hub-client stream** (round 2: ~65 PM; 3 engineers ≈ 21–22 months, 4 ≈ 17; plan/12 §10 Q44).
54. **Fix v2's UI-thread keychain block now?** (09 Q8) → **Yes, a small fix in the guard release** if it is cheap; otherwise freeze v2 except the guard release.

### Testing (from 10)
55. ★ **Accept ~12–15% of effort for tests, with the driver, stub agent and parity file built in P0–P1 before features?** (10 Q1) → **Yes** (C13: ~58 PM in total).
56. ★ **Parity checklist as a hard gate, with drops decided by the owner alone?** (10 Q2) → **Yes.**
57. **Anonymous "session ended cleanly" counter in opted-in builds, stated on the privacy page?** (10 Q3) → **Yes for Preview**; without it G2/G4 fall back to "no repeated crash + soak test".
58. **Test accounts for real agent CLIs for a nightly live suite?** (10 Q4) → **One Claude Code and one Codex account at P2**; stubs and recorded transcripts cover the rest.
59. **Extra self-hosted machines (an NVIDIA Linux box, a Windows arm64 device) from P3?** (10 Q5; extends Q48) → **Yes.**
60. **Screen-reader bar for tests: scripted tree checks plus a 30-minute manual script per OS at G2 and G4?** (10 Q6; product bar is Q17) → **Yes.**
61. **Stop the line when flakes exceed 1 per 200 runs?** (10 Q7) → **Yes**, with the owner's written waiver as the only exception.
62. **Is the Rust reviewer (Q15) also the human reviewer for crypto, updater, migration, `unsafe` and large PRs?** (10 Q8) → **Yes, plus one more engineer for the non-Rust parts.**
63. **Clean v2's tests of sleeps now?** (10 Q9) → **Only files that flake today**; the rest when re-pointed in P1.
64. **Manual check with the real store/TestFlight phone build at G3 and G4?** (10 Q10) → **Yes, 15 minutes each.**

### Round 2 (45 more, in simple Turkish in plan/12 §10)
The ★ ones:
65. ★ **Agent change sets live in the hub**, so review works from the CLI, the phone and headless (plan/12 Q1) → **Yes.**
66. ★ **Split B4** into CPU ≤ 2 ms, ≤ 10 ms at 120 Hz and ≤ 18.7 ms at 60 Hz (plan/12 Q13) → **Yes.**
67. ★ **One web view per visible chat pane** (max 6) instead of one shared view (plan/12 Q29) → **Yes**, confirmed by S3.
68. ★ **Buy a release Mac mini** in P0 (plan/12 Q37) → **Yes.**
69. ★ **Team and timeline at ~65 PM** (plan/12 Q44) → **4th engineer from P1** for the CLI stream; B19 and B27 as G2 gates.


## 8. Testing and functional tests

*From 10-testing.md.*

**The pyramid.** Thousands of Rust unit tests (`cargo nextest`), with **property tests and fuzzing for the buffer**, diff, parsers and updater; integration tests in the **oracle suite**: every v2 black-box test that talks to the hub over its socket (at least 29 files) runs unchanged with `--hub=node|rust`; the remaining ~30 unit tests become Rust tests or golden files, plus black-box contract tests for the Rust `faustian-mcp` and CLI, real LSP servers, PTY, the agent browser, updater and import; hundreds of **GPUI view tests** on GPUI's deterministic test executor, with text snapshots of the drawn frame as the PR gate and pixel goldens only nightly on the reference machines; about **40 end-to-end functional scenarios** that start the real app and a real hub with stub agents; and one install smoke test per package.

**How the app is driven.** A **test-only automation socket** (`faustian-driver`, cargo feature `automation`, never in shipped builds; CI greps the release binary to prove it) queries native elements by `test_id`, sends input through GPUI's event path, waits on app events instead of polling, and reaches the web islands through the `postMessage` shim. Two small extra suites cover what only the OS can prove: an accessibility-tree suite (only if spike S2 passes) and an OS-input suite for IME, dead keys, focus between native and web, dialogs, notifications and drag and drop.

**Functional scenarios (first set).** Chats (6), permission cards (5), projects (4), jobs (4), **review/diff accept** (6), Kod (4), **phone pairing with a fake phone** (4), **computer-to-computer with two hubs** (4, one variant against a v2 hub at a pinned tag), preview and agent browser (3), accounts (2), life cycle (4). Each asserts both what the user sees and what the system did (hub log, stub-agent log, files on disk). The phone app's six Maestro flows also run nightly against the real v3 hub.

**"Every v2 feature still works".** `acceptance/v2-parity.yaml` lists every v2 feature (from v2's `docs/features.md`, 01 §6 and every `PASS` name of v2's test run at the tag frozen at P2), each with its v3 proof (test ids or a manual script) and a phase. CI computes each row's status; a deleted or quarantined test turns its row red. Only the owner may mark a row `dropped`. **G2: every P2 row green. G3: every row green or dropped, ≤ 5% manual. G4: re-run on the release candidate, manual rows redone on three OSes.** Expected size: 250–350 rows.

**Performance** uses the same driver, scenes and stub agents: each budget B1–B18 has a named scenario in the tiers of §4, plus a nightly **8-hour soak test** (no crash, memory growth < 10% after the first hour, no leaks).

**Platforms.** Unit, integration, view tests and E2E on every PR for macOS arm64, Windows x64 and Linux x64 (Wayland and X11); arm64 builds and units on hosted arm64 runners; MSIX (WACK, throwaway-cert install, breakaway checks, 2.x → 3.x upgrade), snap, deb and tarball installs; a nightly Turkish-locale run. **Crash-free rate counts only with ≥ 1,000 sessions from ≥ 30 installs per OS.**

**CI lanes.** PR fast ≤ 8 min; PR full ≤ 25 min (sharded); nightly ≤ 3 h; release; gate (adds T3, manual scripts and the owner-signed parity report).

**Rules for coding agents** (in the agent instructions from the first commit, next to the licence rule): no behaviour change without a test that is shown failing first; test at the lowest level that can fail; new feature → parity row; every native control has a `test_id`; never weaken a test without a human's approval; snapshots reviewed, not bulk-accepted; no network, real accounts or real home folder in tests; author ≠ reviewer, and a human reviews crypto, updater, migration, `unsafe`, CI and large PRs.

**Flakes.** No fixed sleeps (a lint blocks them); wait on pushed events; fake clocks for everything time-based (also in the hub and the stub agent); printed, replayable seeds; 2 retries only to *detect* flakes; quarantine at most 10 tests for at most 7 days, and **a quarantined test can never prove a gate item**; new tests run 30 times under CPU load before merge; stop the line above 1 flake per 200 runs.

**Effort and owner.** ~12–15% of total effort, mostly inside feature work; dedicated tooling ~3–4 PM (C13). **One named engineer owns the test system and the flake report from P0** (may be the perf-harness owner).

## 9. What happens next

1. The owner answers the ★ questions (or accepts the recommended answers).
2. The owner signs "go" for P0. Only then do the spikes start, in a separate throwaway repository.
3. At G0 this plan is re-estimated with the spike numbers, and the items in Faustian's project "Faustian v3: kendi editörümüz" move from draft to planned. Round 2 added 56 draft items (epics of about 1–3 person-weeks, each listing its round-2 subtasks with acceptance criteria) and merged tasks into 28 existing items. The mapping is in plan/12 §9.

## 10. Design (Tasarım)

**The owner's request:** a design agent redesigns the v3 editor **from scratch, much better** than today's screens. This is planned work, not started.

- **When:** after the P0 decisions (G0) and **before any UI is built in P1**. The UI items of P1 (window and top bar, the shell in the web island) wait for the design gate. Non-UI P1 work (hub, `faustian-mcp`, PTY, updater, CI) starts at once, so the stream costs ~6–8 weeks of calendar on the UI path only, and about 2 PM.
- **Deliverables:**
  1. **A complete redesign of every main screen and its states** (empty, loading, error, very full): first launch and import, Pano, Ajanlar (side-by-side and focus), new agent, Kod (live agent edits, review, diff), pending permissions, Projeler, İşler, accounts, preview (browser and phone), terminal, command palette, pairing, settings. **Light and dark; keyboard-first** (a shortcut for every action, a written focus order); **Turkish and English** (long Turkish strings fit); **accessibility** (WCAG AA contrast, focus rings, accessible names, large text).
  2. **A design system:** colour, type, spacing, radius, shadow and motion tokens (light, dark, high contrast) and a component library with all states. One token source generates both GPUI (Rust) and the web islands (CSS); every component has a role and `test_id` rule (§8).
  3. **Gate D-G: the owner reviews and signs off** before UI implementation starts. A "no" sends the design agent back with the owner's notes. After sign-off, design changes need the owner's approval.
  4. **Prototype screenshots for the closed beta** (invitations, the "Faustian Preview" Store listing), light/dark and TR/EN, replaced by real screenshots during P2.
- **Possible input:** a design draft already exists in `design/` (about 22 HTML screen sketches with screenshots, `tokens.css`, `ui.css`, a README). It **stopped half-way** and has not been reviewed; the design agent may use it as starting material and must say what it kept and what it dropped. It is not counted as done work.
- **How it fits the rest:** the shell in the web island (P1) is rebuilt to the new design instead of rehosted unchanged; that keeps 03's reuse of the *code* (no framework, `postMessage` shim) but not necessarily today's look. Native views (editor, terminal, top bar) use the same tokens. The design must respect the overlay rule (nothing native drawn over a web view, 03) and the budgets in §4 (for example, B6/B8 for the chat).

## 11. The CLI (first-class stream)

**The owner's request:** "cliye çok önem ver": put great weight on the CLI. The `faustian` CLI is a client equal to the app and the phone. Everything Faustian does can be done from a terminal, a script, CI, an agent or another computer, with `--json`, the exit codes of 11 §4.4 and no window. It is planned in detail in [11-cli-deep.md](11-cli-deep.md), and its conflicts with the other docs are settled in plan/12 §1–2.

- **Rules:**
  - every op in `schema/hub/ops/` has a CLI form or a written reason (`ops_coverage` in CI), and `faustian call <op>` reaches any op on the day it lands;
  - the CLI never does the hub's work (names, grants, confirmations and Docker tiers live in the hub);
  - a new op lands in one PR with its schema row, the hub handler, the CLI command, a golden test and a parity row;
  - every v2 command keeps working as an alias with the same flags, exit codes and `--json` v1 documents;
  - a window is needed only for `open`, `preview`, `ui`, `driver` and `bench`.
- **Shape:** one small Rust binary (≤ 6 MB, no GPUI) on `faustian-proto` and `faustian-link`. It is also `faustian-mcp` (`faustian mcp …`, argv0). Remote use goes over SSH (`-H ssh://`) or paired computers (`-m`). `faustiand` runs headless (`faustian daemon run --ephemeral -- ./test.sh` in CI; launchd, systemd `--user` or Task Scheduler on servers), and `faustian-server` ships the CLI, `faustiand` and Node without a GUI.
- **Work by phase:**
  - **P0:** spike S13 and the schema export (S14).
  - **P1:** all v2 commands, the daemon and service, term/mcp/call/events, accounts, settings, updates, introspection, completions and man pages, the PATH install, local socket hardening, the v2 contract suite and the headless E2E lane on three OSes.
  - **P2:** `changes` and `diff`, project items, devices, Docker, browser and preview, phone pairing by QR, the test driver, B19, `faustian-server` and a container image.
  - **P3:** Homebrew, winget, apt, Turkish messages and schema-compat in the release lane.
  - **P4:** the `faustian` name, PATH links, the jobs alarm and the MCP wrapper move to v3.
- **Gates:** G0 S13; G1 v2 CLI suites + headless lane + `ops_coverage`; G2 every P2 feature headless + B19; G3 package-manager installs + schema-compat; G4 name takeover tested.
- **Owner and effort:** one named engineer (the recommended 4th, Q69), who also owns `faustian-link` and `faustian-mcp`; ~6.5 PM across P0–P4. In the project, the stream is the item "CLI · `faustian` komutu…", with 14 epics under it. CLI work inside other streams carries the `cli` flag.

## 12. Voice and connection (two new streams, 24 Dec 2026)

*Details in Turkish: [14-sesli-mod-ve-baglanti-tr.md](14-sesli-mod-ve-baglanti-tr.md). Owner's rule: free methods only (plan/13, "Ek karar: yalnız ücretsiz yöntemler"). This section only adds; the text above is unchanged.*

- **"Ses" stream (voice-first mode):** the owner wears a headset and speaks Turkish. Three priorities: (1) say what agents finished and what they need; (2) approve or reject permission cards by voice; (3) "tekrar sor" / "anlamadım" work in noise, unclear answers never act, and questions are never lost.
  - **Shape:** one brain on the PC, `faustian-voice`, a hub client with the `voice` role. The PC headset and the phone are audio endpoints. All audio is processed on the device: Apple dictation or whisper.cpp, Vosk for the fixed answer set, and system voices. No cloud speech service.
  - **Safety:** tiers T0–T3. T2 needs a read-back and a separate "evet". Voice cannot do T3 work or touch sensitive files; that work goes to the screen or the phone. No new owner questions.
  - **Phases:** P0 voice spike S16, using what the v2 `feature/voice-prototype` branch learns. P1 brings the three priorities and safety on the PC. P2 adds speaking code, diffs and errors. P3 adds the phone endpoint.
  - **Budgets:** B30–B37. B34 (zero wrong T2–T3 actions, lost questions and double notifications) is a G2 gate.
  - **Effort:** ~5 PM.
- **"Bağlantı" stream (a connection that never drops):** v2 betas get the encrypted WSS relay and session resume (`feature/never-drop`). v3 gets the iroh-based `faustian-net`: LAN, hole punching and n0's free relays, with the free Cloudflare Worker relay as a fallback.
  - **Phases:** P0 iroh spike S17. P1 ports the v2 connection pack to the v3 hub, adds `resume` in protocol 4 and ships `faustian-net`. P2 brings iroh to the phone and sets up the free relay. P3 moves peers and voice transport to iroh and adds `EndpointId` to the QR code. P4 makes iroh the default.
  - **Budgets:** B38–B40. B38 (zero lost events across a disconnect) is a G2 gate.
  - **Effort:** ~3 PM.
- **Total:** ~8 PM, so the plan grows from ~65 to ~73 PM, and the calendar grows ~1.5–2 months with 4 engineers. Cuts are listed in plan/14 §8 Q7 (~2.5 PM).
- **In the project:** the stream items "Ses · …" (13 epics) and "Bağlantı · …" (9 epics). All are drafts, and none has started.

## Sources

This document cites only the topic files; each of them lists its own primary sources (URLs) and the v2 files it read:
- `plan/01-inventory.md` · `plan/02-language.md` · `plan/03-ui-stack.md` · `plan/04-editor-core.md` · `plan/05-agents-terminal-hub.md` · `plan/06-extensions-plugins.md` · `plan/07-prior-art.md` · `plan/08-platforms-release.md` · `plan/09-performance-budgets.md` · `plan/10-testing.md`
- Round 2: `plan/11-cli-deep.md` · `plan/04-editor-core-deep.md` · `plan/05-agents-terminal-hub-deep.md` · `plan/03-ui-stack-deep.md` · `plan/08-platforms-release-deep.md` · `plan/12-round2-decisions.md`
- The shell default: v2 PR #79 (`faustian.shell.enabled` default `true`, v2.0.0-beta.20), as reported by the coordinator.

> Owner decisions: `plan/13-sahip-kararlari.md` (all 45 questions decided; 41 and 22 differ from the recommendation).

> **Tartışma sonucu / Debate outcome** (24 Dec 2026): after the comfort-vs-security debate some decisions changed. Rationale: `plan/tartisma/hakem-karari.md`; final list: `plan/13-sahip-kararlari.md`. This document's text is unchanged; the ruling overrides it on these points:
> - Delta updates move to after GA (the "candidates to cut" list is applied).
> - Homebrew and winget move to after 3.0; G3 checks only apt installs (P3 5a, §11). The WPE probe also moves to after 3.0.
> - Release builds use ephemeral cloud Macs first; a Mac mini only if P0 queue measurements are bad (Q68, R19).
> - Crash reporting is off by default in Preview and nightly too, asked once on the first crash (Q30).
> - `faustian changes record` moves to P3. The hub identifies agents by process tree (P1, on by default). Preview ships only from the owner's signed tag, with separate Preview and Stable keys.
