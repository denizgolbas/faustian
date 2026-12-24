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
| Stand-in agent (T-0.5) | `testing/stub-agent/stub-agent.js` |
| v2 driver over CDP | `bench/v2/bench.mjs`, `bench/v2/prepare.sh`, `bench/v2/cdp.mjs` |
| CI smoke on free hosted runners, manual only | `.github/workflows/bench-smoke.yml` |

## Running

```sh
cargo build --release -p faustian-bench        # from the repo root (workspace)
./target/release/faustian --bench all --bench-out v3.json            # or one scenario; --quick for a short run
./target/release/faustian --bench open-1gb --data-dir /tmp/s12/data   # writes the 1 GiB log once

bench/v2/prepare.sh                         # hidden copy of /Applications/Faustian.app in /tmp/s12/v2
node bench/v2/bench.mjs all --out /tmp/s12/out   # refuses to run for now: see "Safety" below
```

**The v2 driver is documentation, not a tool, for now.** It exits with code 4 unless
`FAUSTIAN_BENCH_FOCUS_TESTED=1` is set. Set that variable only after the isolated focus test
(below) has been done with the owner at the machine.

Exit code: 0 all gates met (or none checked), 1 a gate missed, 2 the scenario could not run.

Scenarios: `start-cold`, `type-200`, `scroll-100k`, `open-1gb`, `chats-5`, `idle-cpu` in both
drivers; v2 also has `first-launch` and `scroll-chat-5000`. Waiting for the product window:
`start-restore`, `open-50mb`, and `first-launch` / `scroll-chat-5000` on the v3 side.

## Result file (`faustian-bench/1`)

```json
{ "schema": "faustian-bench/1", "scenario": "open-1gb", "target": "v2 | v3 | v3-headless", "version": "…",
  "machine": { "os": "macos", "arch": "aarch64", "cpu": "…", "mem_gb": 32, "reference": "owner-mac | ''" },
  "started": 1798000000,
  "metrics": [ { "id": "first_screen_ms", "budget": "B9", "unit": "ms", "n": 3, "p50": 0, "p95": 0, "max": 0,
                 "samples": [], "gate": 500, "pass": true } ],
  "notes": [] }
```

- Percentiles are nearest rank (index ⌊n·p⌋), the same in Rust and JS.
- `gate` is the plan/09 §3 gate value (Mac column); `pass` compares p95 with it.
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
- **v3 headless memory (B11):** the peak footprint while viewing (sampled every 2 ms) minus
  the footprint before. Headless results check no gate, including open-1gb.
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
- **LSUIElement alone is not enough, and the cause is NOT confirmed.** On 24 Dec 2026 the copy
  became the frontmost app for about 6 s. v2 reveals its panels with `preserveFocus: false`:
  the shell when it opens (`extension/shell/window.js:254`) and every area switch
  (`window.js:357`, `setArea('ajanlar')`). Several paths reach those lines: `faustian start`,
  `faustian reveal`, and a click on a chat row in the shell (`{op:'show'}`). The CLI file open
  (`out/cli.js --reuse-window`) focuses the window too. The driver dropped `reveal` and the CLI
  file open, but `faustian start` and the row click remain. So either that reveal is the cause
  and most scenarios can still raise the copy, or the cause is something else.
- **Isolated focus test (before `FAUSTIAN_BENCH_FOCUS_TESTED=1`).** Do it with the owner at the
  machine and nothing else running. Launch the copy alone, then make each call (`faustian
  start`, a row click, Quick Open) once by hand. Each time, check `lsappinfo front` and watch the
  screen. Write down which call raises it. Only if none does may the variable be set.
- **Guard.** `guard.mjs` runs as its own process, started before the copy and stopped after it.
  Every 100 ms it reads `lsappinfo front`. If the copy is in front, the guard kills it
  (`pkill -9 -f <copy>/Contents/`), writes `guard-abort` and the driver stops with exit code 3.
  It also kills the copy when the driver dies. The driver handles SIGINT, SIGTERM and SIGHUP the
  same way: kill the copy, stop the guard.
- **Only the prepared copy.** `V2_APP` must be the copy from `prepare.sh`: bundle id
  `dev.faustian.s12bench` with `LSUIElement` set, and nothing under /Applications. The driver
  refuses anything else, because its kill pattern is that path.
- Also passed: `--disable-crash-reporter`, `-ApplePersistenceIgnoreState YES`,
  `window.restoreWindows: none`, `window.dialogStyle: custom`, workspace trust off.
- **Leftovers in the real ~/Library.** macOS writes by bundle id whatever HOME the app has. After
  the 24 Dec runs, `~/Library/Preferences/dev.faustian.s12bench.plist` exists. `prepare.sh` and
  the driver's teardown delete these names only: Preferences plist, Saved Application State,
  Caches, HTTPStorages and WebKit for `dev.faustian.s12bench`.
- Run it only on a quiet machine. The numbers in `spikes/7sveb0/results` were taken under heavy
  load and are marked invalid.

## Known flaws (not fixed yet)

- `open-1gb` on v2: the first-screen timer includes the Quick Open wait and a fixed
  `sleep(500)` before Enter.
- Idle and memory baselines (B13, B14, B16) run with `--disable-renderer-backgrounding` and
  `--disable-background-timer-throttling`, so v2 is not throttled as a hidden window normally
  is. Its idle CPU and wakeups may read high.
- The JS and Rust gate tables differ. JS gates `frame_work_ms` and has `B7:frame_ms` 8.33;
  Rust gates `frame_cpu_ms` at 4.0. One table should be generated from the other.

## Where measurements run

- **Real numbers:** by hand on the owner's Mac, only when it is quiet (no heavy builds, swap
  not full). Run `faustian --bench all` and `node bench/v2/bench.mjs all`, then keep the JSON
  files under `spikes/<item>/results`. Set `FAUSTIAN_REF_MACHINE=owner-mac` to label them.
- **Windows and Linux:** only on free GitHub-hosted runners through `bench-smoke.yml`, started
  by hand (`workflow_dispatch`). Those runs prove the scenarios work there. They are not timing
  references.
- There are no dedicated measurement machines and no nightly measurement lane (owner decision,
  plan/13).
