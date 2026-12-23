# 02 · The programming language

## Summary (5 lines)

1. **Recommendation: Rust** for the v3 app: window, editor core, terminal, process and PTY handling, and every new native helper. It is in the fastest group in every measurement below, it has no garbage collector, and it is the only fast language that already has a shipped editor stack on macOS, Windows and Linux (Zed 1.0 on GPUI).
2. **Runner-up: C# on .NET Native AOT with Avalonia.** It is the most complete non-Rust desktop stack (best Windows and MSIX story, good agent support), but it has a garbage collector, 5–7 times the memory of Rust in the tests here, and no editor of Zed's class to learn from.
3. **Zig is the fastest raw language but not buildable by a small team today:** it is still pre-1.0 (0.17.1), its standard library changes every release, and it has no GUI toolkit. Use Zig code only through a C interface (the libghostty-vt terminal library).
4. **TypeScript stays in exactly three places:** the reused web UI inside web views, the phone app, and the existing hub for v3.0 (as topic 05 proposes), which is then ported to Rust module by module. No third language is added.
5. **The main cost of Rust is build time and a steeper language.** Both are manageable: split the code into many crates, use the fast debug settings listed in §7, and let coding agents lean on the compiler, which is where the public data says they do best.

All benchmark numbers in §3 were measured for this document on 23 Dec 2026. Sources are listed in §10.

---

## 1. What the language has to do (read from v2)

What I read: the layout of `extension/` in the v2 repo (283 `.js` files, about 52,000 lines with tests, outside `media/` and `node_modules`), the file lists of `extension/core/`, `extension/remote/` (`hub.js`, `handshake.js`, `crypto.js`, `mdns.js`, `ws.js`, `peers.js` and others), `extension/shell/`, `extension/media/shell/`, and `build/` (`patch-workbench.js`, `patch-frame.js`, `patch-browser.js`, `patch-product.js`). I did not read these files line by line; topics 01 and 05 did, and I use their counts.

From that, the language must be good at:

- **Many child processes and streams.** One agent per tab, each a child process speaking newline-delimited JSON or ACP over stdio. 36 files in `extension/` spawn processes.
- **Terminals.** A PTY per terminal, on Unix and on Windows (ConPTY).
- **A long-lived network daemon.** The hub: WebSocket, mDNS, handshake crypto, tunnels (`extension/remote/`).
- **Drawing text fast.** An editor, a terminal and long chat lists at the screen's refresh rate.
- **Three operating systems and five targets:** macOS arm64 and x64, Windows x64 and arm64 (MSIX for the Store), Linux x64.
- **Being written mostly by coding agents**, reviewed by a small team.

Topic 01 found that about 25,000 lines of v2 do not touch the VS Code API at all. They are plain Node code. This matters for the decision in §6.

---

## 2. The candidates in one table

Scores are 1 (bad) to 5 (best) for *this product*. They are my judgement, based on §3 (measured) and §4–§5 (cited).

| | Rust | Zig | C++ | Swift | Go | C# AOT | TS (Bun/Node) |
|---|---|---|---|---|---|---|---|
| Cold start | 5 | 5 | 5 | 4 | 5 | 4 | 2 |
| Memory | 5 | 5 | 5 | 4 | 3 | 3 | 1 |
| Latency (no GC pauses) | 5 | 5 | 5 | 4 | 3 | 3 | 2 |
| Binary size | 5 | 5 | 5 | 2 (off macOS) | 4 | 4 | 1 |
| macOS / Windows / Linux, incl. Windows arm64 | 5 | 4 | 4 | 2 | 5 | 5 | 5 |
| GUI and editor libraries | 5 | 1 | 4 | 2 (5 on macOS only) | 1 | 4 | 5 (web) |
| Terminal and PTY libraries | 5 | 4 | 3 | 2 | 3 | 2 | 4 |
| Async, processes | 5 | 3 | 3 | 4 | 5 | 5 | 5 |
| Memory and thread safety | 5 | 2 | 1 | 4 | 4 | 4 | 4 |
| Compile times | 2 | 4 | 2 | 3 | 5 | 4 | 5 |
| Hiring | 3 | 1 | 4 | 2 | 4 | 5 | 5 |
| How well agents write it | 5 | 2 | 3 | 3 | 4 | 4 | 5 |
| **Total (of 60)** | **55** | **41** | **44** | **36** | **46** | **47** | **44** |

