# 04 · The editor core

> **Round 2:** [plan/04-editor-core-deep.md](04-editor-core-deep.md) — crate APIs, agent-edit model, review ledger, performance design, CLI, and S4/M1 task breakdown.

## Summary (5 lines)
1. Build the core in Rust on the model Zed proved: an immutable, chunked **rope on a B+ sum-tree** (the Apache-2.0 `gpui_sum_tree` crate, or our own copy of it), with anchors and an **operation log** that tags every edit with its author (the user, or which agent).
2. **Reuse** the boring, solid crates: tree-sitter (parsing and highlighting), `gpui_sum_tree`, `async-lsp` with LSP types from a maintained fork, ripgrep's `grep-*`/`ignore`, `notify`, `imara-diff`, `gix`; **write** the parts that make Faustian different: the agent-aware buffer, per-hunk review/accept, the multi-buffer review view, and the view/layout layer.
3. **Agent review is the core feature, not a side view:** every agent edit becomes an "agent change set" in the buffer's history, shown inline (coloured hunks with accept / reject / ask) and in one multi-file review buffer, and undo works per agent, per edit call.
4. **First usable version (M1):** files up to ~50 MB, multi-cursor, undo/redo, tree-sitter highlighting for ~20 languages, LSP (diagnostics, hover, go-to, completion, rename, format), project search/replace, file watching, diff + per-hunk accept, IME, soft wrap. **Later:** 3-way merge, minimap, vim mode, DAP, multi-GB files, collaborative/remote buffers.
5. **Recommendation:** drop debugging (DAP) from v3.0 and keep "Open in VS Code / Zed" for it; ship vim mode as an opt-in in M3; never fork Zed's GPL editor crates — learn from them, take only Apache/MIT pieces.

> Note on the language: this doc assumes Rust (the likely outcome of 02-language.md). The crate choices below are Rust crates. If 02 picks something else, the *structure* (sum-tree rope, op log, anchors, tree-sitter, LSP client) still holds; only the library names change.

---

## 1. What today's Faustian asks of the editor (v2, read from the code)

v2 borrows the whole VS Code text editor. What Faustian itself adds is thin but central:

| v2 feature | Where | What it needs from v3's core |
|---|---|---|
| **Agent marks**: lines an agent changed get the agent's colour, name and age; the file gets the agent's initials in the tree; marks follow the text when other lines move and fade after one hour | `extension/agentmarks.js` (`noteEdit`, `changedBlock`, decoration types) | Anchored ranges that survive edits, line decorations with colour, file-tree badges. v2 has to *re-find the changed text* on every draw because the VS Code API gives no stable anchors to an extension; v3 can store real anchors. |
| **Agent diffs from ACP tool calls**: each `edit` tool call carries `{path, oldText, newText}`; Faustian opens it in VS Code's diff via a virtual `faustian-diff:` scheme | `extension/extension.js` `openDiff`, `noteEdit` call at the session's tool handler | A diff view that can take two in-memory texts, not only files/git refs. |
| **Undo an agent's edit call** (notes page): the last 40 edit calls per chat, grouped by call, texts > 64 KB not undoable | `extension/extension.js` `shellEdits` | Undo grouped by *agent edit call*, not by keystroke; must not clobber the user's later edits (today it is text-replace based and fragile). |
| **Kod** workbench: files the agents changed vs all files, branch diff per agent, "Fark" (file vs branch base) and "Geçmiş" (timeline) buttons, "ask the agent" about selected lines (Sor / Düzelt / Test yaz / Açıkla) as an inline comment box | `extension/shell/kod.js` (`viewDiff`, `openAsk`, `VERBS`, the `createFileSystemWatcher('**/*')`) | Git-base diff, file watcher, inline widgets (comment box anchored to a range), selection → prompt. |
| Everything else (LSP, search, IME, minimap, debugging, merge editor) | VS Code itself | Comes "free" today; in v3 each is a build/buy decision. This is the real cost of leaving VS Code. |

Takeaway: Faustian's own editor needs are **anchors, author-tagged history, diff/review, and inline widgets**. Generic editing must be good but need not be novel.

---

## 2. Architecture in one picture

