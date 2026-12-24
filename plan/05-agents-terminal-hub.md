# 05 · Agents, terminal and the hub

> **Round 2:** the detailed design (faustiand life cycle, hub protocol 4 with paging and back-pressure, session state machine, shared `faustian-mcp`, `faustian-term`, CLI, tasks) is in [05-agents-terminal-hub-deep.md](05-agents-terminal-hub-deep.md).

## Summary (5 lines)
1. In v2 the agent and hub code already has no VS Code in it. About 18.7k lines of plain Node: `remote/`, `link/`, `mcp-server/server.js`, `jobs/`, `docker/`, `devices/`, `acp.js`, `session.js`, `core/agents.js`, `usage.js`. Only the screens (`extension.js`, `*ui.js`, `*/window.js`, `preview.js`) and the agent browser engine (a workbench patch) depend on VS Code.
2. **Process model:** the hub becomes the one long-lived daemon, `faustiand`. It owns every agent session, job, device, Docker watch, phone and linked computer. The v3 app (Rust UI and editor) becomes one more client of the hub's socket, like the phone and the CLI. Chats then survive a UI crash or restart.
3. **Recommendation:** ship v3.0 with the Node hub kept close to as-is, on a pinned Node runtime that Faustian ships. That runtime is needed anyway, because the Claude and Codex ACP adapters are npm packages. Rewrite three things natively in Rust now: the per-chat `faustian-mcp` stdio helper, the terminals (PTY), and the agent browser driver. Port the rest of the hub to Rust later, module by module, behind the same socket protocol, with golden tests.
4. **Compatibility:** v3 speaks today's three wire protocols unchanged:
   - phone handshake `v:1`, `PHONE_API` 2, `PHONE_UI` 1;
   - computer handshake `v:2`, `WIRE` 1;
   - window socket protocol 3, so that v2 windows on the same machine can keep using a v3 hub during the move.
   The chat item shape becomes a written, versioned schema, because the phone draws it.
5. **Biggest risks:**
   - the agent browser loses its engine, because Electron and VS Code's Playwright service go away;
   - a v2 window and a v3 hub fight over `hub.sock`;
   - ACP v2 drops the `fs` and `terminal` client methods.
   Each has a fix below.

---

## 1. What v2 does today (read from the code)

All paths are under `faustian/extension/`. Line counts come from `wc -l`. VS Code imports come from `grep "require('vscode')"`.