---

## 3. Measurements made for this document

### 3.1 Setup

- **Machine:** Apple M5, 10 cores, 32 GB, macOS 26.5.1.
- **Versions:** rustc 1.100.1, Zig 0.17.1, Apple clang 21.0.0 with simdjson 5.5.0, Swift 6.3.3, Go 1.27.5, .NET SDK 11.0.101 (Native AOT), Bun 1.3.14, Node 24.18.0.
- **Files:** everything is in `/tmp/v3-bench/language/`: sources in `src/`, binaries in `bin/`, the runner `run.py`, the data generator `gen.js`, raw output in `results-1.txt` and `results-2.txt`. Toolchains were downloaded into `toolchains/` there, not installed on the system.
- **Build flags:** Rust `--release` with LTO, one codegen unit, `panic=abort`, stripped. Zig `-O ReleaseFast -fstrip`. C++ `-O2`, stripped. Swift `-O`, stripped. Go `-ldflags "-s -w"`. C# `PublishAot`, `OptimizationPreference=Speed`, invariant globalization, stripped.
- **Important limit:** the machine was shared with the other nine planning agents. The load average was 95–120 on 10 cores during the runs. **Wall-clock times are therefore inflated and noisy.** The reliable column is **CPU time** (user + system, best of N runs), which load barely changes. Peak memory is also reliable. Rerun on an idle machine before quoting wall times to anyone.
- **Not measured:** GC pause lengths (wall-clock jitter under this load would make them meaningless), Windows and Linux, and GUI frame times. Those belong to topic 09's budgets.

### 3.2 Test A: start, print one line, exit (40 runs)

| | CPU time, best (ms) | Wall time, best (ms) | Peak memory (MB) | Binary size |
|---|---|---|---|---|
| Zig | 1.62 | 2.39 | 1.5 | 257 KB |
| Rust | 1.82 | 4.23 | 1.4 | 387 KB |
| C++ | 2.05 | 7.67 | 1.4 | 239 KB |
| Go | 2.48 | 3.80 | 4.3 | 2.68 MB |
| Swift | 3.30 | 5.63 | 5.5 | 78 KB (uses the Swift runtime that macOS ships) |
| C# Native AOT | 3.99 | 4.88 | 7.8 | 3.11 MB |
| Bun, compiled to one file | 14.01 | 25.48 | 25.4 | 63.4 MB |
| Bun, script | 16.09 | 22.62 | 27.8 | (runtime 63.1 MB) |
| Node, script | 28.03 | 35.38 | 43.5 | (runtime binary 244 MB on this machine) |

Reading: all six compiled languages start in a few milliseconds. The difference between them is too small for a person to notice. The JavaScript runtimes cost 7–15 times more CPU to start and 20–30 times more memory before any work is done.

### 3.3 Test B: read an agent stream (126 MB, 200,000 JSON lines; 5 runs)

The file imitates an agent's stream-json output: each line has a type, a message with text and tool-call blocks, and token counts. Each program reads it line by line, decodes each line into typed fields, and adds up three totals. All eight programs print the same totals. Each uses the JSON library a team would normally pick.

| | JSON library | CPU time, best (ms) | Peak memory (MB) |
|---|---|---|---|
| C++ | simdjson, on-demand | 88 | 1.6 |
| Rust | serde_json, typed, borrowed strings | 186 | 2.5 |
| Zig | std.json, typed | 291 | 2.6 |
| C# Native AOT | System.Text.Json, source-generated | 517 | 16.8 |
| Go | encoding/json | 576 | 11.3 |
| Node | JSON.parse | 794 | 164.8 |
| Bun | JSON.parse | 826 | 118.4 |
| Swift | Foundation JSONDecoder | 1,994 | 6.3 |