```
 ┌──────────── view layer (03-ui-stack) ─────────────┐
 │ editor view · diff view · review multi-buffer      │
 │ display map: folds → soft wrap → inlays → blocks   │
 └──────────────────────┬─────────────────────────────┘
                        │ snapshots (cheap clone, Arc)
 ┌──────────────────────┴─────────────────────────────┐
 │ Buffer = rope (sum-tree) + op log + anchors        │
 │   · selections (multi-cursor) as anchor pairs      │
 │   · undo tree, grouped by transaction & author     │
 │   · agent change sets (pending / accepted)         │
 └──┬───────────┬───────────┬───────────┬─────────────┘
    │           │           │           │
 tree-sitter   LSP client   diff engine  file watcher / disk sync
 (bg thread,   (per server  (imara-diff, (notify; mtime+hash,
  incremental)  process)     gix base)    reload / conflict)
```

Rules:
- **The buffer is immutable-snapshot based.** Readers (render, tree-sitter, LSP sync, search, agent MCP tools) take a snapshot (`O(1)` clone of an `Arc` tree) and work off the UI thread. Writers apply transactions on the main thread.
- **Everything that points into text is an anchor** (insertion id + offset + bias), never a raw offset: cursors, diagnostics, agent marks, review hunks, comment threads, bookmarks. This is the thing v2 cannot do and v3 must.
- **Every edit has an author**: `User`, `Agent{chat_id, tool_call_id}`, `Lsp(format/rename)`, `Disk(reload)`. Undo, review and marks are all views over this one log.

---

## 3. Component by component: buy vs build

### 3.1 Buffer (text storage)

Options:
| Option | Notes | Verdict |
|---|---|---|
| **Piece table** (VS Code since 2018) | Great load time for big files (original buffer is the file), but snapshots and concurrent readers are awkward. | No |
| **Gap buffer** (Emacs) | Simple, fast for one cursor; bad for multi-cursor and for sharing snapshots across threads. | No |
| **Ropey** (rope on B-tree, Helix uses it) | Mature, MIT, line/char/utf-16 indexing built in. Cheap clones. Does not have anchors, edit history or summaries beyond lines/chars. | Good for M1 if we want speed of delivery |
| **crop** (rope on B-tree, MIT) | Faster than Ropey in its own benchmarks; byte/line indexing only. | Alternative |
| **Sum-tree rope (Zed model)** | A B+ tree where every node holds a summary of its text (bytes, chars, UTF-16 units, lines, longest line). Any of these "dimensions" can be reached with one seek. Anchors and edit fragments live in the same tree. Zed's `sum_tree` is published as **`gpui_sum_tree` 0.3.0 under Apache-2.0** in the separate gpui repo. Zed's `rope`, `text` and `multi_buffer` crates are **GPL-3.0** and unpublished, so we cannot use them (§6). | **Use `gpui_sum_tree` (or vendor it), and write our own rope, anchors and fragments (~3–5 kLoC) in M1.** |

**Recommendation:** use the Apache-2.0 `gpui_sum_tree` and write a small rope/text crate on top of it in the Zed style. The design is public and well described on Zed's blog. Anchors, author-tagged fragments and multi-buffers all come out of this one structure. If the team wants to start faster, start on Ropey 1.6 behind a `TextStore` trait and swap in M2; the trait boundary is what matters. Ropey 2.0 is still a beta (2.0.0-beta.1, 2025-08) that changes the indexing API, so do not adopt it until it is final.