| Part | Files | Lines | VS Code? | What it does |
|---|---|---|---|---|
| ACP connection | `acp.js` | 109 | no | Runs the agent as a child process and speaks JSON-RPC 2.0, one message per line on stdio (`acp.js:1-2`). No terminal is involved. |
| Agent start | `core/agents.js` | 117 | no | The `TOOLS` table (claude, codex, gemini, grok, opencode, deepseek, antigravity) and the account environment variable per tool (`CLAUDE_CONFIG_DIR`, `CODEX_HOME`, `GEMINI_CLI_HOME`, `GROK_HOME`, `XDG_DATA_HOME`). Claude and Codex go through npm adapters (`claude-agent-acp`, `codex-acp`) in `~/.faustian/adapters`, run on the **user's** `node` (`core/agents.js:94-104`). The others speak ACP natively (`--acp`, `agent stdio`, `acp`). |
| Session | `session.js` | 1117 | no | `initialize` with `protocolVersion: 1` and client capabilities `fs`, `subagents`, `elicitation.url`, `session.notices/compaction` (`session.js:130-139`). Also session/new, load, resume, prompt, cancel, set_config_option, and the transcript model. Permission cards: `session/request_permission` → `permission()` (`session.js:756, 777+`), with automatic approval and job policy answering before a card waits. |
| MCP for agents | `mcp.js`, `mcp-server/server.js`, `mcp-server/window.js` | 314+179+470 | `window.js` only | Collects MCP servers from Claude, Codex and Gemini configs and hands them to each new chat. Adds the `faustian` stdio server: hand-written JSON-RPC, every tool a Link operation (`mcp-server/server.js:1-10`). It is run per chat as `ELECTRON_RUN_AS_NODE=1 <editor> server.js` (`mcp-server/window.js:98`). |
| Link | `link/ops.js` and others | 1127 | no | One operations table with grants (read, message, start, permissions, control, items, projects, devices, docker, jobs, jobsAdmin, browser). The MCP server, the CLI and, later, voice are all built from it (`link/ops.js:1-22`). |
| Hub | `remote/hub.js` and others | 5561 | `client.js`, `machines-window.js` only | One process per computer. It has a local socket `~/.faustian/remote/hub.sock` (a named pipe on Windows) for windows, runners and Link clients, and HTTP+WS on port 47321 for phones and other computers (`remote/hub.js:1-9`). Its WebSocket is hand-written (`ws.js`), and so is its QR encoder (`qr.js`). |
| Crypto | `remote/crypto.js`, `handshake.js` | 173 | no | Phones: X25519 static-static, HKDF-SHA256 and ChaCha20-Poly1305, counter nonces (`crypto.js:1-3`). Computers: Noise-KK-like with ephemeral keys, transcript-salted HKDF and a confirmation HMAC (`handshake.js:1-14`). Test vectors are in `test/remote-vectors.json`. |
| Discovery and transports | `mdns.js`, `methods/lan.js`, `methods/cloudflare.js` | 104+73+278 | no | mDNS uses the system's `dns-sd` or `avahi` with a daily HMAC name. Only computers use it; phones use stored addresses. LAN binds private addresses only. Cloudflare runs quick or named tunnels with `cloudflared`, which is checked against its digest, checksum and code signature. |
| Computers | `remote/peers.js` | 1657 | no | Pairing, grants per link, forwarding calls, keep-alive and redial. |
| Jobs | `jobs/*` | 3171 | `window.js` only | The service runs in the hub. A run is `jobs/runner.js`: a headless chat that joins the hub as `role:'runner'`. That proves `session.js` already runs without a window. OS alarms (launchd, systemd user timer, schtasks) start `tick.js`, which wakes the hub (`jobs/alarm.js`). |
| Docker | `docker/*` | 1863 | no (`dockerui.js` yes) | Its own Engine API client over a unix socket, named pipe, TCP/TLS or `ssh dial-stdio` (`docker/api.js`), API 1.41 to 1.54. |
| Devices | `devices/*` | 2780 | no (`devicesui.js` yes) | iOS: `simctl` plus `idb video-stream --format mjpeg`. Android: `adb exec-out screencap`. PATH shims catch `open -a Simulator` and `emulator` so devices show in the chat's preview, not in their own windows (`devices/shims.js:1-14`). |
| Agent browser | `link/browser.js`, `agentbrowser.js`, `previewbrowser.js` and **`build/frame/faustian-browser.js`** | 60+198+183+458 | engine is a workbench patch | Eight MCP tools (`open_browser_page`, `read_page`, `click_element`, …). Pages are Electron `WebContentsView`s driven by VS Code's `playwrightService.invokeFunction`, with an in-memory session per chat. |
| Usage and limits | `usage.js`, `tokenlog.js`, `usagedb.js`, `sleep.js` | 478+299+140+480 | no | Claude: OAuth usage endpoint with the token from the Keychain or `.credentials.json`. Codex: `rate_limits` in session jsonl files. Antigravity: `usage --json`. DeepSeek: the balance API. Also a token log in `~/.faustian/usage/YYYY-MM.jsonl` and an SQLite copy (`node:sqlite`, Node ≥ 22.5). |
| Terminals | `extension.js:1571,1590`, `dockerui.js:355,489` | — | yes | Only four `vscode.window.createTerminal` calls: two account sign-ins (`sendText(login)`), `docker context use`, and the container shell. There is **no node-pty and no PTY anywhere** in v2. |

**What this means:** the heart of Faustian is already a set of plain-Node services behind one socket. The v3 work here is mostly about which process owns what, not about rewriting logic.

### Live numbers from the running v2 (measured on this machine, 2026-12-23, `ps -o rss`)

