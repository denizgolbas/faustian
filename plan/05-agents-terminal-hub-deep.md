# 05 (deep) · faustiand, the hub protocol, sessions, MCP, terminals and the CLI

*Round 2 of topic 05. Planning only: nothing here is built. It builds on [05-agents-terminal-hub.md](05-agents-terminal-hub.md) (round 1) and [00-master-plan.md](00-master-plan.md). Where this file changes a round-1 decision, it says so ("Changes round 1").*

## Summary (5 lines)

1. **`faustiand`** is a single-instance, start-on-demand daemon per OS user. In the alpha it is the Node hub (shipped as a pinned Node SEA) plus two Rust sidecars; **a Rust hub is written in parallel from day one** and replaces it in one switch when the oracle suite is 100% green (no mixed hub ever ships). The alpha hub supervises its two sidecars: **`faustian-mcp`** (one shared MCP server for every chat) and **`faustian-term`** (every PTY). It upgrades in place by draining, putting chats to sleep and handing over, and it recovers from a crash by bringing back every chat as "asleep, resumes on the next message".
2. **One protocol for every client (UI protocol 4).** The app, the CLI, MCP, runners, phones and other computers all use the same `call` / `result` / `event` envelope and the same op table. Today's Link uses this envelope too, so v2 CLIs and MCP clients keep working. There is one JSON Schema source for ops, events and chat items, with code generated for Rust, TypeScript and JS. The protocol has feature flags, credit-based back-pressure and priority lanes.
3. **Paging from day one.** The hub keeps every chat's transcript in its own store: light items in memory, large bodies on disk. A client subscribes to the **last 50 items in light form** (about 9 KB compressed), scrolls up with `chat.page`, fetches a diff or a long output only when it is opened (`chat.body`), and then gets **only deltas**: changed items, and only the new text of a streaming answer. The phone's 15–20 s open of an 1,800-item chat is measured: v2 builds and sends 7–8 MB, and a quadratic line reader plus a synchronous deflate block the hub for seconds. Paging makes the open about 1,000× smaller.
4. **Sessions and the CLI.** Each session is an explicit state machine with these states: starting, idle, running, permission, cancelling, sleeping, waking, **blocked** (account limit or balance, with a reset time), failed and closed. Permission cards are data: the first answer wins, from any client. The queue survives a hub restart. Account switch is a first-class `chat.handover`. Every op can be run from the `faustian` CLI with `--json`, fixed exit codes and `faustian call <op>`. That includes terminals (`faustian term`), the hub's own life cycle (`faustian hub`) and MCP (`faustian mcp`).
5. **Recommendation:** start P0 with six tasks: four spikes (MCP capability probe, shared `faustian-mcp`, `faustian-term` sidecar, a paging prototype measured against today's real 1,787-item chat) plus the Node SEA lock and the schema pipeline. Then build the 31 P1 tasks in "New project tasks", in this order: protocol crate → lifecycle → wire layer → sessions in the hub → transcript store and paging → MCP, terminals, CLI.

---

## 0. Decisions in this round

| # | Decision | Why | Changes round 1? |
|---|---|---|---|
| D1 | The Rust sidecar **`faustian-term`** owns all PTYs, beside the hub. The app only draws them. | The CLI, phone and other computers can attach to a terminal, and terminals survive an app crash and a hub upgrade. The Node hub needs no `node-pty`. | **Yes.** Round 1 §2.4 kept terminals in the app in v3.0. |
| D2 | **One shared `faustian-mcp serve` process** answers all chats. Agents reach it in one of three ways: MCP-over-ACP (no process at all), Streamable HTTP on loopback, or a thin `faustian-mcp stdio` relay (no tool logic). | Today each chat runs a full Node MCP server. Live today: 22 helpers at 14–15 MB `phys_footprint` each, about 320 MB in total. Round 1 measured ~50 MB RSS each. Each start also costs about 0.3 s of Node start. | Refines round 1 §4 ("one per chat"). |
| D3 | The **hub owns the transcript store** (light items plus bodies on disk). Clients never get a whole chat. | Paging, crash recovery and bounded memory. | New. |
| D4 | **One envelope** (`call`/`result`/`event`) for UI, CLI, MCP, runners, phones and peers. Today's Link envelope is kept byte-compatible. | The CLI then covers everything for free: every op a UI uses can be called with `faustian call`. | Refines round 1 §6.2.4. |
| D5 | The local socket gets **length-prefixed frames with binary payloads**. A first byte of `{` still selects today's NDJSON. | Terminal bytes and device frames need binary payloads. Old Link clients and quick scripts must keep working. | New. |
| D6 | **v2 coexistence by separation (00 C5).** Preview uses its own root and socket. At cutover, v3 refuses `role:'window'` and ignores `quit`/`off` from clients older than protocol 4. | Two hubs must never fight over one socket. | Confirms 00 C5. |
| D7 | Upgrade = **drain → sleep → journal → hand over**. Agent processes do not survive a hub restart in v3.0. Terminals do, because the sidecar keeps them. | Agent stdio pipes belong to the hub. Passing fds across processes comes with the Rust hub switch; until then it matches v2 (the agent restarts on upgrade and resumes). | New. |

---

## 1. What today's code does (the ground this stands on)

All paths are under `faustian/extension/` at `08c8b84`.

- **The hub** (`remote/hub.js`, 1,087 lines, one file):
  - One local socket, NDJSON, three roles: `window`, `runner` and `client`.
  - The welcome is `{t:'welcome', protocol:3, features, built}` (`hub.js:46-57, 781, 789`).
  - Windows hold the sessions. The hub asks them `{t:'request', kind:'full'|'post'|'transcript'|…}` and waits up to 20 s (`ask`, `hub.js:179-186`).
  - Link clients send `{t:'call', id, op, args}` and get `{t:'result', id, ok, data, error, code}` (`hub.js:798-828`, `link/client.js:85-112`).
  - The hub exits after `IDLE_EXIT` = 5 min with no windows, clients, jobs or peers (`hub.js:44, 1074-1081`).
  - A second hub probes the socket, then either exits or clears a stale socket (`hub.js:1058-1064`).
- **Replacement rule:**
  - A window sends `quit` to a hub whose protocol is lower, which lacks a feature, or whose `built` mtime is older (`remote/client.js:176-179`).
  - The window starts the hub detached with `ELECTRON_RUN_AS_NODE=1` and polls 40 × 150 ms (`client.js:114-122`).
- **Opening a chat on a phone** (`hub.js:590-615`):
  - `follow` → ask the window for `full` → the window builds `session.snapshot(true)` = every item with full diffs and outputs (`session.js:1010-1039`, `remote/client.js:230-234`).
  - The hub parses it, then sends the last 60 items and then the rest in one message (`TAIL_FIRST`, `hub.js:381, 601-606`).
  - Each message is deflated with `zlib.deflateSync` when it is over 4 KB (`hub.js:388-399`) and encrypted.
  - Every later `update` carries the **whole `order` array** (all item ids) plus every changed item whole. A streaming answer is re-sent whole each round (`FOLLOW_CHARS` comment, `hub.js:897`).
- **The socket reader** does `buffer += chunk; while (indexOf('\n'))` from position 0 on every chunk (`hub.js:1030-1036`, the same in `remote/client.js:126-134` and `link/client.js:48-56`). That is quadratic for one big line.
- **The session** (`session.js`, 1,117 lines):
  - States: `starting | idle | running | permission | failed | ended`, plus the flags `sleeping` and `waking` (`session.js:30-37`).
  - `queued` holds messages that wait. `steer` uses `_session/steering`.
  - Wake uses `session/resume`, else a muted `session/load` (`session.js:428-495`).
  - Permission cards come from `permission()` (`session.js:779-822`). Automatic approval and job policy can answer before a card waits.
  - Items are only appended (`append`, `session.js:958`). The whole transcript is reset only when a resume fails (`session.js:189-191`).
- **MCP:**
  - `mcp-server/server.js` is a hand-written stdio MCP server. Every tool is a Link op, called with the chat's `FAUSTIAN_CHAT_TOKEN`.
  - It is started per chat as `ELECTRON_RUN_AS_NODE=1 <editor> server.js` (`mcp-server/window.js:93-101`).
  - `mcp.js:255-270` already filters servers by the agent's `mcpCapabilities` (`http`, `sse`).
- **The installed Claude adapter** (`claude-agent-acp` 0.116.0 in `~/.faustian/adapters`) advertises `mcpCapabilities: { http: true, sse: true, acp: true }`. It serves `"type": "acp"` MCP servers by sending each MCP request to the client as `mcp/message` (`dist/mcp-servers.js:148-160`). This is the [MCP-over-ACP RFD](https://agentclientprotocol.com/rfds/mcp-over-acp), still a draft that targets MCP 2026-07-28. The installed `codex-acp` 2.13.0 bundle only shows the SDK defaults (all `false`), so its real answer must be probed (task HUB-01).
- **CLI** (`cli/faustian.js`):
  - Exit codes `{ok:0, failed:1, usage:2, notRunning:3, notFound:4, notAllowed:5, permission:6, skipped:7, offline:8, timeout:124}` (`cli/faustian.js:26`).
  - `--json` with `"v": 1`, checked against `cli/schema.json`.
  - Commands map onto Link ops (`COMMANDS`, `cli/faustian.js:41-69`).
- **Peers:** after the handshake: `ready`, `call`/`result`, `chats`, `update`, `gone`, and `event{seq}` kept 24 h / 500 events and replayed after `resume{last}` (`remote/peers.js:11-17, 36-40`). This is already the resume model we want everywhere.
- **Limit errors** are recognised only in the İşler screen, by a regular expression (`shell/areas/isler.js:249`). Usage readers live in `usage.js` (Claude OAuth usage, Codex `rate_limits`, DeepSeek balance). **Account switch** is a handover: the agent writes a summary or the transcript is used, and a new chat starts with another account (`extension.js:1894-1923`).

### 1.1 Measured: why a big chat takes 15–20 s on the phone

From this computer's `~/.faustian/remote/hub.log` ("phone chat opened" lines, 134 opens; device ids left out):

| Items | Bytes sent to the phone | First (tail) part | Hub-side time before the log line (`windowMs`) |
|---|---|---|---|
| 53–97 | 71–347 KB | 47–311 KB | 9–90 ms |
| 1,550–1,584 | 7.13–7.31 MB | 0.35–1.19 MB | 8.6–13.4 s |
| 1,607–1,621 | 7.38–7.40 MB | 61 KB | 9.2–15.6 s |
| **1,787** | **8.21 MB** | 150 KB | **19.8 s** |

`windowMs` is measured after both sends, so it covers: the window builds the full snapshot, writes it to the socket, the hub reads and parses it, then deflates and encrypts both parts. The phone has not started decrypting yet (on Android, pure-JS ChaCha20 per `docs/plans/mobile-app.md:442`).

**Throwaway benchmark** (`/tmp/v3-bench/05-deep/reader.js`, Node 24.18):
- **Setup:** synthetic items shaped like `session.js`'s. 1,787 items = 20.5 MB of JSON. Machine: 10 cores, load average 55–94 at the time (real use: many agents running).

| Step for a 1,787-item chat | Result (3 runs) |
|---|---|
| v2 line reader (`indexOf` from 0 per 64 KB chunk) + parse | 0.73 / 4.9 / 5.9 s |
| Cursor reader (scan only the new chunk) + parse | 0.01 / 0.11 / 0.18 s |
| `zlib.deflateSync` of the whole chat (blocks the hub's event loop) | 0.59 / 3.6 / 11.8 s → 4.5 MB, 6.0 MB as base64 |
| `order` array alone, re-sent with **every** update | 69.7 KB |
| **Last 50 items in light form** (no diff or output bodies) | **42 KB raw, 9 KB deflated, 1 ms** |
| 3,000 items (34 MB): v2 reader / deflateSync | 13.4 s / 5.7 s |

**Conclusion:**
- Most of the time goes into three things: building and moving the whole chat, a quadratic reader, and a synchronous compressor, all under load. The phone's own decrypt, inflate and parse of 8 MB comes on top.
- Fixing the reader alone helps, but the structural fix is paging plus light items plus deltas (§3.7).

---

## 2. faustiand: process model and life cycle

### 2.1 Processes

```
                          ┌──────────────────────── faustiand (Node SEA, one per OS user) ─────────────────────────┐
 app (Rust/GPUI) ──┐      │ wire: hub.sock (framed or NDJSON) · HTTP/WS :47321 (phones, peers) · loopback MCP port   │
 faustian CLI ─────┼────► │ sessions (ACP) · transcript store · permission cards · jobs · docker · devices · usage   │
 MCP relays ───────┤      │ phones · peers · Link ops · lifecycle (lock, hub.json, upgrade, crash journal)          │
 job runners ──────┘      └───┬─────────────┬────────────────────┬───────────────────┬───────────────────────────────┘
                              │ ACP stdio    │ framed socket       │ framed socket      │ CDP pipe, tools
                      agent CLIs/adapters  faustian-mcp serve   faustian-term        Chromium, cloudflared, idb, adb,
                      (one per awake chat) (ONE, Rust)          (ONE, Rust, owns     docker socket, dns-sd
                                                                  every PTY)
```

| Binary | Language | Count | Started by | Ends when |
|---|---|---|---|---|
| `faustiand` | Node 24 LTS SEA (00 Q14), our JS | 1 per user | app, CLI, MCP relay, jobs alarm (`tick`), login item (optional) | idle policy (§2.3), `faustian hub stop`, upgrade |
| `faustian-mcp serve` | Rust | 1 | faustiand, at its first chat with MCP | with faustiand (stdin EOF) |
| `faustian-mcp stdio` | Rust, same binary | 1 per agent that has only stdio MCP, and per outside MCP client | the agent or outside client | its stdin closes |
| `faustian-term` | Rust | 1 | faustiand, at the first `term.open` | the last terminal closes and no hub has been joined for 60 s. It **outlives** a hub restart. |
| `faustian` (CLI) | Rust | per call | the user, scripts, agents | when the command is done |
| agent processes | theirs | 1 per **awake** chat | faustiand only (the app never spawns agents, 00 §2) | sleep, close, crash |

### 2.2 Files

All files are under the data root `R`:
- P1–P3: `R = ~/.faustian-preview` (08 §2).
- From P4: `R = ~/.faustian`. `FAUSTIAN_HOME` overrides it (tests, CI).

| File | Content | Writer |
|---|---|---|
| `R/run/faustiand.lock` | empty. Held with an exclusive lock (`flock` on Unix, `LockFileEx` on Windows) for the hub's whole life | faustiand |
| `R/run/hub.json` | `{v:1, pid, version, build, protocol, socket, httpPort, mcpPort, started, state: 'starting'\|'ready'\|'draining'\|'stopping', crashes:[ts…]}`, written by temp file + rename | faustiand |
| `R/remote/hub.sock` / `\\.\pipe\faustian[-preview]-hub-<user>-<hash8>` | the local socket. The name rule is `platform.js:23-29`, with a `-preview` infix for Preview | faustiand |
| `R/run/term.sock` / `\\.\pipe\faustian[-preview]-term-<user>-<hash8>` | the sidecar's socket. Only faustiand connects to it | faustian-term |
| `R/run/mcp.sock` / pipe | the shared MCP server's socket, for `faustian-mcp stdio` relays and for the hub's MCP-over-ACP relay | faustian-mcp |
| `R/sessions/index.json` | every open chat: `{chatId, sessionId, account, tool, cwd, nickname, state, sleeping, queue:[…], options:[…], autoApprove, createdAt, lastActivity}` | faustiand (debounced 1 s; temp file + rename) |
| `R/sessions/<chatId>/items.log` | append-only JSON lines: `{n, rev, item}` for each finished item revision (§3.7.5) | faustiand |
| `R/sessions/<chatId>/bodies/<n>-<part>.txt` | large tool outputs and diff texts above 8 KB | faustiand |
| `R/remote/hub.log` | as today, plus rotation at 10 MB × 3 | faustiand |
| `R/remote/{key.json, devices.json, machines.json, clients.json}` | unchanged (round 1 §7) | faustiand |

The pipe's `<hash8>` (decision in plan/13, "Windows boru adının özeti", 25 Dec 2026): over the home for the default root, so the Stable name is v2's `hubSocket()` byte for byte; over the data root when `FAUSTIAN_HOME` overrides it. `faustian_link::discover` owns the rule and the hub calls it.

### 2.3 Single instance and start on demand

**Rule:** whoever holds `faustiand.lock` is the hub. The socket is only a meeting point. This replaces v2's "probe the socket, then delete it" (`hub.js:1058-1064`), which can race when two starters arrive together.

```
ensure_running(opts):                                  # in faustian-hub-client, used by app, CLI, relay, tick
  1  try connect(socket) → hello → welcome            # fast path, < 5 ms
     ok and welcome.protocol >= 4  → return
     ok and welcome.protocol == 3  → v2 hub: see §2.6, return Err(V2HubRunning)
  2  if !opts.may_start → Err(NotRunning)              # CLI without --launch, phone
  3  spawn faustiand --detach (setsid on Unix; DETACHED_PROCESS|CREATE_NEW_PROCESS_GROUP|CREATE_NO_WINDOW on Windows)
  4  wait on hub.json.state == 'ready' (file watch, fallback poll 50 ms). 10 s is "late", not
     a failure: past it the wait goes on while the spawned process (or the hub hub.json names)
     is alive, up to 60 s; the process exiting with an error fails at once (StartFailed)
  5  connect → hello → welcome → return; else Err(StartTimeout{log_tail})

faustiand main:
  1  open R/run/faustiand.lock, try exclusive lock
       held by someone → read hub.json; if its pid is alive → exit 0 ("already running")
                         (the lock is released by the OS on any death, so "held" means alive)
  2  write hub.json {state:'starting'}
  3  remove a stale socket file (Unix; safe, because we hold the lock), listen
  4  start HTTP 127.0.0.1:0 (tunnel target); LAN and tunnels only when phone/peers are on (as today)
  5  load sessions/index.json → every chat comes back as `sleeping` (§2.5)
  6  hub.json {state:'ready'}; start jobs scheduler
```

**Idle policy** (replaces `IDLE_EXIT`):
- The hub stays up while any of these holds:
  - a UI client is joined;
  - a chat is **awake** (its agent runs) or has a turn or a queued message;
  - a job is running or due within 10 min;
  - phone access is on, or peers are accepted;
  - a terminal exists.
- Otherwise it exits after `hub.idleMinutes` (default 10).
- Sleeping chats do not keep the hub up: their state is in `sessions/`, and they come back on the next start.

**Login item (optional, off by default):** `faustian hub autostart on|off` writes a launchd agent, a systemd user unit or a Windows Run key. It is needed only when phones or other computers must reach this computer while no app is open (open question 2). The jobs alarm (`jobs/alarm.js`) stays as it is, pointed at `faustian hub tick`.

### 2.4 Upgrade in place

An update replaces the app bundle. The running faustiand keeps its old code (as v2's `built` check knew, `hub.js:52-57`). The new app sees `welcome.hub.build < own build` and starts an upgrade. It no longer replaces the hub blindly with `quit`.

```mermaid
sequenceDiagram
  participant App as new app / faustian hub upgrade
  participant Old as faustiand (old)
  participant Term as faustian-term
  participant New as faustiand (new)
  App->>Old: call hub.upgrade {when:"idle"|"now", maxWaitS:600}
  Old-->>App: result {state:"draining", running:[chat…]}
  Old->>Old: state=draining: refuse agent.start/chat.send (code DRAINING, retryAfterMs), keep answering cards
  Old-->>App: event hub.draining {waitingOn:[{chat, why:"turn"|"permission"|"job"}]}
  Note over Old: wait for every running turn and job to end (or "now", or the timeout → ask the user in the app)
  Old->>Old: sleep() every chat (kills agents), flush sessions/index.json + items.log
  Old->>Term: detach (keep PTYs, buffer output up to 8 MB per terminal)
  Old->>Old: release lock, hub.json state=stopping, exit 0
  App->>New: ensure_running (spawn new faustiand)
  New->>New: take lock, load sessions (all sleeping), listen
  New->>Term: connect term.sock, adopt terminals
  App->>New: hello (resume tokens) → chats come back; the next message wakes each one (session/resume)
```

Rules:
- **Messages are never lost.** Anything sent while draining goes into the chat's persisted queue and is sent after the wake. A `chat.send` without a queue flag gets `DRAINING`, plus `retryAfterMs`.
- **Phones** see the WebSocket close with code 1012 ("service restart"). They redial with their usual backoff, and the new hub knows them (same `key.json`).
- **Peers:** `peers.js` already redials. `event{seq}` replay covers the gap.
- **Jobs:** a running job's runner is its own process (`jobs/runner.js`). The upgrade waits for it, or the runner re-joins the new hub (it already redials, `jobs/runner.js:120-131`).
- **At the Rust hub switch:** hand the agents' stdio pipes to the new process (`SCM_RIGHTS` over a Unix socket, `DuplicateHandle` on Windows), so even running turns survive. Not in v3.0.

### 2.5 Crash recovery

| What crashed | Detected by | Recovery |
|---|---|---|
| **faustiand** | Clients see the socket close. The lock is released by the OS. | <ul><li>The first client that needs the hub (app, CLI with `--launch`, a relay, the jobs tick) runs `ensure_running`.</li><li>The new hub loads `sessions/index.json`. Every chat that was awake comes back as `sleeping` with `recovered: true`. Its transcript comes from `items.log` (§3.7.5) and its queue from the index.</li><li>The agents died with the pipes (EOF). Their own stores (Claude, Codex) hold the truth, so the next message resumes them.</li><li>A turn that was running gets a `notice` item: "Faustian restarted during this turn; the answer may be cut short."</li></ul> |
| faustiand **crash loop** | `hub.json.crashes`: 3 starts within 5 min with no clean exit | **Safe mode:** no automatic wakes, no jobs, phone and peers off. The app shows "Faustian's background service crashed 3 times" with *Send report* and *Start normally*. `faustian hub status --json` reports `safeMode: true`. |
| an **agent** process | `ACPConnection` exit (`acp.js:73-79`) | As today: the chat becomes `failed` with `restartable`, and the queue is handed back (`session.js:977-984`). |
| **faustian-mcp serve** | child exit | Restart with backoff (0.2 s, 1 s, 5 s, then every 30 s). Tool calls in flight return an MCP error, "Faustian's tool server restarted; try again". The HTTP port and tokens stay the same: the port is written to `hub.json`, and tokens live in the hub. |
| **faustian-term** | socket close | The terminals are lost. Each terminal view shows "terminal ended (helper crashed)". Sign-in cards offer *Try again*. Restart on demand. |
| the **app** | the hub sees the client go | Nothing is lost, because chats live in the hub. When the app restarts, it re-subscribes with its resume tokens (§3.7.4). |

**Unhandled errors in the hub:**
- The hub does not die on an error in one handler. Every handler runs under `try/catch` (as `hub.js:1043`), and `process.on('uncaughtException')` logs and continues.
- But after 3 unhandled errors in 60 s, it exits for a clean restart, so a corrupt state does not linger.

### 2.6 Living beside a v2 hub

| Situation | What happens |
|---|---|
| **P1–P3: Preview beside v2** | <ul><li>Different root, socket and pipe name (`faustian-preview-hub-…`), and a different CLI name (`faustian-preview`). The two hubs never meet (00 C5).</li><li>Port 47321: the Preview hub uses **47322** by default, so both can serve phones. A phone pairs again with Preview (00 Q33).</li></ul> |
| **The v3 app meets a v2 hub** (only from P4, on `~/.faustian`) | <ul><li>Its `welcome` says `protocol: 3`. The app calls `hub.status` (it exists in v2).</li><li>If `windows` is empty → it sends `quit` (v2 obeys) and starts faustiand.</li><li>Otherwise it shows "Close Faustian 2 to finish the upgrade" (round 1 §6.2.3).</li></ul> |
| **A v2 window meets the v3 hub** | <ul><li>v3 answers `hello{role:'window'}` with `{t:'bye', code:'V3_OWNS', error:'This data is managed by Faustian 3'}` and closes.</li><li>The v2 guard release honours `owner.json` and does not start a hub (08 §3).</li><li>`quit`/`off` from protocol < 4 clients is ignored and logged.</li></ul> |
| **A v2 Link client** (old `faustian` CLI, an outside client's old `faustian-mcp`) | <ul><li>Served: the NDJSON hello `{t:'hello', role:'client'}`, `call`/`result`/`event` and the v2 op names are kept (§3.2).</li><li>`welcome` still carries `protocol` and `features` with all seven v2 names, so the old CLI's checks pass.</li></ul> |
| **A v2 computer as a peer** | WIRE 1 and handshake v2, unchanged. New ops are refused there as `unknown operation`, which v3 handles (round 1 §6.2.2). |
| **An old phone app** (`PHONE_API` 2, `PHONE_UI` 1) | Handshake v1 unchanged. Without the `page` feature in `auth`, it gets the legacy path (§3.7.6). |

---

## 3. The hub protocol (UI protocol 4)

### 3.1 Transports and framing

| Link | Transport | Encryption | Framing |
|---|---|---|---|
| app, CLI, relays, runners ↔ hub | `hub.sock` / named pipe. Owner-only (0600 / pipe ACL, `platform.js:49-52`) | none (same user only) | **framed** or **NDJSON** (below) |
| faustiand ↔ faustian-mcp, faustian-term | their own sockets | none | framed |
| phone ↔ hub | WS `/ws` on :47321 (LAN, tunnels) | handshake v1, ChaCha20-Poly1305 channel (`remote/crypto.js`) | sealed JSON `{c,d}` frames as today. New: WS binary frames for binary payloads when the phone says `bin` |
| computer ↔ computer | WS, handshake v2 | as today | sealed JSON `{c,d}` frames; WIRE 1 messages |

**How the hub tells the two local framings apart** (from the first bytes of a new connection):
- `{`: **NDJSON** (protocol ≤ 3 clients, and quick scripts like `socat`). One JSON object per line. The hub's reader uses a cursor and scans only new bytes (fixing `hub.js:1030`). The line limit is 16 MiB, after which the connection is closed with `bye{code:'TOO_LARGE'}`. No binary.
- `FHP\x04`: **framed**. Each frame is `u32 BE length | u8 kind | payload`, with `length` ≤ 16 MiB (`limits.maxFrame`):
  - `kind 0`: UTF-8 JSON message.
  - `kind 1`: binary. `u16 BE header length | JSON header | raw bytes`. Used for terminal output and input, device frames, and bodies above 64 KB.
  - `kind 2`: ping. `kind 3`: pong (8-byte timestamp).

### 3.2 The envelope

Every message is a JSON object with `t`. The names are today's Link names, so `link/client.js` and old CLIs work unchanged.

```rust
// crate faustian-proto  (generated from schema/hub/envelope.json; hand-written parts marked)
pub const PROTOCOL: u32 = 4;
pub const MIN_PROTOCOL: u32 = 3;          // NDJSON Link clients of v2

#[derive(Serialize, Deserialize, Debug, Clone)]
#[serde(tag = "t", rename_all = "camelCase")]
pub enum Msg {
    Hello(Hello),
    Welcome(Welcome),
    Call(Call),
    Result(CallResult),
    Event(Event),
    Cancel { id: u64 },                    // client gives up a call; hub stops work if it can
    Ack(Ack),                              // credits for a subscription (§3.8)
    Bye(Bye),                              // either side closes, with a reason
    Chunk(Chunk),                          // a large result in parts (§3.8.4)
}

pub struct Hello {
    pub role: Role,                        // "ui" | "client" | "cli" | "runner" | "mcp" | "window" (v2, refused)
    pub protocol: Option<u32>,             // absent = 3 (v2 Link client)
    pub client: ClientInfo,                // { name, version, build }
    pub features: Vec<String>,             // what the client understands (§3.3)
    pub token: Option<String>,             // chat token or outside-client token (as today)
    pub chat: Option<String>,              // FAUSTIAN_CHAT (as today)
    pub resume: Option<String>,            // opaque token from an earlier Welcome (§3.7.4)
}
pub enum Role { Ui, Client, Cli, Runner, Mcp, Window }

pub struct Welcome {
    pub protocol: u32,                     // 4
    pub features: Vec<String>,             // v2's seven names + v4 names (§3.3)
    pub client: String,                    // connection id (as today)
    pub window: Option<String>,            // only for v2 compatibility; None in v4
    pub built: f64,                        // build time (ms), as today
    pub hub: HubInfo,                      // { version, build, pid, started, safeMode, root }
    pub grants: Vec<Grant>,                // what this caller may do
    pub limits: Limits,                    // { maxFrame, maxInflight, defaultWindow, maxSubs }
    pub schema: String,                    // sha256 of the generated op table, so a client knows it matches
    pub resume: String,                    // token for reconnects
}

pub struct Call { pub id: u64, pub op: String, pub args: serde_json::Value }

pub struct CallResult {
    pub id: u64,
    pub ok: bool,
    pub data: Option<serde_json::Value>,
    pub error: Option<String>,             // human text (v2 field, kept)
    pub code: Option<ErrorCode>,           // machine word (v2 field, widened)
    pub retry_after_ms: Option<u64>,
    pub detail: Option<serde_json::Value>, // structured extra, e.g. LimitInfo
}

pub struct Event {
    pub event: String,                     // "chat.delta", "chat.list", "ask", "term.exit", …
    pub sub: Option<String>,               // the subscription it belongs to
    pub seq: Option<u64>,                  // per-subscription sequence (for acks and resume)
    #[serde(flatten)] pub data: serde_json::Map<String, serde_json::Value>,
}

pub struct Ack { pub sub: String, pub seq: u64, pub window: Option<u32> }
pub struct Bye { pub code: ErrorCode, pub error: String }
pub struct Chunk { pub id: u64, pub n: u32, pub of: u32, pub data: String /* base64 in JSON; raw in binary frames */ }
```

**Error codes** (`ErrorCode`, serialised in SCREAMING_SNAKE). v2's `REFUSED` and `NOT_CONNECTED` keep their meaning. The "CLI exit" column follows the one exit-code table in **11 §4.4** (plan/12 §1); `schema/hub/envelope.json` carries each code's CLI word and exit, and `exit.rs` is generated from it.

| Code | Meaning | CLI exit |
|---|---|---|
| `BAD_ARGS` | arguments fail the op's schema | 2 |
| `UNKNOWN_OP` | no such op (v2's error text "unknown operation: x" is kept in `error`) | 1 |
| `NOT_FOUND` / `AMBIGUOUS` | chat, account, job, terminal or computer missing / name matches several | 4 |
| `REFUSED` / `NOT_CONNECTED` | no grant / token not known | 5 |
| `NEEDS_CONFIRM` | a dangerous act needs `confirm: true` (CLI `--yes`) | 5 |
| `PERMISSION_WAITING` | `--on-permission fail` hit a card | 6 |
| `SKIPPED` | nothing to do (job skipped) | 7 |
| `OFFLINE` | another computer is offline | 8 |
| `TIMEOUT` | waited too long | 124 |
| `RATE_LIMITED` | too many calls (with `retryAfterMs`) | 1 |
| `DRAINING` | hub upgrading (with `retryAfterMs`) | 3 |
| `LIMIT` | the account's usage limit or balance (with `detail: LimitInfo`) | 12 (new) |
| `AUTH` | the account must sign in again | 13 (new) |
| `TOO_LARGE` | frame or body over the limit | 1 |
| `INTERNAL` | a bug: logged with an id | 1 |

### 3.3 Versioning and feature flags

1. **`protocol`** is one integer. It is raised only when an existing message changes meaning. Adding ops, fields, events or item kinds does **not** raise it.
2. **Unknown fields are ignored** by every reader, and unknown events are dropped. An unknown op returns `UNKNOWN_OP` (as today, `hub.js:802`).
3. **Features** are strings. The client lists what it understands in `hello.features`, and the hub lists what it offers in `welcome.features`. A feature is used only when both sides list it.

   | Feature | Meaning |
   |---|---|
   | `mcp` `projects` `devices` `docker` `previews` `jobs` `machines` | v2's seven (kept so v2 clients' checks pass) |
   | `page` | chat subscriptions with paging, light items and deltas (§3.7) |
   | `text-delta` | streaming text as appends (§3.7.3) |
   | `bin` | binary frames (§3.1) |
   | `credits` | acks and windows (§3.8) |
   | `term` | `term.*` ops |
   | `acp-mcp` | the hub serves MCP-over-ACP |
   | `notify` | `ask` events carry OS-notification text and actions |
   | `limits` | `blocked` state, `limit` items, `LIMIT` errors |
   | `handover` | `chat.handover` |
   | `items-ui:2` | chat item schema version 2 (§3.6) |
4. **Op table:**
   - `hub.ops` returns the op list with each op's grant, args schema and data schema.
   - `welcome.schema` is the hash of that table. The app and CLI compare it with their build: a mismatch is fine (features rule), but the CLI says so under `faustian hub doctor`.
5. **Removing an op:** only after it has been marked `deprecated` for 2 minor releases. Never for an op that a phone or a v2 peer can send (`POSTABLE`, `PHONE_JOB_OPS`, WIRE 1 ops).
6. **Chat item schema:**
   - `items-ui:N` is the item schema version. It maps to the phone's `ui` field. `PHONE_UI` stays 1 for phones that lack `items-ui:2` (§3.6).
   - The hub down-converts new kinds for older readers, e.g. `limit` → `notice` with text.

### 3.4 Schema files and code generation

```
schema/
  hub/envelope.json        # Msg, Hello, Welcome, Call, CallResult, Event, Ack, Bye, Chunk, ErrorCode (JSON Schema 2020-12)
  hub/ops/*.json           # one file per area: chat.json, hub.json, term.json, mcp.json, accounts.json, jobs.json, …
                           #   each op: name, grant, agents?, agentsIf?, tool? (MCP name), cli? (command path), args, data, events, since
  hub/events.json          # chat.delta, chat.list, ask, askDone, term.output, term.exit, hub.draining, usage.changed, …
  chat-items.json          # item kinds, fields, light/full forms, ui version
  cli-output.v1.json       # successor of cli/schema.json; generated from the CLI's Rust output types (11 §4.3)
xtask/                     # `cargo xtask schema` →
  → crates/faustian-proto/src/gen.rs      (typify)
  → faustiand/src/gen/{ops.js, validate.js} (ajv standalone validators, no runtime ajv)
  → mobile/src/gen/protocol.ts            (json-schema-to-typescript)
  → islands/chat/gen/items.d.ts
  → docs/protocol.md                      (tables, for humans and agents)
```

- `link/ops.js` (634 lines) becomes `schema/hub/ops/*.json`. Its fields (`grant`, `tool`, `agents`, `agentsIf`, `agentGrant`, `cli`) are kept one to one, so the generated table matches the old one. A golden test diffs them during P1.
- **CI:** `cargo xtask schema --check` fails when the generated files differ from what is committed.

### 3.5 Op catalogue

Legend: **v2** = exists today with this name (kept). **new** = added in v3. Grant names follow `remote/agents.js:9-31`. New grants: `ui` (app only), `terminal`, `hub`.

**Hub and life cycle**

| Op | Args → Data | Grant | Notes |
|---|---|---|---|
| `whoami` (v2) | – → `{role, grants, chat?, …}` | read | |
| `hub.status` (v2, widened) | – → `{protocol, version, build, pid, started, state, safeMode, phone, phones, peers, chats:{awake, sleeping, running, permission}, jobs, terms, mcp:{state, port}, memory:{rss, heap}}` | read | |
| `hub.ops` (new) | – → `{schema, ops:[…]}` | read | |
| `hub.upgrade` (new) | `{when:'idle'\|'now', maxWaitS}` → `{state, waitingOn}` | hub | the CLI asks for confirmation for `now` |
| `hub.stop` (new) | `{when, reason}` → `{}` | hub | |
| `hub.logs` (new) | `{since?, follow?, level?}` → stream of `hub.log` events | hub | |
| `hub.metrics` (new) | – → per-client queue bytes, subs, credits; per-chat items and bytes | hub | |
| `hub.config.get` / `hub.config.set` (new) | `{key, value}` | hub | idle minutes, ports, autostart |

**Chats and sessions**

| Op | Args → Data | Grant | Notes |
|---|---|---|---|
| `chats.list` (v2) | `{window?, state?, machine?}` → `ChatSummary[]` | read | |
| `chats.subscribe` (new) | – → `{sub, list}` then `chat.list` events (debounced 150 ms, as `broadcastChats`) | read | |
| `chat.subscribe` (new) | `{chat, tail=50, form='light', since?:{epoch, seq}, window?}` → `ChatPage & {sub, epoch, seq}` then `chat.delta` events | read | §3.7 |
| `chat.unsubscribe` (new) | `{sub}` | read | |
| `chat.page` (new) | `{chat, before?:n, after?:n, around?:n, limit≤200, form}` → `ChatPage` | read | |
| `chat.body` (new) | `{chat, n, part:'output'\|'diff:<i>'\|'input'\|'text', range?:{from, to}}` → `{text, total, truncated}` or binary | read | |
| `chat.find` (new) | `{chat, text, kinds?, limit≤100}` → `{hits:[{n, kind, snippet}]}` | read | |
| `chat.read` (v2) | `{chat, before, limit≤100, maxChars}` → compact page | read | kept for MCP and v2 CLIs. Served from the store, no window round-trip |
| `chat.follow` / `chat.unfollow` (v2) | as today | read | implemented on top of `chat.subscribe`. Events keep the v2 shape `chat.update` |
| `chat.send` (v2, widened) | `{chat, text, attach?, queue?, wait?, timeoutSeconds?, onPermission?, label?}` → `{queued, messageId, reply?}` | message | |
| `chat.stop` (v2) | `{chat}` | message | `cancel()`; the forced end after 5 s is kept |
| `chat.queue.list` / `chat.queue.remove` / `chat.queue.steer` (new) | `{chat, index}` | message | v2 `unqueue` and `steerQueued` posts |
| `permission.answer` (v2) | `{chat, card?, option?, answer:'allow'\|'reject', always?}` → `{decision, decidedBy}` | permissions | agents never (`agents:false`) |
| `chat.option` (v2) | `{chat, category, value}` | control | |
| `chat.autoApprove` (v2) | `{chat, on, confirm}` | control | |
| `chat.sleep` / `chat.wake` / `chat.restart` (new) | `{chat}` → `{state}` | control | `restart` = v2's "Start again" |
| `chat.close` (new) | `{chat}` | control | |
| `chat.handover` (new) | `{chat, account, mode:'summary'\|'transcript', prompt?}` → `{newChat}` | start | §4.6 |
| `chat.rename` (new) | `{chat, nickname}` | control | |
| `chat.upload` (new) | `{chat, name, mime, data(bin)}` → `{insert}` | message | was the phone's `upload` |
| `agent.start` (v2) | `{account, folder, prompt?, continue?, wait?, nickname?, noTeam?}` → `{chat}` | start | |
| `agent.sessions` (new) | `{account, folder?, limit}` → earlier sessions (`session/list`, `session.js:153-168`) | read | |
| `reply.wait` (v2) | as today | message | |

**Accounts and usage**

| Op | Args → Data | Grant |
|---|---|---|
| `accounts.list` (v2) | – → `Account[]` with `usage` and `limit` | read |
| `accounts.signin` (new) | `{account}` → `{term}` (a terminal running the tool's login) | control |
| `usage.get` (new) | `{account?, refresh?}` → `UsageInfo[]` | read |
| `usage.history` (new) | `{days}` (the phone's `history`) | read |

**Terminals** (§6), all new:

| Op | Args → Data | Grant |
|---|---|---|
| `term.open` | `{cwd?, cmd?, args?, env?, account?, cols, rows, title?, purpose:'user'\|'signin'\|'docker'\|'agent', keepOpen?}` → `{term}` | terminal |
| `term.list` | – → `TermInfo[]` | terminal (read-only list: read) |
| `term.attach` | `{term, mode:'rw'\|'ro', since?:offset}` → `{sub, snapshot?, offset}`, then binary `term.output` events | terminal (`ro`: read) |
| `term.input` | `{term, data(bin\|string)}` | terminal |
| `term.resize` | `{term, cols, rows}` | terminal |
| `term.signal` | `{term, signal:'INT'\|'TERM'\|'KILL'\|'HUP'}` | terminal |
| `term.close` | `{term}` | terminal |
| `term.wait` | `{term, timeoutSeconds}` → `{exitCode}` | terminal |

**MCP** (§5), all new:

| Op | Args → Data | Grant |
|---|---|---|
| `mcp.status` | – → `{serve:{pid, port, uptime}, chats:[{chat, transport:'acp'\|'http'\|'stdio'}], clients}` | read |
| `mcp.clients.list` / `mcp.clients.add` / `mcp.clients.change` / `mcp.clients.remove` | v2's window-side `manage` (`remote/agents.js:439-480`) | hub |
| `mcp.servers.list` / `mcp.servers.set` | the servers each chat gets (`mcp.js`) | control |

**Kept as they are (v2 names, now served by the hub with no window):** `projects.*`, `project.*`, `item.*`, `items.*`, `plan.*`, `review.*`, `jobs.*`, `runs.*`, `device.*`, `docker.*` (moved from window to hub), `machines.*`, the browser ops (`link/browser.js`), and phone `pairStart` / `revoke` / `devices` / `config` as `phone.pair` / `phone.revoke` / `phone.list` / `phone.config` (new names; the window messages are gone).

### 3.6 Chat items (`schema/chat-items.json`, items-ui 2)

`items-ui 1` is what `session.js` produces today and phones draw (`mobile/src/chat/model.ts:57-87`). Version 2 adds three fields and one kind. It drops nothing.

```rust
pub struct Item {
    pub id: String,        // UUID, as today (phones key by it)
    pub n: u32,            // NEW: position in the chat, 0-based, never reused within an epoch
    pub rev: u32,          // NEW: bumped on every change of this item
    pub time: i64,
    #[serde(flatten)] pub body: ItemBody,
}
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ItemBody {
    User { text: String, label: Option<String> },
    Agent { text: String },
    Thought { text: String },
    Tool(ToolItem),
    Permission(PermissionItem),
    Plan { entries: Vec<PlanEntry> },
    Subagent(SubagentItem),          // tools: Vec<ToolItem> nested, as today
    Notice { text: String, key: Option<String> },
    Compaction { compaction_id: String, status: String, summary: String, error: String },
    Mcp { failed: Vec<McpFail>, auth: Vec<McpFail> },
    Signin { server: String, message: String, url: Option<String>, state: String },
    Limit(LimitItem),                // NEW (ui 2); sent as Notice to ui-1 readers
}
pub struct ToolItem {
    pub tool_id: String, pub title: String, pub tool_kind: String, pub status: String,
    pub name: Option<String>, pub input: String, pub note: String,
    pub locations: Vec<Location>,
    // full form only:
    pub diffs: Option<Vec<Diff>>,    // {path, oldText, newText}
    pub output: Option<String>,
    // light form only (NEW):
    pub output_head: Option<String>, // first 2 KB / 8 lines
    pub output_bytes: Option<u32>,
    pub diff_stat: Option<Vec<DiffStat>>, // {path, added, removed}; link/transcript.js lineChanges
}
pub struct PermissionItem {
    pub title: String, pub detail: String, pub tool_kind: String,
    pub options: Vec<PermOption>,     // {id, name, kind, label, key}
    pub decision: Option<String>, pub decision_key: Option<String>, pub chosen_id: Option<String>,
    pub decided_by: Option<String>,   // NEW: "you", "phone Ayşe's iPhone", "terminal", "job rules", "auto"
    pub state: Option<String>,        // NEW: "open" | "decided" | "cancelled" | "expired"
}
pub struct LimitItem {
    pub account: String, pub limit_kind: LimitKind, // "window5h" | "weekly" | "balance" | "rate" | "auth"
    pub resets_at: Option<i64>, pub message: String,
    pub actions: Vec<String>,         // "wait", "handover", "topUp", "signIn"
}
```

**Forms:**
- **light** = all fields, except tool `diffs` and `output` (replaced by `outputHead`, `outputBytes` and `diffStat`). Text items (`user`, `agent`, `thought`) longer than 16 KB are cut to the last 16 KB, with `textBytes` set and `chat.body` used for the rest.
- **full** = today's item.

A light item is about 0.2–1 KB, whatever the tool printed.

### 3.7 Paging

#### 3.7.1 The hub's transcript store

```
Transcript (per chat, in faustiand)
  epoch: u32                  // bumped when the item list is replaced (resume failed → items reset, session.js:189)
  seq:   u64                  // bumped on every change
  items: Vec<LightItem>       // index = n; in memory
  rev:   Vec<u32>
  bodies: LRU<(n, part), Arc<str>> (max 32 MB across all chats) → miss → R/sessions/<chat>/bodies/<n>-<part>.txt
  ring:  VecDeque<(seq, DeltaOp)>  // last 2,000 ops or 4 MB, for resume
```

- `session.js` keeps its item logic: `append`, `touch` and `mergeTool` are unchanged. `touch(item)` now calls `transcript.changed(item)`. That function updates the light copy, moves large fields to the body store, and pushes delta ops to the subscribers.
- **Memory:**
  - An 1,800-item chat costs about 1–2 MB in light form, against 20+ MB today in the extension host.
  - Bodies are paged out. This keeps faustiand inside 00's B13/B14 budgets even with 13 long chats.

#### 3.7.2 Opening a chat

```mermaid
sequenceDiagram
  participant P as phone / app / CLI
  participant H as faustiand
  P->>H: call chat.subscribe {chat, tail:50, form:"light", since?}
  H-->>P: result {sub, epoch, seq, total:1787, first:1737, items:[50 light], meta, hasMore:true}
  Note over P: draw at once (about 9 KB compressed)
  H-->>P: event chat.delta {sub, seq:+1, ops:[text n=1786 at=5120 add="…"]}
  P->>H: ack {sub, seq}
  P->>H: call chat.page {chat, before:1737, limit:100}    (user scrolls up)
  H-->>P: result {items:[100 light], nextBefore:1637}
  P->>H: call chat.body {chat, n:1701, part:"diff:0"}     (user opens a diff)
  H-->>P: result {text, total}   (binary frame if > 64 KB)
```

```rust
pub struct ChatPage {
    pub chat: String, pub epoch: u32, pub seq: u64, pub total: u32,
    pub first: u32,                 // n of items[0]
    pub items: Vec<Item>,           // light or full
    pub next_before: Option<u32>,   // None = start reached
    pub meta: ChatMeta,             // today's snapshot().meta (session.js:1014-1035)
    pub open_cards: Vec<u32>,       // n of permission items still open, even outside the page
}
```

`open_cards` matters: a permission card above the visible page must still show, so the phone's banner and the app's "waiting" chip work without loading the whole chat.

#### 3.7.3 Deltas

```rust
pub struct ChatDelta { pub chat: String, pub epoch: u32, pub seq: u64, pub total: u32,
                       pub ops: Vec<DeltaOp>, pub meta: Option<ChatMeta> /* only when changed */ }
#[serde(tag = "op", rename_all = "camelCase")]
pub enum DeltaOp {
    Upsert { item: Item },                                      // new item, or replaced (rev > known)
    Text { n: u32, field: String, at: u32, add: String },       // append to user/agent/thought text or tool output
    Nested { n: u32, tool: ToolItem },                          // a subagent's tool changed
    Reset { reason: String },                                   // epoch changed: drop everything, call chat.subscribe again
}
```

- **No `order` array.** Order is `n`, and v2's 70 KB per update is gone.
- **Streaming text** is sent as `Text` appends. The hub tracks how much text each subscriber has seen. If `at` does not match, the client asks for `chat.page {around:n}`, which is idempotent.
- **Coalescing:**
  - Each subscriber has a timer: 50 ms for `ui`, 100 ms for `cli`, and 100–500 ms for phones, set by the measured round-trip (§3.8).
  - Within one tick, ops for the same `n` merge: Text appends join, and a later Upsert replaces earlier ones.
- **Scope:** a subscription receives ops for the items it has seen (`n ≥ first`) and every new item. Changes to items above the loaded page (rare: a permission decided long ago, a subagent finishing) are sent as `Upsert` only when the item is open, a card or a subagent. Otherwise the client sees them when it pages up.

#### 3.7.4 Resume after a reconnect

- The client keeps `(chat, epoch, seq)` per open chat.
- On reconnect it calls `chat.subscribe {since:{epoch, seq}}`:
  - **Same epoch, `seq` still in the ring:** the result has `items: []`, followed by replayed `chat.delta` events. On a LAN that costs nothing.
  - **Otherwise:** a fresh tail with `reset: true`.
- `hello.resume` (from `welcome.resume`) lets the hub re-create a dropped connection's subscriptions in one step. That is what a phone on a flaky tunnel needs.

#### 3.7.5 The journal (crash and upgrade)

- `items.log` gets one line per item **when the item settles**: when its turn ends, a tool call completes or fails, a card is decided, or at least every 2 s for an item still streaming.
- On load the hub reads the file backwards until it has the last revision of each `n`. A 2,000-item chat log of about 3 MB loads in well under 100 ms; this is checked in HUB-15.
- **Compaction:** when the chat closes or every 1,000 lines, rewrite the file with only the last revision of each item.
- **If the journal is missing or corrupt:** the hub falls back to the agent's `session/load` replay, which is what v2 does at every reopen.

#### 3.7.6 Older readers

| Reader | What it gets |
|---|---|
| New phone app (`auth.page: true`, task HUB-19) | `chat.subscribe` over the encrypted channel |
| v2 phone app / phone web page (no `page`) | <ul><li>Legacy `follow` → `update` messages, but built by the hub from its store: first a full update of the **last 60 items** (light form and down-converted to ui 1, with outputs cut to 8 KB and a "… open on the computer" note), then earlier items **in chunks of 200**, each sent after the previous one is flushed.</li><li>`zlib.deflate` (async) instead of `deflateSync`.</li><li>Later `update` messages carry the changed items and `order`, as ui 1 requires, but at most 5 per second.</li><li>This alone turns 20 s into a first frame after about 0.2 s on the hub.</li></ul> |
| v2 CLI / MCP (`chat.read`, `chat.follow`) | served from the store with `link/transcript.js`'s `compact` (no window round-trip) |
| The app's chat island (`media/chat.js`) | `chat.subscribe` through the island's `postMessage` shim. `chat.js` already draws "earlier items" on demand (`media/chat.js:214-260`); the change is to fetch them with `chat.page` instead of holding them all (task HUB-20) |

#### 3.7.7 Paging budgets (new rows for 09)

| # | Scenario | Target |
|---|---|---|
| H-B1 | Open a 1,800-item chat: first `chat.subscribe` result size (compressed) | ≤ 64 KB (measured synthetic: 9 KB) |
| H-B2 | Same, hub CPU from call to result | ≤ 20 ms |
| H-B3 | Same, phone first frame over LAN / over a tunnel | ≤ 1.0 s / ≤ 2.0 s (today: 15–20 s) |
| H-B4 | Streaming answer, bytes per second sent to each subscriber | ≤ 2 × the text rate (today: whole item each round) |
| H-B5 | Hub event-loop block in any operation | ≤ 20 ms (today: whole-chat `deflateSync` up to 11.8 s under load) |

### 3.8 Back-pressure

#### 3.8.1 Rules

1. **No unbounded queue anywhere.** Every connection has an outbound byte cap:

   | Client | Cap |
   |---|---|
   | `ui` | 32 MB |
   | `cli` | 8 MB |
   | `mcp` | 4 MB |
   | phone | 4 MB |
   | peer | 8 MB |

   A client that stays over its cap for 30 s is closed with `bye{code:'TOO_SLOW'}` and can resume (§3.7.4).
2. **Subscriptions use credits** (feature `credits`):
   - Each subscription has a `window` in bytes (default 256 KB; phones 128 KB).
   - The hub stops sending `chat.delta` when unacked bytes exceed the window. The client sends `ack{sub, seq}` as it draws.
   - While it is stopped, the hub keeps **coalescing** into one pending delta per subscription. Transcript ops are idempotent upserts and appends, so nothing is lost, only merged.
   - When the client acks, it gets the merged catch-up.
3. **Lanes.** Each connection's writer serves 4 priority queues in order:
   1. control: `result` for small calls, `ask`, `askDone`, `bye`, ping;
   2. chat deltas, `chat.list`, `term.output`;
   3. bodies and pages;
   4. bulk: files, uploads, device frames.

   Big messages are **chunked** at 256 KB (`Chunk`), so a 5 MB diff never delays a permission card.
4. **Agents are never blocked.** The hub always reads ACP stdout at full speed (`acp.js` `consume`). Slowness is absorbed by coalescing in the store, never by pausing the pipe. If it paused, the agent's write would block and stall its turn.
5. **Terminals** (§6.4) are a byte stream and cannot be merged. A slow viewer gets the sidecar's **screen snapshot** and continues from there (`gap: true`). A `faustian term attach --raw` reader instead gets true back-pressure: the sidecar stops reading the PTY when that reader is 1 MB behind, so the program blocks like it would in a real terminal. This is only for `--raw`, and only when it is the sole rw attacher.
6. **Device frames:** latest-frame-wins with `simAck` / `devAck`, as today (`hub.js:743-751`).
7. **Request limits:**
   - In-flight calls per connection: 64 (`limits.maxInflight`); more is answered `RATE_LIMITED`.
   - v2's 30 calls / 10 s for phones and Link agents is kept (`hub.js:564-572, 807-811`).
   - `ui` and `cli` (the user) get 1,000/s as a runaway guard.
8. **CPU work is off the event loop.**
   - Compression uses async `zlib.deflate` (libuv's thread pool) or zstd later.
   - Parsing large lines uses the cursor reader.
   - `JSON.stringify` of a page is bounded by the page size. No op may build a whole chat.

#### 3.8.2 Phone link quality

- The hub measures each phone's round trip (ping/pong every 20 s, plus ack latency) and its throughput (bytes acked per second).
- From those it sets the coalescing tick (100–500 ms) and whether to send `outputHead` (2 KB) or a shorter head (512 B).
- Both values show in `hub.metrics`, and `faustian hub status --phones` lists them.

---

## 4. The agent session state machine

### 4.1 States

```mermaid
stateDiagram-v2
  [*] --> Starting: agent.start / restore
  Starting --> Idle: initialize + session/new|load|resume ok
  Starting --> Failed: spawn/initialize/open error
  Idle --> Running: send (queue empty) / self-turn
  Running --> Permission: session/request_permission (not auto-answered)
  Permission --> Running: all cards decided
  Running --> Cancelling: chat.stop
  Permission --> Cancelling: chat.stop (cards → cancelled)
  Cancelling --> Idle: prompt returns / 5 s forced end
  Running --> Idle: prompt returns (end_turn, max_tokens, refusal…)
  Running --> Blocked: limit/balance/rate error
  Starting --> Blocked: limit error at open
  Blocked --> Idle: resetsAt passed + probe ok / user "try now"
  Blocked --> Closed: handover done (old chat closed if user chose)
  Idle --> Sleeping: sleep policy (idle N min) / upgrade / chat.sleep
  Sleeping --> Waking: send / option / chat.wake
  Waking --> Idle: resume|load ok (queue flushes)
  Waking --> Failed: resume failed
  Running --> Failed: agent exited
  Failed --> Waking: chat.restart (resume|load)
  Idle --> Closed: chat.close
  Failed --> Closed: chat.close
```

```rust
pub enum SessionState {
    Starting { phase: StartPhase },                 // Spawn | Initialize | Open(OpenKind) where OpenKind = New|Load|Resume
    Idle,
    Running { turn: u32, since: i64, self_turn: bool },
    Permission { turn: u32, cards: Vec<u32> },     // n of open cards
    Cancelling { turn: u32, deadline: i64 },
    Blocked { limit: LimitInfo },
    Sleeping { since: i64, recovered: bool },
    Waking { since: i64 },
    Failed { reason: FailReason, restartable: bool },
    Closed,
}
pub enum FailReason { Spawn(String), Initialize(String), Open(String), Exited { code: Option<i32>, stderr_tail: String }, Auth, ResumeFailed }
pub struct LimitInfo {
    pub account: String, pub kind: LimitKind, pub resets_at: Option<i64>,
    pub source: LimitSource,                       // StopReason | RpcError | UsageReader | Notice
    pub message: String, pub percent: Option<f32>,
}
```

**On the wire to ui-1 readers** (the v2 `state` string plus flags, so phones and v2 CLIs keep working):

| v3 state | v2 `state` | flags |
|---|---|---|
| Starting, Waking | `starting` | `waking` for Waking |
| Idle | `idle` | |
| Sleeping | `idle` | `sleeping: true` |
| Blocked | `idle` | `limit: {kind, resetsAt}` |
| Running, Cancelling | `running` | `cancelling` for Cancelling |
| Permission | `permission` | |
| Failed | `failed` | `restartable` |
| Closed | `ended` | |

### 4.2 Events and who may cause them

| Event | Source | Allowed in | Effect |
|---|---|---|---|
| `send(text, opts)` | `chat.send` (UI, CLI, phone `post send`, agent message, MCP) | any but Closed/Failed | <ul><li>Idle → prompt.</li><li>Running/Permission + `canSteer` + user's own → steer.</li><li>Otherwise → queue.</li><li>Sleeping → queue + wake.</li><li>Blocked → queue (held).</li><li>Failed → `unsent` handed back (`session.js:243-266`).</li></ul> |
| `steer(index)` | `chat.queue.steer` | Running, Permission | `_session/steering` |
| `unqueue(index)` | `chat.queue.remove` | any | |
| `cancel` | `chat.stop` | Running, Permission | `session/cancel`; open cards → `cancelled`; 5 s forced end (`session.js:384-406`) |
| `decide(card, option)` | `permission.answer` | Permission | first answer wins (§4.3) |
| `option(cat, value)` | `chat.option` | Idle, Running (as the agent allows), Sleeping (wakes first) | `session/set_config_option` |
| `autoApprove(on)` | `chat.autoApprove` | any | answers open cards with `allow_once` (`session.js:655-666`) |
| `sleep` | policy, `chat.sleep`, upgrade | Idle, Blocked | stop process |
| `wake` | send, option, `chat.wake` | Sleeping | resume, else muted load |
| `restart` | `chat.restart` | Failed (restartable) | as wake |
| `handover(account, mode)` | `chat.handover` | Idle, Blocked, Failed | §4.6 |
| `close` | `chat.close` | any | kill tree; journal compacted; `chat.gone` to subscribers |
| agent `exit` | process | any awake | → Failed (queue handed back) |
| limit detected | §4.5 | Starting, Running | → Blocked |

### 4.3 Permission cards

- **Cards are data.** The `Permission` item is created in the transcript (`session.js:779-822`), and the hub emits one event to every client with the `notify` feature or a subscription:

  ```json
  {"t":"event","event":"ask","kind":"permission","chat":"<key>","n":1742,"id":"<itemId>",
   "title":"Bash","detail":"npm test","toolKind":"execute",
   "options":[{"id":"a1","kind":"allow_once","label":"Allow once"},{"id":"r1","kind":"reject_once","label":"Reject"}],
   "notify":{"title":"Deli Recep wants to run a command","body":"npm test","actions":["a1","r1"]}}
  ```

- **First answer wins.**
  - `permission.answer` on a card that is already decided returns `{ok:false, code:'NOT_FOUND', error:'already answered: Allow once (by phone)'}`. This is today's runner wording (`jobs/runner.js:155`), applied everywhere.
  - Every client gets `askDone {id, decision, decidedBy}`.
  - The OS notification is withdrawn by the app.
- **Who may answer:**
  - the app (`ui`), the CLI (`terminal`), outside MCP clients with `permissions`, phones, and peers with `steer`;
  - peers and job cards only with `allow_once` / `reject_once` (`remote/client.js:302-313`, `jobs/runner.js:157`);
  - agents never (`ops.js` `agents:false`, `mcp-server/server.js:117`).
- **Automatic answers come before a card waits** (unchanged order): automatic approval → job policy → wait (`session.js:791-818`). `decidedBy` records `auto`, `job rules`, or who answered.
- **Cancellation:** `chat.stop`, an agent exit or a hub upgrade marks open cards `state: 'cancelled'` and answers ACP with `{outcome:'cancelled'}`.
- **No timeout for chat cards.** The agent waits, as today. Jobs have their policy and run timeout.
- **Other "Allow?" questions** (agent reach, the `more` caps, device erase: `mcp-server/window.js:128-160`, `hub.js:151-157`) become `ask` events of `kind: 'question'`, answered with `ask.answer {id, allow}`. They move from the window into the hub, because there is no window any more. Phones get them as today's `ask`/`askDone` (`hub.js:77-85`).

### 4.4 Queue

- **Shape:** `{id, text, label?, from:{kind, name}, attach?, onDone? (in-memory only), remote?}`, persisted in `sessions/index.json` without `onDone`.
- **After a hub restart:**
  - Items that had an `onDone` waiter (an agent waiting with `send_message wait:true`, or `reply.wait`) are delivered. The waiter gets `{state:'restarted'}` through the reply store (`remote/agents.js:235`), and the sender's agent sees "Faustian restarted; the message was delivered, its reply will come as a new message".
- **Never dropped in silence:** this keeps v2's `unsent` rule (`session.js:316-337`). A queue that cannot be sent (wake failed, chat closed) is handed back: the user's own messages go to the composer through the `ui` event `chat.unsent`, and other people's stay as notices.

### 4.5 Limit, balance and auth errors

Sources, in order of trust:

| Source | Example | Maps to |
|---|---|---|
| ACP `session/prompt` JSON-RPC error or `stopReason` with a recognisable message | "usage limit reached", "rate limit", 429, "insufficient balance", "out of credits", "credit balance is too low" (the regex in `shell/areas/isler.js:249` moves into the hub as `limits.js`, with per-tool patterns and fixtures) | `LimitInfo{source: RpcError}` |
| ACP `notice` update | the agent's own warning | `source: Notice` |
| Usage readers (`usage.js`) | Claude OAuth usage: `percent ≥ 100` with `resets_at`; Codex `rate_limits`; DeepSeek `balance_infos` empty or 0 | `source: UsageReader`, gives `resetsAt` |
| `authenticate` needed / 401 | the account was signed out | `kind: auth` → sign-in card (`accounts.signin`) |

Behaviour:
1. The session goes to **Blocked**. A `limit` item is appended (a notice for ui-1 readers), and an `ask` event `kind: 'limit'` gives the actions: *Wait until 14:05*, *Continue with another account* (handover, §4.6), *Top up* (DeepSeek URL), *Sign in*.
2. **The queue is held, not dropped.** With `chats.autoRetryAfterLimit` (default on), the hub probes at `resetsAt + 30 s` (usage reader first, then the next queued message) and goes back to Idle. Without a `resetsAt`, the probes back off: 5, 15, 30, then 60 min.
3. **Jobs:** the run outcome is `limited` (new) with `resetsAt`. The job's retry policy decides; the default is one retry after the reset.
4. **`agent.start` on a blocked account** returns `code: LIMIT` with `detail: LimitInfo`. The new-agent dialog and `faustian start` show the reset time and the accounts in the same group that have room (`accounts.list` `usage`).
5. **Never guess silently:** the raw error text is kept in `LimitInfo.message` and shown under "details".

### 4.6 Account switch (handover)

- **`chat.handover {chat, account, mode}`** moves v2's flow (`extension.js:1894-1923`) into the hub. It is one op for UI, CLI, phone (the `handover.ts` targets, `mobile/src/chat/handover.ts:21-24`) and MCP (not for agents in v3.0).
  - `mode: 'summary'`: the hub sends the current agent the handover request as a labelled message and waits for the reply. Then it starts the new chat with `handoverPrompt(tool, reply)`.
  - `mode: 'transcript'`: built from the store with `compact` (no agent call). This is the only mode when the chat is Blocked or Failed: a blocked agent cannot write a summary.
  - The old chat gets a notice "Continued in X". It stays open (`closeOld: false` by default).
- **The same tool with another account (for example two Claude accounts) is still a handover**, not a resume:
  - The session's history lives in the first account's config folder (`CLAUDE_CONFIG_DIR`).
  - Copying an agent's session file between accounts is possible for Claude (`projects/<cwd>/<id>.jsonl`), but it is undocumented. It is left as open question 5.

### 4.7 Resume and restore

| Situation | Order of tries |
|---|---|
| Wake a sleeping chat | `session/resume` → muted `session/load` → Failed (`session.js:428-495`) |
| Open an earlier session from the list (`agent.start {continue}`) | `session/load` with replay shown → `session/new` with a notice (`session.js:180-212`) |
| Hub restart / crash | all chats Sleeping (`recovered`), transcript from the journal, then the wake rule above |
| Agent cannot resume or load | the chat stays readable (store) and is marked `restartable: false`. *Continue with this account* = handover with `mode: transcript` to the same account |

### 4.8 Module layout

**v3.0 (Node hub):** `remote/hub.js` (one file) is split, and the session code moves out of the windows.

```
faustiand/src/
  main.js                 lifecycle: lock, hub.json, idle, upgrade, crash journal      ← hub.js:1014-1087
  wire/{reader.js, framed.js, ndjson.js, conn.js, lanes.js, credits.js}                ← hub.js:1024-1056 (rewritten)
  ops/{index.js, gen/*}   dispatch + generated validators                              ← link/ops.js, hub.js:798-895
  sessions/
    session.js            AgentSession (state machine §4.1)                            ← session.js
    acp.js                ACPConnection (cursor reader)                                ← acp.js
    agents.js             TOOLS, env per account                                       ← core/agents.js
    transcript.js         store, light/full, deltas, ring                              ← new (+ link/transcript.js)
    journal.js            sessions/index.json, items.log, bodies                       ← new
    limits.js             LimitInfo detection                                          ← shell/areas/isler.js:249, usage.js
    handover.js                                                                        ← extension.js:1894-1923
    asks.js               cards, questions, first-wins, notify                         ← hub.js:77-85, mcp-server/window.js:128+
    sleep.js              sleep policy                                                 ← sleep.js
  mcp/{supervisor.js, acp-relay.js, tokens.js, servers.js}                             ← mcp-server/window.js, mcp.js, remote/agents.js
  term/supervisor.js                                                                   ← new
  phone/{index.js, legacy.js}  peers/  jobs/  docker/  devices/  usage/                ← remote/*, jobs/*, docker/*, devices/*, usage.js
```

**Rust crates** (built in P1; the port targets in P5 use the same types):

```
crates/
  faustian-proto        envelope, ops (generated), chat items, deltas, codecs (NDJSON + framed), errors
  faustian-hub-client   connect, ensure_running, call, subscribe, resume, term attach
  faustian-mcp          bin: serve | stdio
  faustian-pty          lib: portable-pty + alacritty_terminal wrapper
  faustian-term         bin: the PTY sidecar
  faustian-cli          bin: faustian (and faustian-preview)
  xtask                 schema codegen and checks
```

```rust
// faustian-hub-client
pub struct ConnectOpts { pub root: PathBuf, pub role: Role, pub name: String, pub token: Option<String>,
                         pub chat: Option<String>, pub may_start: bool, pub start_timeout: Duration }
pub struct HubClient { /* framed conn, pending calls, subs */ }
impl HubClient {
    pub async fn connect(opts: ConnectOpts) -> Result<HubClient, ConnectError>;   // runs ensure_running if may_start
    pub fn welcome(&self) -> &Welcome;
    pub async fn call<O: Op>(&self, args: O::Args) -> Result<O::Data, CallError>;
    pub async fn call_raw(&self, op: &str, args: Value) -> Result<Value, CallError>; // `faustian call`
    pub async fn subscribe_chat(&self, chat: &str, opts: SubscribeOpts) -> Result<ChatStream, CallError>;
    pub async fn term_attach(&self, term: &str, mode: TermMode) -> Result<TermStream, CallError>;
    pub fn events(&self) -> broadcast::Receiver<Event>;
}
pub trait Op { const NAME: &'static str; const GRANT: Grant; type Args: Serialize; type Data: DeserializeOwned; }
pub enum ConnectError { NotRunning, V2HubRunning { windows: u32 }, StartTimeout { log_tail: String }, Refused(String), Io(io::Error) }
pub enum CallError { Hub { code: ErrorCode, message: String, retry_after: Option<Duration>, detail: Option<Value> }, Disconnected, Timeout }
impl ChatStream { pub async fn next(&mut self) -> Option<ChatEvent>; pub async fn page_before(&self, n: u32, limit: u32) -> Result<ChatPage, CallError>;
                  pub async fn body(&self, n: u32, part: &str) -> Result<String, CallError>; }
pub enum ChatEvent { Delta(ChatDelta), Reset, Gone }
```

---

## 5. One shared MCP helper in Rust (`faustian-mcp`)

### 5.1 Today and the target

- **Today:** one Node process per chat (`mcp-server/window.js:93-101`), started through Electron's helper.
  - Round 1 measured about 50 MB RSS each.
  - Today on this machine, `footprint` shows **14–15 MB `phys_footprint` each for 22 processes (≈ 320 MB)**. `ps` RSS is about 1 MB because macOS has compressed them.
  - Each one costs a Node start of about 0.3 s when its chat opens.
- **Target:** **one** `faustian-mcp serve` (Rust, single process, a few MB). Chats reach it in the cheapest way their agent supports:

| Agent advertises (`initialize.agentCapabilities.mcpCapabilities`) | How the `faustian` server is given in `session/new|load|resume.mcpServers` | Extra processes per chat |
|---|---|---|
| `acp: true` (installed `claude-agent-acp` 0.116.0) | `{type:'acp', name:'faustian', id:'faustian'}`. The agent sends `mcp/message` on the ACP connection → faustiand forwards the raw MCP payload to `serve` over `mcp.sock`, tagged with the chat | **0** |
| `http: true` | `{type:'http', name:'faustian', url:'http://127.0.0.1:<mcpPort>/mcp', headers:[{name:'Authorization', value:'Bearer <chat token>'}]}` (Streamable HTTP, [MCP 2025-11-25 transports](https://modelcontextprotocol.io/specification/2025-11-25/basic/transports)) | **0** |
| neither (stdio is required of every agent, [ACP session setup](https://agentclientprotocol.com/protocol/session-setup)) | `{name:'faustian', command:'<bin>/faustian-mcp', args:['stdio'], env:[FAUSTIAN_CHAT_TOKEN]}`. The relay copies lines between stdio and `mcp.sock`; it has no tool logic | 1 tiny relay (to measure in P0; expected a few MB, no runtime) |
| outside clients (Claude Desktop, Codex in a terminal, Cursor) | `~/.faustian/bin/faustian-mcp` (stable path, `mcp-server/clients.js:58`) → `faustian-mcp stdio` with `FAUSTIAN_MCP_TOKEN` | 1 relay per outside client |

Choice rule:
- Prefer `acp`, then `http`, then `stdio`.
- Overrides: the setting `mcp.transport` (`auto|acp|http|stdio`) and a per-tool deny list for adapters with bugs.
- The MCP-over-ACP RFD is a **draft** (it targets MCP 2026-07-28 and has no connect handshake, [RFD](https://agentclientprotocol.com/rfds/mcp-over-acp)). It is therefore behind the feature `acp-mcp` and falls back to `http` on any error at session setup (the adapter reports failed servers, `mcp-servers.js:70-79`).

### 5.2 How it works

```mermaid
sequenceDiagram
  participant A as agent (adapter)
  participant H as faustiand
  participant S as faustian-mcp serve
  Note over H,S: S started once; H gives it the op table (hub.ops) and connects as role "mcp"
  A->>H: (acp) mcp/message {sessionId, toolCallId, message:{tools/call…}}
  H->>S: frame {chat:key, transport:"acp", message}
  A-->>S: (http) POST /mcp  Authorization: Bearer <chat token>
  A-->>S: (stdio relay) line over mcp.sock with hello{token}
  S->>S: who = token → chat (asks H once, caches; H tells S on token drop)
  S->>H: call <op> args  (as the chat, over its one hub connection, multiplexed: "on behalf of" field set by H only for S)
  H-->>S: result
  S-->>A: MCP result (structuredContent for 2025-06-18+, image content for screenshots)
```

- **One implementation** of MCP tool semantics, today's `server.js` behaviour ported line for line:
  - the version list `2025-11-25 … 2024-11-05` (`server.js:16-17`);
  - `tools/list` filtered by grants and `agentsIf` (`server.js:96-104`);
  - image content (`server.js:108-113`);
  - error texts (`server.js:26-31`);
  - the long timeouts for `wait` (`server.js:122-124`).
  - New: the MCP 2026-07-28 stateless form that the acp bridge uses.
- **Trust:**
  - `serve` connects to faustiand as `role: 'mcp'`. It is the only role that may send `call` with `as: <chat token>`. faustiand checks the token exactly as it checks a v2 Link client's token (`remote/agents.js:68-93`).
  - The HTTP port binds `127.0.0.1` only, with a random port written to `hub.json`. Each request needs a chat or client bearer token; a missing or unknown token gets 401.
  - `Origin` headers are refused (DNS-rebinding guard, as the MCP spec advises).
- **Tokens:** made by faustiand per chat at each agent start (`mcp-server/window.js:59-67` moves to the hub), held in memory only, and dropped at sleep and close.

```rust
// crates/faustian-mcp
pub enum Mode { Serve(ServeOpts), Stdio(StdioOpts) }
pub struct ServeOpts { pub root: PathBuf, pub http: bool, pub port: u16 /* 0 = random */ }
pub struct StdioOpts { pub root: PathBuf, pub token: String }          // from FAUSTIAN_CHAT_TOKEN | FAUSTIAN_MCP_TOKEN
pub async fn serve(opts: ServeOpts, hub: HubClient) -> anyhow::Result<()>;
pub async fn relay_stdio(opts: StdioOpts) -> anyhow::Result<()>;      // ensure_running(may_start=true) first, like today's relay
pub struct ToolTable { pub tools: Vec<ToolDef> }                     // built from hub.ops (no compiled-in table → never out of date)
impl ToolTable { pub fn from_ops(ops: &[OpDef], caller: &Caller, protocol: McpVersion) -> Self; }
```

**Edge cases:**
- **Hub not running when an outside client starts the relay:** the relay runs `ensure_running(may_start=true)`. If the app is not installed, the relay answers every tool with today's `NOT_RUNNING` text (`server.js:26`).
- **`serve` crashes:** §2.5. HTTP agents retry. The adapter reports the server as failed, and the hub re-sends it at the next resume.
- **Windows:**
  - `mcp.sock` is a named pipe.
  - The stdio relay is a `.exe` (no `.cmd` shell; `platform.spawnSpec` today).
  - MSIX: the relay is in the package and runs through the app execution alias (08 §4.2).

---

## 6. Terminals and PTYs (`faustian-term`)

### 6.1 What needs a PTY in v3

1. The user's terminal panel (VS Code gave it before).
2. Sign-ins: `claude` login, `codex login`, `opencode auth login`, `agy acp --login` (`extension.js:1571-1592`) as a **sign-in card**.
3. `docker exec -it … sh` and `docker context use` (`docker/service.js:345`).
4. Later, with the owner's yes (open question 6): ACP `terminal/*` for agents (round 1 keeps `terminal: false` in v3.0).

Agents themselves do not need a PTY: ACP runs over pipes (`acp.js:1-2`).

### 6.2 Design

- **`faustian-term`** is one process holding every PTY. It is built on `faustian-pty`:
  - [`portable-pty`](https://docs.rs/portable-pty) for spawning (Unix PTY, Windows ConPTY on Windows 10 1809+);
  - [`alacritty_terminal`](https://docs.rs/alacritty_terminal) for a server-side grid **per terminal**, used only for snapshots and for search in scrollback.
- **The app draws** with its own `alacritty_terminal` instance, fed the same bytes (client-side emulation, low latency). A late attacher gets a snapshot.
  - *Changed (27 Dec 2026, plan/13 "terminal web adasında gömülü xterm.js ile çizilir"):* the app draws with xterm.js in a web island, not with `alacritty_terminal`. The hub's `alacritty_terminal` grid stays, and it alone answers the program's queries.
- **Ownership:** faustiand supervises `faustian-term` and is its only client. All `term.*` ops go app/CLI/phone → faustiand → sidecar. Grants are checked in one place.
- **Survives hub restarts:** the sidecar listens on `term.sock`. When faustiand goes away it keeps PTYs alive for up to `term.orphanMinutes` (default 30), buffering output in each terminal's ring. The next faustiand re-adopts them (§2.4).
- **Scrollback:**
  - a byte ring of 8 MB per terminal (setting);
  - plus the grid's 10,000 lines;
  - output offsets are `u64` byte counts since the terminal started.
- **Account environment:**
  - `term.open {account}` runs with the account's variables (`CLAUDE_CONFIG_DIR`, `CODEX_HOME`, …) from `core/agents.js` and the PATH shims for simulators (`devices/shims.js`).
  - Faustian's own variables (`FAUSTIAN_CHAT`, tokens) are never inherited into user terminals.
- **Kill:** `term.close` sends SIGHUP to the process group, then SIGKILL after 3 s. On Windows: closing the ConPTY, then a job object kill (as `platform.killTree`).

```rust
// crates/faustian-pty
pub struct Spawn { pub cmd: Option<String>, pub args: Vec<String>, pub cwd: PathBuf, pub env: Vec<(String,String)>,
                   pub size: Size, pub login_shell: bool }
pub struct Pty { /* master, child, reader thread */ }
impl Pty {
    pub fn spawn(s: Spawn) -> io::Result<Pty>;
    pub fn write(&self, bytes: &[u8]) -> io::Result<()>;
    pub fn resize(&self, size: Size) -> io::Result<()>;
    pub fn signal(&self, sig: Signal) -> io::Result<()>;
    pub fn output(&self) -> crossbeam::channel::Receiver<Bytes>;
    pub fn wait(&self) -> ExitStatus;
}
pub struct Screen { /* alacritty_terminal::Term */ }
impl Screen { pub fn feed(&mut self, b: &[u8]); pub fn snapshot(&self) -> ScreenSnapshot /* cells + cursor + modes, compact */; }

// sidecar wire (framed, kind 0/1 as §3.1): requests mirror term.* ops; output = binary frames
// header {"t":"out","term":"t3","at":<u64 offset>} + bytes ; {"t":"exit","term":"t3","code":0}
```

### 6.3 The sign-in card

```
app → accounts.signin {account} → faustiand → term.open {purpose:'signin', account, cmd:<tool login>, cols:80, rows:24}
  ← {term}; app shows a small terminal inside the account card (term.attach rw)
  on term.exit code 0 → faustiand re-runs the usage reader (usage.js) → accounts.changed event → card closes
  on exit ≠ 0 → card keeps the terminal with "Try again"
CLI: faustian account signin <account>   (attaches to the same terminal in the user's own tty; exit code = the tool's)
```

### 6.4 Viewers and back-pressure

| Viewer | Mode | When behind |
|---|---|---|
| app panel | rw | snapshot plus continue (`gap`), after 2 MB behind |
| CLI `faustian term attach` | rw, or ro with `--read-only` | same; with `--raw`, true back-pressure (§3.8.1 rule 5) |
| phone / peer (later, grant `terminal`, off by default) | ro first; rw only with an explicit per-device grant | snapshot every 250 ms instead of a byte stream when throughput is under 64 KB/s |

Several rw viewers share input; the last resize wins.

---

## 7. Multi-computer and phone relay notes

- **Peers stay WIRE 1** (`remote/peers.js`). A v3 hub sends v4 ops to a v3 peer as plain `call` frames, gated by its `ready.version`. To a v2 peer it sends only the WIRE 1 op set.
  - **Paging across computers:** `chat.subscribe` with a `machine` argument is routed like today's routable ops (`peers.route`, `hub.js:814-815`). The remote hub's deltas travel as `update` frames carrying v4 delta payloads inside `msg` (feature-gated, so a v2 peer never sees them).
  - Peers' own `event{seq}` and `resume{last}` (24 h / 500 events) already give reconnect without loss.
- **Grants:**
  - Peer grants (`link/machines.js`) get `terminal: false` by default. Still only once-options for cards from another computer (`remote/client.js:302-313`).
  - `chat.handover` from another computer needs the `start` grant on the side that owns the target account (accounts never leave their computer, `peers.js:7-9`).
- **Phones:**
  - Handshake v1 stays (00 Q37).
  - `ready.api` becomes **3** and `features` adds `page`, `limits`, `handover` and `bin`. The app starts reading `api` (round 1 §6.2.1).
  - `POSTABLE` (`hub.js:87`) stays as the phone's allowed set. New phone-callable ops are listed explicitly in the schema (`phone: true`).
- **Relay server (P3+, optional, open question 3):**
  - A dumb forwarder for when neither LAN nor a Cloudflare tunnel works: phone and hub both dial out to it, and it pairs the two WebSockets by a rendezvous id derived from the hub key.
  - Everything stays sealed end to end by today's channel; the relay sees only sizes and timing.
  - It is the same place for **push wake-ups**: content-free APNs/FCM pushes ("a card is waiting in chat X"; the phone fetches the text over the channel), as `docs/plans/mobile-app.md:399-417` planned (`pushRegister`).
  - Paging is what makes tunnels and relays usable for big chats: a 9 KB first page instead of 8 MB.
- **Bandwidth budget per phone:** at most 1 delta batch per tick, coalesced (§3.7.3), and bodies only on tap. Over a tunnel at a few hundred KB/s (`hub.js:384-386`), a busy chat costs under 10 KB/s.

---

## 8. The CLI covers all of it

The CLI is a Rust rewrite of `cli/faustian.js`, built on `faustian-hub-client` (named **`faustian-link`** in plan/12 §6). **11-cli-deep owns the command tree and the exit codes;** where this section differs, 11 wins (plan/12 §2): `hub …` is an alias of `daemon …`, `asks` / `answer` are `perm watch` / `perm answer`, `account signin` is an alias of `account login`, `ops` is `schema ops`, and the chat commands live under `chat …` with the v2 verbs as aliases. The rules carried over from v2:
- text to stdout and messages about the command to stderr (`cli/faustian.js:9-11`);
- `--json` prints one document, or NDJSON for streams, always with `"v"`;
- exit codes as in 11 §4.4 (the hub's codes map to them, §3.2);
- `--machine` on routable commands;
- `--launch` to start the hub (now `ensure_running`).

New in v3:
- `"v": 1` documents with `type` and `ok` for every command, new or old (11 §4.2: additive changes keep `v`; `cli/schema.json` v1 shapes stay);
- `faustian call` for any op;
- `faustian events` for any subscription;
- `--root` / `FAUSTIAN_HOME` for scratch homes (CI, tests, other users).

| Area | Commands (new in bold) | Op(s) |
|---|---|---|
| Hub life cycle | **`faustian hub start [--foreground] [--stay]`**, **`hub stop [--now]`**, **`hub restart`**, **`hub upgrade [--now] [--max-wait S]`**, `status` (v2) / **`hub status [--phones] [--clients]`**, **`hub logs [-f] [--level]`**, **`hub doctor`** (socket, lock, versions, schema hash, ports, sidecars, v2 hub present?), **`hub autostart on\|off`**, **`hub tick`** (jobs alarm) | `hub.*` |
| Chats | `chats`, `show <chat> [--last N]` + **`--before N --limit N --full`**, `follow <chat> [--until idle]` + **`--since EPOCH:SEQ`**, **`find <chat> <text>`**, **`body <chat> <n> [--part diff:0]`**, `send`, `stop`, **`queue <chat> [rm I\|steer I]`**, **`sleep\|wake\|restart\|close <chat>`**, **`rename <chat> <name>`**, **`handover <chat> --account A [--transcript]`** | `chat.*` |
| Cards | `permissions [<chat>]`, `allow`, `reject`, `decide`, **`asks [--follow]`** (every open card and question, live), **`answer <ask-id> allow\|deny`** | `permission.answer`, `ask.answer` |
| Agents and accounts | `start` (+ **`--nickname`, `--no-team`**), **`sessions --account A [--folder F]`** (resumable), `accounts` (+ **limit and reset columns**), **`account signin <A>`**, **`usage [--refresh] [--history D]`** | `agent.*`, `accounts.*`, `usage.*` |
| Options | `mode`, `model`, `effort`, `auto-approve` | `chat.option`, `chat.autoApprove` |
| Terminals | **`term ls`**, **`term open [--cwd D] [--account A] [-- cmd args…]`** (prints the id; `--attach` to join), **`term attach <t> [--read-only] [--raw]`**, **`term send <t> <text>\|-`**, **`term resize <t> C R`**, **`term kill <t> [--signal S]`**, **`term wait <t> [--timeout S]`** (exit code = the program's) | `term.*` |
| MCP | **`mcp status`**, **`mcp clients [add\|rm\|grants]`**, **`mcp servers [<chat>]`**, **`mcp stdio`** (the relay itself; what `~/.faustian/bin/faustian-mcp` runs) | `mcp.*` |
| Generic | **`call <op> [--args JSON\|-]`** (any op, raw JSON out), **`events <event…> [--chat C]`** (NDJSON stream), **`ops [--json]`** (the op table: what this hub supports) | any |
| Existing | `jobs`, `job`, `runs`, `run`, `machines`, `machine`, `projects`, `open`, `completion`, `help` | unchanged |

**Headless and CI:**
- `faustiand --foreground --root /tmp/x` runs a hub with no app. It logs to stderr, exits on SIGTERM after draining, and needs no window for anything. v2 needed windows for `accounts.list`, `projects.list` and `docker.*` (`hub.js:873-877, 888-892`); in v3 the hub answers them itself.
- **A CI recipe:**

  ```sh
  export FAUSTIAN_HOME=$(mktemp -d)
  faustian hub start --stay
  faustian start --account ci-claude --folder . --prompt "run the tests and fix failures" --wait --on-permission fail --json > out.json
  echo $?
  ```

  Exit 6 means a card waited; 12 means the account hit its limit (11 §4.4).
- **Agents inside Faustian** run `faustian` with `FAUSTIAN_CHAT` and `FAUSTIAN_CHAT_TOKEN` set, and get exactly their chat's grants (`link/client.js:20-25`). They never get `terminal`, `hub` or `control`.
- **Other computers:** `--machine <name>` on chats, start, show, follow, find, body, permissions and handover. `term` across computers comes later, behind the peer grant.

**Exit codes**: the one table in 11 §4.4. This topic adds **12 `limit`** (account limit or balance; JSON `error.detail.resetsAt`) and **13 `auth`** (sign in again). They were first written here as 9 and 10, which 11 had already given to `no-window` and `protocol` (plan/12 §1).

---

## 9. Edge cases and failure modes

| Case | Behaviour |
|---|---|
| A huge chat (5,000+ items, 60 MB of tool output) | Light items ≈ 5 MB in memory; bodies on disk. Open cost is the same as for a small chat (§3.7.7). `chat.find` scans the light text in memory and the bodies on disk with a 2 s budget, then returns a partial result with `partial: true`. |
| One tool output of 200 MB (a runaway `cat`) | The hub caps a stored body at 16 MB (head 8 MB + tail 8 MB, marked `truncatedMiddle`). The agent still has its own copy. |
| Slow disk (journal writes block) | Journal writes go through a single async writer with a 64 MB queue. If it fills: stop writing bodies (keep them in memory, flagged `unsaved`), log, and keep chats working. Never block ACP reading. |
| Disk full | As a slow disk. `hub.status` shows `journal: 'degraded'`, and the app shows a notice. |
| Offline (no network) | Local work continues. Phones and peers reconnect later with resume. The usage readers fail soft and keep the last known value. |
| The phone drops mid-open | The first page is small, so it either made it or the phone re-subscribes. Old phones: the chunked legacy path stops at the first failed send. |
| Two clients answer a card at the same moment | The hub serialises per session. The second gets `already answered … (by …)`. |
| The app closed while a card waits | The card stays open in the hub. Phones and the CLI can answer. The OS notification comes from the app only when it runs (the login item, open question 2, would let the hub post it alone). |
| Clock jumps (sleep, NTP) | Timers that matter (limit resets, the forced end of a cancel) use monotonic time plus wall-clock checks on wake. |
| Agent floods updates (thousands per second) | Coalescing per subscriber; the store is O(1) per update. The `ring` keeps ops by size, not count. |
| An adapter sends a non-JSON line | Ignored, as today (`acp.js:85`), and counted in `hub.metrics`. |
| `sessions/index.json` corrupt | Keep `.bak` of the last good copy (temp + rename + backup). If both are bad, start with no chats and log which agents' session ids were lost. Agents' own stores still list them (`agent.sessions`). |
| Lock held by a zombie hub (hung, not dead) | `ensure_running` connects and gets no welcome in 5 s → it reads `hub.json.pid`, shows "Faustian's service is not answering" and offers `faustian hub stop --kill` (SIGKILL, or TerminateProcess on Windows). Never automatic. |
| Windows: AV scanning slows the first spawn of the sidecars | The supervisor timeouts are 10 s, and the first spawn is warmed at hub start. |
| MSIX: sidecars started from a packaged app | Same package. Spawning `faustian-term` with breakaway decides whether user shells see the real environment (08 S9). P0 spike S6 covers it. |

---

## 10. Mapping from v2

| v2 file or feature | v3 home |
|---|---|
| `remote/hub.js` socket, windows, clients, idle | `faustiand/src/main.js`, `wire/*`, `ops/*`; window role removed (§2.6) |
| `remote/hub.js` phones (`onPhone`, `handshake`, `sendPhone`, previews, sims) | `faustiand/src/phone/*` (legacy path §3.7.6; async deflate) |
| `remote/client.js` (window side: start hub, `answer` kinds, pairing UI, status bar) | start: `faustian-hub-client::ensure_running`; `answer` kinds → hub ops (sessions now in the hub); pairing and status UI → app (topic 03) using `phone.*` ops |
| `remote/agents.js` (tokens, grants, reach, replies) | `faustiand/src/mcp/tokens.js` + `ops/grants.js` (unchanged rules) |
| `remote/peers.js`, `handshake.js`, `crypto.js`, `ws.js`, `mdns.js`, `methods/*`, `qr.js` | `faustiand/src/peers/*`, unchanged (Rust port runs in parallel, proven by the oracle; one switch) |
| `remote/projects.js`, `files.js`, `phonefiles.js`, `phonehistory.js` | `faustiand/src/{projects, phone}/*`; file reads no longer ask a window |
| `remote/machines-window.js` | app UI (03) over `machines.*` ops |
| `session.js` | `faustiand/src/sessions/session.js` + `transcript.js` + `journal.js` + `limits.js` |
| `acp.js` | `faustiand/src/sessions/acp.js` (cursor reader) |
| `core/agents.js` | `faustiand/src/sessions/agents.js` (adapters on the bundled Node) |
| `sleep.js` | `faustiand/src/sessions/sleep.js` |
| `mcp.js` (servers per chat) | `faustiand/src/mcp/servers.js` (+ `faustian` server by transport, §5.1) |
| `mcp-server/server.js` | `crates/faustian-mcp` (`serve`) |
| `mcp-server/window.js` (tokens, questions, caps, `answer` kinds) | `faustiand/src/mcp/*` + `sessions/asks.js` |
| `mcp-server/clients.js` (outside clients' wrapper) | `faustian mcp clients` + wrapper → `faustian-mcp stdio` |
| `link/ops.js` | `schema/hub/ops/*.json` → generated |
| `link/client.js` | `crates/faustian-hub-client` (Rust); the JS copy stays for v2 tests |
| `link/transcript.js` (`compact`, `transcript`) | `faustiand/src/sessions/transcript.js` (compact form for `chat.read` and MCP) |
| `link/render.js`, `link/modes.js`, `link/machines.js` | `crates/faustian-cli` (render), `faustian-proto` (modes), `faustiand/src/peers` (machines) |
| `cli/faustian.js`, `cli/machines.js`, `cli/schema.json`, `cli/install.js` | `crates/faustian-cli`; `schema/cli-output.v1.json`; installer (08) |
| `jobs/runner.js` (runner role) | kept as `role:'runner'` in v3.0; later a session inside the hub with `job` flag |
| `extension.js` handover, sign-in terminals, `createTerminal` calls | `sessions/handover.js`; `accounts.signin` + `faustian-term` |
| `dockerui.js` container shell | `term.open {purpose:'docker'}` |
| `shell/areas/isler.js:249` limit regex | `faustiand/src/sessions/limits.js` |
| `usage.js` | `faustiand/src/usage/*` (+ limit hints) |
| `media/chat.js` earlier-items drawing | island uses `chat.page` / `chat.body` |
| `mobile/src/chat/model.ts` | consumes `chat.subscribe` + deltas (HUB-19); keeps ui-1 path for old hubs |

---

## 11. Tests

Each item says what it proves; the task ids are in "New project tasks".
- **Protocol:**
  - `faustian-proto` round-trip and fuzz targets for both codecs.
  - A golden test that the generated op table equals `link/ops.js` (P1).
  - The v2 `link-hub` / `mcp-server` / `cli` tests run against faustiand unchanged (10 §3).
- **Paging:**
  - An 1,800-item scenario (stub agent, `STUB_AGENT_SCENARIOS`) asserts: first result ≤ 64 KB compressed; no op builds more than one page; text deltas reproduce the final text exactly (a property test against the full snapshot); resume from any `seq` in the ring equals a fresh subscribe.
- **Back-pressure:**
  - a client that never reads → hub RSS stays bounded and the client is closed after 30 s;
  - a phone at 50 KB/s → deltas merge and a card still arrives within 1 s;
  - `yes` in a terminal with a slow viewer → snapshot plus gap.
- **State machine:** a table test per transition in §4.2 with the stub agent (`PERMIT`, `HANG`, `CRASH`, `USAGE`, plus a new `LIMIT` script line).
- **Life cycle:**
  - two `ensure_running` at once → one hub;
  - `kill -9` faustiand mid-turn → the chat comes back sleeping with its transcript and queue;
  - crash loop → safe mode;
  - upgrade with a running turn and a terminal → the turn finishes, the terminal survives, the queue is delivered.
- **MCP:** the v2 `mcp-agents.test.js` flows against `serve` over all three transports; the RSS of `serve` with 20 chats; the stdio relay RSS.
- **Benchmarks:** `/tmp/v3-bench/05-deep/reader.js` becomes bench scenario `phone-open-1800` (09's harness), run against v2 and v3.

---

## 12. Open questions for the owner

1. **Upgrade with running turns:** wait until they end, with "Upgrade now" as the user's choice (recommended), or always upgrade at once (turns cut short)?
2. **Login item:** should faustiand start at login so phones, other computers and card notifications work with the app closed? Recommended: an opt-in switch in Phone settings, off by default.
3. **Relay server for phones** (§7): wanted for 3.0, or keep LAN + Cloudflare only? It needs a small hosted service. Recommended: after 3.0.
4. **MCP-over-ACP** is a draft RFD. Is it acceptable to use it when an adapter offers it, with HTTP as the fallback? Recommended: yes, behind the `acp-mcp` feature.
5. **Account switch inside the same tool:** copy the agent's session file between accounts so the chat continues with full context (undocumented and fragile), or keep the handover (summary or transcript)? Recommended: handover only.
6. **Terminals on the phone and other computers:** read-only view in 3.0, input later? Recommended: read-only by grant in P3, input after 3.0.
7. **Auto-retry after a limit reset** on by default? Recommended: yes for chats with a queued message, a notice when it fires.
8. **Journal on disk** (`sessions/<chat>/items.log`, bodies): v2 stores no transcripts. Is keeping a copy of chats (including tool output) under `~/.faustian` acceptable? Recommended: yes, owner-only files, deleted with the chat, with a setting for the number of days to keep closed chats (default 30).

---

## Sources

- MCP-over-ACP RFD (draft; `type:"acp"`, `mcp/message`, `mcpCapabilities.acp`): https://agentclientprotocol.com/rfds/mcp-over-acp
- ACP session setup (stdio required; `http`/`sse` gated by `mcpCapabilities`): https://agentclientprotocol.com/protocol/session-setup
- MCP Streamable HTTP transport (2025-11-25): https://modelcontextprotocol.io/specification/2025-11-25/basic/transports
- ACP Rust SDK: https://agentclientprotocol.com/libraries/rust
- portable-pty: https://docs.rs/portable-pty · alacritty_terminal: https://docs.rs/alacritty_terminal
- Node single executable applications: https://nodejs.org/api/single-executable-applications.html
- `flock(2)`: https://man7.org/linux/man-pages/man2/flock.2.html · `LockFileEx`: https://learn.microsoft.com/windows/win32/api/fileapi/nf-fileapi-lockfileex
- Passing fds (`SCM_RIGHTS`): https://man7.org/linux/man-pages/man7/unix.7.html · `DuplicateHandle`: https://learn.microsoft.com/windows/win32/api/handleapi/nf-handleapi-duplicatehandle
- v2 sources read (at `08c8b84`): `extension/remote/{hub.js, client.js, agents.js, peers.js}`, `extension/{acp.js, session.js, mcp.js, platform.js}`, `extension/mcp-server/{server.js, window.js}`, `extension/link/{client.js, ops.js, transcript.js}`, `extension/cli/{faustian.js, schema.json}`, `extension/jobs/runner.js`, `extension/extension.js:1894-1923, 2252-2266`, `extension/shell/areas/isler.js:249`, `mobile/src/chat/model.ts`, `mobile/src/link/connection.ts:221-223`, the installed `claude-agent-acp` 0.116.0 `dist/mcp-servers.js` and `codex-acp` 2.13.0 bundle.
- Measurements: `~/.faustian/remote/hub.log` ("phone chat opened", 134 lines); `footprint` of live MCP helpers; `/tmp/v3-bench/05-deep/reader.js`.

---

## New project tasks

Sizes: S ≤ 2 days, M 3–4 days, L 5 days. Bigger work is split. Phase P0 = spike (throwaway repo); P1 = skeleton.

| id | title (Turkish) | size | phase | depends on | acceptance criteria |
|---|---|---|---|---|---|
| HUB-01 | Ajanların MCP yeteneklerini yokla (acp/http/stdio) | S | P0 | – | A script runs `initialize` on all seven tools and records `mcpCapabilities` and versions in a table in the plan folder |
| HUB-02 | Ortak faustian-mcp spike'ı: serve + stdio röle + acp röle | M | P0 | HUB-01 | `link-hub` and `mcp-agents` flows pass over all three transports with one `serve` process; RSS of `serve` with 20 chats and of one relay recorded |
| HUB-03 | faustian-term spike'ı: portable-pty + alacritty_terminal, hub yeniden başlarken PTY yaşar | M | P0 | – | On macOS, Windows and Linux: open a shell, kill and restart the owner process, re-attach and see the screen snapshot plus new output; ConPTY under MSIX noted |
| HUB-04 | Sayfalama prototipi: 1.800 öğelik sohbet, ilk sayfa ölçümü | M | P0 | – | On a v2 hub copy: `chat.subscribe` tail 50 light ≤ 64 KB compressed, ≤ 20 ms hub CPU; phone first frame measured on LAN and tunnel vs today's 15–20 s |
| HUB-05 | faustiand Node SEA açılışı ve tek kopya kilidi | S | P0 | – | The SEA starts from the app bundle on 3 OSes; 10 parallel starters → exactly one hub; `hub.json` written; stale socket cleared only by the lock holder |
| HUB-06 | Protokol şeması taslağı ve kod üretim hattı | M | P0 | – | `schema/hub/*.json` + `chat-items.json` for 10 core ops; `cargo xtask schema` makes Rust, TS and JS validators; `--check` fails on drift in CI |
| HUB-10 | faustian-proto crate'i: zarf, hata kodları, NDJSON ve çerçeveli codec | M | P1 | HUB-06 | Round-trip tests for every message; fuzz targets for both codecs run 60 s in CI with no crash; NDJSON v2 Link hello is accepted |
| HUB-11 | faustian-hub-client: bağlan, ensure_running, call, abonelik, resume | M | P1 | HUB-10, HUB-12 | Integration test against a real faustiand: start on demand, call, subscribe, drop the socket, resume with no lost delta |
| HUB-12 | faustiand yaşam döngüsü: kilit, hub.json, boşta kapanma, log döndürme | M | P1 | HUB-05 | Idle policy table tested with fake clock; log rotates at 10 MB × 3; `faustian hub status --json` shows state |
| HUB-13 | Tel katmanı: çerçeve algılama, imleçli okuyucu, şeritler, parçalama | L | P1 | HUB-10 | A 50 MB line is read in O(n); a 5 MB body never delays an `ask` by more than 50 ms; per-client byte caps enforced |
| HUB-14 | Oturumları hub'a taşı (session.js, acp.js, agents.js) | L | P1 | HUB-13 | `session-*`, `sleep`, `stub-agent` tests pass with sessions inside faustiand and no window; the app never spawns an agent (checked) |
| HUB-15 | ui rolü; pencere protokolünün kaldırılması | M | P1 | HUB-14 | `role:'window'` gets `bye V3_OWNS`; every former window `answer` kind is a hub op; v2 Link CLI still works |
| HUB-16 | Transkript deposu ve günlük (hafif/tam biçim, items.log, gövdeler) | L | P1 | HUB-14 | 1,800-item chat: light store ≤ 2 MB; journal reloads in ≤ 100 ms; property test: light + bodies = full item |
| HUB-17 | Sayfalama işlemleri: chat.subscribe/page/body/find ve deltalar | L | P1 | HUB-16 | Ops per schema; no op builds more than one page (assert in debug); `open_cards` shown for cards above the page |
| HUB-18 | Akan metin deltaları ve abone başına birleştirme | M | P1 | HUB-17 | Property test: applying text deltas equals the final text; bytes sent ≤ 2 × text rate |
| HUB-19 | Yeniden bağlanmada devam (halka, resume jetonu) | M | P1 | HUB-17 | Resume from any seq in the ring equals a fresh subscribe; beyond the ring → `reset` |
| HUB-20 | Eski telefonlar için hafif yol: async deflate, 200'lük parçalar | M | P1 | HUB-16 | A v2 phone app opens a 1,800-item chat with first frame after ≤ 0.2 s hub time; no `deflateSync` in the hub (lint) |
| HUB-21 | Telefon uygulamasında sayfalama (mobile/ chat modeli) | M | P1 | HUB-17, HUB-19 | jest tests for subscribe, page, deltas, reset; the Maestro chat flow passes; ui-1 path kept for old hubs |
| HUB-22 | Sohbet adasında sayfalama (media/chat.js → chat.page) | M | P1 | HUB-17 | The island scrolls a 5,000-item chat holding ≤ 300 items; B8 scenario passes |
| HUB-23 | Açık oturum durum makinesi ve v2 durum eşlemesi | M | P1 | HUB-14 | A table test per transition in §4.2 with the stub agent; wire mapping to v2 `state` strings tested |
| HUB-24 | İzin kartları v3: ask olayı, ilk cevap kazanır, decidedBy, iptal | M | P1 | HUB-23 | Two clients answer at once → one decision and one "already answered"; stop cancels open cards; phone `ask` still works |
| HUB-25 | Kuyruğun hub yeniden başlamasında korunması | S | P1 | HUB-16 | `kill -9` with 3 queued messages → after restart all 3 are sent in order; `onDone` senders told `restarted` |
| HUB-26 | Limit/bakiye hataları: blocked durumu, limit öğesi, sıfırlanınca yeniden dene | M | P1 | HUB-23 | Fixtures for Claude, Codex, DeepSeek errors map to `LimitInfo`; the queue is held; fake clock passes `resetsAt` → retry; CLI exits 12 |
| HUB-27 | Hesap değiştirme: chat.handover (özet/transkript) | M | P1 | HUB-16 | UI, CLI and phone hand over; a blocked chat uses the transcript mode; the old chat gets a notice |
| HUB-28 | Çökme kurtarma ve güvenli mod | M | P1 | HUB-16, HUB-12 | `kill -9` mid-turn → chats come back sleeping with transcript; 3 crashes in 5 min → safe mode shown in `hub status` |
| HUB-29 | Yerinde güncelleme: boşalt, uyut, devret; terminalleri geri al | M | P1 | HUB-28, HUB-33 | Upgrade with a running turn and an open terminal: the turn ends, the terminal survives, nothing queued is lost |
| HUB-30 | v2 ile birlikte yaşama: Preview soket adları, v2 hub algılama, quit yok sayma | S | P1 | HUB-15 | Preview and v2 run side by side with phones on both; v3 ignores `quit` from protocol < 4; v2 window is refused |
| HUB-31 | faustian-mcp üretim: serve, acp röle, HTTP, stdio röle, dış istemciler | L | P1 | HUB-02, HUB-11 | v2 MCP tests pass on all transports; 20 chats cost one `serve` process; outside clients work through the stable wrapper path |
| HUB-32 | MCP belirteçleri ve izinleri hub'a taşı | S | P1 | HUB-31 | Tokens made per agent start, dropped at sleep and close; unknown bearer → 401; grants equal v2's table |
| HUB-33 | faustian-term üretim: term.* işlemleri, ikili çerçeveler, geri kaydırma, anlık görüntü | L | P1 | HUB-03, HUB-13 | `term.*` ops per schema; snapshot for late attach; slow viewer → gap; kill tree on 3 OSes |
| HUB-34 | Oturum açma kartı ve docker exec arka ucu | M | P1 | HUB-33 | `accounts.signin` runs the login with the account's environment; exit 0 → usage re-read; `docker exec` terminal works |
| HUB-35 | Rust faustian CLI: v2 komutlarıyla eşlik, JSON v1, çıkış kodları | L | P1 | HUB-11 | `cli.test.js` passes against the Rust binary; `cli/schema.json` v1 shapes unchanged |
| HUB-36 | Yeni CLI komutları: hub, term, mcp, call, events, find/body | M | P1 | HUB-35, HUB-33, HUB-31 | Each command has a test with `--json` output checked against `schema/cli-output.v1.json` and its exit code |
| HUB-37 | Geri basınç testleri: yavaş istemci, yavaş telefon, terminal seli | M | P1 | HUB-13, HUB-17, HUB-33 | Hub RSS bounded with a non-reading client; a card reaches a 50 KB/s phone within 1 s; flood test passes |
| HUB-38 | Uyumluluk paketi: v2 Link istemcileri, telefon v1 vektörleri, WIRE 1 eşi | M | P1 | HUB-15 | The v2 CLI, a v2 phone (fake phone) and a v2 hub as peer all pass against faustiand in CI |
| HUB-39 | Gözlem: hub.metrics, faustian hub doctor, yapılandırılmış log | S | P1 | HUB-12 | `hub doctor` finds a stale lock, wrong schema hash, missing sidecar, running v2 hub; metrics list per-client queue bytes |
| HUB-40 | Sayfalama ölçümünü bench düzeneğine ekle (phone-open-1800) | S | P1 | HUB-17 | The scenario runs in 09's harness against v2 and v3 and records H-B1…H-B5 |
| HUB-41 | Kâhin düzeneği `--hub=node|rust` | M | P0 | HUB-05 | Every v2 black-box hub test (≥ 29 files) runs unchanged against either hub; ~30 unit tests become Rust tests or golden files (crypto: `remote-vectors.json`); headless E2E and the CLI column join the suite |
| HUB-42 | Rust hub iskeleti ve paralel port | L | P1 (off the critical path) | HUB-41, HUB-10 | `hub-*` crates start, take the lock and pass a growing share of the oracle; a forwarding table lists every op not yet in Rust; never shipped outside CI and a flag |
| HUB-43 | Rust hub gölge çalışma | M | P1→P3 | HUB-42 | Behind a flag on the owner's machine the Rust hub mirrors the Node hub's inputs; every divergence is logged and turns into an oracle test |
| HUB-44 | Hub geçiş kapısı | S | gate | HUB-43 | Oracle 100% on 3 OSes and headless Linux, empty forwarding table, H-B5 and memory budgets, 3 consecutive Preview releases in shadow with zero regressions → one switch |