Reading:

- C++ wins because simdjson's on-demand mode skips the fields the program never asks for. A Rust binding and a Rust port of simdjson exist, so this lead is a library choice, not a language limit.
- Rust and Zig handle about 430–680 MB of JSON per CPU-second with 2.5 MB of memory. An agent stream is thousands of times smaller than that, so **stream parsing will never be the bottleneck in a Rust, Zig or C++ core.**
- Go and C# are 3 times slower than Rust and use 4–7 times the memory, which is still fine for this job.
- JavaScript needs about 45–65 times Rust's memory for the same stream.
- Swift's standard decoder is the slowest by far. This is a known cost of Foundation's JSONDecoder, not of Swift's compiled code.

### 3.4 Test C: start 100 child processes one after another and read their output (5 runs)

| | CPU time, best (ms) | Peak memory (MB) |
|---|---|---|
| Zig | 192 | 1.8 |
| C++ | 198 | 1.4 |
| Bun | 206 | 35.6 |
| Rust | 215 | 1.7 |
| C# Native AOT | 241 | 9.1 |
| Swift | 241 | 6.9 |
| Node | 247 | 49.3 |
| Go | 335 | 7.7 |

Reading: about 2 ms of CPU per child in every language. The operating system does almost all of this work. **Process start speed does not separate the candidates.**

### 3.5 Build times

Wall-clock build times under this load are not usable. Two CPU-time figures are: the Rust benchmark (serde, serde_json, full LTO, from nothing) took 17 s of CPU, and the Go one (including the standard library, from nothing) took 10 s. Published numbers for real projects are in §5.6.

### 3.6 One more data point: how the agent did

I am a coding agent and wrote all eight programs. Seven compiled and gave the right totals on the first try. The Zig one could not be written from memory: Zig 0.17 changed how `main`, files, readers and child processes work (the new `std.Io` interface), so I had to read the standard library source in the download before writing it. It then worked on the first try. This is one small sample, but it matches the general point in §5.7: agents are weaker where a language keeps changing.

---

## 4. The candidates one by one

### 4.1 Rust (recommended)

- **Speed and memory:** in the top group in all three tests; no garbage collector, so no collector pauses in a frame.
- **Proof it works for this exact product type:** Zed reached 1.0 on 29 Apr 2026 with more than a million lines of Rust, on macOS, Windows and Linux, drawn by its own framework GPUI "like a video game" [Z1]. Zed's Windows build shipped on 15 Oct 2025 with a DirectX 11 renderer and DirectWrite text [Z2]. GPUI moved to its own Apache-2.0 repository with a new crates.io release on 9 Dec 2026 [Z3].
- **Agents and terminals in Rust already:** OpenAI rewrote its Codex CLI from TypeScript to Rust, citing performance, security (native sandboxing) and no runtime dependency [C1]. The Agent Client Protocol that v2 already uses (`extension/acp.js`) comes from Zed and has a Rust crate.
- **Libraries for our list in §1:** tokio (async, processes), portable-pty 0.9 (Unix PTY and Windows ConPTY) [T1], alacritty_terminal, and safe Rust bindings to libghostty-vt (0.2.0, still unstable) [T2]; tree-sitter; Microsoft's own `windows` crate for Win32 and WinRT.
- **Platforms:** macOS arm64, Windows x64, Windows arm64 and Linux x64 and arm64 are all Tier 1 with host tools. macOS x64 is Tier 2 with host tools, which still means official builds [R1]. Microsoft documents MSIX packaging for Rust apps with its winapp CLI [R2].
- **Weak points:** build times (§5.6), a steeper language, and GPUI gives no stability promise (topics 03 and 07 cover that risk).

### 4.2 Zig