| Process | RSS each | Note |
|---|---|---|
| hub (`node remote/hub.js`) after 5.5 h | 11–15 MB | Small. This is not where memory goes. |
| `claude-agent-acp` adapter (Node) | 47–65 MB | One per Claude chat. 13 were running, about 533 MB in total. |
| `claude` CLI behind it | 125–220 MB | The agent itself. This is outside our control. |
| `faustian` MCP server (`mcp-server/server.js` on Electron's helper) | about 50 MB | One per chat. 11 were running, about 500 MB in total. **This is pure overhead that v3 can remove.** |

---

## 2. Process model for v3

```
                         ┌───────────────── faustiand (the hub, one per user per computer) ─────────────────┐
 Faustian app (Rust) ──► │ local socket hub.sock  ·  HTTP/WS :47321  ·  agent host  ·  jobs  ·  docker      │
 (windows, editor,       │ devices  ·  phones  ·  peers (other computers)  ·  usage  ·  MCP/Link ops        │
  terminals, previews)   └───┬──────────────┬──────────────────┬───────────────────────┬────────────────────┘
                             │ ACP stdio     │ stdio             │                        │
                     agent CLI / adapter   faustian-mcp (Rust,  cloudflared, idb, adb,   Chromium (agent
                     (claude, codex, …)    one per chat)        docker socket, dns-sd    browser, CDP)
```

1. **`faustiand` owns the sessions.**
   - In v2 a chat's `AgentSession` lives in the window's extension host, and the hub forwards phone and Link requests to "the window that has the chat" (`remote/client.js:228-279`: `full`, `post`, `message`, `decide`, `startAgent`, …).
   - In v3 the sessions move into the hub. `jobs/runner.js` already shows that this works.
   - **What it gives:**
     - A UI crash or restart loses no chat.
     - Phones and jobs work with no window open.
     - One code path instead of "the window answers or the hub answers".
     - v2's per-window extension host (about 50 MB each) disappears.
2. **The app is a client.**
   - It joins `hub.sock` in a new role, `ui`. It gets chat lists, item streams and permission cards as events, and sends `post`, `decide` and `option` like the phone does.
   - The editor (topic 04) gets agent edits as file changes plus the tool call's `{path, oldText, newText}`, which the session already has.
   - **One rule: the app never spawns agents itself.**
3. **The app starts the hub, like v2.**
   - The app finds or starts the hub (same rule as `remote/client.js:118`), with a detached process and an idle exit.
   - Change the idle exit: the hub stays up while any session is alive, not just five minutes after the last window (`IDLE_EXIT`, `hub.js:44`).
   - The OS alarm for jobs stays as it is (`jobs/alarm.js`), pointed at the new binary.
4. **Terminals live in the app, not the hub, in v3.0.**
   - Terminals are interactive and latency-bound, and only the user uses them.
   - Moving them into the hub (so the phone could watch a terminal) is a later step, and it needs the hub in Rust (see §4).
5. **One hub per OS user.**
   - Multi-window means one app process with several windows. That is topic 03's call, but nothing here needs per-window processes.

### Why not put everything in the app process?
- The hub must outlive the UI: jobs at 03:00, phones, other computers.
- A crash in a WebSocket handler or a `cloudflared` restart must not take the editor down.
- v2 already learned this lesson: the hub became a separate process for exactly these reasons (`remote/hub.js:1-9`).

---

## 3. Running agent CLIs

### 3.1 ACP stays the only agent transport
- All seven tools speak ACP, either natively or through the two adapters. The Rust UI never parses agent output; the hub does.
- ACP has an official Rust SDK, the `agent-client-protocol` crate, which Zed uses ([agentclientprotocol.com/libraries/rust](https://agentclientprotocol.com/libraries/rust), [docs.rs 0.14](https://docs.rs/crate/agent-client-protocol/0.14.0/source/README.md)). When the hub moves to Rust, `acp.js` and the wire half of `session.js` map onto it. Faustian's own extensions travel in `_meta` (steering, `session.notices`, `compaction`) and must be kept.
- **ACP v2 watch item:** an ACP v2 RFD proposes removing the client `fs/*` and `terminal/*` methods ([RFD](https://agentclientprotocol.com/rfds/v2/client-filesystem-terminal-capabilities)).
  - v2 Faustian answers `fs/read_text_file` and `fs/write_text_file` (`session.js:760-771`). It does not advertise `terminal`, so nothing breaks today.
  - The plan does not depend on either method. Agent edits are detected from tool calls plus the file watcher (topic 04 §file watching).
  - **Advertise `terminal: false` in v3.0.** Agents then run commands themselves, as today.

### 3.2 PTY: what for, and how
Agents do **not** need a PTY: ACP uses pipes. A PTY is needed only for:
1. the user's own terminal panel, which VS Code gave for free;
2. tool sign-ins (`claude` login, `codex login`, `opencode auth login`, `agy acp --login`), which v2 runs as `createTerminal` + `sendText` with the account's environment (`extension.js:1571-1592`);
3. `docker exec -it … sh` (`docker/service.js:345`) and `docker context use`.

**Choice:** `portable-pty` (WezTerm's crate; Unix PTY plus Windows ConPTY, needs Windows 10 1809 or later) for the PTY ([docs.rs/portable-pty](https://docs.rs/portable-pty), [ConPTY loader source](https://docs.rs/crate/portable-pty/latest/source/src/win/psuedocon.rs)), plus a VT parser and grid in Rust.
- The parser and grid are `alacritty_terminal` (Apache-2.0, used by Zed's terminal) or `vte` plus our own grid. Rendering is topic 03's.
- **Why not node-pty in the hub:** it is a native addon, so we would need a prebuild for six OS and CPU targets and a rebuild at every Node upgrade. The app is already Rust.
- **Sign-ins become a "sign-in card"** instead of a raw terminal. A small terminal opens inside the account card with the account's environment already set, runs the login command, and closes when the process exits 0. The usage check then runs again (`usage.js`).
- **Later (v3.x):** if the owner wants terminals on the phone, PTYs move into a Rust hub and stream over the same encrypted channel. The model is identical to how simulator frames go to phones today (`hub.js` `simWatch` / `simAck`).

### 3.3 Accounts and usage limits
- **Keep the on-disk format:** `~/.faustian/accounts.json`, per-account folders, and the same environment variables per tool. This keeps v2 and v3 interchangeable on the same disk (see §7).
- **Usage readers** (`usage.js`) are fragile by nature: an undocumented Claude OAuth usage endpoint, Codex session jsonl files, CLI calls. Keep them in the hub and give each a contract test with recorded fixtures.
  - The finding from reading: `usage.js` says it never writes a sign-in token, but `forgetClaudeMcp` rewrites the Keychain item or `.credentials.json` (`usage.js:129-144`). v3 should isolate this in one module, with a comment that matches what it does.
- **Token log** (`~/.faustian/usage/*.jsonl`) and the SQLite copy stay as they are. In Rust, `rusqlite` replaces `node:sqlite`.

### 3.4 Permission cards
- Cards are data, not UI. The session turns `session/request_permission` into a transcript item with options (`id`, `kind`, `label`, `key` for translation) and waits.
  - Automatic approval answers `allow_once`, never "always".
  - Job policy answers before a person is asked (`session.js:777-805`).
- In v3 this logic stays in the hub. Every client (app, phone, Link with the `permissions` grant) can answer, and the first answer wins. That is already true for phones.
- **New in v3:** the app can show the card both in the chat and as an OS notification with Allow and Deny buttons. The hub emits one `ask` event and the app decides how to present it.

---

## 4. Keep, wrap or rewrite: decision per part

| Part | v3.0 | Later | Why |
|---|---|---|---|
| Hub core (`hub.js`, `ws.js`, `crypto.js`, `handshake.js`, `peers.js`, `mdns.js`, `lan.js`, `cloudflare.js`, `qr.js`) | **Keep as Node**, add the `ui` role, sessions move in | **Parallel port from day one, proven by the oracle** (`--hub=node|rust`); one switch, no mixed hub (plan/13 "Karar: hub dili") | Protocol-critical and already tested against vectors. A port is about 6k lines and needs a full compatibility suite first. |
| `session.js`, `acp.js`, `core/agents.js` | **Keep, move into the hub** | **Parallel port from day one, proven by the oracle** (`--hub=node|rust`); one switch, no mixed hub (plan/13 "Karar: hub dili") | The transcript shape is what phones and the UI draw. Port it only together with a schema (§6.3). |
| `faustian-mcp` stdio server (`mcp-server/server.js`) | **Rewrite in Rust now.** A tiny static binary: stdio JSON-RPC ↔ `hub.sock`, tools from `ops.js`'s table exported as JSON | — | One process per chat. It is about 50 MB on Electron's Node today, and a ~300 ms Node start per chat (`node -e ''` took 0.29–0.35 s here). Small, stateless and easy to test. Could use `rmcp`, the official Rust MCP SDK ([docs.rs/rmcp](https://docs.rs/crate/rmcp/3.12.1)), or keep it hand-written. |
| CLI (`cli/faustian.js`) | Same as above: a Rust binary that calls Link ops | — | It is on users' PATH, and a native start is instant. |
| Link ops table (`link/ops.js`) | **Becomes the single source:** a JSON or TOML schema checked into the repo, generated into the JS hub, the Rust MCP helper, the CLI and the phone types | — | Today the MCP server and the CLI build from the JS table, and a Rust helper needs the same table. |
| Jobs (`jobs/*` minus `window.js`) | Keep in the hub. Rewrite only the Jobs UI | **Parallel port from day one, proven by the oracle** (`--hub=node|rust`); one switch, no mixed hub (plan/13 "Karar: hub dili") | — |
| Docker (`docker/*` minus `dockerui.js`) | Keep. Rewrite the UI. Container shell → app PTY | **Parallel port from day one, proven by the oracle** (`--hub=node|rust`); one switch, no mixed hub (plan/13 "Karar: hub dili") | — |
| Devices (`devices/*`) | Keep. Frames go to the app over the socket as JPEG bytes, not base64 `data:` URLs | **Parallel port from day one, proven by the oracle** (`--hub=node|rust`); one switch, no mixed hub (plan/13 "Karar: hub dili") | The shims and `simctl` / `idb` / `adb` stay external tools. |
| Agent browser | **Rebuild** (§5) | — | Its engine is a VS Code workbench patch. |
| Phone web page (`media/remote/*`, served by the hub) | Keep serving it, or retire it once the app covers everyone (open question) | — | It reuses the editor's `media/chat.js`. v3 has no such file unless the hub ships its own copy. |

**The runtime under the Node parts:** v2 runs everything as `ELECTRON_RUN_AS_NODE=1 <editor>` (`jobs/runner.js:127`, `jobs/tick.js:36`, `mcp-server/clients.js:58`). v3 has no Electron, so it **ships a pinned Node**:
- as a Node SEA (single executable with `--build-sea`, ESM and a VFS in Node 26, [docs](https://nodejs.org/download/release/v26.12.1/docs/api/single-executable-applications.html)),
- or as a plain `node` binary next to `hub.js`.

That Node is also what runs `claude-agent-acp` and `codex-acp`, which today need the user's own `node` on PATH (`core/agents.js:96`). In v3 the user no longer needs Node installed at all. **Cost:** installer size; the Node binary here is 233 MB on disk. Measure official arm64 and x64 SEA builds in M0. Topic 08 owns the size budget.

**Superseded by the hub verdict (plan/tartisma/hub-hakem-karari.md, owner-approved 24 Dec 2026):** the Rust hub is written in parallel from day one and replaces the Node hub in one switch when **all** of these hold: the oracle suite 100% green on three OSes and headless Linux, the forwarding table empty, H-B5 and memory budgets met, and 3 consecutive Preview releases in shadow on the owner's daily use with zero regressions. No mixed or strangler hub ships. The older list below is kept for the record:
- (a) Node's size or signing becomes the main packaging pain (MSIX, snap);
- (b) terminals must reach phones;
- (c) the transcript schema (§6.3) is stable and a JS ⇄ Rust golden suite passes;
- (d) the hub shows up in performance budgets (topic 09).

From today's numbers, (d) is unlikely: the hub is 11–15 MB, and parsing ACP lines in Node runs at about 180–300k messages a second (§9).

---

## 5. The preview browser for agents

v2 uses Electron `WebContentsView`s plus VS Code's Playwright service (`build/frame/faustian-browser.js:1-21, 326-370`). v3 has neither. **Proposal: one shape for "things shown in the preview",** where the hub owns the process and the app draws frames and forwards input. The iOS and Android preview already works this way (`devices/screens.js`).

- **Agent browser:** a Chromium (the user's Chrome or Edge if present, otherwise a downloaded "Chrome for Testing") started by the hub with `--remote-debugging-pipe` and an in-memory profile per chat.
  - The eight MCP tools map onto CDP calls: `Accessibility.getFullAXTree` for `read_page` refs, `Input.dispatch*` for clicks and typing, `Page.captureScreenshot`.
  - The preview shows `Page.startScreencast` frames, and user input is forwarded the same way.
  - The pages are never the user's browser session, which is the same promise v2 makes (`link/browser.js:1-9`).
  - It works the same on all three OSes and does not depend on the UI toolkit.
- **User's own preview browser** (the live app preview): this can be a native webview (WKWebView, WebView2, WebKitGTK) owned by topic 03. Agents never drive it.
- **Cost:** a CDP client in the hub, about 600–900 lines. The agent tools drop Playwright selectors (`link/browser.js:14`) unless we write a small selector engine.

---

## 6. The hub on the wire, and compatibility

### 6.1 Today's protocol versions (all must keep working)

| Link | Version markers today | Code |
|---|---|---|
| Phone handshake and framing | `pair` / `hello` with `v: 1` (anything else → error); X25519+HKDF+ChaCha20-Poly1305; frames `{c, d}`; first sealed frame `auth{z, tail, lang}` | `hub.js:443`; `mobile/src/link/connection.ts:119-124,186,223` |
| Phone API | `ready{api: 2, features: [client, usage, trouble, lang, ask, projects, jobs, history]}`. The app reads only `features.includes('projects')` and never reads `api`. | `hub.js:64,71,423`; `mobile/src/projects/data.ts:53` |
| Phone chat items | `ui: 1` on every `update`. The app shows "update the app" when `ui > KNOWN_UI`. | `hub.js:70,390`; `mobile/src/chat/model.ts:67-69` |
| Computer ↔ computer | handshake `v: 2` (`mhello` / `confirm`), then `ready{version, wire: 1, grants, …}`; an unknown op is answered `unknown operation` | `handshake.js:1-18`; `peers.js:32,287`; `docs/plans/multi-machine.md` decision 12 |
| Window / runner / Link ↔ hub (local) | `welcome{protocol: 3, features, built}`. A window **replaces** a hub whose protocol is lower, lacks a feature, or whose `built` mtime is older. | `hub.js:46-57,781,789`; `remote/client.js:176-178` |

There is **no app-version gate anywhere**: `client.version` is stored for display only (`hub.js:488-493`).

### 6.2 Rules for v3
1. **Phones:** a v3 hub accepts handshake `v:1` unchanged and keeps every `POSTABLE` type and every push.
   - New capabilities go into `features`. The app already hides what a hub lacks.
   - **Raise `PHONE_API` to 3 for v3,** and teach the app to read `api`. Today nothing reads it, so the number carries no meaning until the app checks it.
   - Phones stay on handshake v1 (`multi-machine.md` decision 13). An optional `v:2` (forward secrecy) can be offered later as a feature, never required.
2. **Computers:** v3 speaks handshake v2 / `WIRE` 1 and the same `call` / `result` frames, so a v2 computer and a v3 computer link both ways.
   - Ops added in v3 are refused by v2 peers as `unknown operation`, which v2 already handles.
   - v3 must not rename any op in `link/ops.js` / `link/machines.js`. New names only.
3. **Same computer, v2 and v3 both installed.** This is the trap. Both use `~/.faustian/remote/hub.sock`, and a v2 window sends `quit` to a hub whose `protocol < 3`, that lacks a `FEATURES` entry, or whose `built` is older than the v2 build (`remote/client.js:176-178`).
   - The v3 hub therefore:
     - sends `protocol: 4`, all seven v2 feature names, and `built` = its own build time (newer than any v2 build);
     - ignores `quit` / `off` from a client whose protocol is lower than its own;
     - keeps answering v2's window protocol, so a v2 window's chats still appear on phones.
   - The reverse case: a v3 app meets a running v2 hub (protocol 3). It asks the hub to quit **only when no v2 window is joined**. Otherwise it shows "Close Faustian v2 to finish the upgrade".
   - **Decision for the owner:** whether coexistence must last more than one release (open question 3).
4. **The local socket protocol (window ↔ hub) becomes the public "UI protocol".**
   - Version 4 adds the `ui` role and session ownership by the hub.
   - Write it down as a schema in the repo, the same file that generates the Link ops (§4).

### 6.3 The chat transcript schema
The phone renders the item kinds and fields that `session.js` produces, through `media/chat.js` on the web page and `mobile/src/chat/model.ts` in the app. That makes them a protocol, even though no file defines them.
- **For v3:** write `schema/chat-items.json` (kinds, fields, `PHONE_UI` number) from today's `session.js`.
- Generate TypeScript for the phone and Rust types for the app from that file.
- Raise `PHONE_UI` only when a kind changes, never for UI-only changes.
- This schema is also the precondition for porting `session.js` to Rust.

### 6.4 Transports
Keep all of them:
- LAN on private addresses, port 47321;
- Cloudflare quick and named tunnels, with `cloudflared` downloaded and verified as in `methods/cloudflare.js`;
- mDNS for computers with daily names.

The plans' unbuilt items stay as planned and are not v3 blockers: mDNS for phones, the push relay (`pushRegister`), a relay server, phones on handshake v2 (`docs/plans/mobile-app.md:399-417`).

---

## 7. Data on disk: shared, not migrated
- v3 reads and writes the same `~/.faustian/` layout:
  - `accounts.json`, `adapters/`, `remote/{key.json, devices.json, machines.json}`;
  - `jobs/`, `usage/`, `devices/`, `mcp.json`, `browser/<account>`.
- **Why:**
  - The computer's key (`remote/key.json`) is what paired phones and computers trust. Keeping it means **no phone or computer has to pair again**.
  - The jobs alarm, the MCP client wrapper `~/.faustian/bin/faustian-mcp` (`mcp-server/clients.js:58`) and `faustian-jobs` are rewritten by v3 to point at v3's binaries. Outside MCP clients keep working because their config names the stable wrapper path, not the editor.
- Chats themselves live in the agents' own stores (Claude, Codex and the others). v2 only keeps pointers, so there is nothing to migrate.

---

## 8. Plan and size

| Step | Work | Rough size |
|---|---|---|
| M0 (spike, 2 weeks) | Node SEA hub runs from the v3 app bundle; Rust `faustian-mcp` helper passes the existing `test/link-hub.test.js` flows; `portable-pty` + `alacritty_terminal` sign-in card on mac, Windows, Linux; CDP agent browser prototype with `read_page` and `click_element` | 1 engineer |
| M1 | Sessions move into the hub (`ui` role, protocol 4); written `chat-items` and `ops` schemas with codegen; v2 / v3 coexistence rules (§6.2.3); Jobs, Docker, Devices and Usage screens on the new UI; permission notifications | 2 engineers, about 6–8 weeks, beside topic 03's UI work |
| M2 | Agent browser complete (all 8 tools, screencast in preview); phone `PHONE_API` 3, with the app reading `api`; compatibility test matrix in CI (phone v1 vectors, a v2 computer, a v2 window) | about 4 weeks |
| Later | Hub → Rust, module by module, behind the same socket. Order: ws+crypto+handshake (vectors exist) → peers → session/ACP → jobs → docker → devices. Terminals to phones after that. | 3–4 months, only when an exit criterion in §4 is hit |

**Tests to keep or add:**
- `test/remote-vectors.json` (94 lines, already used by the iOS CryptoKit self-test);
- `link-hub`, `phone-*`, `jobs-hub`, `devices-hub`, `machines-*` in `extension/test/`. These are hub-level tests and run unchanged against a hub with sessions inside;
- a recorded ACP transcript suite per tool (stub agent: `test/stub-agent.js`).

---

## 9. Benchmarks (throwaway, `/tmp/v3-bench/05/`)

Machine: this Mac, Node v24.18.0.

| What | Result |
|---|---|
| `node -e ''` cold start (3 runs) | 0.29 / 0.35 / 0.33 s (`time -p`) |
| Requiring `remote/crypto.js`, `ws.js`, `link/ops.js` | 174 ms first, 34 ms warm; RSS 51 MB |
| ACP line parsing (275-byte `session/update` lines, 64 KB chunks, `indexOf` from position) | 178k–300k messages/s (47–79 MB/s), `acp2.js` |
| The same with v2's `buffer.slice` per line (`acp.js:76-80`) on a 270 KB buffer | 47k–61k messages/s. It is quadratic on large buffers. Harmless with 64 KB pipe reads, but a v3 port should use an index or a cursor. |
| Live RSS (`ps`) | hub 11–15 MB; Claude adapter 47–65 MB each; `claude` 125–220 MB each; `faustian` MCP server about 50 MB each (11 procs about 502 MB) |

**Conclusion:** the agent path is I/O-bound, and the agents' own processes dominate memory. Rewriting the hub does not make agents faster. Removing the per-chat Node helpers (`faustian-mcp`, and v2's extension hosts) saves the most memory.

---

## 10. Open questions for the owner
1. **Node in the v3 bundle:**
   - Is shipping a pinned Node (about 100+ MB, to measure) acceptable for v3.0?
   - Or must the hub be Rust from day one? That adds about 3–4 months before v3 can link to any phone.
2. **Claude and Codex adapters:** keep running the npm adapters (`claude-agent-acp`, `codex-acp`) on the bundled Node, or wait for or ask for native ACP in those CLIs?
3. **v2 / v3 side by side:** how long must a v2 window and a v3 app share one hub (§6.2.3)? One release, or until v2 is retired?
4. **The phone web page** (`media/remote/`, served by the hub): keep it in v3, or make the Expo app the only phone client?
5. **Terminals on the phone:** wanted? If yes, that is the trigger for moving PTYs into a Rust hub.
6. **Agent browser engine:** is downloading Chrome for Testing acceptable when no Chrome or Edge is installed? The alternative is to require one.
7. **Phones on handshake v2** (forward secrecy): do it in v3, or keep it as a later, optional feature?
8. **ACP `terminal` capability:** let agents run commands inside Faustian-owned terminals, so the user can watch them? ACP v2 may remove this capability (§3.1).
9. **Usage readers** use undocumented endpoints and files. Is that acceptable to keep, given that v3 is a fresh start?

---

## Sources
- ACP Rust SDK: https://agentclientprotocol.com/libraries/rust · https://docs.rs/crate/agent-client-protocol/0.14.0/source/README.md · https://agentclientprotocol.github.io/rust-sdk/
- ACP terminals and the v2 RFD that removes the client fs and terminal methods: https://agentclientprotocol.com/protocol/terminals · https://agentclientprotocol.com/rfds/v2/client-filesystem-terminal-capabilities
- portable-pty (WezTerm), ConPTY loader: https://docs.rs/portable-pty · https://docs.rs/crate/portable-pty/latest/source/src/win/psuedocon.rs
- rmcp, the official Rust MCP SDK: https://docs.rs/crate/rmcp/3.12.1
- Node single executable applications (v26): https://nodejs.org/download/release/v26.12.1/docs/api/single-executable-applications.html
- v2 sources read: `extension/{acp.js, session.js, core/agents.js, mcp.js, usage.js}`, `extension/remote/*`, `extension/link/*`, `extension/mcp-server/*`, `extension/jobs/*`, `extension/docker/*`, `extension/devices/*`, `build/frame/faustian-browser.js`, `mobile/src/link/*`, `mobile/src/chat/model.ts`, `docs/plans/{multi-machine.md, mobile-app.md}`.
