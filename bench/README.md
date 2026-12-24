# Bench harness (S12)

The plan/09 §4 harness: one set of scenarios, run against v3 (`faustian --bench`) and against v2
(`bench/v2/bench.mjs`), both writing the same result file. The S12 report with the first numbers
is `spikes/7sveb0/RAPOR.md`.

| Part | Where |
|---|---|
| `faustian --bench <scenario>` (stand-in until the app binary exists) | `crates/faustian-bench/src/bin/faustian.rs` |
| Scenarios, `Target` trait, headless stand-in | `crates/faustian-bench/src/{scenarios,target}.rs` |
| Outside measurement: process tree, memory, CPU, wakeups, start time | `crates/faustian-bench/src/sample.rs`, CLI `fbench-probe` |
| 1 GB log viewer core (`pread`, sparse line index) | `crates/faustian-bench/src/viewer.rs` |
| Stand-in agent (v2's `extension/test/stub-agent.js`, MIT) | `bench/stub-agent/stub-agent.js` |
| v2 driver over CDP | `bench/v2/bench.mjs`, `bench/v2/prepare.sh`, `bench/v2/cdp.mjs` |
| CI: T1 smoke (hosted), T2 nightly (reference machines) | `.github/workflows/bench-smoke.yml`, `bench-nightly.yml` |

## Running

```sh
cd crates/faustian-bench && cargo build --release
./target/release/faustian --bench all --bench-out v3.json            # or one scenario; --quick for a short run
./target/release/faustian --bench open-1gb --data-dir /tmp/s12/data   # writes the 1 GiB log once

bench/v2/prepare.sh                         # hidden copy of /Applications/Faustian.app in /tmp/s12/v2
node bench/v2/bench.mjs all --out /tmp/s12/out
```

Exit code: 0 all gates met (or none checked), 1 a gate missed, 2 the scenario could not run.

Scenarios: `start-cold`, `type-200`, `scroll-100k`, `open-1gb`, `chats-5`, `idle-cpu` in both
drivers; v2 also has `first-launch` and `scroll-chat-5000`. Waiting for the product window:
`start-restore`, `open-50mb`, and `first-launch` / `scroll-chat-5000` on the v3 side.

## Result file (`faustian-bench/1`)

```json
{ "schema": "faustian-bench/1", "scenario": "open-1gb", "target": "v2 | v3 | v3-headless", "version": "…",
  "machine": { "os": "macos", "arch": "aarch64", "cpu": "…", "mem_gb": 32, "reference": "r-mac | ''" },
  "started": 1798000000,
  "metrics": [ { "id": "first_screen_ms", "budget": "B9", "unit": "ms", "n": 3, "p50": 0, "p95": 0, "max": 0,
                 "samples": [], "gate": 500, "pass": true } ],
  "notes": [] }
```

- Percentiles are nearest rank (index ⌊n·p⌋), the same in Rust and JS.
- `gate` is the R-mac value from plan/09 §3; `pass` compares p95 with it.
- `v3-headless` results carry no `pass`: there is no window yet, so their UI numbers are only the
  harness's CPU floor.

## How each number is taken

- **Times** use OS clocks. v2 start times run from the main process's kernel start time
  (`proc_pidinfo`, through `fbench-probe start`) to the renderer's `performance` marks (epoch
  clock). The v3 `Target` takes input times from the OS event and present times from the
  compositor, as plan/09 §4 lists. The headless stand-in uses the monotonic clock.
- **Memory** is read from outside, summed over the process tree: macOS `phys_footprint`
  (`proc_pid_rusage`), Linux PSS (`smaps_rollup`), Windows private bytes. In `chats-5`, the
  editor-owned share is the tree minus the agent processes and their children; B15 is the whole
  tree.
- **Idle CPU and wakeups** (B16) take two snapshots of the same tree 20 s apart. Wakeups are
  macOS package-idle + interrupt wakeups. Linux has no such counter, so context switches stand in.
- **v2 typing** runs from the keydown event's timestamp to the task after the next
  `requestAnimationFrame`. That is the frame produced, not presented.
- **v2 frames.** The copy's window is never in front, so macOS paces it at about 75 Hz, not the
  panel's 120 Hz. Dropped frames are counted against the pace actually seen: an interval of k
  paces drops k−1 frames. `frame_work_ms` (rAF callback → next task) is the main-thread work per
  frame, compared with B7's CPU-frame gate.

## Safety rules for the v2 driver

- Only a copy runs, with `LSUIElement` set and its own bundle id (`prepare.sh`).
- It is started with `open -g -j -n` under `env -i`, with its own HOME, `--user-data-dir` and
  `--extensions-dir`. It is driven only through CDP, never activated, and killed after each
  scenario.
- `env -i` matters: an agent running inside Faustian v2 inherits `ELECTRON_RUN_AS_NODE` and
  `VSCODE_IPC_HOOK`. Without the clean environment the copy would start as Node or talk to the
  real app.
- Every chat runs the stand-in agent (`FAUSTIAN_TEST_AGENT`), so there are no accounts, no
  network and no model.
- **LSUIElement alone is not enough.** On 24 Dec 2026 the copy became the frontmost app for about
  6 s. Two calls ask VS Code to focus its window, and macOS then activates even an LSUIElement
  app: `faustian reveal` (a webview reveal without preserveFocus) and opening a file through
  `out/cli.js --reuse-window`. The driver no longer uses either. A chat is opened by clicking its
  row in the shell's DOM, and the 1 GB log through Quick Open typed over CDP (neither tested
  yet). A guard checks `lsappinfo front` every 100 ms. If the copy is in front, the guard kills it
  and stops the run with exit code 3.
- Also passed: `--disable-crash-reporter`, `window.restoreWindows: none`, workspace trust off.
- Run it only on a quiet machine. The numbers in `spikes/7sveb0/results` were taken under heavy
  load and are marked invalid.

## Reference machines (T2)

`bench-nightly.yml` runs on self-hosted runners labelled `r-mac`, `r-win` and `r-linux`. It runs
for `main` (schedule, manual dispatch) and tags only, never for pull requests. To attach a
machine:

1. Hardware per plan/09 §3: **R-mac** MacBook Air M1, 8 GB, current macOS, plus a 120 Hz
   external screen. **R-win** 4-core x64 laptop (about i5-1235U), 16 GB, Windows 11.
   **R-linux** the same class with Ubuntu LTS, Intel iGPU, Wayland.
2. A dedicated user, auto-login, no other apps. Sleep, Spotlight indexing, automatic updates and
   Time Machine / Windows Update active hours off. Plugged in, fixed power mode.
3. Install Rust stable, Node 22 and (R-mac) Faustian v2 in /Applications, for the v2 lane.
4. Register the runner: repo Settings → Actions → Runners → New self-hosted runner. Add the
   label (`r-mac` / `r-win` / `r-linux`) and run it as a service.
5. In repo settings, keep "Require approval for all outside collaborators" on. Never add these
   labels to a workflow that runs on `pull_request`.
6. Record the machine's model, OS build and display in the runner description. Results carry
   `machine.reference` from `FAUSTIAN_REF_MACHINE`.

The 7-day rolling baseline and the +10% check (plan/09 §4) need a few nights of history first.
They will read the uploaded `bench-*.json` artifacts; not built yet.