Zed's published numbers show what to copy:
- Building the tree level by level, in parallel, cut loading a 500 MB file from about 18 s to about 2 s (PR #7731).
- 64-byte chunks instead of 16 halved memory for a 138 MB file, from about 827 MB to about 396 MB (PR #10321).
- Zed still refuses files of 6 GB or more, because 5 GB peaked near 16 GB of RAM (PR #27458).
So a pure in-memory rope needs a separate read-only path for huge files (§3.4).

Encoding: store UTF-8; keep summaries for chars, UTF-16 code units (LSP's default position encoding) and lines. Line endings: normalise to `\n` in memory, remember the file's style (LF/CRLF/mixed) and BOM, write it back unchanged.

### 3.2 Edit history: undo / redo / agent change sets

- Each edit is an operation `{id, author, ranges, new_text, parent_version}`. Operations are grouped into **transactions** (keystrokes coalesce for ~300 ms like Zed/VS Code; one agent tool call = one transaction).
- **Undo is selective, not a stack pop**: "undo" undoes the user's last transaction; "undo agent X's call Y" undoes exactly that transaction even if later edits exist, as long as they don't overlap — if they overlap, show the conflict in the review view instead of corrupting text. This replaces v2's fragile text-replace undo in `shellEdits`.
- Implementation: either Zed's approach (each insertion's fragment in the sum-tree has visibility flags; undo = flip visibility, which is why it is conflict-free) or a simpler "inverse op rebased over later ops" for M1. Recommend the fragment approach from day one; retrofitting is hard.
- History is kept in memory per open buffer and **persisted** for agent change sets (so "review what the agent did" survives a restart). User keystroke history can be session-only.

### 3.3 Multi-cursor and selections

Write it. Selections are sorted, non-overlapping anchor pairs; every command maps over them. Needed in M1: add cursor above/below, add next occurrence, column (box) selection, select all occurrences, split selection into lines. These are a few hundred lines on top of anchors; no library fits a custom buffer anyway.

### 3.4 Very large files

Targets (to agree with 09-performance-budgets):
| Size | M1 behaviour |
|---|---|
| < 50 MB | Full features. |
| 50 MB – 1 GB | Load in background with progress; tree-sitter off (or only on the visible window), LSP not attached, no minimap, soft wrap off by default, search stays on. |
| > 1 GB / binary | Read-only, memory-mapped, line index built lazily; hex/"open externally" for binaries. |

Also: very long lines (minified JS, 10 MB single line) — cap layout per line, shape only the visible slice, show a "long line" banner. This is where editors usually fall over; Zed and VS Code both have open issues about it (see §7).

Build, not buy: lazy loading = load chunks into the rope from a background thread; mmap read-only mode with `memmap2`.

### 3.5 Syntax highlighting and structure: tree-sitter

- **Buy**: `tree-sitter` (MIT) + grammars compiled in (or as WASM grammars loaded on demand for the long tail, as Zed does). Use `tree-sitter-highlight`-style queries but run them ourselves on our snapshots (incremental reparse after each transaction, off the main thread, with a time budget).
- Queries (`highlights.scm`, `injections.scm`, `indents.scm`, `textobjects.scm`, `outline.scm`): take them from the grammar repos and from **nvim-treesitter (Apache-2.0)**. Helix's queries are MPL-2.0, so we may copy them but must keep those files open source. **Zed's queries are GPL-3.0; do not copy them.** Keep the queries in our repo as data.
- Uses beyond colour: smart indentation, bracket matching, outline / symbol list, sticky scroll, text objects (needed for vim), fold ranges, "select enclosing node" (good for "ask the agent about this function").
- Fallback: TextMate grammars are **not** needed; drop them. Languages without a tree-sitter grammar get plain text + LSP semantic tokens.
- M1 set (~20): Rust, TS/JS/TSX, Python, Go, Java, Kotlin, Swift, C/C++, C#, Ruby, PHP, HTML, CSS, JSON, YAML, TOML, Markdown, Bash, SQL, Dockerfile.

### 3.6 LSP client

- **Buy the transport and types, write the rest**:
  - Transport: `async-lsp` (MIT/Apache, 0.2.4, 2026). It explicitly supports the client side. `lsp-server` from rust-analyzer (sync) is the fallback.
  - Types: `lsp-types` 0.97 has had no release since 2024-06. Use a maintained fork: Zed's MIT fork, or the community `ls-types`, or our own fork.
  - The client itself is small. The big part is the **UI for each feature**.
- Server discovery: a TOML table of known servers per language (like Helix's `languages.toml`) + "use what is on PATH", plus optional auto-download for a few (rust-analyzer, typescript-language-server, pyright/basedpyright, gopls, clangd) in M2.
- M1 features: diagnostics (push + pull), hover, go to definition/references, completion (with snippets), signature help, rename, format (on save, optional), code actions, document symbols, workspace symbols, inlay hints, semantic tokens (as a layer over tree-sitter).
- M2: call hierarchy, type hierarchy, code lens, document links, folding range from LSP, linked editing, multiple servers per buffer (e.g. TS + ESLint + Tailwind).
- **Agents and LSP:** expose diagnostics and "go to definition / references / rename" to agents as MCP tools (topic 05). This is cheap once the client exists, and is a real advantage over agents running blind in a terminal.

### 3.7 Debugging (DAP)

Recommendation: **drop from v3.0**. Reasons: DAP is a large UI surface (breakpoints, call stack, variables, watch, console, launch configs per language, `launch.json` compatibility), Faustian's users mostly let agents run code and tests, and VS Code / Zed remain one click away. Keep an "Open this project in VS Code / Zed / your IDE" command. Revisit in M4. The Rust DAP crates are immature: `dap-types` 0.0.1 is from 2024, and Zed uses its own fork. So generate the types from Microsoft's `debugAdapterProtocol.json` schema and use Zed's design as a reference. a minimal "run + breakpoints + variables" for Node, Python and Rust (codelldb) would be ~3 months of work.

### 3.8 Search and replace across files

- **Buy**: ripgrep's library crates — `ignore` (gitignore-aware parallel walk), `grep-searcher`, `grep-regex` (or `grep-pcre2` behind a flag) — all MIT/Unlicense. Results stream into a multi-buffer (§3.9) so they can be edited in place, like Zed's project search.
- Searches must see **unsaved buffer contents**, not only disk: search open buffers from their snapshots and skip those paths in the disk walk.
- Replace: apply as one transaction per file with author `User`, undoable per file; show a preview first.
- File finder (Cmd-P) and command palette: `nucleo` (Helix's fuzzy matcher, MPL-2.0; we can use the crate unmodified, and changes to its files must be published). Keep a file index that the watcher updates.

### 3.9 Diff, review and merge — the Faustian core

This is where v3 should beat every other editor, because agents' changes are what the user looks at all day.

**Data model:**
- An **agent change set** = the transactions of one agent tool call (from ACP/MCP `edit` events or detected on disk, §3.10), each with hunks, the agent's identity/colour, the chat and the prompt that caused it ("said" in v2's `shellEdits`).
- A hunk is a pair of anchor ranges (base, current) + status: `pending | accepted | rejected | superseded`.
- "Base" options: *before this call*, *before this chat's first edit*, *branch base (main)*, *HEAD*, *index*. v2 has the last two only (`viewDiff` in `shell/kod.js`).

**Views (all built on one multi-buffer, like Zed's `MultiBuffer`, which we write ourselves):**
1. **Inline review** in the normal editor: changed lines tinted in the agent's colour (v2's agent marks), deleted lines shown as read-only blocks, per-hunk buttons **Accept · Reject · Ask** (Ask opens the inline comment box that goes to that agent, v2's `openAsk`).
2. **Review all** (one scrolling buffer of every pending hunk across files, grouped by agent → call → file), keyboard driven: `y` accept, `n` reject, `]` next, `e` edit in place. Editing in the review buffer edits the real file.
3. **Side-by-side diff** for two arbitrary texts (file vs git ref, two agent versions, two chats' answers to the same task — useful for "best of N" runs).
4. **3-way merge** (M3): conflict markers from git, or two agents editing the same region; ours/theirs/base with per-hunk pick. Use `diffy::merge` (MIT/Apache, 0.5.2) for text 3-way merges and `gix-merge` for blob/tree merges. `gix` does not do porcelain merge state (continue/abort) yet, so that part goes through the `git` CLI. Write the UI.

**Libraries:** `imara-diff` (fast Myers/histogram, Apache-2.0) for line diffs; `similar` for word/char-level inline highlighting inside a hunk; `gix` 0.91 for reading blobs at refs, status and merge-base without spawning `git`. Its blame has no rename tracking, so run `git blame` for that (keep shelling to `git` for writes/commits where users expect their hooks). Diffs must be **incremental**: re-diff only the hunks touched by an edit, on a background thread, as Zed does for its git gutter.

**Accept/reject semantics with git:** accepted = keep in working tree (optionally `git add` the hunk — a setting); rejected = selective undo of that hunk's operations (§3.2). If the agent is still running, rejecting a hunk also tells the agent (message in its chat) so it does not re-apply it.

### 3.10 File watching and disk sync

- **Buy**: `notify` 9.x (CC0, about 236M downloads), which uses FSEvents on macOS by default, ReadDirectoryChangesW on Windows and inotify on Linux. Add our own debouncer, or its MIT/Apache debouncer crates. Watchman (MIT) is an optional backend for huge monorepos; ignore paths from `.gitignore` via `ignore`.
- Agents in terminals (Claude Code, Codex, Gemini CLI…) write files **directly to disk**, not through our buffer. So the watcher is how most agent edits arrive. Flow: change event → read file → diff against the buffer's last-synced snapshot → apply as a transaction with author = the agent whose tool call wrote that path (we know it from ACP/hooks; fallback `Disk`). If the buffer had unsaved user edits in the same region → conflict banner with a merge view, never silent overwrite.
- Detect "same content" by hash to avoid reload churn; handle atomic-rename saves, case-only renames on macOS/Windows, and watcher overflow (rescan).
- Watch limits: inotify watch count on Linux for big monorepos — fall back to polling for huge trees and tell the user.

### 3.11 Text input, IME, soft wrap, rendering-side items

These sit on the boundary with 03-ui-stack; the core provides the data.
- **IME**: required in M1 (Turkish is fine without, but CJK users and macOS dead keys need it). Core provides "marked text" (composition range) as a temporary, non-undoable overlay; the platform layer supplies preedit and commit events and asks for the caret rectangle. With winit, 0.30 has `Ime::{Enabled, Preedit, Commit, Disabled}`. 0.31 (beta.5) adds `request_ime_update` and `DeleteSurrounding` and fixes IME bugs on macOS, Windows and Wayland, so target 0.31. Test with macOS Japanese/Chinese input, Windows IME, and Linux IBus/Fcitx.
- **Soft wrap**: a "wrap map" layer in the display map (folds → tabs → wrap → inlays → blocks), updated incrementally on edit and on width change; wrap at word boundaries using the text shaper's widths (`cosmic-text`/`parley`, per 03). M1.
- **Minimap**: M3. It's a cheap render of the display map at 1–2 px per line; the useful part for Faustian is **agent-coloured markers** in the minimap/scrollbar (where agents changed this file). Do the scrollbar markers in M1, the full minimap later.
- Other M1 items: line numbers, current-line highlight, bracket pairs, auto-close, auto-indent, indent guides, whitespace render, folding (tree-sitter), go to line, find/replace in file, word wrap toggle, encoding detection (`encoding_rs` + `chardetng`), read-only mode, large-file banner.

### 3.12 Vim mode

Opt-in, **M3**. Zed's `vim` crate is GPL-3.0 and Helix's modal editing is tied to Helix. The standalone crates are `modalkit` (Apache-2.0, 0.0.32, still pre-1.0) and `vimcore` (very new, so experimental). Evaluate `modalkit` for parsing keys into actions. Write the actions ourselves on top of our motions and text objects; tree-sitter provides the text objects. Scope for the first cut: normal/insert/visual/visual-line/visual-block, counts, operators d/c/y/>/</gU/gu, common motions, text objects (w, s, p, quotes, brackets, f(unction), c(lass)), registers, `.` repeat, macros, `:s` with our search, marks. Skip Vimscript and plugins. Measure demand first (open question).

---

## 4. Phasing

| Phase | Goal | Contents |
|---|---|---|
| **M0 — spike (2–3 weeks)** | Prove the core | sum-tree rope + anchors + op log; open a 100 MB file; insert at 10 cursors; snapshot to a thread; tree-sitter reparse on a snapshot; numbers recorded against 09's budgets. |
| **M1 — first usable (≈4–5 months, 2–3 engineers)** | Someone can work in v3 all day with agents | Buffer, undo/redo (selective, by author), multi-cursor, files ≤ 50 MB full / ≤ 1 GB degraded, tree-sitter for ~20 languages, LSP core features, project search/replace (multi-buffer), file finder, file watching with agent attribution, **inline agent review with per-hunk accept/reject/ask**, **review-all view**, side-by-side diff vs git base, IME, soft wrap, scrollbar markers, encoding/line-ending preservation. |
| **M2 — parity for daily use** | Stop sending people back to VS Code | More LSP (multiple servers per file, code lens, call hierarchy), auto-install of top 5 servers, WASM grammars for the long tail, persistence of agent change sets across restarts, staged-hunk git integration, sticky scroll, outline. |
| **M3 — comfort** | Power users | 3-way merge editor, minimap, vim mode, very long lines polish, > 1 GB files read-only with mmap. |
| **M4 — optional** | Only if asked | DAP (Node/Python/Rust), collaborative buffers (the op log is already CRDT-shaped if built Zed-style), remote buffers over the hub for phone/other machines (topic 05). |

Rough size of our own code by M1: buffer + history + anchors 6–8 kLoC, display map 4–6 kLoC, LSP client + features 6–8 kLoC, review/diff/multi-buffer 5–7 kLoC, search/watch glue 2 kLoC. ~25–30 kLoC of Rust, excluding UI chrome. (Estimates from the size of comparable parts in Helix and Lapce; not measured.)

---

## 5. Buy vs write, the short list

| Need | Use | Write |
|---|---|---|
| Rope / sum-tree | `gpui_sum_tree` (Apache-2.0); Ropey 1.6 as a stop-gap | **Our rope, anchors and fragments on top** |
| Undo / history / agent change sets | — | **Write** |
| Multi-cursor, display map, soft wrap | — | **Write** |
| Parsing / highlight | `tree-sitter`, grammars, queries | Highlight runner on our snapshots |
| LSP | `async-lsp` + an `lsp-types` fork | Server registry, feature UI |
| DAP | (later) types generated from the DAP schema | — (dropped from v3.0) |
| Project search | `ignore`, `grep-searcher`, `grep-regex` | Result multi-buffer, unsaved-buffer search |
| Fuzzy finder | `nucleo` (or similar) | Index |
| Diff | `imara-diff`, `similar` | Incremental hunk tracking, review UI |
| Git | `gix` (read), `git` CLI (write) | — |
| Merge | `diffy::merge`, `gix-merge` | Merge UI (M3) |
| File watch | `notify` | Debounce, attribution, conflict handling |
| Encodings | `encoding_rs`, `chardetng` | — |
| Big files | `memmap2` | Lazy line index |
| Text shaping, IME | per 03-ui-stack (`cosmic-text`/`parley`, winit IME) | Composition overlay in buffer |
| Vim | maybe `modalkit` for key parsing | **Write** the actions (M3) |

---

## 6. Licenses: what we may take

- **Zed:**
  - The editor crates (`rope`, `text`, `editor`, `multi_buffer`, `language`, `lsp`, `dap`, `vim`, `grammars`) are **GPL-3.0-or-later** and are not published on crates.io. Using their code would make Faustian v3 GPL. **Read them for design only.**
  - The gpui repo (`gpui`, `gpui_platform`, `gpui_sum_tree` and others) is **Apache-2.0** and published, so we may use those crates directly.
  - Zed's tree-sitter queries are GPL; do not copy them.
- **Helix and `nucleo`:** MPL-2.0. Its copyleft works per file, so we can use the crates unmodified, but any changes to their files must be published. `helix-core` is not published on crates.io (only a 0.0.0 placeholder), so it would be a git dependency.
- **Lapce:** Apache-2.0. **floem:** MIT. **lapce-xi-rope:** Apache-2.0. All are free to use.
- **Tree-sitter:**
  - The core and `tree-sitter-highlight` are MIT.
  - The nvim-treesitter queries are Apache-2.0.
  - Grammars vary, so keep a license manifest for each grammar.
- **Other crates:**
  - ripgrep's crates: Unlicense OR MIT.
  - `notify`: CC0, and its debouncers are MIT/Apache.
  - `imara-diff` and `similar`: Apache-2.0.
  - `diffy`, `gix`, `async-lsp`, `lsp-server`, `cosmic-text`, `parley`, `swash`: MIT/Apache.
  - `winit`: Apache-2.0.
- **libgit2 (`git2`):** GPL-2.0 with a linking exception, so it is fine to link. We still prefer `gix` to avoid the C dependency.

---

## 7. Sources (checked 2026-12-23)

| Topic | URL |
|---|---|
| Zed licensing (GPL-3.0 or later, with Apache parts where marked) | https://github.com/zed-industries/zed#licensing |
| Zed `rope` crate is GPL and unpublished (the other crates have the same layout) | https://github.com/zed-industries/zed/blob/main/crates/rope/Cargo.toml |
| gpui repo and `gpui_sum_tree` (Apache-2.0, 0.3.0) | https://github.com/zed-industries/gpui/blob/main/crates/sum_tree/Cargo.toml , https://crates.io/crates/gpui_sum_tree |
| Zed's rope and sum-tree design | https://zed.dev/blog/zed-decoded-rope-sumtree , https://zed.dev/blog/zed-decoded-rope-optimizations-part-1 |
| Zed: parallel tree build, 500 MB file loads in about 2 s instead of 18 s | https://github.com/zed-industries/zed/pull/7731 |
| Zed: chunk size 64, 138 MB file uses about 396 MB instead of 827 MB | https://github.com/zed-industries/zed/pull/10321 |
| Zed: files of 6 GB or more are refused | https://github.com/zed-industries/zed/pull/27458 , https://github.com/zed-industries/zed/issues/27283 |
| Ropey 1.6.1 and the 2.0 beta changes | https://crates.io/crates/ropey , https://github.com/cessen/ropey/blob/2.x/CHANGELOG.md |
| crop | https://github.com/noib3/crop |
| Helix (MPL-2.0); helix-core placeholder | https://github.com/helix-editor/helix , https://crates.io/crates/helix-core |
| Lapce, floem, lapce-xi-rope | https://github.com/lapce/lapce , https://crates.io/crates/floem , https://crates.io/crates/lapce-xi-rope |
| tree-sitter 0.27.3, tree-sitter-highlight | https://crates.io/crates/tree-sitter , https://crates.io/crates/tree-sitter-highlight |
| nvim-treesitter queries (Apache-2.0) | https://github.com/nvim-treesitter/nvim-treesitter |
| lsp-types (stale), ls-types | https://crates.io/crates/lsp-types , https://crates.io/crates/ls-types |
| async-lsp (client and server) | https://github.com/oxalica/async-lsp |
| lsp-server, tower-lsp, tower-lsp-server | https://crates.io/crates/lsp-server , https://crates.io/crates/tower-lsp , https://crates.io/crates/tower-lsp-server |
| dap-types and Zed's fork; DAP spec license | https://crates.io/crates/dap-types , https://github.com/zed-industries/dap-types , https://github.com/microsoft/debug-adapter-protocol/blob/main/License-code.txt |
| ripgrep crates (ignore, grep-*) | https://github.com/BurntSushi/ripgrep , https://crates.io/crates/ignore |
| nucleo (MPL-2.0) | https://github.com/helix-editor/nucleo |
| notify 9 (FSEvents default on macOS) | https://github.com/notify-rs/notify/blob/main/README.md |
| Watchman | https://github.com/facebook/watchman/blob/main/LICENSE |
| imara-diff, similar, diffy (3-way merge) | https://crates.io/crates/imara-diff , https://crates.io/crates/similar , https://docs.rs/diffy |
| gitoxide feature status (diff, merge, blame) | https://github.com/GitoxideLabs/gitoxide/blob/main/crate-status.md |
| git2 / libgit2 license | https://crates.io/crates/git2 , https://github.com/libgit2/libgit2/blob/main/COPYING |
| cosmic-text, parley, swash | https://crates.io/crates/cosmic-text , https://github.com/linebender/parley , https://crates.io/crates/swash |
| winit IME (0.30 events, 0.31 changes) | https://docs.rs/winit/0.30.0/winit/event/enum.Ime.html , https://github.com/rust-windowing/winit/blob/master/winit/src/changelog/v0.31.md |
| Vim: Zed `vim` (GPL), modalkit, vimcore | https://github.com/zed-industries/zed/blob/main/crates/vim/Cargo.toml , https://crates.io/crates/modalkit , https://crates.io/crates/vimcore |

We found no primary-source numbers for Helix or Sublime on large files.

---

## 8. Benchmarks

No throwaway benchmark was run for this topic: the machine has no Rust toolchain (`cargo` not found), and numbers from another language would not inform a Rust crate choice. M0 (the spike) is where the buffer numbers get measured; the test list:
- open 1 MB / 100 MB / 1 GB files: time to first paint, RSS;
- 10 000 single-char inserts at random positions, 100 cursors typing;
- snapshot clone cost; anchor resolve cost for 10 000 anchors;
- tree-sitter full parse and incremental reparse on a 50 kLoC TS file;
- `imara-diff` on a 10 kLoC file with 200 hunks; search across a 2 GB monorepo (vs `rg`).

---

## 9. Open questions for the owner

1. **Debugging:** OK to ship v3.0 without a debugger (with "open in VS Code/Zed")? Or is DAP a must-have?
2. **Vim mode:** how many users ask for it? Is M3 acceptable?
3. **Accept semantics:** should "accept hunk" also `git add` it, or only mark it reviewed? Should unreviewed agent changes block commit?
4. **Agent edits on disk:** may we require agents to route writes through Faustian (MCP/ACP edit tools) when possible, for exact attribution, or must we always rely on the file watcher?
5. **File size target:** is "full features up to 50 MB, read-only above 1 GB" enough?
6. **Extensions (06):** will third parties add languages/LSP configs? That decides whether grammars are WASM-loaded from day one.
7. **License:** what license will v3 itself have? If it is closed or permissive, Zed's GPL crates are off the table entirely (assumed here).
8. **Remote/phone:** should the phone app show and accept/reject hunks (needs the review model to be serialisable over the hub — cheap if planned now)?