- **Speed:** fastest start in the tests here, tiny binaries, no hidden allocation. Ghostty 1.4 (27 Oct 2026) shows what it can do: plain-text terminal parsing went from 128 to 725 MB/s, and its terminal core now works on Windows and is tested there [G1].
- **Why not:** Zig is not 1.0. The latest stable is 0.17.1 (Nov 2026), and the release notes still list things required "before tagging Zig 1.0" [G2]. The standard library changed again in 0.17 (see §3.6). The fast self-hosted compiler backend is not yet the default on Windows or arm64 [G2]. There is no cross-platform GUI toolkit; Ghostty itself uses Swift on macOS and GTK on Linux, and its GUI has dropped the Windows roadmap [G1]. No memory safety. 2.1% of developers use it [S1]. No public benchmark of coding agents covers it.
- **How we still benefit:** libghostty-vt has a C interface and Rust bindings. Topic 05 decides whether the terminal uses it.

### 4.3 C++

- **Speed:** equal to Rust and Zig; the best JSON library in the test is C++.
- **Why not:** no memory or thread safety, which is the wrong trade for a program that runs untrusted agent output through terminals and parsers. No standard package manager or build system; each of the three platforms needs its own care. Agents solved the fewest tasks in C and C++ of the seven language groups in SWE-bench Multilingual (28.6%) [A1]. Qt is a mature GUI option, but its licence is LGPL or commercial, and a code editor on it would be written from nothing.

### 4.4 Swift

- **Good:** the best language for a macOS-only app; automatic reference counting instead of a collector.
- **Why not:** v3 must ship on Windows and Linux. Swift 6.3 has Windows x64 and arm64 toolchains [W1], but there is no official GUI toolkit off Apple platforms; the community SwiftUI ports are described as experimental by their own authors [W1]. Off macOS the app must carry the Swift runtime and Foundation. Foundation's JSON decoder was the slowest in Test B by a wide margin. 5.4% of developers use Swift [S1], nearly all on Apple platforms.

### 4.5 Go

- **Good:** fastest builds, simple, excellent for the hub's kind of work (network daemon, many processes), and Microsoft chose it to port the TypeScript compiler, because Go allowed a line-by-line port of garbage-collected code [M1].
- **Why not:** no serious GUI or editor stack. Wails is a web view shell; Fyne and Gio are small; none has a code editor or terminal to build on [O1]. It has a garbage collector: the new Green Tea collector, default since Go 1.26, cuts collector CPU cost by 10–40%, but the Go team's post does not claim shorter pauses [O2]. Agents solved 31% of Go tasks in SWE-bench Multilingual, well below Rust's 58% [A1].
- **Tempting use we reject:** Go only for the hub. That would mean two native languages, two build systems and two sets of platform bugs for a small team.

### 4.6 C# on .NET Native AOT (runner-up)

- **Good:** starts in 4 ms and 7.8 MB in Test A, 3.1 MB binary, no runtime to install. Avalonia is a mature, MIT-licensed GUI toolkit that draws its own controls on all three systems and supports Native AOT [N1]; AvaloniaEdit is a working code editor control. Windows, MSIX and arm64 are first-class because Microsoft owns the chain. 27.8% of developers use C# [S1], and agents write it well.
- **Why second:** it has a garbage collector, so pause-free frames cannot be promised, only tuned. Memory was 5–7 times Rust's in the tests. Native AOT restricts reflection and some libraries [N1]. There is no editor of Zed's class in C# to learn from, and the terminal and tree-sitter pieces would come through C bindings anyway. Uno's own Native AOT figures for a desktop app are about 300 ms to start and about 212 MB of memory [N2], far from Zed's class.
- **When to switch to it:** if the GPUI risks in topic 03 turn out to be blocking and the owner prefers one managed language over Rust plus web views.

### 4.7 TypeScript on Bun or Node (today's baseline)

