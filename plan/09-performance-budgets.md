# 09 · Performance budgets, risks and effort

*Round 2: B4/B5 are split into a/b/c, B11 reads with `pread`, and B19–B29 are new (CLI, diff and review, hub paging). The numbering was reconciled in [12-round2-decisions.md](12-round2-decisions.md) §3.*

## Summary (5 lines)
1. **v2 measured on this machine (built app, separate HOME and profile):** the workbench is up in about 0.8 s and the agent UI in about 1.3 s. Idle use is about 640 MB over 8 processes. Typing takes 8–10 ms from key to frame at the median. A 100k-line file scrolls at about 117 fps. A 1 GB log takes 7.8 s and about +1.5 GB of memory to show. Five awake Claude chats come to about 3.5 GB, measured in `docs/plans/memory.md`.
2. **v2 is not slow on a fast Mac. It is heavy.** The gaps that matter are memory (about 1.4 GB is the editor's own), huge files, and a UI thread that can block. One run here froze on a keychain call (§2.3).
3. **v3 budgets on the reference Mac (M1, 8 GB):**
   - start under 300 ms to the first full frame;
   - typing p95 under 10 ms from key event to frame presented, with 0 dropped frames while scrolling at 120 Hz;
   - idle under 150 MB;
   - with 5 chats, the editor's own share under 400 MB;
   - a 1 GB log readable in under 500 ms with under 100 MB extra.
4. **Testing has three tiers:**
   - instruction-count micro-benchmarks gate every PR (low noise);
   - scripted end-to-end scenarios run each night on dedicated reference hardware and fail at +10%;
   - a photon-level latency check with a camera or Typometer runs before every phase gate.
5. **Effort:** about **55 person-months with agents, range 40–70**. That is roughly 18–20 months for 3 engineers, or 14–16 months for 4. The two biggest risks are the editor core growing beyond M1 and the web-view islands eating the memory budget. Both get a spike in P0.

**Recommendation:**
- Adopt the budget table in §3 as the G2 exit gate in `08-platforms-release.md`.
- Build the bench harness in P0, before any product code.
- Rule from day one: the UI thread never waits on disk, the keychain, the network or a child process.

---

## 1. How v2 was measured

- **Build:** the installed release (Faustian 2.0.0-beta.19 on VSCodium 1.143.17232, Electron 43.7.7), copied with `cp -c` into `/tmp/v3-bench/09/`.
- **Isolation:**
  - The copy ran with its own `HOME`, `--user-data-dir` and `--extensions-dir`, so it had its own hub socket under the fake `HOME`/.faustian/remote (`extension/platform.js:23`, `extension/remote/hub.js:33`).
  - The real app and the real `~/.faustian` were never written. The real app was only read with `ps` and `footprint` (§2.2).
- **Machine:** Apple M5, 10 cores, 32 GB, macOS 26.5.1, with a 120 Hz display. This is much faster than the reference machine proposed in §3, so expect v2 to be slower on an M1 or on a typical Windows laptop.
- **Driver:** `bench.mjs` uses the Chrome DevTools Protocol (`--remote-debugging-port`). It starts the app and reads the workbench's own `code/*` performance marks. It sends key and wheel events with `Input.dispatch*`, records frame times with `requestAnimationFrame`, and sums memory over the process tree (`mem.py`, using RSS and macOS `footprint`). Scripts and raw output are in `/tmp/v3-bench/09/` (`start2.txt`, `start3.txt`, `type.txt`, `scroll.txt`, `gb.txt`).
- **Flags:** `--use-mock-keychain`, `--disable-backgrounding-occluded-windows` and `--disable-renderer-backgrounding`. The last two let the window draw while other windows cover it.
- **Limits:**
  - Disk caches were warm; a cold start after a reboot was not measured.
  - Latency runs from when the renderer receives the event to its next frame. OS input, the compositor and the display are excluded, so add about 1 frame plus keyboard scan: 15–60 ms per [L3].
  - Five live agent chats need real sign-ins, so §2.2 uses the v2 team's own measurement plus a read-only snapshot.

## 2. v2 today

### 2.1 Numbers

| Metric | v2 result | Notes |
|---|---|---|
| Start → renderer running | **497 ms** median (459–588) | fresh profile, 4 runs (`start3.txt`) |
| Start → workbench ready (`code/didStartWorkbench`) | **791 ms** median (718–1203) | first launch on an empty profile: 1203 ms |
| Start → Faustian agent UI live ("New agent" status item) | **1294 ms** median (1150–1796) | the extension activates `onStartupFinished` (`extension/package.json:16`) |
| Same, with a restored session (2 editors, TS server) | workbench 941 ms, agent UI 1907 ms | 6 runs (`start2.txt`) |
| Idle memory, one window, no chats | **642 MB** footprint (1084 MB RSS sum), 8 processes | renderer 369, 3 Node utility processes 350, main 180, hub 72, GPU 70, network 42 (RSS, MB) |
| Idle with a restored TS project | 2.7 GB footprint, 12 processes | two `tsserver`s take 710 MB |
| Typing, small file, key → DOM updated | median **5.7 ms**, p95 8.9, max 69 | 200 keys at 40 ms intervals (`type.txt`) |
| Typing, small file, key → next frame | median **8.1 ms**, p95 12.0, max 91 | |
| Typing in a 100k-line file, key → next frame | median **10.5 ms**, p95 15.0, max 63 | key → DOM median 5.9 ms |
| Scrolling a 100k-line, 10 MB file (wheel, 5.4 s) | **117 fps** on 120 Hz, frame median 8.3 ms, p95 9.3, p99 16.6, 1 frame over 25 ms | `scroll.txt` |
| Opening a 1 GB log (9.3 M lines) | **7.8 s** to the first visible line; footprint **+1.5 GB** | VS Code switches off tokenization, wrap, folding and sticky scroll. Its default `workbench.editorLargeFileConfirmation` of 1024 MB would ask first; the test raised it. |
| Installed size | 585 MB (`Faustian.app`) | 08 expects 80–130 MB for v3 |

### 2.2 Memory with agent chats

The v2 memory plan already measured this (`docs/plans/memory.md`, "Measurements"). Its setup was a built app with a scratch home, one account and six Claude chats:

| | processes | total RSS |
|---|---|---|
| 6 chats awake | 27 | 3929 MB |
| 6 chats asleep (`extension/sleep.js`) | 9 | 1418 MB |
| per awake Claude chat | — | ~420 MB: ACP adapter (Node) ~113, `claude` CLI ~250, `faustian-mcp` (Electron's Node) ~59 |

- **Five awake chats come to about 1.42 GB + 5 × 0.42 GB ≈ 3.5 GB.**
- About 1.4 GB of that belongs to the editor itself: renderers 561 MB, `faustian-mcp` about 5 × 59 MB, and the main process, extension host and hub.
- The CLI and the adapter belong to the agent vendors.

A read-only snapshot of the real app this evening showed 4 windows and 19 of the editor's own processes at **1.47 GB RSS**. Its `claude` sessions used 75–324 MB each, so the plan's per-chat figure still holds.

### 2.3 What the measurements say

- **Start is fine on a fast Mac but not fast.** 0.8 s to the workbench and 1.3 s to a live agent UI is about 4× the v3 goal. The biggest single slice is `willLoadWorkbenchMain → didLoadWorkbenchMain`, about 1.6 s on the first run before code caching.
- **Typing and scrolling are already good on this hardware.** v3 will not win by much here on an M5. The gain is on slower machines and in the tail: v2 had 63–91 ms worst cases while the extension host was busy.
- **Huge files are v2's weak spot.** 7.8 s and +1.5 GB for 1 GB. A native `mmap` plus a line index on the same file (`/tmp/v3-bench/09/native/lineindex.c`) gives:
  - first screen under 1 ms;
  - the full line index in 178 ms warm and 2.7 s from a cold disk;
  - 70 KB of index for 9.3 M lines.
  - The §3 budget comes from this.
- **The UI thread can block forever.** On the first runs, the isolated copy's main process hung inside `SecItemAdd → makeLoginAuthUI`. Electron's keychain access ran on the main thread, and macOS waited for an authorization dialog: the fake `HOME` had no login keychain. Nothing rendered and DevTools stopped answering until the process was killed.
  - Real users rarely hit exactly this, but it is the class of bug v3 must rule out (risk R8).
  - The dialog may have appeared on screen briefly during these runs. The `--use-mock-keychain` runs did not trigger it.
- **Memory is mostly per-chat helpers and renderers, not Monaco.** The largest editor-owned costs are each chat's `faustian-mcp` on a full Electron Node runtime and the webview renderers. Some of those are still `retainContextWhenHidden`: `extension/shell/window.js:188`, `extension/preview.js:352`, `extension/sidebar.js:52`.

## 3. v3 budgets

**Reference machines** (to confirm, see open questions):

| Code | Machine | Display |
|---|---|---|
| **R-mac** | MacBook Air M1, 8 GB, macOS current | 60 Hz internal, plus an external 120 Hz monitor for frame tests |
| **R-win** | 4-core x64 laptop (about an i5-1235U), 16 GB, Windows 11 | 60 Hz |
| **R-linux** | same class as R-win, Ubuntu LTS, Intel iGPU | Wayland |

Budgets are for R-mac unless a column says otherwise. "Gate" values must hold at G2 (08 §9). "Stretch" values are the long-term aim.

| # | Metric (exact definition) | v2 now (M5) | v3 gate | Stretch | Win / Linux gate |
|---|---|---|---|---|---|
| B1 | **Cold start**: process spawn → first full frame with the restored layout (chat list, tabs, the visible file's text) | 791 ms (workbench) / 1294 ms (agent UI) | **≤ 300 ms** | ≤ 150 ms | ≤ 450 ms |
| B2 | **Visible chat live**: spawn → the visible chat's log drawn and its composer accepts input (hub already running) | ~1.3–1.9 s | ≤ 500 ms | ≤ 300 ms | ≤ 700 ms |
| B3 | **First launch** (empty profile, after install) to first frame | 1203 ms | ≤ 600 ms | — | ≤ 900 ms |
| B4a | **Typing, CPU**: OS input event → GPU submit, in the code editor, 200 keys, drawn on input (04-deep §5.1) | — | **p95 ≤ 2 ms** (instruction-count gate on every PR) | ≤ 1 ms | p95 ≤ 2 ms |
| B4b | **Typing at 120 Hz**: OS input event timestamp → frame *presented* (R-mac on its 120 Hz external monitor) | p50 8.1 / p95 12 ms (to rAF, not presented) | **p95 ≤ 10 ms**, max ≤ 25 ms | — | — (no 120 Hz panel) |
| B4c | **Typing at 60 Hz**: same metric on a 60 Hz panel; ≤ one refresh + 2 ms | — | p95 ≤ 18.7 ms | — | p95 ≤ 18.7 ms |
| B5 | Typing in a 100k-line file: the same three checks (B5a/B5b/B5c) | p50 10.5 / p95 15 ms | B4a–B4c values | — | B4a and B4c values |
| B6 | Typing in the **chat composer** (web island or native) | not measured | p95 ≤ 16 ms | ≤ 10 ms | ≤ 16 ms |
| B7 | **Scrolling** a 100k-line file for 5 s at 120 Hz: dropped frames, and CPU frame time | 1 frame > 25 ms; p99 16.6 ms | **0 dropped frames**, CPU frame p95 ≤ 4 ms | — | 0 dropped at 60 Hz |
| B8 | Scrolling a 5,000-item chat log | not measured (v2 draws a 3,000-item chat in 24 ms, `docs/plans/memory.md`) | 0 dropped at 120 Hz | — | 0 dropped at 60 Hz |
| B9 | **1 GB log**: open → first screen of text | 7.8 s | **≤ 500 ms** | ≤ 100 ms | ≤ 800 ms |
| B10 | 1 GB log: jump to the last line / search the whole file | not measured | ≤ 300 ms / ≤ 2 s warm | — | same |
| B11 | 1 GB log: memory added while viewing | +1.5 GB | **≤ 100 MB** (`pread` block cache, read-only viewer; 04-deep §5.2) | ≤ 50 MB | same |
| B12 | Editable file limit: open → first frame, highlighted | VS Code goes into large-file mode at 20 MB | 50 MB: ≤ 300 ms, memory ≤ 2× file size | — | — |
| B13 | **Idle memory**: one window, empty project, no chats, whole tree including the hub (macOS phys_footprint, Windows private working set, Linux PSS) | 642 MB | **≤ 150 MB** | ≤ 100 MB | ≤ 200 MB |
| B14 | **5 awake chats**, editor-owned processes only (UI, hub, web islands, `faustian-mcp`; not the agent CLI or adapter) | ~1.4 GB | **≤ 400 MB** | ≤ 250 MB | ≤ 500 MB |
| B15 | 5 awake Claude chats, whole tree | ~3.5 GB | ≤ 2.3 GB (the agents' ~1.8 GB is outside our control) | — | — |
| B16 | Idle CPU, 5 idle chats, window in the background | not measured | ≤ 0.5% of one core, ≤ 10 wakeups/s | — | same |
| B17 | **UI-thread stall**: longest main-thread block in any scenario | unbounded (keychain hang, §2.3) | ≤ 50 ms; ≤ 16 ms in the typing and scrolling scenarios | — | same |
| B18 | Download size per arch | ~210–230 MB (08) | ≤ 130 MB, without CEF | — | — |
| B19 | **CLI** (11-deep §5.1): release binary size; `faustian --version`; `faustian chat list --json` with the hub warm; shared `faustian-mcp` memory | v2: 0.05–0.13 s per command (Electron as Node) | **≤ 6 MB stripped; ≤ 5 ms; p95 ≤ 30 ms**; `mcp serve` + relays ≤ 25 MB for 5 chats (03-deep §4.8 split of B14) | — | `chat list` p95 ≤ 50 ms |
| B20 | Keystroke in a 100k-line file with 1,000 diff hunks: main-thread cost of hunk bookkeeping (04-deep §5.3) | — | ≤ 0.05 ms (inside B4a); gutter updated ≤ 50 ms later | — | same |
| B21 | Full diff of a 100k-line file against HEAD, 1,000 hunks, background | — | ≤ 100 ms | — | same |
| B22 | **Review-all** with 500 files / 10,000 hunks: first frame; scrolling; extra memory | — | **≤ 200 ms; 0 dropped frames at 120 Hz; ≤ 150 MB** | — | 0 dropped at 60 Hz |
| B23 | **ACP edit event → hunk visible** in an open buffer | — | **≤ 100 ms** | — | same |
| B24 | `faustian changes list --json` with 10,000 hunks; `faustian diff --stat` in a 10k-file repo | — | ≤ 150 ms; ≤ 300 ms | — | same |
| B25 | Open a 1,800-item chat: size of the first `chat.subscribe` result, compressed (05-deep §3.7, H-B1) | 7–8 MB built and sent | ≤ 64 KB | — | same |
| B26 | Same open: hub CPU from call to result (H-B2) | seconds (whole-chat build) | ≤ 20 ms | — | same |
| B27 | **Same open: phone first frame** over LAN / over a tunnel (H-B3) | 15–20 s | **≤ 1.0 s / ≤ 2.0 s** | — | same |
| B28 | Streaming answer: bytes per second sent to each subscriber (H-B4) | whole item each round | ≤ 2 × the text rate | — | same |
| B29 | Hub event-loop block in any operation (H-B5) | up to 11.8 s (`deflateSync` under load) | ≤ 20 ms | — | same |

**Gates and targets (plan/12 §3):** B1–B18 are G2 gates as before, with B4 replaced by B4a, B4b and B4c (and B5 likewise). Of the new rows, **B19 (size and `chat list` latency), B22, B23 and B27 are G2 gates**; B20, B21, B24, B25, B26, B28 and B29 are targets, checked nightly and reported at every gate.

**Voice and connection (plan/14 §6, added 24 Dec 2026).** Everything runs on free, on-device engines and free network paths (owner's rule, plan/13 "Ek karar: yalnız ücretsiz yöntemler"). Voice rows are measured by `faustian voice stats` and the nightly voice lane (stub agent + recorded Turkish utterances + café noise); connection rows by the network-switch rig (BAG-13 in v2, then the `faustian-net` bench).

| # | Metric (exact definition) | v2 now | v3 value | Gate or target |
|---|---|---|---|---|
| B30 | **Finished → heard (PC):** hub `turn.end` timestamp → first audio sample in the headset | not built (v2 prototype measures it) | p50 ≤ 1.5 s, p95 ≤ 3 s | voice gate at end of P1 (added to G1) |
| B31 | **Permission card → heard (PC):** `ask` event → first audio sample | not built | p50 ≤ 1.0 s, p95 ≤ 2.5 s | voice gate at end of P1 |
| B32 | End of utterance → result: closed set ("onayla") / grammar command / optional LLM command | — | p95 ≤ 0.8 s / ≤ 1.8 s / ≤ 3 s | target |
| B33 | Barge-in: owner starts speaking → TTS silent | — | ≤ 300 ms | target |
| **B34** | **Voice safety:** wrong actions in T2–T3; lost questions (hub cards vs voice queue); the same item both spoken and sent as a phone notification | — | **0; 0; 0** (T1 wrong actions ≤ 1/1000) | **G2 gate** |
| B35 | First-try success on the 200-utterance set (S16), SNR at the headset mic: **B35a answers** (closed set, two-engine rule) quiet / café 10 dB / quiet with one "tekrar"; **B35b commands** quiet / café 10 dB / with one "tekrar". At café 5 dB no target: voice mode switches to crowd mode | S16 (synthetic voice, local stack): a 94.6 / 73.9 / 95.7 %; b 71.3 / 35.2 / 73.1 %; 5 dB: 35.9 / 9.3 % | a ≥ 95 / ≥ 75 / ≥ 97 %; b ≥ 85 / ≥ 50 / ≥ 90 % | target; re-set by S16 (2f13h8, `spikes/2f13h8/RAPOR.md`); checked again on the owner's own recordings |
| B36 | `faustian-voice` while waiting (VAD + Vosk): CPU / memory, STT model reported separately; with voice mode off | — | ≤ 3% of one core / ≤ 150 MB; not running | target (outside B13–B14: voice is opt-in) |
| B37 | Phone endpoint: finished → heard | — | p95 ≤ 3.5 s | G3 gate |
| **B38** | **Session resume:** 500 events produced during a 30 s disconnect arrive in order; a disconnect under 4 s leaves no trace on screen | updates lost; "offline" after ~15 s | **0 lost; no trace** | **G2 gate** |
| B39 | Wi-Fi → cellular with the phone in the foreground: gap in streamed text (iroh / WSS relay); laptop wake → phone connected | 15+ s, often a full reconnect | ≤ 300 ms / ≤ 1.5 s; ≤ 5 s | G3 gate |
| B40 | Voice transport: audible gap during a network switch (iroh / WSS relay) | — | ≤ 300 ms / ≤ 1.5 s | target |

Why these numbers:
- **B1 300 ms** is the owner's own target. A native app that shows a cached layout before it reads anything else can meet it: Zed claims "<1 s" with no method [Z1].
- **B4 is split in three** (04-deep §5.1, Q1). Drawing immediately on input with CPU time `c` gives p95 ≈ c + 7.9 ms at 120 Hz and ≈ c + 15.8 ms at 60 Hz, because the frame still waits for the next vsync. So "p95 ≤ 10 ms to presented" can only hold at 120 Hz with `c` ≤ 2 ms (B4a, B4b), and no app can meet it on a 60 Hz panel; B4c states the 60 Hz bound honestly. The old "stretch ≤ 6 ms" and "Win/Linux ≤ 16 ms" values were below these floors and are dropped.
- **B4 "≤ 10 ms"** is the owner's target, defined at the frame *presented* by the app, not at the photon. Display and keyboard add 15–60 ms that no editor controls [L2][L3]. For reference:
  - Zed's own engineers measured a median keypress-to-pixel time of about 24–26 ms at 120 Hz, end to end [Z2].
  - Sublime averaged 8.2 ms and GVim 0.9 ms in Fatin's app-side tests [L1].
  - So p95 ≤ 10 ms app-side is ambitious but proven.
- **B7** uses 120 Hz, because 8.33 ms is the frame budget there [Z3].
- **B9 to B11** come from the native line-index measurement in §2.3: a read-only viewer that indexes lines in the background. Round 2 (04-deep §5.2) reads with `pread` and a block cache instead of mmap: the same speed, about 16 MB of memory, and no resident-page growth, SIGBUS on truncation or Windows log-rotation lock.
  - Editing switches to the rope model of 04 and is budgeted up to 50 MB (B12).
  - Zed refuses files of 6 GB or more [Z4]. v3 should open any size in viewer mode instead.
- **B14** counts the parts v3 can change: chat web views under an island budget instead of one renderer per tab, and one shared Rust `faustian-mcp` instead of about 59 MB of Node per chat (05). Round 2 moved to **one web view per visible chat pane** (03-deep §4.8, about +13 MB per chat on macOS against iframes), so the split is app ≤ 110 MB, hub ≤ 70 MB, `faustian-mcp` ≤ 25 MB, islands ≤ 195 MB. S3 confirms it.

## 4. How the budgets are tested in CI

**One harness, built into the app.** `faustian --bench <scenario> --bench-out result.json` runs a scripted scenario with no network and no real accounts, then exits.
- Agents are stand-ins: a Rust port of v2's `extension/test/stub-agent.js`, which streams a fixed chat.
- Timestamps come from the OS, not from the app's own clock:
  - input event times: `NSEvent.timestamp`, `GetMessageTime`, Wayland `wl_pointer`/`wl_keyboard` times;
  - present times: the `CAMetalDrawable` presented handler, `IDXGISwapChain::GetFrameStatistics`, `wp_presentation`.
- Scenarios:
  - `start-cold`, `start-restore`, `first-launch`;
  - `type-200` (small and 100k-line files, and the composer);
  - `scroll-100k`, `scroll-chat-5000`;
  - `open-1gb`, `open-50mb`;
  - `chats-5` (stub agents, steady memory after 30 s), `idle-cpu`.
- Memory is read from outside: `footprint` on macOS, private working set on Windows, PSS from `/proc/*/smaps_rollup` on Linux.
- Debug builds add a **UI-thread watchdog**. It records a stack and fails the test when the UI thread is busy for more than 50 ms (B17).
- The same scenarios also run as a CDP script against v2 (`/tmp/v3-bench/09/bench.mjs`), so the comparison is always on the same machine.

| Tier | When | Where | What gates | Threshold |
|---|---|---|---|---|
| T1 micro | every PR | GitHub-hosted runners | `cargo bench` with **instruction counts**, not wall time: rope ops, layout, highlighting, line index, hub message parse | fail at +5% instructions; a reviewer can accept with a `perf-accepted` label and a reason |
| T1 smoke | every PR | GitHub-hosted macOS arm64, Windows and Linux | `start-cold`, `type-200`, `open-1gb`, `idle` in wall time, 10 runs, median | fail only at **+50%** against main or over 2× budget. Hosted runners are too noisy for finer checks: 2.7% CV per CodSpeed [C3], and only ±50% detectable per Quansight [C4] |
| T2 nightly | each night and before every release | **dedicated reference hardware** as self-hosted runners (R-mac, R-win, R-linux), only for main and tags | all scenarios, 20 runs, median and p95, against the budget table and a rolling 7-day baseline | fail at budget breach or +10% against the baseline; results go to a JSON history and a chart |
| T3 photon | before each phase gate (G1–G4) and monthly | R-mac with an external 120 Hz screen | end-to-end key-to-photon with Typometer-style screen sampling [C2] or a 240 fps camera | report p50/p95 next to Zed, VS Code and v2 on the same machine |

Rules:
- A budget breach in T2 blocks the next tag.
- The G2 gate (08) needs **all gate values in §3 met on all three reference machines for 7 nights in a row**.
- The perf harness belongs to P0, with its own owner. Budgets that are not measured from the first commit end up negotiated, not met.

## 5. Risk register (top 10)

| # | Risk | Likelihood | Impact | Early signal | Mitigation |
|---|---|---|---|---|---|
| R1 | **The editor core grows past its M1 scope** (04). It is the largest single work item; Zed took 5 years and more than 1 M lines to reach 1.0 [E1]. | High | High (schedule) | P1 slips more than 25% on editor tickets | Day one is read-mostly code view + diff (01). Freeze the M1 list from 04. No DAP, no vim mode, no plugins in 3.0 (04, 06). Re-plan at each gate. |
| R2 | **Web-view islands eat the memory and latency budgets.** WKWebView, WebView2 and WebKitGTK each start helper processes; one per chat breaks B14. | Medium | High | `chats-5` over 400 MB in the P0 spike | *Round 2 (03-deep §4.8, plan/12 §4):* one web view per **visible** chat pane, at most 6 live, warm and frozen states under a 195 MB island budget; S3 measures it on all three OSes. Fallback: the native chat log if a real chat island costs more than 35 MB on R-mac. |
| R3 | **GPUI is pre-1.0 and owned by a competitor.** Breaking changes, or a direction we cannot follow (03, 07). | Medium | High | upstream breaking changes needing more than 1 week per quarter | Pin a version and keep a vendored fork. Wrap it in our own widget layer. Budget 10% of UI time for upgrades. |
| R4 | **Accessibility and IME** in a custom GPU UI come late and cost a rewrite of input handling. | Medium | High | VoiceOver/NVDA or Japanese/Turkish IME fails in the P0 spike | P0 spike with screen readers and IME on all 3 OSes. Add them to G2 as tests. |
| R5 | **Linux and Windows GPU and web-view variance** breaks the frame budgets (WebKitGTK, iGPU drivers, remote desktop). | Medium | Medium | T2 Linux frames miss B7 | A software-render fallback path. CEF for the preview as a fallback (08). Linux budgets at 60 Hz. |
| R6 | **Agent CLIs dominate memory** (about 250 MB each) and we cannot change them; users blame the editor. | High | Medium | user reports of "v3 uses 3 GB" | Keep the v2 sleeper (`extension/sleep.js`). Show the per-chat memory split in the Resources view. Budget only the editor-owned share (B14). |
| R7 | **Perf CI is noisy:** false alarms make people ignore it, missed regressions pile up. | High | Medium | over 1 false fail per week | Instruction counts for PR gates, wall time only on dedicated hardware, rolling baselines, a named owner. |
| R8 | **Blocking work on the UI thread** (keychain, disk, process spawn, DNS). v2 hung forever on a keychain dialog (§2.3). | Medium | High | watchdog hits in debug builds | Architecture rule plus the watchdog (B17). Keychain and spawn always on worker threads. A test with a locked or missing keychain and a slow disk (`open-1gb` on a network drive). |
| R9 | **Long dual maintenance of v2 and v3.** Parity gaps keep users on v2, and fixes land twice. | Medium | Medium | v2 bug fixes taking more than 0.5 FTE | Phase gates and the guard release (08). Day-one parity list (01). Freeze v2 features at P2. |
| R10 | **Small team plus agent-written code:** bus factor, review load, and productivity gains smaller than hoped. METR found −19% in early 2025 and about +18% (wide CI) in late 2025 [E4][E5]. | Medium | High | velocity below plan for 2 sprints | Plan at a 1.25× gain, not 2×. Tests and perf gates on every agent PR. Two people know each core area. |

Also watched, but not in the top 10:
- the Node runtime kept for the hub and adapters (05): start time and memory of the hub, to be measured in P0;
- Store and MSIX rules (08).

## 6. Effort estimate

**Assumptions:**
- 3 to 4 engineers who know Rust or will learn it, plus coding agents.
- Scope as in 01, 03, 04, 05, 06 and 08: GPUI; web islands for chats and preview; the Node hub kept at first; no plugin system or DAP in 3.0.
- "With agents" applies a **1.25× gain** to coding-heavy work and none to spikes, device testing, store work and review. This sits between METR's late-2025 central estimate (about −18% time) and DORA 2025's reported throughput gains [E5][E6]. The early-2025 METR slowdown [E4] is why it is not higher.
- v2 upkeep runs in parallel: about 0.3–0.5 FTE until P4, listed separately.

| Phase (08) | Main work | PM without agents | **PM with agents** | Calendar, 3 eng. |
|---|---|---|---|---|
| **P0 · Spikes** | GPUI + web view hello-world on 6 targets; signing and packaging; editor-core spike (rope + 1 GB viewer); a11y/IME spike; shared web view for chats; **perf harness + v2 baseline + reference hardware** (about 2 PM of the total) | 7 | **6** | 2.5–3 months |
| **P1 · Internal** | Shell host (reuse `media/shell`), chats, accounts, hub kept on Node, Rust `faustian-mcp`, terminal (PTY), file tree, read-mostly code view + diff, preview browser, updater, crash reporting, T1/T2 perf CI | 24 | **18** | 6 months |
| **P2 · Closed beta** | Editor M1 (LSP, multi-cursor, search/replace, per-hunk review), day-one parity list, import from v2 and VS Code, Windows and Linux polish, **budgets met (G2)** | 21 | **16** | 5 months |
| **P3 · Open beta** | Hardening, a11y, deb and Store, phone compatibility against the v3 hub, perf tuning of the tail (p95/max), docs | 12 | **10** | 3.5 months |
| **P4 · Cutover** | Identity takeover, staged rollout, rollback tooling, triage | 4 | **3.5** | 1.5 months |
| **P5 · v2 sunset** | Security fixes on v2, archive | 1.5 | **1.5** | 3 months (part-time) |
| **Total v3** | | **~70** | **~55 (range 40–70)** | **~18–20 months with 3 engineers; ~14–16 with 4** |
| v2 upkeep in parallel | | 6–9 | 5–8 | — |

How to read it:
- The range is mostly R1 (editor scope) and R2 (web islands).
- Getting there faster means cutting scope, not adding agents. The biggest lever is shipping P2 with a read-mostly editor plus "open in VS Code/Zed" and moving editor M1 to 3.1. That saves about 8–10 PM.
- For scale: Zed reached 1.0 after about 5 years with a funded team and a far wider scope (collaboration, extensions, its own AI) [E1][E2]. Lapce is still pre-1.0 after about 8 years [E3]. A narrower product built on GPUI and existing crates is what makes 40–70 PM plausible. It is still a large bet for a small team.

## 7. Open questions for the owner

1. **Reference machines:** is an **M1 with 8 GB** the floor for budgets, or a newer Mac? Which Windows and Linux machines represent your users?
2. **Should we buy dedicated perf hardware** (a Mac, a Windows mini PC, a Linux box, about 2,000–3,000 USD) as self-hosted runners? On a public repo they must run only for `main` and tags, never for fork PRs.
3. **What does "start" mean to you:** the window with the last layout (B1), or a chat ready to accept a message (B2)? The 300 ms target fits B1. B2 depends on the hub already running, perhaps as a login item.
4. Is a **read-only viewer for files over 50 MB** acceptable, with editing such files as a later feature?
5. Is it acceptable that the **agents' own memory** is outside the budget, so that only the editor-owned share (B14) is a gate?
6. Are the budgets **hard gates at G2**, or targets with a waiver process?
7. **Team plan:** how many engineers, from when, and how much will the owner build personally? The estimate assumes 3–4 full-time people.
8. Should v2 get a small fix now for the **UI-thread keychain block** (§2.3), or is v2 frozen except for the guard release?

## Sources

v2 code and docs (read-only, Faustian repo):
- `docs/plans/memory.md` (chat memory measurements, the sleeper, chat drawing times);
- `extension/package.json:16` (activation events);
- `extension/platform.js:23` and `extension/remote/hub.js:33` (hub socket under `HOME`);
- `extension/shell/window.js:188`, `extension/preview.js:352`, `extension/sidebar.js:52` (webviews retained when hidden);
- `extension/sleep.js`;
- `extension/test/stub-agent.js`;
- `extension/updates.js` (update check);
- `build/patch-product.js:12`;
- `build/VSCODIUM_VERSION`.

Benchmarks run for this document: `/tmp/v3-bench/09/` (`bench.mjs`, `cdp.mjs`, `mem.py`, `native/lineindex.c`, `start2.txt`, `start3.txt`, `type.txt`, `scroll.txt`, `gb.txt`), 2026-12-23.

External sources, checked 2026-12-23:

**Zed**
- [Z1] Zed vs VS Code comparison page (Zed's own claims): https://zed.dev/compare/vscode
- [Z2] This Month in GPUI, Nov 2026 (frame times, keypress-to-pixel latency at 120 Hz): https://zed.dev/blog/this-month-in-gpui-2026-11
- [Z3] Zed, "120 FPS" (frame budget, Metal HUD testing): https://zed.dev/blog/120fps
- [Z4] Zed PR refusing files of 6 GB or more: https://github.com/zed-industries/zed/pull/27458
- [Z5] Zed rope / SumTree: https://zed.dev/blog/zed-decoded-rope-sumtree

**VS Code**
- [V1] VS Code perf tools wiki: https://github.com/microsoft/vscode/wiki/%5BDEV%5D-Perf-Tools-for-VS-Code-Development
- [V2] Large-file confirmation default (`getLargeFileConfirmationLimit`): https://github.com/microsoft/vscode/blob/main/src/vs/platform/files/common/files.ts
- [V3] TextModel large-file limits: https://github.com/microsoft/vscode/blob/main/src/vs/editor/common/model/textModel.ts

**Latency**
- [L1] Pavel Fatin, "Typing with pleasure": https://pavelfatin.com/typing-with-pleasure/
- [L2] Dan Luu, input lag: https://danluu.com/input-lag/
- [L3] Dan Luu, keyboard latency: https://danluu.com/keyboard-latency/

**CI and benchmarking**
- [C1] hyperfine: https://github.com/sharkdp/hyperfine
- [C2] Typometer: https://github.com/pavelfatin/typometer
- [C3] CodSpeed, benchmark noise on GitHub runners: https://codspeed.io/blog/benchmarks-in-ci-without-noise
- [C4] Quansight, benchmarks on GitHub Actions: https://labs.quansight.org/blog/2021/08/github-actions-benchmarks/
- [C5] GitHub-hosted runner specs: https://docs.github.com/en/actions/reference/runners/github-hosted-runners

**Effort and productivity**
- [E1] Zed 1.0: https://zed.dev/blog/zed-1-0
- [E2] Zed Series B: https://zed.dev/blog/sequoia-backs-zed
- [E3] Lapce: https://github.com/lapce/lapce
- [E4] METR, early-2025 study: https://metr.org/blog/2025-07-10-early-2025-ai-experienced-os-dev-study/
- [E5] METR, 2026 uplift update: https://metr.org/blog/2026-02-24-uplift-update/
- [E6] DORA 2025: https://blog.google/technology/developers/dora-report-2025/
