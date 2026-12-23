# 07 · Prior art: fork, embed or build?

## Summary (5 lines)
1. **Recommendation: build v3 ourselves on Apache/MIT parts. Fork no editor, and embed no editor as the core.** The base is GPUI (Zed's UI framework, Apache-2.0, in its own repo since 9 Dec 2026) plus GPUI Kit (Apache-2.0), tree-sitter, a terminal VT library and the ACP crate. We write the editor, the shell and the agent views ourselves.
2. **Forking Zed is the one serious alternative, and we reject it for licence reasons.** Every crate we would want (`editor`, `rope`, `multi_buffer`, `terminal`, `lsp`, `acp_thread`, `agent_ui`, `workspace`) is GPL-3.0-or-later. A fork makes all of Faustian GPL for good (today it is MIT). It also ties us to roughly 1.5–2 M lines of Rust that change every week, and Zed already ships the "parallel agents in one window" feature we would be forking.
3. **Neovim** (Apache-2.0, `nvim --embed`) is a good optional "Neovim mode" later, but not the core: agent-aware buffers, per-hunk review and IME need a buffer we own. **Helix, Lapce, Theia, Pulsar and Warp** are sources of ideas, not bases. Helix and Lapce have no agent features and small cores. Theia and Pulsar are Electron again, which misses the "fastest" goal. Warp is AGPL apart from its UI crates.
4. **Lessons we adopt:** from Xi, don't split the UI and the editor core into separate processes, and keep async out of the editor. From Fleet (shut down 22 Dec 2025), the product must have its own niche. From Zed, ACP over stdio is the agent interface, the same one v2 already uses. From Gram and Wu (Zed forks), a fork stays GPL forever and keeps paying a merge cost.
5. **Main risks:** GPUI is pre-1.0 with breaking changes and is owned by a company whose products compete with ours. Building the editor is the largest single work item. A copy-paste from Zed's GPL code would taint the codebase. Each risk has a mitigation in §7.

Facts about other projects were checked on 23 Dec 2026, using the GitHub API (stars, last push, licence field, releases, commits since 23 Sep 2026) and the sources listed in §10. No benchmark was run for this topic; speed claims come from the cited sources.

---

## 1. What a base must give Faustian (read from v2)

Faustian v2 is a VSCodium build plus a large extension. The parts that decide which base fits:

| Need | Where it lives in v2 | What it means for a base |
|---|---|---|
| Licence | `LICENSE` (MIT, "Faustian contributors") | A copyleft base would change the licence of the whole product. |
| Agents over ACP | `extension/acp.js` (JSON-RPC 2.0 over stdio, "No terminal is involved"); `extension/core/agents.js` (Claude via `claude-agent-acp`, Codex via `codex-acp`, Gemini `--acp`, Grok `agent stdio`, OpenCode/DeepSeek `acp`, Antigravity `acp`) | The base needs an ACP client, or room to add our own. Zed's is GPL. The protocol crate is Apache-2.0. |
| Per-account agent homes | `core/agents.js` (`CLAUDE_CONFIG_DIR`, `CODEX_HOME`, `GEMINI_CLI_HOME`, …) | No editor we looked at has "one account per tab". This is ours to build either way. |
| Web content: chats in sandboxed frames, preview browser, simulators | `extension/shell/kod.js` ("a chat … run in a sandboxed frame"), `preview.js`, `previewbrowser.js`, `devices/` | The base needs native web views next to GPU content. Zed has none. GPUI Kit has a Wry web view. |
| Hub / phone / multi-machine | `extension/remote/` (`hub.js`, `handshake.js`, `crypto.js`, `mdns.js`) | No base has this. It stays a separate daemon (see 05-agents-terminal-hub.md). |
| Code view with diff and "ask the agent" | `extension/shell/kod.js` | An editor component with inline widgets and hunk-level actions. |

From 01-inventory.md: only 34 of 142 extension files import `vscode`. Most of Faustian is its own code that any base would have to host. That lowers the value of a fork: the part a fork gives for free (an editor) is the part 01 schedules after day one.

---

## 2. The candidates at a glance

GitHub data from 23 Dec 2026. "90-day commits" counts commits on the default branch since 23 Sep 2026; the API caps it at 100.

| Project | Language / UI | Licence | Stars · last release · 90-day commits | Agent features | Verdict |
|---|---|---|---|---|---|
| **Zed** | Rust, GPUI (GPU: Metal, DX11, wgpu) | GPL-3.0-or-later for the app crates; Apache-2.0 for a few utility crates | 97.5k · v1.33.0 (16 Dec 2026), weekly · 100+ | Best in class: created ACP, runs parallel agent threads, has an ACP registry | **Learn from it, don't fork** (GPL) |
| **GPUI** (from Zed) | Rust | Apache-2.0 | 8.6k · own repo since 9 Dec 2026 · 100+ | n/a (UI framework) | **Use** (as 03-ui-stack.md proposes) |
| **GPUI Kit** (Longbridge, formerly gpui-component) | Rust on GPUI | Apache-2.0 | 23.8k · active daily | n/a; includes a web view component (Wry) | **Use / study** |
| **Lapce** | Rust, Floem (wgpu) | Apache-2.0 (Floem: MIT) | 39.3k · v0.4.6 (Jan 2026), nightlies · 100+ | None found | Ideas only |
| **Helix** | Rust, terminal UI | MPL-2.0 | 47.4k · 25.07.1 (Jul 2025) · 100+ | None built in. The Steel plugin PR #8675 is still open | Ideas only; some crates are reusable |
| **Xi** | Rust core + native front ends | Apache-2.0 | 19.8k · last push Mar 2024 · 0 | n/a | Post-mortem only |
| **Neovim** | C + Lua, headless core + RPC UIs | Apache-2.0 (+ Vim licence for Vim-derived parts) | 104.5k · v0.13.0 (9 Dec 2026) · 100+ | Through plugins (e.g. CodeCompanion; Zed lists Neovim as an ACP client) | **Optional embed later**, not the core |
| **JetBrains Fleet** | Kotlin/JVM | Proprietary | Discontinued 22 Dec 2025 | Its platform now powers JetBrains Air (agentic) | Lessons only |
| **Eclipse Theia** | TypeScript, Electron/browser, Monaco | EPL-2.0 | 21.9k · v1.78.1 (21 Dec 2026), monthly · 100+ | Strong: Theia AI, native Claude Code, MCP | No: Electron again |
| **Pulsar** (Atom fork) | JavaScript, Electron | MIT | 4.2k · v1.133.1 (Nov 2026) · 72 | None built in | No |
| **Warp** | Rust, own GPU UI (`warpui`) | AGPL-3.0; `warpui`/`warpui_core` MIT | 66.4k · open source since 28 Apr 2026 · 100+ | Strong: blocks model, agents, Oz cloud orchestration (closed) | Ideas + maybe `warpui`; no fork |
| **Gram, Wu** (2026 Zed forks) | Rust/GPUI | GPL-3.0-or-later (inherited) | small | Gram removes AI; Wu has Claude Code/Codex/OpenCode | Case studies of forking Zed |
| **Zed Delta** (Aug 2026) | Rust/GPUI, web via WASM | Closed (DeltaDB is proprietary) | private beta | Multi-person agent threads | Competitor signal |
| **Void and other Code-OSS forks** | TypeScript/Electron | Void MIT; Cursor, Windsurf, Antigravity, Kiro closed | 28.7k · active | Yes | No: same base we are leaving |

---

## 3. Each project in more detail

### 3.1 Zed: the closest match, and the reason not to fork it
- **Architecture.** One process. A GPU UI (GPUI) draws straight to Metal, DirectX 11 or wgpu. The text model is a rope on a B+ "sum tree" with anchors. Multi-buffers make one editor out of excerpts from many files. Tree-sitter handles syntax, LSP handles languages, and `alacritty_terminal` drives the terminal. Extensions run as WebAssembly. Native Windows support has been stable since 15 Oct 2025 (DX11 plus DirectWrite); 1.0 shipped on 29 Apr 2026.
- **Agents.** Zed created the Agent Client Protocol (Aug 2025, with Gemini CLI as the first agent). It added Claude Code through ACP (Oct 2025), then Codex, OpenCode and Cursor. The ACP Registry went live on 28 Jan 2026. "Parallel agents" (spring 2026) gives each thread its own agent, with a threads sidebar that controls which folders each one can reach. **That is very close to Faustian's core idea.** The gaps are Faustian's own features: one account per tab, the phone and computer hub, preview and simulators, Docker, and jobs.
- **Licence, per crate** (checked file by file in `crates/*`):
  - **GPL-3.0-or-later:** `editor`, `rope`, `text`, `multi_buffer`, `terminal`, `terminal_view`, `language`, `lsp`, `acp_thread`, `agent_servers`, `agent_ui`, `ui`, `workspace`, `project`, `worktree`, `fs`, `settings`, `theme`, `remote_server`, `collab`.
  - **Apache-2.0:** `util`, `collections`, `gpui_tokio`, `http_client_tls`, `extension_api`, and `sum_tree` (which now lives in the GPUI repo).
  - The root README says "GPL-3.0-or-later, with Apache-2.0 components where marked". The repo root no longer has an AGPL file; earlier coverage said the server parts were AGPL.
  - Contributing upstream requires signing Zed's CLA.
- **Size and churn.** About 62 MB of Rust source by GitHub's byte count. At roughly 30–40 bytes per line that is 1.5–2 M lines (an estimate, not a count). The repo has about 230 crates, 100+ commits in 90 days, and a release every week.
- **Company direction.** In Aug 2026 Zed Industries launched **Delta**, a closed product for team agent work on a proprietary sync database (DeltaDB). GPUI is now maintained "alongside Zed and Delta". Their paid strategy points at the same space Faustian is in.

### 3.2 GPUI: the part of Zed we can take
- Apache-2.0, in its own repo and on crates.io since 9 Dec 2026, with docs at gpui.rs. Targets: macOS, Windows, Linux, FreeBSD and the web (WASM), plus experimental iOS. Its README says it is "pre-1.0 … releases can include breaking API changes" and that it tracks the latest stable Rust with no minimum-version promise.
- Its own `sum_tree` crate is Apache-2.0, so the core data structure behind Zed's rope can be reused. The `rope` crate on top of it is GPL and must be written again. 04-editor-core.md reaches the same conclusion.
- **GPUI Kit** (Longbridge, Apache-2.0, 23.8k stars): 75+ components, AccessKit accessibility, a **web view built on Wry**, and a code-editor component. It is the best open evidence that people outside Zed ship real apps on GPUI, and the quickest route to the web-view islands that 03-ui-stack.md needs.

### 3.3 Lapce (and Floem)
- Rust, GPU UI through Floem (MIT, wgpu). The editor core runs in a separate "proxy" process, which is what enables remote development. Plugins run as WASI modules. Apache-2.0.
- **Health:** active (daily merges in Dec 2026, mostly UI polish) but slow to release (v0.4.5 Sep 2025, v0.4.6 Jan 2026). The codebase is small (about 3 MB of Rust). I found no built-in agent features.
- **For us:** Floem is a credible second-choice UI framework if GPUI fails a check in 03. Lapce itself is too small and too far from our product to be worth forking, even though its licence would allow it.

### 3.4 Helix
- Rust, terminal UI, modal editing in the style of Kakoune. Tree-sitter and LSP are built in. MPL-2.0, which is file-level copyleft: we may link it into an MIT app, but any Helix file we change must stay MPL and be published.
- **Health:** a large community (47k stars) but rare releases (latest 25.07.1, Jul 2025). The plugin system (Steel, a Scheme) is still in PR #8675, last updated 19 Dec 2026.
- **Agents:** none built in. Users run agent CLIs in another terminal pane.
- **For us:** a terminal UI is the wrong shape for Faustian. Some `helix-core` pieces (text objects, selection model, tree-sitter query handling) are worth reading, and under MPL could even be used as dependencies.

### 3.5 Xi: what the post-mortem says
Raph Levien's 2020 retrospective lists five bets: a Rust core, a rope, a multi-process design (front end and plugins each in their own process), fully async editing, and a CRDT. What he concluded:
- "I now firmly believe that the process separation between front-end and core was not a good idea." Plugin processes (like LSP) are still fine.
- "The reality was that adding async made everything more complicated." In an interactive UI, word wrap, scrolling and tearing all became hard.
- The rope was a clear win. Native UI toolkits were poor at drawing text, and GPU rendering became essentially required.
- The project was "optimized for learning rather than shipping". Contributors stalled behind rework of the architecture.

**For Faustian:** the editor buffer and the UI share one process and one thread model, as in Zed. The *agents* and the *hub* are separate processes: agents are separate programs already, and the hub must outlive the window (05). That is the "plugin process" kind of split, which Xi says works. CRDTs stay out of v3.0, as 04 also decides.

### 3.6 Neovim as an embedded core
- `nvim --embed` turns stdin/stdout into a msgpack-RPC channel. The UI calls `nvim_ui_attach` and then receives redraw events (line grids, or `ext_multigrid` / `ext_messages` for richer UIs). Neovide, VSCode-Neovim and others work this way. Apache-2.0, apart from Vim-derived parts. Very healthy: 104k stars, 0.12 in Mar 2026 with a built-in plugin manager, 0.13 on 9 Dec 2026.
- **Why not as the core:**
  - The buffer lives in another process. That is the Xi split again, with every agent edit, inline hunk widget and per-agent undo going through RPC.
  - Redraws arrive as a character grid, so proportional text, inline widgets, multi-buffers and IME have to be bolted on.
  - Users' own `init.lua` would run inside our editor, which makes behaviour hard to support.
  - Most Faustian users are not Vim users.
- **Where it fits:** an opt-in "Neovim mode" (as Zed has a vim mode) or an "open in Neovim" pane in the terminal. Agent support in the Neovim world comes from plugins; Zed's ACP page lists Neovim (through CodeCompanion) as an ACP client.

### 3.7 JetBrains Fleet
- Kotlin/JVM with JetBrains' own UI, and a distributed design: front end, workspace, and IntelliJ-based "smart mode" back ends. Announced Dec 2025 and **shut down 22 Dec 2025**; JetBrains said it could neither replace IntelliJ nor "carve out a differentiated niche". Its platform lives on in **JetBrains Air**, an agentic development tool.
- **Lessons:**
  1. "A faster, lighter editor" is not a product by itself. Faustian's niche (many agents and many accounts, a phone, many machines) must stay the centre of v3. A general-purpose editor is not the goal.
  2. Even JetBrains moved its new-editor effort toward agent tooling.
  3. A distributed front/back design cost them a lot of complexity, the same lesson as Xi.

### 3.8 Eclipse Theia
- TypeScript on Electron or in the browser. It uses Monaco and runs VS Code extensions (from Open VSX). EPL-2.0, a weak copyleft at file and module level that permits proprietary add-ons. Healthy and corporate-backed, with a monthly release train (1.78.1 on 21 Dec 2026).
- **Agents:** the strongest of the open "framework" options. Theia AI (Mar 2025), native Claude Code (1.65, Oct 2025), MCP, agent modes, agents handing tasks to each other, AGENTS.md (1.77).
- **For us:** it would swap one Electron and Monaco stack for another and so fails the brief's "fastest language" goal. Read Theia AI's design for ideas (agent modes, MCP server registry, task delegation), but don't build on it.

### 3.9 Pulsar
- The community fork of Atom. JavaScript on Electron, MIT. Releases continue (1.133.1, Nov 2026) but the community is small (4.2k stars) and there are no agent features. It shows the cost of maintaining an Electron editor with few people. **Not a candidate.**

### 3.10 Warp
- Rust with its own GPU UI framework. Its UI is built from just glyphs, icons and rectangles, and its early framework work was done with Nathan Sobo, who later created GPUI. Warp open-sourced its client on 28 Apr 2026: the **`warpui` and `warpui_core` crates are MIT, everything else is AGPL-3.0**. The server and the Oz cloud orchestration stay closed.
- **Agents:** the "block" model (each command and its output, or each agent step, is one object you can address), agent mode in the terminal, and cloud agents.
- **For us:**
  - The block model is the best prior art for how Faustian's login and agent terminals could show output.
  - `warpui` is a fallback UI framework under MIT.
  - The rest is AGPL, so it can be studied but not copied. AGPL is stronger than GPL: it also applies to network use.

### 3.11 Newcomers, 2025–2026
- **Gram** (Mar 2026): a hard fork of Zed with AI, telemetry and collaboration removed. The author forked partly because of the "rapid development of Zed", and only a few upstream patches have been merged since. It shows that a Zed fork drifts quickly and stays GPL.
- **Wu** (around Oct 2026): a heavily changed Zed fork with a VS Code-like layout and built-in Claude Code, Codex and OpenCode. It shows that "Zed plus our agent features" can be done, but only as a GPL-3.0-or-later product.
- **Zed Delta** (Aug 2026): a closed product for teams working with agents. It is a competitor, and it shows where GPUI's owner is heading.
- **Edit (rustedit.dev, Oct 2026):** a Rust agent editor with a GPU desktop app and a terminal UI. I could not confirm whether it is open source, so it is listed only as a signal.
- **Code-OSS forks** (Void is MIT; Cursor, Windsurf, Antigravity and Kiro are closed): agent-heavy, but on the stack v3 is leaving.

---

## 4. What a fork would oblige Faustian to

| If we fork or link… | Obligation | Effect on Faustian |
|---|---|---|
| Zed app crates (GPL-3.0-or-later) | The whole program we ship (the GPUI binary with our code linked in) must be GPL-3.0-or-later. We must offer the complete source for every build (macOS, MSIX, snap), including build scripts, and we may not add terms that restrict users. | Faustian's MIT licence ends for the app. Closed modules (for example a future paid feature) could not be linked in. Zed's trademark and cloud services (sign-in, collab, LLM proxy) must be removed. Upstream contributions need Zed's CLA. |
| Warp client (AGPL-3.0) | All of the GPL terms, plus: users who reach the software over a network must be offered its source. | Our hub serves phones and other computers over the network, so AGPL would reach that too. Do not use. |
| Helix crates (MPL-2.0) | Changed MPL files stay MPL and their source must be published. Our own files keep their own licence. | Acceptable as a dependency. Prefer using it without changes. |
| Theia (EPL-2.0) | Changed EPL files and modules stay EPL. Separate modules may use another licence. | Acceptable, but the stack is rejected for speed. |
| GPUI, GPUI Kit, `sum_tree`, Zed's Apache crates, Lapce, Neovim, ACP crate, tree-sitter, `alacritty_terminal` (Apache/MIT) | Keep copyright notices and the licence text, and state changes in modified Apache files. | No effect on our own licence. |

**Store question.** Faustian ships an MSIX to the Microsoft Store (see the brief and 08). Microsoft dropped its 2022 attempt to restrict open-source apps, and GPL apps such as VLC are listed today. I did not find current policy text that settles GPLv3 in the Store either way (§9, Q3). If we stay MIT or Apache, the question never comes up.

---

## 5. The decision: fork, embed or build

### Option A: fork Zed
- **For:**
  - Years of editor work for free: editor, multi-buffer, LSP, tree-sitter, terminal, git UI, DAP, remote, settings, keymaps, Vim mode, and an ACP client with parallel threads.
  - The fastest way to a usable v3.
  - Proven on all three operating systems.
- **Against:**
  1. Faustian becomes GPL-3.0-or-later for good.
  2. We would follow a codebase of 1.5–2 M lines that changes weekly, or freeze and drift, as Gram did.
  3. Zed's own product already covers "parallel agents in one window", so a fork's added value is exactly the parts Zed doesn't have (accounts, hub, phone, preview), which are ours to write anyway.
  4. Zed's architecture assumes its own cloud and collab model, and each piece must be cut out.
  5. Our upstream is a company moving into the same market (Delta).
- **Verdict:** no. Reconsider only if the owner accepts GPL **and** speed to market matters more than independence (§9, Q1).

### Option B: embed a core (Neovim, Helix-core, or Lapce's proxy)
- **For:** a mature text engine without writing one.
- **Against:**
  - Neovim puts the buffer in another process, the split Xi warns against.
  - Its grid UI model fights inline agent widgets.
  - Helix and Lapce cores are small enough that we gain little, and neither is built for an agent-aware buffer.
- **Verdict:** no for the core. **Yes, later**, for an optional Neovim mode (M3 or later).

### Option C: build on permissive parts (**recommended**)
- **Stack:**
  - **UI:** GPUI + GPUI Kit (with web-view islands through Wry, as 03 proposes).
  - **Text:** GPUI's `sum_tree` (Apache) or `ropey` (MIT); 04 decides.
  - **Syntax:** tree-sitter (MIT).
  - **Languages:** `lsp-types` and our own JSON-RPC client.
  - **Terminal:** `alacritty_terminal` (Apache, used by Zed and Warp) or `libghostty-vt` (MIT, VT core 1.0, wider API still in progress); 05 decides.
  - **Agents:** `agent-client-protocol` (Apache-2.0) for the agents v2 already runs.
- **We write:** the editor view, the agent-aware buffer and review, the shell, accounts, and the bridge to the hub. 04 and 05 already plan these.
- **For:**
  - Faustian keeps its MIT licence.
  - Same speed class as Zed, because it is the same rendering engine.
  - Every architecture choice serves our niche.
  - No upstream we must merge, apart from GPUI itself.
- **Against:**
  - The editor is the largest work item; 01 and 04 place it after day one.
  - GPUI's API is unstable.
  - We must actively keep GPL code out.

---

## 6. Ideas to take (design only, no code from GPL or AGPL sources)

| From | Idea | Where it lands |
|---|---|---|
| Zed | Sum-tree rope with anchors; multi-buffer review of agent edits; ACP threads with per-thread agent and folder access; action-log of agent edits | 04, 05 |
| Zed | ACP Registry as the way to discover agents (alongside our per-account model) | 05, 06 |
| Warp | Blocks: each agent step or command plus its output is one object you can address, share, rerun and send to the phone | 05 terminal, mobile |
| Theia AI | Agent modes, task delegation between agents, MCP server/skill registry, AGENTS.md as project instructions | 05, 06 |
| Xi | Keep the UI and buffer in one process and synchronous. Plugins and agents run out of process. | 04, 05 |
| Fleet | Avoid a distributed editor core. Keep a niche; don't aim at "a general IDE". | 00 |
| Lapce | WASI plugins as an option for v3 extensions | 06 |
| Helix | Small, opinionated defaults; tree-sitter text objects | 04 |
| Neovim | `--embed` mode as an opt-in later | 04 (M3+) |

---

## 7. Risks and how to handle them

| Risk | Likelihood | Mitigation |
|---|---|---|
| GPUI breaks its API, or its owner changes direction (Delta comes first) | High for API breaks, medium for direction | Pin exact versions and upgrade on our own schedule. Keep our widgets behind our own thin layer. Keep a 2-week "can we switch to Floem or `warpui`?" spike on file (03 owns this). The Apache licence means we can always fork **GPUI** itself, which is allowed and is the fallback. |
| GPL code from Zed leaks into the codebase (an agent or a person copies a function) | Medium (agents will be writing much of v3, and Zed's code is the most similar code they know) | Write the rule into `AGENTS.md` / `CLAUDE.md`: "never copy from Zed `crates/*` marked LICENSE-GPL, or from Warp outside `warpui*`". Add `cargo-deny` licence checks in CI (allow-list: MIT, Apache-2.0, BSD, MPL-2.0 as a dependency only, Unicode, Zlib). Review suspicious large additions. Name Zed in a NOTICE file only for the Apache crates we use. |
| The editor takes longer than planned | High | Day one ships the read-mostly code view and diff (01). The full editor comes in milestones (04). "Open in Zed / VS Code" stays as an exit. |
| Zed's product overlaps more with ours over time (parallel agents today, team agents in Delta) | High | Keep v3's centre on what no editor has: one account per tab, the phone and multi-machine hub, preview with browser and simulators, Docker, jobs (05). |
| A web view on top of GPU content misbehaves (focus, z-order, IME) | Medium | GPUI Kit already ships a Wry web view. Test it first (03, "What to verify first"). |

---

## 8. Answer to the question

- **Fork:** nothing. Zed is the only fork worth taking, and its GPL licence plus weekly churn outweigh the head start.
- **Embed:** GPUI (+ GPUI Kit) as the UI framework, and permissive libraries for text, syntax, terminal and ACP. Neovim later, only as an opt-in mode.
- **Build:** the editor, the agent-aware buffer and review, the shell and the agent views, with Zed as the design reference and Xi and Fleet as the warnings.

---

## 9. Open questions for the owner

1. **Licence stance.** Must v3 stay MIT (or at least non-copyleft)? If GPL-3.0 is acceptable, forking Zed becomes a real option that trades independence for 12+ months of editor work. This is the one answer that could change the recommendation.
2. **Paid or closed parts.** Will v3 ever have closed or paid modules (for example a hosted relay, team features)? If yes, GPL and AGPL bases are ruled out for good.
3. **Microsoft Store and GPL.** If Q1 is "GPL is fine", someone must confirm current Store policy for GPLv3 apps before choosing. Not needed if we stay MIT.
4. **Dependence on Zed Industries.** Are we comfortable with GPUI, owned by a company building a competing agent product (Delta), as our UI base? The fallbacks are Floem (MIT) and `warpui` (MIT), and both are weaker.
5. **Neovim mode.** Is an embedded Neovim mode wanted at all, and in which milestone?
6. **Agent rule.** May the coordinator add the "no GPL/AGPL copying" rule and the `cargo-deny` licence check to v3's agent instructions from the first commit?
7. **Contributing upstream.** Should Faustian contribute fixes to GPUI (Apache, but under Zed's CLA), or only patch locally?

---

## 10. Sources

**GitHub data** (API, 23 Dec 2026): repository metadata, the `releases` and `commits?since=2026-09-23` endpoints, and the `languages` endpoint for
zed-industries/zed, zed-industries/gpui, lapce/lapce, lapce/floem, helix-editor/helix, neovim/neovim, neovide/neovide, xi-editor/xi-editor, eclipse-theia/theia, pulsar-edit/pulsar, warpdotdev/warp, longbridge/gpui-kit, agentclientprotocol/agent-client-protocol, voideditor/void, alacritty/alacritty, ghostty-org/ghostty. The per-crate licence files were read from `zed-industries/zed/crates/<crate>/`.

**Zed / GPUI**
- Zed README, licensing section: https://github.com/zed-industries/zed
- Zed is now open source (licence split): https://zed.dev/blog/zed-is-now-open-source
- GPUI in its own repository: https://zed.dev/blog/gpui-own-repository · https://github.com/zed-industries/gpui · Phoronix: https://phoronix.com/news/Zed-Splits-Out-GPUI
- Zed 1.0: https://zed.dev/blog/zed-1-0 · https://www.theregister.com/2026/04/30/zed_team_releases_version_10/
- Parallel agents: https://zed.dev/blog/parallel-agents · https://zed.dev/docs/ai/parallel-agents
- ACP: https://zed.dev/acp · https://zed.dev/blog/bring-your-own-agent-to-zed · https://zed.dev/blog/claude-code-via-acp · https://zed.dev/blog/acp-registry · https://zed.dev/blog/codex-is-live-in-zed
- Windows: https://zed.dev/blog/zed-for-windows-is-here
- Delta: https://zed.dev/blog/introducing-delta
- CLA: https://zed.dev/cla
- GPUI Kit: https://github.com/longbridge/gpui-kit · web view: https://longbridge.github.io/gpui-component/docs/components/webview

**Forks of Zed**
- Gram: https://www.theregister.com/2026/03/04/gram_cut_down_zed/ · https://lwn.net/Articles/1060912/
- Wu: https://raw.githubusercontent.com/dstrml/wu/main/README.md

**Lapce / Floem**
- https://github.com/lapce/lapce/releases · https://github.com/lapce/floem

**Helix**
- https://github.com/helix-editor/helix · Steel PR: https://github.com/helix-editor/helix/pull/8675 · https://www.thoughtworks.com/en-au/radar/tools/helix-editor

**Xi**
- Retrospective: https://raphlinus.github.io/xi/2020/06/27/xi-retrospective.html
- CRDT notes: https://xi-editor.github.io/docs/crdt.html

**Neovim**
- UI protocol: https://neovim.io/doc/user/api-ui-events/
- LICENSE.txt: https://github.com/neovim/neovim
- 0.12 news: https://neovim.io/doc/user/news-0.12/
- 0.13: https://neovim.io/news/release-0.13/

**Fleet**
- https://www.devclass.com/ai-ml/2025/12/09/jetbrains-abandons-fleet-ide-pins-hopes-on-forthcoming-air-agentic-development-tool/1728894
- https://alternativeto.net/news/2025/12/jetbrains-will-discontinue-its-fleet-ide-on-december-22-2025-due-to-overlapping-purposes
- https://heise.de/-11107960

**Theia**
- https://newsroom.eclipse.org/node/41704 · https://newsroom.eclipse.org/tags/eclipse-theia · https://github.com/eclipse-theia/theia

**Pulsar**
- https://github.com/pulsar-edit/pulsar · https://pulsar-edit.dev/

**Warp**
- https://www.warp.dev/blog/warp-is-now-open-source
- README licensing: https://github.com/warpdotdev/warp
- https://www.warp.dev/blog/how-warp-works
- https://www.warp.dev/blog/block-model-behind-warps-agentic-development-environment
- https://www.helpnetsecurity.com/2026/04/30/warp-open-source-client/

**Terminal library**
- https://mitchellh.com/writing/libghostty-is-coming · https://docs.rs/libghostty-vt/0.2.0/libghostty_vt/

**Microsoft Store and open source (2022 policy reversal)**
- https://techcrunch.com/2022/07/19/microsoft-u-turns-on-policy-that-wouldve-banned-commercial-open-source-apps/
- https://learn.microsoft.com/windows/apps/publish/store-policies-change-history

**Faustian v2 files read**
`LICENSE`, `extension/acp.js`, `extension/core/agents.js`, `extension/shell/kod.js`, and the layout of `extension/` (`remote/`, `link/`, `mcp-server/`, `media/shell/`) and `build/`. Sibling plans read: 01-inventory.md, 03-ui-stack.md, 04-editor-core.md, 05-agents-terminal-hub.md.