- **Good:** v2 is written in it, agents write it best, and the web UI can be reused.
- **Why not for the core:** in the tests it needs 20–30 times the memory to start and about 45–65 times the memory to read a stream, and a compiled Bun program is 63 MB before any of our code. Moving the editor off VS Code but keeping a JavaScript core would keep most of the weight the owner wants to lose.
- **Where it stays:** see §6.

---

## 5. The criteria across languages (cited)

### 5.1 Cold start, memory, binary size
Measured in §3. Rust, Zig and C++ are equal for practical purposes. Published comparisons of whole editors agree in direction: reviews in 2026 report Zed cold starts of roughly 0.2–0.6 s against 1.3–2.1 s for VS Code [Z4]. These are secondary sources with unclear method; topic 09 should measure this itself.

### 5.2 Latency and garbage collection
Rust, Zig and C++ have no collector. Swift counts references. Go, C# and JavaScript have collectors that can pause or steal CPU in the middle of a frame. At 120 frames per second a frame has 8.3 ms. A collector does not make that impossible, but it turns it from a design property into a tuning task that never ends.

### 5.3 Cross-platform
Rust, Go and C# cover all five targets officially. Zig cross-compiles to all of them but is pre-1.0. Swift and C++ can target all of them, with real per-platform work. Zed's Windows report is the honest list of what a Rust GPU app must still do on Windows by hand: a DirectX 11 renderer because Vulkan is not always present, DirectWrite text, a helper binary for updates because a running `.exe` cannot be replaced, and minidump crash reports [Z5]. That work is the same in any native language; in Rust it is already done inside GPUI.

### 5.4 GUI, text and terminal libraries
This criterion decides the outcome. Only two candidates have a proven native editor stack that runs on all three systems: Rust (GPUI, plus Zed's public design to learn from) and C# (Avalonia with AvaloniaEdit). C++ has Qt. Zig, Go and cross-platform Swift have none.

### 5.5 Safety
Faustian reads agent output, terminal escape sequences, web content and phone traffic. Memory-safe by default: Rust, Go, C#, Swift, TypeScript. Not memory-safe: C++ and Zig. Only Rust is both memory-safe and collector-free, and only Rust checks data races at compile time.

### 5.6 Compile times
This is Rust's real weakness. In the Rust project's 2025 survey (over 3,700 answers), 55% wait more than ten seconds for a rebuild, and about 45% of people who stopped using Rust named compile times as a reason [R3]. The project's 2026 goals include a faster debug backend, a faster linker and the parallel front end; a February 2026 test found the Cranelift backend about 5% faster than LLVM for an incremental build of Zed [R4]. Go builds are the fastest of the group; C# and Zig are in between; C++ is as slow as Rust without Rust's tooling.

### 5.7 How well coding agents write it
- **SWE-bench Multilingual** (300 real GitHub tasks; SWE-agent with Claude 3.7 Sonnet; May 2025): Rust 58.1% solved, Java 53.5%, PHP 48.8%, Ruby 43.2%, JavaScript/TypeScript 34.9%, Go 31.0%, C/C++ 28.6% [A1]. About 43 tasks per language and one model, so read it as a direction, not a ranking. It has no Zig, Swift or C# tasks.
- **Chess-engine study** (Acher and Jézéquel, June 2026; Claude Code and Codex building 34 engines in 17 languages): the only engines that reached 1900–2100 Elo were in Java and Rust; mainstream languages cost a median of about $40 per engine, exotic ones $60–$480 [A2]. It has no Go, C#, Swift, Zig or TypeScript engines.
- **Why Rust does well:** the compiler rejects whole classes of mistakes and explains them, so an agent gets a precise error to fix instead of a crash later. For a team that reviews more than it types, "it compiles" meaning more is worth a lot.
- **Zig:** no public data; my own sample in §3.6 shows the churn problem.

### 5.8 Hiring
Share of developers who used each language in the past year (Stack Overflow 2025, all respondents): JavaScript 66%, TypeScript 43.6%, C# 27.8%, C++ 23.5%, Go 16.4%, Rust 14.8%, Swift 5.4%, Zig 2.1% [S1]. Rust's pool is smaller than C#'s or Go's but seven times Zig's, and the people in it are the ones who build editors and terminals.

---

## 6. Where each language is used in v3

| Part | Language | Why |
|---|---|---|
| App shell, window, editor core, terminal, PTY, process supervision, updater, new native helpers | **Rust** | The recommendation. |
| Reused shell and chat UI inside web views (`extension/media/shell/`) | TypeScript/JavaScript, HTML, CSS | Topic 03 keeps these as web islands at first. It is UI code, not core code. |
| Hub, MCP server, jobs, Docker, devices (the ~25,000 host-independent lines) | JavaScript on a shipped runtime **for v3.0**, then **Rust**, one module at a time | Topic 05's plan. A rewrite of working protocol code before the first release adds risk and no user-visible speed. Each port must pass golden tests on the existing wire protocols. |
| Phone app (`mobile/`) | TypeScript (Expo), unchanged | Out of scope for v3. |
| Third-party libraries with a C interface (tree-sitter, possibly libghostty-vt) | C or Zig, used through Rust bindings | We do not write code in these languages. |

Rules that keep this from growing:

1. **New native code is Rust.** No Go, C++, Swift or Zig code of our own, with one exception: the few lines of platform glue a system API forces (for example Objective-C or Swift for a macOS extension point).
2. **The JavaScript runtime is on a removal path.** Every release after 3.0 should move at least one hub module to Rust. The end state is one language for everything outside the web views and the phone.
3. **A port is a translation with tests, not a redesign.** This is the lesson of the TypeScript compiler's move to Go [M1].

---

## 7. Making Rust workable for a small team with agents

- **Many small crates** in one workspace (editor core, terminal, hub client, UI views, platform layer), so a change rebuilds little.
- **Fast debug builds:** dependencies optimized, our own crates not; split debug info off; a fast linker; a shared build cache in CI. Try the Cranelift debug backend when it is stable on all our targets [R4].
- **A budget, checked in CI:** for example incremental debug rebuild under 10 s and clean release build under 15 min. Topic 09 owns the numbers.
- **Rules agents follow:** `unsafe` only in the platform crate and reviewed by a person; no `unwrap` outside tests; `clippy` and `rustfmt` enforced; no async inside the editor core (topic 07's lesson from Xi).
- **Pin the toolchain and GPUI version** in the repo, and update on purpose, not by drift.

---

## 8. Risks of the recommendation

| Risk | How likely | What we do |
|---|---|---|
| Rust build times slow the team and the agents | Likely | §7. Measure from day one. |
| GPUI is pre-1.0 and owned by a company with a competing product | Real | Topics 03 and 07. The language choice survives a UI change: Tauri, the UI runner-up, is also Rust. |
| Few people on the team know Rust well | Depends on the team | Agents write most code; reviewers need to read Rust, which is easier than writing it. One experienced Rust reviewer is needed from the start. |
| The hub stays on JavaScript longer than planned | Likely | Rule 2 in §6, tracked per release. |
| macOS x64 is Tier 2 in Rust | Low impact | It still has official builds and host tools [R1]. Test it in CI. |

---

## 9. Open questions for the owner

1. **Does "fastest" mean the whole product or the app the user sees?** I assumed the second: the Rust app is fast on day one, and the hub moves to Rust later. If it must be the first, v3.0 takes longer.
2. **Is shipping a JavaScript runtime inside v3.0 acceptable** (about 60 MB for Bun, more for Node), for the hub and for the agent adapters that are npm packages?
3. **Who reviews Rust?** Is there at least one person who can read and judge Rust code, or should one be hired or contracted before building starts?
4. **Is a dependency on GPUI (pre-1.0, steered by Zed) acceptable**, given that the fallback UI (Tauri) keeps the same language?
5. **Is Intel macOS still a required target for v3?** It is the only Tier 2 target in the list, and dropping it removes one build and test lane.
6. **Should the benchmarks be rerun on an idle machine, and on Windows and Linux**, before the master plan quotes them? The CPU and memory figures here are sound; the wall-clock ones are not.
7. **May the terminal depend on a Zig-built library (libghostty-vt)?** It adds the Zig compiler to our build, pinned to one version.

---

## 10. Sources

Benchmarks made for this document: `/tmp/v3-bench/language/` (`results-1.txt`, `results-2.txt`, `src/`, `run.py`, `gen.js`).

- [Z1] Zed is 1.0 (29 Apr 2026): https://zed.dev/blog/zed-1-0
- [Z2] Zed for Windows is here (15 Oct 2025): https://zed.dev/blog/zed-for-windows-is-here
- [Z3] GPUI in its own repository (9 Dec 2026): https://zed.dev/blog/gpui-own-repository
- [Z4] Secondary reviews of Zed and VS Code start times (2026, method unclear): https://tech-insider.org/zed-vs-vscode-2026/ and https://dev.to/pickuma/zed-editor-review-a-gpu-accelerated-code-editor-worth-switching-for-2hjk
- [Z5] Zed for Windows: what's taking so long (19 Aug 2025): https://zed.dev/blog/windows-progress-report
- [C1] Codex CLI rewritten in Rust (InfoQ, June 2025): https://www.infoq.com/news/2025/06/codex-cli-rust-native-rewrite
- [T1] portable-pty: https://docs.rs/portable-pty
- [T2] libghostty-vt Rust bindings: https://docs.rs/libghostty-vt
- [R1] Rust platform support: https://doc.rust-lang.org/rustc/platform-support.html
- [R2] Microsoft winapp CLI guide for Rust: https://learn.microsoft.com/windows/apps/dev-tools/winapp-cli/guides/rust
- [R3] Rust compiler performance survey 2025 results: https://blog.rust-lang.org/2025/09/10/rust-compiler-performance-survey-2025-results/
- [R4] Rust 2026 goals, fast builds and Cranelift: https://rust-lang.github.io/rust-project-goals/2026/roadmap-fast-builds.html and https://rust-lang.github.io/rust-project-goals/2026/improve-cg_clif-performance.html
- [G1] Ghostty 1.4.0 release notes (27 Oct 2026): https://ghostty.org/docs/install/release-notes/1-4-0
- [G2] Zig downloads and 0.17.0 release notes: https://ziglang.org/download/ and https://ziglang.org/download/0.17.0/release-notes.html
- [W1] Swift on Windows: https://swift.org/install/windows/ and https://forums.swift.org/c/platform/windows/67
- [M1] TypeScript's native port to Go (11 Mar 2025): https://devblogs.microsoft.com/typescript/typescript-native-port/ and https://www.devclass.com/development/2025/03/12/typescript-compiler-ported-to-native-code-c-faithful-ask-why-go-was-used/1622506
- [O1] Go GUI options: https://v3.wails.io and https://en.wikipedia.org/wiki/Fyne_(software)
- [O2] The Green Tea garbage collector (29 Oct 2025): https://go.dev/blog/greenteagc and https://go.dev/doc/go1.26
- [N1] Avalonia Native AOT: https://docs.avaloniaui.net/docs/deployment/native-aot
- [N2] Uno Platform Native AOT figures: https://platform.uno/blog/native-aot-in-uno-platform-faster-startup-five-platforms/
- [A1] SWE-bench Multilingual, per-language results (May 2025): https://www.swebench.com/multilingual.html
- [A2] Acher and Jézéquel, "Do programming languages still matter to your AI coding agent teammate?" (11 Jun 2026): https://arxiv.org/abs/2606.13763
- [S1] Stack Overflow Developer Survey 2025, technology: https://survey.stackoverflow.co/2025/technology/

Not verified by me: the exact GPUI crate version, the Zed start-time figures in [Z4], and the TypeScript blog URL in [M1] (the search result gave the post's date and content, not this exact address).
