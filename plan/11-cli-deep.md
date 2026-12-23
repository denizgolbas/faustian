# 11 · The `faustian` CLI (round 2, deep)

*Round 2 topic, new in this round. Planning only: nothing here is built. The owner: "cliye çok önem ver" (put great weight on the CLI).*

## Summary (5 lines)

1. **Role:** `faustian` is a first-class client of `faustiand`, equal to the app and the phone. **Every feature has a CLI form**, and a CI test enforces it: every Link op in `schema/ops.json` maps to a command, or carries a written reason why it does not. The app is *one* way to use Faustian; the CLI with `faustiand` alone is another, on servers, in CI and over SSH.
2. **Recommendation:** a single small **Rust** binary (~4–6 MB, no GPUI). It shares `faustian-proto` (generated from `schema/ops.json`, `schema/chat-items.json` and `schema/events.json`) and `faustian-link` (the socket client) with the app and `faustian-mcp`. `faustian-mcp` is the same binary, run as `faustian mcp serve` or under the name `faustian-mcp`.
3. **Contract:** a noun–verb command tree (`faustian chat send`, `faustian docker logs`, …). **Every v2 command keeps working** as an alias, with the same flags, the same exit codes (0–8, 124) and the same `--json` v1 documents. New: `type` and `ok` fields on every document, `seq` on stream events for resume, and exit codes 9, 10, 11 and 130. The output schema is `schema/cli-output.v1.json` (JSON Schema 2020-12), and a release cannot remove or retype a field.
4. **Headless:** `faustian daemon start|run|service install` runs `faustiand` with no window under launchd, systemd `--user` or Task Scheduler. A `faustian-server` bundle (CLI + `faustiand` + pinned Node, no GUI) ships as a tarball, deb, Homebrew formula and container image. CI uses `faustian daemon run --home "$TMP" -- ./test.sh`. Remote use goes over **SSH** (`-H ssh://host`, the CLI's protocol over SSH stdio, like Docker) or over **paired computers** (`-m desktop`, today's grants). We invent no new network auth.
5. **Tests and phases:** golden tests (trycmd + insta), with every JSON output checked against the schema. v2's `cli.test.js` and `machines-cli.test.js` run as a contract suite against the Rust binary. **The CLI is the functional-test driver for everything without pixels**: a headless E2E lane runs on every PR on three OSes. P0 has 5 spike tasks, P1 has the core and every v2 command (23 tasks), P2 has the new feature areas, P3 distribution, P4 the identity takeover. See "## New project tasks".

---

## 0. What exists in v2 (read from the code)

All paths are under `faustian/extension/` unless noted.

| v2 file | Lines | What it does |
|---|---|---|
| `cli/faustian.js` | 1026 | The CLI. A `COMMANDS` table maps each command to a Link op (`status`, `chats`, `show`, `follow`, `permissions`, `accounts`, `projects`, `send`, `stop`, `start`, `allow`, `reject`, `decide`, `mode`, `model`, `effort`, `auto-approve`, `machines`, `machine`, `jobs`, `job`, `runs`, `run`, `open`, `completion`, `help`; `faustian.js:51-78`). Global flags: `--json --launch --launch-timeout --help --yes --color --no-color --machine/-m` (`:80`). Exit codes: `{ok 0, failed 1, usage 2, notRunning 3, notFound 4, notAllowed 5, permission 6, skipped 7, offline 8, timeout 124}` (`:34`). Errors map hub messages to a fixed `code` word by regex (`fromHub`, `:158-175`). Name resolution (chat by key, nickname, last word or prefix; account by id, label or `tool/label`; folder by path or project name) happens in the CLI (`:267-353`). The streaming `Printer` dedupes items by position `at` (`:488-555`). `--wait` uses `reply.wait` with a fallback to "busy then idle" (`:751-854`). Completion scripts for zsh, bash and fish call `faustian __complete chats|accounts` (`:907-974`). |
| `cli/machines.js` | 180 | `faustian machines` and `faustian machine accept\|add\|grants\|revoke\|rename\|access`. Starts the hub with no window when needed (`hubOnly`, `:21-41`). The pairing question comes as a `machine.pairAsk` event and is answered with `machine.answer` (`:59-73`). |
| `jobs/cli.js` | 177 | `jobs`, `job show\|run\|pause\|resume\|new\|edit\|rm`, `runs`, `run show\|cancel\|wait`. Also starts a windowless hub (`hubReady`, `:13-24`). Run outcome maps to an exit code (`done 0`, `failed/cancelled 1`, `skipped 7`). |
| `cli/schema.json` | 21 | The `--json` contract, v1: required fields and types per document (`status`, `chats`, `show`, `permissions`, `accounts`, `projects`, `event.*`, `jobs`, `job`, `job.run`, `runs`, `run`, `run.ended`, `error`). "New fields may be added; these stay." `test/cli.test.js` checks outputs against it. |
| `cli/faustian`, `cli/faustian.cmd` | 80 + 44 | Shell dispatchers. A known command word runs the CLI on the editor's own Node (`ELECTRON_RUN_AS_NODE=1`); anything else opens the editor (`faustian .`). The command list is copied by hand into both files. |
| `cli/launch.js` | 58 | Microsoft Store: the app execution alias `faustian.exe` → C# launcher (`build/windows/launcher.cs`) → this file, which routes `__jobs-tick`, `__mcp-server`, CLI commands or the editor. |
| `cli/install.js` | 108 | "Install 'faustian' Command": a symlink in `~/.local/bin` (macOS and Linux), the user PATH in the registry through PowerShell (Windows; never `setx`), Store alias, `/snap/bin`. |
| `link/client.js` | 125 | The socket client: `hello{role:'client', token?, chat?, client{name,version}}` → `welcome`, then `call`/`result`, `event` and `bye`. |
| `link/ops.js` (+ `docker/ops.js`, `jobs/ops.js`, `link/machines.js`, `link/browser.js`) | 634 + … | One table of ~130 ops with grants (`read message start permissions control items projects devices docker jobs jobsAdmin browser`), `agents:false`, `agentsIf`, `cli:true` args and `tool` (MCP name). Docker has three tiers (read, operate, destroy). Devices have ~30 ops. |
| `remote/agents.js`, `remote/hub.js:770-830` | — | Who calls: an agent (chat token or `FAUSTIAN_CHAT`), an outside MCP client (client token, `clients.json`), or, with neither, **the user's terminal** (`TERMINAL_GRANTS` = all outside grants + `control items projects devices docker`). Rate limit: 30 calls per 10 s per client. Every non-local call is audited (who, op, chat, ok; never the text). |
| `docs/plans/faustian-cli.md` | 304 | The v2 plan. Its out-of-scope list (headless Faustian, Windows, driving another computer) is exactly what v3 now puts in scope. |

**Measured v2 start (2026-12-24, this Mac, `/tmp/v3-bench/11-cli/notes.md`):**

| Command | Time |
|---|---|
| `node cli/faustian.js help` | 0.09–0.11 s (5 runs) |
| Shipped app's Electron-as-Node (Node 24.21), `status --json` with the hub running | 0.13 s cold, then 0.05–0.06 s |
| The same, `chats --json` with 22 chats | 0.05 s |

v2 is already acceptable on a fast Mac. The Rust CLI matters for slow machines (R-mac, an M1 with 8 GB, and Windows) and for agents and scripts that call it hundreds of times. It also removes Electron from the CLI path, which v3 needs anyway, since v3 has no Electron.

**Findings that shape v3:**
- **F1.** Name resolution is done twice: in the CLI (`resolveChat`) and in the hub, where `chat` args accept nicknames. → In v3 the **hub resolves**, and the CLI sends handles as typed (§5.3).
- **F2.** Errors are recognised by regex over English messages (`fromHub`). → In v3 the hub returns a typed `code` and the CLI maps it to an exit code by table (§4.4).
- **F3.** The Windows pipe name is predictable (`\\.\pipe\faustian-hub-<user>-<hash of home>`, `platform.js:23-29`). The default pipe DACL gives Everyone read access ([MS docs](https://learn.microsoft.com/en-us/windows/win32/ipc/named-pipe-security-and-access-rights)), and another user could create the pipe first (squatting). → A local auth cookie and a server-owner check (§6.1).
- **F4.** The command list is copied by hand into `faustian`, `faustian.cmd`, `launch.js` and `faustian.js`. → In v3 one native binary owns the dispatch.
- **F5.** Chat events reach a Link client only for chats it follows (`chat.follow`). "Wait for any permission card" therefore needs a hub-wide event stream (§7.3).

---

## 1. The CLI's role in v3

```
           ┌─────────── clients (all equal, all speak the UI/Link protocol v4) ───────────┐
           │  Faustian app (GPUI)   phone (Expo)   faustian CLI   faustian-mcp   other hub │
           └──────┬─────────────────────┬──────────────┬──────────────┬─────────────┬─────┘
                  │ hub.sock (role ui)   │ WS :47321    │ hub.sock     │ hub.sock    │ WIRE 1
                  ▼                      ▼  (role client)▼  (role client)▼             ▼
           ┌────────────────────────────── faustiand ────────────────────────────────────┐
           │ sessions · cards · change sets · jobs · docker · devices · browser · peers  │
           └──────────────────────────────────────────────────────────────────────────────┘
```

Rules:
1. **No op without a CLI form.** Every row of `schema/ops.json` has a `cli` block, either a command path or `{"none": "<reason>"}`. Example reason: "the phone's simulator frame ack; not a user action". `cargo test -p faustian-cli ops_coverage` fails on a row with neither. The generic `faustian call <op> --args '<json>'` is the escape hatch, so any op is scriptable on the day it lands.
2. **The CLI never does work the hub should do.** It parses, calls, prints and maps exit codes. Names, grants, confirmation policy, Docker tiers and the job policy all live in the hub, so the CLI, MCP, phone and app agree.
3. **The CLI is the reference client.** A new op lands in one PR with its schema row, the hub handler, the CLI command, a golden test and a parity row (10's agent rules, extended).
4. **Window optional.** Only five command groups need the app (`open`, `preview`, `chat reveal`, `driver`, `settings edit --ui`). Everything else needs only `faustiand`.

### Feature coverage

| Feature (v3 area) | CLI commands | Needs window | Ops (existing v2 / new v3) |
|---|---|---|---|
| Chats | `chat list\|show\|follow\|send\|wait\|stop\|start\|close\|rename\|resume\|history\|export\|reveal\|link\|handover`, `chat mode\|model\|effort\|auto-approve` | `reveal` only | v2: `chats.list chat.read chat.follow chat.unfollow chat.send reply.wait chat.stop agent.start chat.option chat.autoApprove`; new: `chat.close chat.rename chats.history chat.export chat.reveal chat.link chat.handover` |
| Permission cards | `perm list\|allow\|reject\|decide\|wait\|watch` | no | v2: `permission.answer`; new: `permissions.list`, events `permission.opened/closed` |
| Agents (tools) | `agent list\|doctor\|install\|update` | no | new: `agents.tools agents.install agents.doctor` |
| Accounts and usage | `account list\|show\|add\|remove\|rename\|group\|login\|logout`, `usage [--by] [--since]` | no | v2: `accounts.list`; new: `account.add account.remove account.update account.loginCommand account.logout usage.query` |
| Projects and items | `project list\|show\|create\|commit`, `item list\|show\|create\|edit\|move\|delete\|accept\|reopen\|drop\|start\|continue\|answer`, `plan start\|accept\|discard\|versions\|save\|drop` | no | v2: `project.* item.* items.* plan.* review.start`; new: — |
| Review and accept | `review list\|start\|submit` (project items), `changes list\|show\|diff\|accept\|reject\|ask` (agent code changes) | no | v2: `review.start review.submit item.requestReview item.accept`; new: `changes.list changes.show changes.diff changes.accept changes.reject changes.ask` (§9) |
| Jobs | `job list\|show\|run\|pause\|resume\|new\|edit\|rm`, `run list\|show\|cancel\|wait` | no | v2: `jobs.* runs.*` |
| Agent browser | `browser pages\|open\|read\|screenshot\|click\|type\|navigate\|close\|release` | no | v2: `browser.*` (agents only); new: terminal grant `browser` with `--chat` |
| User's preview | `preview open\|reload\|screenshot\|close` | **yes** | new: `preview.*` (routed to the `ui` client) |
| Devices | `device list\|runtimes\|boot\|shutdown\|create\|erase\|delete\|screenshot\|tap\|swipe\|text\|key\|home\|open-url\|push\|location\|appearance\|status-bar\|privacy\|record\|apps\|install\|launch\|terminate\|uninstall`, `device run start\|status\|stop\|reload\|logs\|configs\|list` | no | v2: `devices.* device.* runtimes.list runs.* run.* app.*` |
| Docker | `docker engines\|projects\|ps\|inspect\|logs\|stats\|images\|volumes\|networks\|start\|stop\|restart\|pause\|unpause\|up\|down\|rm\|kill\|prune\|shell` | no | v2: `docker.*`; new: `docker.execCommand` (for `shell`) |
| Computers | `computer list\|accept\|add\|grants\|revoke\|rename\|access` (alias `machine(s)`) | no | v2: `machines.list machine.*` |
| Phones | `phone pair\|list\|revoke\|rename\|access\|address` | no | new: `phone.pair phone.list phone.revoke phone.rename phone.access phone.addresses` (today window-only, `remote/hub.js`) |
| Outside MCP clients | `mcp serve\|config\|clients list\|add\|remove\|grants` | no | new: `mcpClients.*` (today window commands, `remote/agents.js:438`) |
| Settings | `settings list\|get\|set\|unset\|edit\|schema\|import\|export` | no (`edit --ui` yes) | new: `settings.*` |
| Updates | `update status\|check\|apply\|channel` | no | CLI-local (`faustian-update` crate) + `hub.restart` |
| Daemon | `daemon start\|stop\|restart\|status\|run\|logs\|service install\|uninstall\|tick` | no | v2: `hub.status`; new: `hub.quit hub.logs hub.restart` |
| Introspection | `status`, `whoami`, `doctor`, `events`, `call`, `schema`, `version`, `help` | no | v2: `whoami hub.status`; new: `events.subscribe` |
| The app | `open [path] [--line N] [--new-window] [--wait]`, `faustian <path>` | yes (starts it) | — |
| Test driver | `driver query\|click\|type\|key\|wait\|island\|screenshot\|events` (automation builds only) | yes | driver socket (10 §2) |
| Bench | `bench run <scenario>` (wraps the app's `--bench`, 09 §4) | yes | — |

---

## 2. Headless mode: `faustiand` with no window

### 2.1 What "headless" means

- `faustiand` is the hub with sessions inside it (05 §2). It needs no window, and in v2 it already runs jobs windowless (`jobs/runner.js`).
- Headless Faustian is `faustiand` + `faustian` + `faustian-mcp` + the pinned Node runtime + the agent CLIs. It has **no GPUI, no web view, no GPU and no display server**, so it runs on a Linux server, in a container or on a CI runner.
- Features that need a screen degrade with a clear exit code 9 ("needs the Faustian app"): `preview *`, `chat reveal`, `open`. Everything else, including devices on a Mac build server and Docker, works.

### 2.2 Starting and supervising the daemon

| Command | What it does |
|---|---|
| `faustian daemon start [--home DIR] [--wait-ready] [--log-level L]` | Spawns `faustiand` detached and waits until `hub.status` answers (default 10 s, `--timeout`). If one already answers, exit 0 and say so. |
| `faustian daemon run [--home DIR] [--ephemeral] [-- CMD ARGS…]` | Runs `faustiand` **in the foreground**, with logs on stderr and the right shape for containers and systemd. With `-- CMD`, it starts the daemon, waits until ready, runs `CMD` with `FAUSTIAN_HOME` set, stops the daemon and **exits with CMD's code**. `--ephemeral` makes a temporary home and deletes it afterwards. |
| `faustian daemon stop [--force] [--grace S]` | `hub.quit`. Sessions get `session/cancel`, then the agents are terminated. Refuses while a job run is active, unless `--force`. |
| `faustian daemon restart` | Stop, then start. Chats resume with `session/load` where the agent supports it (05 §3.1). |
| `faustian daemon status [--json]` | Running or not, pid, version, protocol, uptime, sessions, clients by kind, phone/computer access, data root, socket path. Never starts anything. |
| `faustian daemon logs [-f] [--since T] [--level L] [--audit]` | The hub log; `--audit` shows only the audit lines (who called what). |
| `faustian daemon service install [--start] [--linger]` / `uninstall` | macOS: `~/Library/LaunchAgents/dev.faustian.daemon.plist` with `KeepAlive` ([launchd](https://developer.apple.com/library/archive/documentation/MacOSX/Conceptual/BPSystemStartup/Chapters/CreatingLaunchdJobs.html)). Linux: `~/.config/systemd/user/faustiand.service`; `--linger` runs `loginctl enable-linger` so it lives without a login session ([loginctl](https://www.freedesktop.org/software/systemd/man/latest/loginctl.html)). Windows: a per-user Task Scheduler task "at logon" (a Windows service would run as the wrong user). |
| `faustian daemon tick` | What the OS job alarm calls (replaces `jobs/tick.js` and `__jobs-tick`, which stays as a hidden alias). It wakes or starts the hub and lets it run due jobs. |

**Auto-start rules** (v2-compatible):
- Read-only commands (`status`, `chat list`, `chat show`, …) **never** start anything. With no hub: exit 3, as in v2 (`cli.test.js` expects it).
- Commands that create work start `faustiand` silently, with no window: `chat start`, `job run`, `computer accept/add`, `phone pair`, `daemon start`. v2's `machines.js` and `jobs/cli.js` already did this.
- `--launch` (or `FAUSTIAN_LAUNCH=1`) also opens the **app window**, as v2's `--launch` did. `--no-start` (or `FAUSTIAN_NO_START=1`) forbids any auto-start.

### 2.3 Accounts on a server

- `faustian account add --tool claude --label ci [--dir PATH] [--env-pass NAME…]` creates an account folder as v2 does (`~/.faustian/accounts/…`, `core/agents.js`).
- `--env-pass ANTHROPIC_API_KEY` makes the hub pass that variable from **its own environment** to the agent. The account file stores only the variable's name, never the secret.
- `faustian account login <account>` asks the hub for `account.loginCommand`, which returns `{command, args, env}`. The CLI then **runs the login in the user's own terminal** (it inherits the TTY), with the account's env set. Sign-in over SSH works with device-code or URL flows (`claude` prints a URL). This replaces the app's PTY sign-in card on servers. When done, the CLI calls `account.refreshUsage`.
- On another computer (`-m`) login is refused with exit 5, word `needs-terminal-there`. Remote PTYs are out of scope for 3.0 (05 Q5).

### 2.4 Servers and CI recipes

```sh
# One-off CI job: ephemeral hub, stub or real agent, exit code of the script
faustian daemon run --ephemeral -- sh -c '
  faustian account add --tool claude --label ci --env-pass ANTHROPIC_API_KEY --json
  faustian chat start --account claude/ci --folder "$PWD" \
      --prompt "Run the tests and fix failures" \
      --wait --on-permission reject --timeout 1800 --json > reply.jsonl
'
```

```sh
# Long-lived build server reached over SSH
faustian daemon service install --start --linger
faustian phone pair            # prints a QR code in the terminal (§11)
faustian computer accept       # prints a pairing link for your laptop
```

```yaml
# GitHub Actions (illustrative)
- run: faustian daemon start --home "$RUNNER_TEMP/faustian" --wait-ready
- run: faustian job run nightly-audit --wait --timeout 3600 --json
  env: { FAUSTIAN_HOME: "${{ runner.temp }}/faustian" }
- if: always()
  run: faustian daemon stop --home "$RUNNER_TEMP/faustian"
```

**Container image** `faustiand` (P2): Debian slim + `faustian-server`. Entrypoint `faustian daemon run`, volume `/home/faustian/.faustian`. Agent CLIs are not bundled (each vendor's licence); a documented `FROM` layer adds them.

### 2.5 Failure modes (headless)

| Case | Behaviour |
|---|---|
| Hub crashes during `chat send --wait` | The CLI gets EOF → exit 3, word `disconnected`. The `messageId` goes to stderr and into the JSON error. `faustian chat wait <chat> --message ID` resumes once the hub is back (replies are kept 1 h, `remote/agents.js` `KEEP_REPLY`). |
| Hub restarts during `follow` | Reconnect with backoff (0.5 s → 10 s, as `link/client.js:72`). Resume from the last `seq`. If the hub lost its ring buffer, re-read the page with `chat.read` and dedupe by `at`. Text mode prints `[reconnected]` on stderr. JSON mode emits `{"event":"resync"}`. |
| Stale socket file (hub died) | Connect refused → treat as not running. `daemon start` removes a socket file that nobody answers on, and checks the owner first. |
| Slow disk or a stuck hub | Every call has a deadline: 60 s by default, `--timeout` per command, `FAUSTIAN_TIMEOUT` globally. Exit 124, word `timeout`. Streams are not limited by the deadline, only by `--timeout`. |
| Two CLIs start the daemon at once | `faustiand` takes an exclusive lock on `<home>/remote/hub.lock`. The loser exits, and its CLI connects to the winner. |
| Container without `HOME` | `--home` or `FAUSTIAN_HOME` is required. Otherwise exit 2 with a hint. |
| Disk full while writing the transcript export | Exit 1, word `io`. A partial file is removed unless `--keep-partial`. |

---

## 3. The command tree

### 3.1 Conventions

- **Shape:** `faustian <noun> <verb> [args] [flags]`, plus a few top-level verbs kept from v2 (§12). Nouns are singular (`chat`, `device`). A noun given alone runs its `list` verb (`faustian chat` = `faustian chat list`); a noun with no `list` verb (`docker`, `update`, `daemon`) prints its help.
- **Handles:** a chat, account, project, item, job, run, device, container or computer is named by what a person types. The hub resolves it (§5.3). `<computer>:<handle>` addresses another computer's object (v2 rule, `faustian.js:287-290`).
- **Output:** text on stdout and notes on stderr, as in v2. `--json` prints one document. Streaming commands print JSON Lines ([jsonlines.org](https://jsonlines.org/)).
- **Confirmations:** destructive or automatic actions ask on a TTY. Scripts must pass `--yes`, and the hub may still ask a person (§6.4).
- Every command takes `-h/--help`. `faustian help <noun> [verb]` and `man faustian-<noun>` show the same text (clap_mangen, [docs.rs/clap_mangen](https://docs.rs/clap_mangen)).

### 3.2 Global flags and environment

| Flag | Env | Meaning |
|---|---|---|
| `--json` | `FAUSTIAN_JSON=1` | One JSON document per command (JSONL for streams). |
| `--json-version N` | `FAUSTIAN_JSON_VERSION` | Pin the output schema major (§4.2). |
| `--fields a,b.c` | — | With `--json`: keep only these fields of each list item (as `gh --json fields`, [gh formatting](https://cli.github.com/manual/gh_help_formatting)). No built-in jq. |
| `-q, --quiet` | — | No notes on stderr; data only. |
| `--color / --no-color` | `NO_COLOR` ([no-color.org](https://no-color.org/)) | Colour only on a TTY by default. |
| `-m, --machine C` | `FAUSTIAN_MACHINE` | Act on a paired computer through this hub (v2). |
| `-H, --host URL` | `FAUSTIAN_HOST` | Reach a hub directly: `unix:///path`, `npipe:////./pipe/name`, `ssh://[user@]host[:port]` (§6.3). |
| `--home DIR` | `FAUSTIAN_HOME` | Data root (default `~/.faustian`, Preview `~/.faustian-preview`). The socket path follows from it. |
| `--socket PATH` | `FAUSTIAN_SOCKET` | Override only the socket (tests). |
| `--timeout S` | `FAUSTIAN_TIMEOUT` | Deadline for the command (waits included). |
| `--launch` | `FAUSTIAN_LAUNCH=1` | Start the app window if needed (v2). |
| `--launch-timeout S` | — | v2; default 30. |
| `--no-start` | `FAUSTIAN_NO_START=1` | Never auto-start `faustiand`. |
| `-y, --yes` | — | Confirm in a script. |
| `-v, --verbose` (repeatable) | `FAUSTIAN_LOG=debug` | Protocol trace on stderr (no message text unless `-vvv`). |
| `--version` | — | `faustian 3.0.0 (proto 4, schema v1)`. |
| — | `FAUSTIAN_CHAT`, `FAUSTIAN_CHAT_TOKEN` | Set by the hub for agents. The CLI forwards them, so an agent's command gets no more than the agent (v2 guard). |
| — | `FAUSTIAN_TOKEN` (alias `FAUSTIAN_MCP_TOKEN`) | Act as a scoped outside client (§6.2). |

### 3.3 Every command

Positional args are in `<>`, optional in `[]`. "J" means the command has a documented `--json` schema; "S" means it streams JSONL.

**Overview and introspection**

| Command | Flags | Out | Notes |
|---|---|---|---|
| `status` | — | J | v2 shape + `daemon`, `ui` (app windows), `access`. Exit 3 if not running. |
| `whoami` | — | J | Caller kind (`terminal`, `agent`, `client`, `remote`), grants, chat, computer. |
| `doctor` | `--fix` | J | Socket perms, cookie, PATH, completions installed, Node runtime, agent CLIs and adapters, docker, simctl/idb, adb, cloudflared, Chrome for the agent browser, clock, disk. Exit 1 if any check fails. |
| `events` | `--kind K…` `--chat C…` `--since SEQ` | S | Hub-wide events (§7.3). |
| `call <op>` | `--args JSON\|-` `--stream` | J/S | Raw Link op; the result is `{"v":1,"type":"call","op":…,"data":…}`. |
| `schema [command]` | `--ops` `--events` `--items` | J | Prints JSON Schemas: CLI output, the ops table, events, chat items. For agents and code generators. |
| `version` | — | J | CLI, hub, app, protocol and schema versions, channel. |
| `help [noun [verb]]` | `--json` `--agents` | J | `--json` gives the whole tree with flags and types (machine-readable). `--agents` is a short page written for coding agents (§8.2). |

**Chats**

| Command | Flags | Out |
|---|---|---|
| `chat list` (v2 `chats`) | `--waiting --tool T --folder F --window W --state S --all-machines` | J |
| `chat show <chat>` (v2 `show`) | `--last N` (≤100, default 20) `--before AT` `--all` `--max-chars N` `--full` | J |
| `chat follow <chat>` (v2 `follow`) | `--last N` `--until idle\|end\|permission` `--since SEQ` `--no-reconnect` | S |
| `chat send <chat> <text>\|-` (v2 `send`) | `--stdin --attach FILE… --queue --steer --wait --timeout S --on-permission fail\|ask\|wait\|reject` | J/S |
| `chat wait <chat>` | `--message ID` `--until idle\|reply` `--on-permission …` `--timeout S` | J/S |
| `chat stop <chat>` (v2 `stop`) | — | J |
| `chat start` (v2 `start`) | `--account A` (req) `--folder F` `--prompt T\|--prompt-file F` `--continue SESSION` `--nickname N` `--mode M` `--model M` `--wait --timeout --on-permission` | J/S |
| `chat close <chat>` | `--yes` (if busy) | J |
| `chat rename <chat> <nickname>` | — | J |
| `chat history` | `--account A --folder F --limit N` | J |
| `chat resume <session>` | `--account A` | J |
| `chat export <chat>` | `-o FILE` `--format jsonl\|md` | J |
| `chat reveal <chat>` | — | J (needs the window) |
| `chat link <a> <b>` / `chat handover <chat> --to ACCOUNT` | — | J |
| `chat mode\|model\|effort <chat> [value]` (v2 same) | `--yes` | J |
| `chat auto-approve <chat> on\|off` (v2 same) | `--yes` | J |

**Permission cards**

| Command | Flags | Out |
|---|---|---|
| `perm list [<chat>]` (v2 `permissions`) | `--all-machines` | J |
| `perm allow <chat>` (v2 `allow`) | `--card ID --always` | J |
| `perm reject <chat>` (v2 `reject`) | `--card ID` | J |
| `perm decide <chat>` (v2 `decide`) | `--card ID --option ID` (both required) | J |
| `perm wait [<chat>]` | `--timeout S` `--all-machines` | J (the first open card) |
| `perm watch [<chat>…]` | `--auto-reject-after S` | S; interactive on a TTY (§7.2) |

**Agents, accounts, usage**

| Command | Flags | Out |
|---|---|---|
| `agent list` | — | J (tools: installed, version, ACP native or adapter, adapter version) |
| `agent doctor [<tool>]` | — | J |
| `agent install <tool>` / `agent update [<tool>]` | `--yes` | J (adapters in `~/.faustian/adapters` on the bundled Node) |
| `account list` (v2 `accounts`) | `--usage` | J (usage % and reset per account, from `accounts.list`) |
| `account show <account>` | — | J |
| `account add` | `--tool T --label L [--dir D] [--group G] [--env-pass NAME…] [--color C]` | J |
| `account remove <account>` | `--yes` `--keep-files` | J |
| `account rename <account> <label>` / `account group <account> <group>` | — | J |
| `account login <account>` / `account logout <account>` | — | J |
| `usage` | `--account A --tool T --since DATE --until DATE --by day\|account\|tool\|model` | J (token log `~/.faustian/usage/*.jsonl`, 05 §3.3) |

**Projects, items, plans, review**

| Command | Flags | Out |
|---|---|---|
| `project list` (v2 `projects`) | — | J |
| `project show <project>` | — | J (`project.overview`) |
| `project create <folder>` | `--name N` | J |
| `project commit <project>` | — | J |
| `item list <project>` | `--status S --assignee CHAT` | J |
| `item show <item>` | — | J |
| `item create <project>` | `--title T --body-file F --parent ITEM` | J |
| `item edit\|move\|delete\|accept\|reopen\|drop <item>` | per op (`--yes` for delete/drop) | J |
| `item start <item>` / `item continue <item>` | `--account A --wait` | J/S |
| `item answer <item>` | `--text T\|-` | J |
| `plan start\|accept\|discard\|versions\|save\|drop` | per op | J |
| `review list` | `--project P` | J (items in review + chat change sets waiting) |
| `review start <item>` / `review submit <item>` | `--verdict accept\|changes --notes T` | J |
| `changes list [<chat>]` | `--project P --status open\|all` | J |
| `changes show <chat\|set>` | — | J (files, hunks with ids, +/−) |
| `changes diff <chat\|set>` | `--file F` `--color` `--unified N` | text (unified diff; `--json` gives hunks) |
| `changes accept\|reject <chat\|set>` | `--file F…` `--hunk ID…` `--all` `--yes` | J |
| `changes ask <chat\|set> --hunk ID <text>` | — | J (sends a message to the agent quoting the hunk) |

**Jobs** (v2 `jobs`, `job …`, `runs`, `run …`, all kept)

| Command | Flags | Out |
|---|---|---|
| `job list` | `--paused --needs-you --folder F` | J |
| `job show\|pause\|resume <job>` | — | J |
| `job run <job>` | `--input T\|-` `--wait --timeout S` | J; exit = outcome (0/1/7) |
| `job new` | `--name --account --folder --prompt [--cron C\|--at T] [--tz Z]`, or a definition on stdin | J |
| `job edit <job>` | `--set key=value…` (non-interactive), or `$EDITOR` on a TTY | J |
| `job rm <job>` | `--yes` | J |
| `run list [<job>]` (v2 `runs`) | `--outcome O --limit N` | J |
| `run show\|cancel\|wait <run>` | `--timeout S` | J |

**Browser and preview**

| Command | Flags | Out |
|---|---|---|
| `browser pages` | `--chat C` | J |
| `browser open <url>` | `--chat C` (required for the terminal) `--new-page` | J |
| `browser read <page>` | `--mode outline\|text` | J |
| `browser screenshot <page>` | `-o FILE` `--full-page` | J |
| `browser click <page>` / `browser type <page>` / `browser navigate <page>` | as the MCP tools (`link/browser.js`) | J |
| `browser close <page>` / `browser release <page>` | — | J (release = take control back from the agent) |
| `preview open <url\|path>` | `--chat C` `--window W` | J (needs the window) |
| `preview reload\|close` / `preview screenshot -o F` | — | J |

**Devices** (one command per v2 device op; `--platform ios|android` where the op has it)

| Command | Out |
|---|---|
| `device list [--platform] [--state] [--memory]`, `device runtimes` | J |
| `device boot\|shutdown\|erase\|delete <device>` (`--yes` for erase/delete) | J |
| `device create <name> [--type T] [--runtime R] [--from D] [--platform P]` | J |
| `device screenshot <device> -o FILE` | J |
| `device tap <device> <x> <y>`, `device swipe <device> <x> <y> <x2> <y2>`, `device text <device> <text>`, `device key <device> return\|delete\|escape\|tab`, `device home <device>` | J |
| `device open-url\|push\|location\|appearance\|status-bar\|privacy\|record <device> …` | J |
| `device apps\|install\|launch\|terminate\|uninstall <device> …` | J |
| `device run configs <folder>`, `device run start <folder> [--config] [--device] [--platform]`, `device run list\|status\|stop\|reload [<run>]`, `device run logs [<run>] [-f] [--filter T]` | J / S for `logs -f` |

`device run` sits under `device` because v2's top-level `run` already means a job run.

**Docker** (the read, operate and destroy tiers from `docker/ops.js`)

| Command | Tier | Out |
|---|---|---|
| `docker engines\|projects\|ps\|images\|volumes\|networks` | read | J |
| `docker inspect <target>`, `docker logs <target> [--tail N] [--grep T] [--stderr] [-f]`, `docker stats [--project P]` | read | J / S |
| `docker start\|stop\|restart\|pause\|unpause <target>`, `docker up <project> [--build]` | operate | J |
| `docker down <project> [--volumes]`, `docker rm <target> [--kind K]`, `docker kill <target>`, `docker prune` | destroy: the hub asks a person every time (`docker/ops.js:1-5`); `--yes` is necessary but not sufficient | J |
| `docker shell <target> [--cmd sh]` | operate | Interactive. The CLI asks `docker.execCommand` for the engine endpoint and command, then runs `docker exec -it` in the user's TTY. |

**Computers and phones**

| Command | Out |
|---|---|
| `computer list` (v2 `machines`) | J |
| `computer accept [--name N] [--yes]` (v2 `machine accept`) | S (`link`, `pairAsk`, `end`) |
| `computer add <link> [--yes]` (v2 `machine add`) | J |
| `computer grants <c> [--none\|--see\|--steer\|--start [--any-folder]] [--agents on\|off]` | J |
| `computer revoke <c> [--yes]`, `computer rename <c> <name>`, `computer access on\|off [--hours H]` | J |
| `phone pair [--via lan\|tunnel\|auto] [--name N] [--no-qr]` | S: terminal QR + link + 6-digit compare, then `paired` |
| `phone list`, `phone revoke <phone> [--yes]`, `phone rename <phone> <name>` | J |
| `phone access on\|off [--hours H] [--via …]`, `phone address` | J |

**MCP, settings, updates, app, completion, driver**

| Command | Out |
|---|---|
| `mcp serve` (also argv0 `faustian-mcp`; hidden alias `__mcp-server`) | stdio MCP server |
| `mcp config <claude-desktop\|claude-code\|codex\|gemini\|cursor> [--write]` | the snippet, or it writes the client's config |
| `mcp clients list`, `mcp clients add --name N [--grant G…]` (prints the token **once**), `mcp clients remove <n>`, `mcp clients grants <n> [--grant G…] [--revoke G…]` | J |
| `settings list [--changed] [--scope user\|project]`, `settings get <key>`, `settings set <key> <value>` (value parsed as JSON, else string), `settings unset <key>`, `settings edit` (`$EDITOR`; `--ui` opens the app), `settings schema [<key>]`, `settings export\|import <file>`, `settings import --from vscode\|cursor\|vscodium\|windsurf\|faustian2 [--dry-run]` (P3) | J |
| `update status`, `update check [--channel C]`, `update apply [--restart-daemon] [--yes]`, `update channel [stable\|preview]` | J |
| `open [path…] [--line N] [--new-window] [--wait]`, `faustian <path>` | J (`--wait` blocks until the file's tab closes, for `EDITOR=faustian --wait`) |
| `completion bash\|zsh\|fish\|powershell\|elvish` | script |
| `driver …` (feature `automation`, §13.4) | J/S |
| `bench run <scenario> [-o result.json]` | J |

---

## 4. Output, schemas and exit codes

### 4.1 Document shapes

Every JSON document is one object on one line with at least `v` and `type`. Success documents add `ok: true`. v2 documents had only `v`. Adding fields is allowed by v2's own rule (`cli/schema.json` `$comment`), so v2 scripts keep working.

```json
{"v":1,"type":"chat.list","ok":true,"chats":[{"key":"c869bf65:a1b2","window":"c869bf65","nickname":"Deli Recep","tool":"claude","toolName":"Claude Code","account":"work","folder":"/src/app","state":"idle","waitingPermission":false,"autoApprove":false}]}
```

Error (always on **stdout** with `--json`, so a pipe sees it; the message also goes to stderr in text mode):

```json
{"v":1,"type":"error","ok":false,"error":{"code":"ambiguous","message":"Recep names 2 chats: …","exit":4,"candidates":[{"key":"…","nickname":"Deli Recep"},{"key":"…","nickname":"Kör Recep"}]}}
```

Stream (JSONL). Each line has `type: "event"`, `event`, `seq` and the chat or object it concerns. The last line is always `event: "end"`, with `reason` and, on failure, `error`. The process exit code matches it.

```json
{"v":1,"type":"event","event":"sent","seq":0,"chat":"c869bf65:a1b2","messageId":"m-7f3"}
{"v":1,"type":"event","event":"state","seq":8812,"chat":"c869bf65:a1b2","state":"running"}
{"v":1,"type":"event","event":"item","seq":8813,"chat":"c869bf65:a1b2","ui":2,"item":{"at":41,"kind":"tool","title":"npm test","status":"running"}}
{"v":1,"type":"event","event":"permission","seq":8820,"chat":"c869bf65:a1b2","permission":{"id":"p-19","title":"Run rm -rf build","options":[{"id":"o1","kind":"allow_once","label":"Allow"},{"id":"o2","kind":"reject_once","label":"Reject"}]}}
{"v":1,"type":"event","event":"end","seq":8820,"chat":"c869bf65:a1b2","reason":"permission","error":{"code":"permission","exit":6,"messageId":"m-7f3"}}
```

- `item` objects are exactly `schema/chat-items.json` (05 §6.3). `ui` carries that schema's version (today's `PHONE_UI`), so a script can tell when item kinds changed.
- Times are integers in **ms since the epoch** (as v2: `lastSeen`, `expires`). Durations are `…Ms`, sizes are bytes, paths are absolute strings. Non-UTF-8 paths are lossy, plus `pathBytes` (base64) when lossy.
- `seq` is one event counter for the whole hub, the same for every client. It rises for the life of the hub process. `status` and `welcome` carry an `epoch`, so a client can tell that the hub restarted and its `seq` started again.

### 4.2 Versioning rules

1. `v` is the **major** of `schema/cli-output.v1.json`. It starts at **1**, which is v2's existing v1 contract, extended.
2. **Additive changes keep `v`**: new fields, new document types, new `event` kinds, new values in documented open enums (`state`, `kind`, `reason`). Consumers must ignore unknown fields and values. The docs and the schema say so (`"x-open-enum": true`).
3. **Breaking changes bump `v`**: removing, renaming or retyping a field, or making an optional field mean something else. The CLI then keeps the old shape behind `--json-version 1` for **at least 12 months and two minor releases**. `FAUSTIAN_JSON_VERSION=1` pins it for a whole CI setup.
4. **Enforced in CI**: `schema-compat` diffs the release's schema against the last released one and fails on any removal or type change while `v` is unchanged. `golden` validates every JSON output in the golden corpus against the schema.
5. The **text output is not a contract**. It may change in any release, and scripts must use `--json`. That is said in `--help` and the docs (as [clig.dev](https://clig.dev/) recommends).

### 4.3 The schema file

`schema/cli-output.v1.json` is JSON Schema 2020-12 ([spec](https://json-schema.org/draft/2020-12)). It is **generated from the Rust output types** with `schemars` ([docs.rs/schemars](https://docs.rs/schemars)) and checked in, so the code and the schema cannot drift. Each document type is a `$defs` entry keyed by `type`:

```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "$id": "https://faustian.dev/schema/cli-output.v1.json",
  "oneOf": [{"$ref": "#/$defs/chat.list"}, {"$ref": "#/$defs/error"}, {"$ref": "#/$defs/event"}],
  "$defs": {
    "envelope": {"type": "object", "required": ["v", "type"], "properties": {"v": {"const": 1}, "type": {"type": "string"}, "ok": {"type": "boolean"}}},
    "chat.list": {"allOf": [{"$ref": "#/$defs/envelope"}], "required": ["chats"], "properties": {"type": {"const": "chat.list"}, "chats": {"type": "array", "items": {"$ref": "#/$defs/chatSummary"}}}},
    "error": {"allOf": [{"$ref": "#/$defs/envelope"}], "required": ["ok", "error"], "properties": {"ok": {"const": false}, "error": {"type": "object", "required": ["code", "message", "exit"]}}}
  }
}
```

v2's `schema.json` keys map to v3 `type`s one to one: `status`→`status`, `chats`→`chat.list`, `show`→`chat.show`, `permissions`→`perm.list`, `accounts`→`account.list`, `projects`→`project.list`, `jobs`→`job.list`, `job`→`job.show`, `job.run`→`job.run`, `runs`→`run.list`, `run`→`run.show`, `run.ended`→`run.ended`, `event.*`→`event`, `error`→`error`. Every field v2 required stays required in v3. A test loads v2's `schema.json` and checks each v3 output against it.

### 4.4 Exit codes

**This is the one exit-code table for every `faustian` command** (plan/12 §1). 03-deep, 04-deep, 05-deep and 08-deep point here. Rows 12 and 13 and the extra words were added in plan/12 from the other topics.

| Code | Word(s) in `error.code` | Meaning | v2? |
|---|---|---|---|
| 0 | — | done (also `follow` ended by Ctrl+C, as v2) | yes |
| 1 | `failed`, `not-available`, `gone`, `io`, `unknown-op`, `rate-limited`, `too-large`, `internal`, `stalled`, `bad-signature`, `no-space` | failed: the hub, a window or an agent reported an error. Also "differences found" for `diff --exit-code` and `changes list --exit-code` (git's convention) | yes |
| 2 | `usage` | wrong usage | yes |
| 3 | `not-running`, `disconnected`, `draining` | `faustiand` not reachable, or it went away, or it is upgrading (`retryAfterMs`) | yes |
| 4 | `no-chat`, `no-account`, `no-folder`, `no-job`, `no-run`, `no-device`, `no-container`, `no-machine`, `no-card`, `no-option`, `no-choice`, `no-file`, `no-item`, `no-hunk`, `no-term`, `no-pane`, `no-action`, `ambiguous` | not found, or more than one match | yes |
| 5 | `not-allowed`, `needs-confirmation`, `refused`, `unauthenticated`, `needs-terminal-there`, `managed`, `fs-denied`, `ledger-newer`, `no-before-blob` | not allowed, or not confirmed (`managed`: a package manager owns updates) | yes |
| 6 | `permission` | a permission card is waiting (`--wait` with `--on-permission fail`) | yes |
| 7 | `skipped` | the job run was skipped | yes |
| 8 | `offline` | the other computer is offline | yes |
| 9 | `no-window` | the command needs the Faustian app open (headless hub); also `ui …` with no app attached | **new** |
| 10 | `protocol` | CLI and hub versions cannot talk (§5.4) | **new** |
| 11 | `conflict` | someone else acted first: card already answered differently, file changed since the hunk, a hunk depends on a later one, name taken, a job run is in progress | **new** |
| 12 | `limit` | the account hit its usage limit or balance; `error.detail.resetsAt` (05-deep §4.5) | **new** |
| 13 | `auth` | the account must sign in again (`faustian account login <A>`) | **new** |
| 124 | `timeout` | timed out (same as GNU `timeout`, [coreutils](https://www.gnu.org/software/coreutils/manual/html_node/timeout-invocation.html)); a `changes wait` that times out with hunks still pending reports `error.detail.pending` | yes |
| 130 | `interrupted` | Ctrl+C during a wait (not `follow`); the message was already sent, and its `messageId` is printed | **new** |

- **Pass-through:** `daemon run -- cmd`, `term wait` and `account login` exit with the child's own code. With `--json`, the last document says `"source":"child"`, so a script can tell a child's 4 from Faustian's 4.
- Before v3, v2 returned 3 for "no window". In v3, commands that v2 ran with a window now run with the hub only, so v2 scripts get 0 where they used to get 3, never the reverse.
- **Broken pipe** (`faustian chat list | head -1`): exit 0, quietly. Rust ignores SIGPIPE, so the writer sees `EPIPE`, and the output layer treats that as the end.
- The map from the hub's `code` to the exit code is one table in `faustian-cli/src/exit.rs`, tested against every code in `schema/ops.json`'s error list.

---

## 5. Architecture and interfaces (Rust)

### 5.1 Crates

```
crates/
  faustian-proto/        # shared with app + faustian-mcp + (later) Rust hub
    build.rs             # typify/codegen from schema/ops.json, events.json, chat-items.json
    src/{frame.rs, hello.rs, ops.rs (generated), events.rs (generated), items.rs (generated), error.rs}
  faustian-link/         # the client: transports, auth, calls, subscriptions, reconnect
    src/{transport/{unix.rs, npipe.rs, ssh.rs}, auth.rs, client.rs, stream.rs, discover.rs}
  faustian-cli/          # bin "faustian" (+ argv0 "faustian-mcp", "faustian-preview")
    src/main.rs  cli.rs (clap tree)  exit.rs  output/{text.rs, json.rs, table.rs, color.rs}
    src/cmd/{chat.rs, perm.rs, account.rs, project.rs, item.rs, changes.rs, job.rs, device.rs,
             docker.rs, browser.rs, preview.rs, computer.rs, phone.rs, mcp.rs, settings.rs,
             update.rs, daemon.rs, open.rs, introspect.rs, completion.rs, driver.rs}
    src/gen/ (generated simple commands, see 5.5)
    src/render/{item.rs, card.rs, diff.rs, qr.rs}   # port of link/render.js
  faustian-mcp-core/     # MCP server logic (05's faustian-mcp), linked into the same binary
  faustian-update/       # shared with the app's updater (08 §5)
  faustian-driver-client/  # feature "automation" only
  faustian-fakehub/      # test-only: scripted hub for golden tests
```

Dependencies (all MIT/Apache, `cargo-deny` allow-list): `clap` 4 (derive) ([docs](https://docs.rs/clap)), `tokio` (current-thread runtime, `net io-util time signal process`), `serde`/`serde_json`, `schemars`, `anstream`/`anstyle` (colour that respects `NO_COLOR` and Windows consoles), `qrcode` ([docs](https://docs.rs/qrcode)) for terminal QR, `sha2`/`hmac`, `windows-sys` (pipe owner checks), `rmcp` or hand-written JSON-RPC for MCP ([docs.rs/rmcp](https://docs.rs/rmcp)). No OpenSSL. SSH uses the system `ssh` binary, not a crate.

**Size and speed budget** (adopted as **B19** in 09, plan/12 §3; the MCP line is restated there for the one shared `faustian-mcp`):
- release binary ≤ 6 MB stripped per target;
- `faustian --version` ≤ 5 ms;
- `faustian chat list --json` with the hub warm ≤ 30 ms p95 on R-mac and ≤ 50 ms on R-win;
- `faustian-mcp` RSS ≤ 8 MB per chat (v2: ~50 MB, 05 §1).

### 5.2 Public interfaces (Rust-like signatures)

```rust
// faustian-proto
pub const PROTOCOL: u32 = 4;             // UI/Link protocol (05 §6.2.4)
pub const CLI_SCHEMA: u32 = 1;           // `v` in CLI output

#[derive(Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "lowercase")]
pub enum Frame {
    Hello(Hello), Welcome(Welcome), Auth(Auth), Call(Call), Result(CallResult),
    Event(Event), Bye(Bye),
}
pub struct Hello {
    pub role: Role,                      // Client for CLI and MCP; Ui for the app; Window/Runner legacy
    pub client: ClientInfo,              // { name: "faustian-cli", version, kind: ClientKind::Cli }
    pub protocol: u32,                   // what the client speaks (new in 4; absent = 3)
    pub token: Option<String>,           // chat token or outside-client token
    pub chat: Option<String>,            // FAUSTIAN_CHAT
}
pub struct Welcome { pub protocol: u32, pub features: Vec<String>, pub client: String,
                     pub nonce: Option<String>, pub epoch: u64, pub hub_version: String }
pub struct Auth { pub mac: String }      // hex HMAC-SHA256(cookie, nonce || client.name)
pub struct Call { pub id: u64, pub op: OpName, pub args: serde_json::Value }
pub struct CallResult { pub id: u64, pub ok: bool, pub data: Option<Value>,
                        pub code: Option<ErrorCode>, pub error: Option<String>, pub detail: Option<Value> }
pub struct Event { pub seq: u64, pub event: EventKind, pub chat: Option<String>, #[serde(flatten)] pub body: Value }

pub enum ErrorCode { NotRunning, NotConnected, Refused, NeedsConfirmation, NoChat, Ambiguous,
                     NotFound(Entity), Offline, Timeout, Conflict, NoWindow, Protocol, Failed, /* … */ }

// Generated per op from schema/ops.json:
pub trait Op { const NAME: &'static str; type Args: Serialize; type Out: DeserializeOwned;
               const GRANT: Grant; const ROUTABLE: bool; }
pub mod ops { pub struct ChatsList; impl Op for ChatsList { /* … */ } /* ~170 ops */ }

// faustian-link
pub enum Target { Local { home: PathBuf }, Socket(PathBuf), Pipe(String), Ssh(SshTarget) }
pub struct ConnectOpts { pub target: Target, pub name: &'static str, pub token: Option<String>,
                         pub chat: Option<String>, pub timeout: Duration, pub reconnect: bool }
pub struct Link { /* … */ }
impl Link {
    pub async fn connect(opts: ConnectOpts) -> Result<Link, LinkError>;     // hello → welcome → auth
    pub async fn call<O: Op>(&self, args: O::Args) -> Result<O::Out, LinkError>;
    pub async fn call_raw(&self, op: &str, args: Value, deadline: Option<Instant>) -> Result<Value, LinkError>;
    pub async fn subscribe(&self, filter: EventFilter) -> Result<EventStream, LinkError>;  // events.subscribe
    pub async fn follow(&self, chat: &str, since: Option<u64>) -> Result<EventStream, LinkError>;
    pub fn hub(&self) -> &Welcome;
}
pub enum LinkError { NotRunning, Disconnected, Timeout, Protocol { hub: u32, ours: u32 },
                     Unauthenticated, Hub { code: ErrorCode, message: String, detail: Option<Value> }, Io(io::Error) }
pub fn discover(home: &Path, channel: Channel) -> Target;  // socket/pipe path, v2 rule (platform.js:23-29)

// faustian-cli
pub struct Ctx { pub out: Output, pub link: OnceCell<Link>, pub flags: Global, pub caller_env: CallerEnv }
pub enum Output { Text { color: bool, quiet: bool }, Json { version: u32, fields: Option<FieldSel> } }
impl Output {
    pub fn doc<T: Serialize + Documented>(&self, value: &T) -> io::Result<()>;    // adds v, type, ok
    pub fn event<T: Serialize>(&self, ev: &T) -> io::Result<()>;                  // JSONL line
    pub fn note(&self, msg: impl Display);                                        // stderr unless quiet
}
pub struct CliError { pub exit: Exit, pub code: &'static str, pub message: String, pub data: Option<Value> }
#[repr(u8)] pub enum Exit { Ok=0, Failed=1, Usage=2, NotRunning=3, NotFound=4, NotAllowed=5,
                            Permission=6, Skipped=7, Offline=8, NoWindow=9, Protocol=10, Conflict=11,
                            Timeout=124, Interrupted=130 }
pub trait Documented { const TYPE: &'static str; }   // the schema id, e.g. "chat.list"
```

### 5.3 Names are resolved by the hub

- Every op arg that names an object accepts a **handle**. For a chat that is the key, a nickname, the nickname's last word, a unique prefix, or a session id; for accounts, folders, jobs and devices it is the rules in `faustian.js:318-353`, `jobs/ops.js` and `devices` (UDID / AVD / name + runtime).
- The hub returns `code: "ambiguous"` with `detail.candidates`, or `not-found` with `detail.entity`. The CLI only adds one local step: a folder arg that is an existing **local** path is made absolute before the call. It is never made absolute with `-m`, where the folder is the other computer's (v2 `theirFolder`).
- This moves `resolveChat` and `resolveAccount` from v2's CLI into the hub's `resolve` module (ported once to Rust with the hub). MCP, the phone, voice and the CLI then agree.

### 5.4 Version negotiation

- The CLI sends `protocol: 4`. The hub answers `welcome.protocol`.
- **Hub newer (5+):** fine. New ops are unknown to this CLI, but `faustian call` reaches them.
- **Hub older but ≥ 3** (a v2 hub during the move): the CLI works in **v2 mode**. It uses only ops that v2's hub has, does client-side resolution (kept in `faustian-cli/src/compat_v2.rs` until P5) and maps errors by v2's regex table. Commands that need v3 ops exit 10 with "this Faustian is version 2; update it or use its own faustian command".
- **Hub < 3 or garbage:** exit 10.
- `features` gate optional areas (`docker`, `devices`, `browser`, `changes`, …). A missing feature → exit 1, word `not-available` (v2 word).

### 5.5 Generated commands

About 60% of ops are "one op, flat args, a list or object out" (devices, docker reads, items, settings). For those, `schema/ops.json` carries a `cli` block:

```json
{ "name": "docker.logs", "grant": "read", "tier": "read",
  "cli": { "path": ["docker", "logs"], "positional": ["target"],
           "flags": { "tail": "tail", "grep": "grep", "stderrOnly": "stderr" },
           "stream": { "flag": "follow", "event": "docker.log" },
           "table": { "columns": ["time", "stream", "line"] } } }
```

`faustian-cli/build.rs` generates clap subcommands and a default text table from these blocks. Hand-written commands (`chat follow`, `chat send --wait`, `perm watch`, `phone pair`, `computer accept`, `daemon *`, `open`, `docker shell`, `account login`, `changes diff`) override the generated ones by path. The coverage test (§1 rule 1) checks that every op is generated, hand-written, or `none` with a reason.

---

## 6. Auth and permissions

### 6.1 Local socket

| Layer | v2 | v3 |
|---|---|---|
| File permissions (Unix) | socket `0600` in a `0700` folder (`platform.js:48-52`) | same; `faustiand` refuses to start if the folder's owner is not the user, or its mode is wider |
| Peer check (Unix) | none | `faustiand` (Rust part, or a small native helper while the hub is Node) reads `SO_PEERCRED` (Linux) or `getpeereid` (macOS) and drops other UIDs ([unix(7)](https://man7.org/linux/man-pages/man7/unix.7.html), [getpeereid](https://man.freebsd.org/cgi/man.cgi?query=getpeereid)). Until the hub is Rust, file permissions plus the cookie are enough. |
| Windows pipe | predictable name; default DACL (Everyone may read) | the pipe is created with an **explicit DACL for the current user SID only** (Rust launcher/helper, or the hub once it is Rust). The **CLI checks the server's owner** with `GetNamedPipeServerProcessId` → process token SID = ours, before sending anything. That defeats squatting ([MS docs](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-getnamedpipeserverprocessid)). |
| Cookie | none | `faustiand` writes 32 random bytes to `<home>/remote/local.cookie` (`0600`; user-only ACL on Windows) at each start. `welcome` carries a `nonce`. Every local client answers `auth{mac: HMAC-SHA256(cookie, nonce ‖ client.name)}`. A wrong or missing MAC → `bye{code:"unauthenticated"}` → exit 5. Works the same for the Node hub (Node has `crypto.createHmac`), and a squatter learns nothing it can replay. |

**Caller kinds and grants** (unchanged from v2 `remote/agents.js`, plus one new kind):

| Caller | How the hub knows | Grants |
|---|---|---|
| **terminal** (the user) | cookie OK, no token, no `FAUSTIAN_CHAT` | `TERMINAL_GRANTS`: read, message, start, permissions, jobs, jobsAdmin, control, items, projects, devices, docker, **+ browser** (new, `--chat` required), **+ settings, phones, computers, mcpClients, daemon** (new, terminal-only) |
| **agent** | `FAUSTIAN_CHAT_TOKEN` (or `FAUSTIAN_CHAT`) | `AGENT_GRANTS` (read, message, start, items, jobs, browser) under `agentsIf` settings. Never `permissions` or `control` on its own chat. |
| **outside client** | `FAUSTIAN_TOKEN` / `FAUSTIAN_MCP_TOKEN` (`clients.json`) | What the user ticked (`DEFAULT_GRANTS`: read, message) |
| **remote computer** | peer link (WIRE 1) | levels none < see < steer < start (`link/machines.js`) |
| **ssh terminal** (new, §6.3) | cookie OK through the SSH bridge | the same as terminal on that computer: SSH *is* the user |

**The known hole, stated plainly** (as v2's plan did): any process of the same user can read the cookie, agents included. An agent that clears `FAUSTIAN_CHAT_TOKEN` and runs `faustian perm allow` on its own card becomes "the terminal". The env guard stops mistakes, not a determined agent. The real boundary is the agent's own permission to run shell commands. v3 adds two optional tightenings (Q3):
- `faustian.cli.confirmControl` = `always`: `control`, `permissions` and destroy-tier calls from a **non-TTY** terminal caller need a click in the app or on the phone.
- The hub refuses `permission.answer` from any process whose parent chain contains an agent process it started. The Rust hub can check PIDs; this is best-effort.

### 6.2 Scoped tokens for CI and scripts

- `faustian mcp clients add --name ci --grant read --grant message --grant start` prints a token once (v2 stores only the hash, `remote/agents.js` `hashOf`).
- Setting `FAUSTIAN_TOKEN` makes every CLI call run as that client, with only those grants. Use it when a CI script or a third-party tool should not get full terminal power on a shared dev box.

### 6.3 Remote computers

Two paths, both reusing existing trust. Neither opens a new port.

1. **Paired computers (`-m desktop`)**: v2's model unchanged. The CLI talks to its **local** hub, which routes `ROUTABLE` ops to the peer over WIRE 1. The peer enforces its grants. Offline → exit 8, or `--queue` for `chat send` (outbox). Works for chats, projects, accounts and starting agents (with `start`). Docker, devices, settings and daemon are **not routable** in 3.0 (`link/machines.js` `OP_GRANT`); exit 5, word `not-allowed`, with "use -H ssh://…".
2. **SSH (`-H ssh://user@build-box`)**: the CLI runs `ssh -T user@build-box faustian daemon dial-stdio`, which connects to that machine's local socket and copies bytes both ways. This is the same model as Docker's `DOCKER_HOST=ssh://` and `docker system dial-stdio` ([Docker docs](https://docs.docker.com/engine/security/protect-access/)), which v2's Docker client already speaks (`docker/api.js`). Auth is the user's SSH key. The far side answers the cookie challenge itself (`dial-stdio` reads the cookie locally and injects `auth`), so the cookie never crosses the wire. Every command works, Docker and devices included. The remote side needs `faustian` on PATH; if it is missing, exit 3 with "install faustian on build-box". `FAUSTIAN_HOST` makes it the default for a shell.

Phones never use the CLI. A headless machine pairs phones with `faustian phone pair` (§11).

### 6.4 Confirmations

| Action | TTY | Script (`--yes`) | Also asked in the app/phone |
|---|---|---|---|
| automatic mode, auto-approve on | type the nickname (v2) | required | yes, unless `faustian.cli.unattendedAutoApprove` (v2 setting) |
| docker destroy tier, `device erase/delete`, `job rm`, `account remove`, `computer revoke`, `phone revoke`, `changes reject --all` | y/N | required | Docker destroy and device erase: **always**, a person (`docker/ops.js`, `device.erase confirm: 'always'`). On a headless machine the card goes to paired phones, and `faustian perm watch` on that machine can answer it. |
| `daemon stop` with active runs | y/N | `--force` | no |
| `update apply` | y/N | required | no |

---

## 7. Streaming: follow, wait, permissions

### 7.1 Follow and send --wait

The v2 `Printer` logic (`faustian.js:488-555`) is ported unchanged in behaviour:
- items are keyed by `at`;
- an answer streams as appended text;
- a turn's start is printed before its items, and its end after them;
- subscribe first, read second, so nothing in between is lost.

v3 adds `seq` for exact resume and `--until`.

```mermaid
sequenceDiagram
  participant U as user shell
  participant C as faustian CLI
  participant H as faustiand
  participant A as agent (ACP)
  U->>C: faustian chat send Recep "run tests" --wait --json
  C->>H: hello{role:client, protocol:4} 
  H-->>C: welcome{protocol:4, nonce, epoch}
  C->>H: auth{mac}
  C->>H: call chat.follow{chat:"Recep"}  (resolved by hub → key K)
  H-->>C: result{ok, data:{key:K, seq:8800}}
  C->>H: call chat.read{chat:K, limit:20}
  C->>H: call chat.send{chat:K, text}
  H->>A: session/prompt
  H-->>C: result{ok, data:{messageId:m-7f3, status:"started"}}
  C-->>U: {"event":"sent","messageId":"m-7f3"}
  A-->>H: session/update (tool call, text…)
  H-->>C: event chat.update{seq:8812.., items, state:running}
  C-->>U: {"event":"item",...} lines
  A->>H: session/request_permission
  H-->>C: event permission.opened{seq:8820, card p-19}
  alt --on-permission fail (script default)
    C-->>U: {"event":"end","reason":"permission","error":{exit:6,messageId}}
    Note over C: exit 6
  else ask (TTY default)
    C-->>U: "Allow once [y], always [a], reject [n], leave [Enter]?"
    U->>C: y
    C->>H: call permission.answer{chat:K, item:p-19, option:o1}
  else wait
    Note over C: keeps waiting; app, phone or another CLI answers
  end
  A-->>H: end of turn
  H-->>C: event reply{messageId:m-7f3, reply}
  C-->>U: {"event":"end","reason":"replied","reply":"..."}
```

`--on-permission reject` is new and safe for unattended CI: every card is rejected, the agent goes on without the action, and the run ends with whatever it could do. There is deliberately **no** `--on-permission allow`. A script that wants that sets automatic approval explicitly (`chat start --mode …` with `--yes`), which goes through the confirmation in §6.4.

### 7.2 Answering a card from another terminal

```mermaid
sequenceDiagram
  participant S as script (CI)
  participant T as user terminal 2
  participant H as faustiand
  S->>H: chat send K "deploy" --wait --on-permission wait
  H-->>S: event permission.opened{card p-21}
  T->>H: faustian perm wait --json   (events.subscribe kinds=[permission.opened])
  H-->>T: {"type":"perm.wait","permission":{chat:K,id:p-21,...}}  exit 0
  T->>H: faustian perm allow K --card p-21
  H-->>T: result{ok, decidedBy:"terminal", option:o1}  exit 0
  H-->>S: event permission.closed{p-21, option:o1}
  H-->>S: event reply → end  exit 0
  Note over T,H: if the phone answered first: perm allow → exit 11 conflict, detail.option = winner
```

`perm watch` is a small approval console for a TTY. It prints each new card across chats (or the given ones) as it opens and asks `[y]es once / [a]lways / [n]o / [s]kip`. The answer goes out at once; the first answer wins, as for phones (05 §3.4). With `--json` and no TTY it is the same as `events --kind permission.opened --kind permission.closed`.

### 7.3 Hub-wide events (new op `events.subscribe`)

`events.subscribe{kinds?: [..], chats?: [..], since?: seq}` → a result with the current `seq`, then events. Event kinds (in `schema/events.json`):

`chat.added`, `chat.gone`, `chat.state`, `chat.update` (followed chats only), `permission.opened`, `permission.closed`, `reply`, `changes.updated`, `job.run.started`, `job.run.ended`, `job.needsYou`, `device.state`, `device.run`, `docker.state`, `computer.online`, `computer.offline`, `computer.pairAsk`, `phone.paired`, `phone.pairAsk`, `update.available`, `hub.quitting`, `resync`.

The hub keeps a **ring buffer of the last 10,000 events** (or 5 MB). `since` replays from it; if `since` is older than the buffer, the hub sends `resync` and the client re-reads state.

### 7.4 Huge chats and slow consumers

- `chat show` pages: `--last N` (≤ 100), `--before AT`. `--all` walks pages backwards and prints oldest-first, streaming, so memory stays bounded at one page.
- Texts are cut at `--max-chars` (default 4000 for `show`, 20000 for `follow`, as v2). `--full` asks for uncut text, page by page.
- `chat export` writes JSONL item by item; a 50,000-item chat is never held in memory.
- **Backpressure:** if stdout blocks (the pipe is full), the CLI stops reading the socket. The hub buffers up to 1 MB per client, then drops that client's queue and sends `resync`. Other clients are never slowed. The CLI then re-reads from the last `at` it printed.
- Rate limit: v2 allows 30 calls in 10 s per connection (`hub.js` `onClientMessage`). For **terminal** callers v3 raises it to 120 per 10 s, as v2's plan proposed. Events don't count.

---

## 8. `faustian` as a tool for agents

### 8.1 Through MCP

- `faustian-mcp` (05 §4) is **the same binary**. The hub starts it per chat as `faustian mcp serve` (or via the argv0 name `faustian-mcp`), with `FAUSTIAN_CHAT_TOKEN` set.
- Tools are generated from the same `schema/ops.json` rows that have `tool` names (v2 `link/ops.js` `tool`). So MCP tools and CLI commands cannot disagree.
- One binary means one build, one signature and one update, and ~4 MB on disk instead of two.
- RSS per chat stays small, because the MCP path never touches clap or the renderers. Target ≤ 8 MB (§5.1).
- Outside MCP clients: `faustian mcp config claude-desktop --write` writes the config with the stable launcher path `~/.faustian/bin/faustian-mcp` (08 §6, unchanged path).

### 8.2 Through the shell

Agents run commands. The hub sets, for every agent:
- `FAUSTIAN_CHAT`, `FAUSTIAN_CHAT_TOKEN` (v2);
- `FAUSTIAN_AGENT=1`, which turns off TTY prompts (they fail with exit 5, never hang) and colour;
- `PATH` with the bundled `faustian` first, so an agent always reaches the CLI of *this* Faustian, Preview or stable.

What agents need, and the CLI gives:
- **Discovery:** `faustian help --json` (the whole tree), `faustian schema`, and `faustian help --agents`: a 60-line page with the 15 commands an agent most often needs, the exit codes and "always use --json".
- **No hangs:** non-TTY means no prompts. `--wait` has `--timeout`. `--on-permission` defaults to `fail` without a TTY.
- **Stable parsing:** `--json`, `--fields` to keep the context small, and `--quiet`.
- **The same limits as MCP:** grants are checked by the hub for the agent's token, whichever path it uses. An agent cannot do more through the shell than through MCP (except by stripping its token, see §6.1).

Example an agent can run: `faustian chat send Temel "review src/api.rs" --wait --timeout 600 --json --fields reply`.

### 8.3 Shell completions

- **One dynamic engine:** hidden `faustian __complete <words…>` returns candidates, one per line with an optional `\t` description. This is the cobra model ([cobra completions](https://github.com/spf13/cobra/blob/main/site/content/completions/_index.md)) and v2's `__complete`.
- The scripts for bash, zsh, fish, PowerShell and elvish are thin templates that call it. That keeps static subcommands and flags (from the clap tree) and dynamic values (chats, accounts, projects, jobs, runs, devices, containers, computers, phones, settings keys, card ids for `perm allow --card`) in one place.
- Dynamic values ask the hub with a **300 ms budget** and give nothing when it is not running (v2: 1.5 s, `faustian.js:908-910`). They never auto-start anything.
- Chat names offer the nickname's **last word**, which needs no quoting (v2 bash rule).
- **Installed by packages:** Homebrew (`bash_completion`, `zsh_completion`, `fish_completion` from the cask/formula), deb (`/usr/share/bash-completion/completions/faustian`, `/usr/share/zsh/vendor-completions/_faustian`, `/usr/share/fish/vendor_completions.d/faustian.fish`), snap (completer). Windows prints `faustian completion powershell | Out-String | Invoke-Expression` for `$PROFILE`. `faustian doctor` reports whether completion is set up.

---

## 9. Review and accept from the CLI (an interface the editor must agree to)

The P2 "agent review" (04 §3.9–3.10) lives in the app's editor in the round-1 plan: change sets from ACP tool calls plus the file watcher, with Accept · Reject · Ask per hunk. **For the CLI and the phone to accept or reject, the change-set index must live in `faustiand`**, which sees every ACP tool call anyway. Proposal (to be agreed with 04-deep and 05-deep):

- **The hub keeps change sets:** per chat, a list of `{set_id, chat, files:[{path, base_hash, base_blob, hunks:[{id, old_range, new_range, status}]}]}`. It builds them from tool calls (`{path, oldText, newText}`) and its own file watcher on the chat folder. Bases are stored in `<home>/changes/<set>/`, so a crash loses nothing (04 Q46 asked for a serialisable model; this is it).
- **The app subscribes** (`changes.updated`). It draws hunks over its rope with anchors, and may refine them, but the hub's hunk ids are the shared names.
- **`changes accept`** marks hunks accepted. Content stays as it is; there is no `git add` by default (00 Q42).
- **`changes reject`** writes the reverse patch **only if the file still matches the hunk's new text**. Otherwise exit 11 `conflict`, listing the hunks that could not be reverted.
  - If the file is open in the app with unsaved edits, the hub sends `changes.applyRequest` to the `ui` client, and the app applies the reject to its buffer, so the user's unsaved text is never overwritten from outside.
  - With no app open, the hub writes the file atomically (temp + rename).
- **`changes ask --hunk H "why?"`** sends the agent a message quoting the hunk (path, range, text).
- **`changes diff`** prints a unified diff (colour on a TTY), so `faustian changes diff Recep | less -R` works on a server.

If 04-deep keeps change sets app-only, the CLI form degrades to `changes list/diff` through a `ui` round trip, `accept/reject` need the window (exit 9), and **headless review is lost**. This plan recommends against that (Q1).

---

## 10. Settings, updates, daemon life cycle

- **Settings:** one store with a schema (00 P1 deliverable 2), file `<home>/settings.json` (user) and `.faustian/settings.json` (project). `faustiand` owns writes, through `settings.set`, so the app, the CLI and the phone never race on the file. The app watches the file and the `settings.changed` event.
  - `settings set` validates against the schema: a type error → exit 2 with the expected type.
  - Settings that weaken safety (`faustian.cli.unattendedAutoApprove`, `jobs.agentsMayRun`, `browser.agents`, `projects.agentsMayCreate`) need `--yes`, and agents can never set them (`control` grant).
- **Updates:**
  - `update check|apply` uses the `faustian-update` crate (Ed25519 manifest, 08 §5) **directly**, with no hub needed. `apply` downloads, verifies and stages; the app swaps on its next start.
  - For a headless install, `apply` swaps the server bundle and `--restart-daemon` restarts `faustiand`; chats resume via `session/load`.
  - Installs owned by a package manager (Homebrew, apt, snap, winget/Store) **refuse `apply`** with exit 5, word `managed`, and a hint (`brew upgrade faustian`). The updater already knows its install kind (08).
- **Version skew:** CLI and hub ship together. After an app update, an old hub may still run. `faustian status` shows `hub outdated, restart with: faustian daemon restart` and keeps working (§5.4).

## 11. Phone pairing and computers on a headless machine

```mermaid
sequenceDiagram
  participant T as ssh terminal on server
  participant C as faustian CLI
  participant H as faustiand (server)
  participant P as phone app
  T->>C: faustian phone pair --via tunnel
  C->>H: call phone.access{on:true, via:"tunnel"} then phone.pair{}
  H-->>C: result{link:"faustian-phone:…", expires, addresses}
  C-->>T: QR code (Unicode half blocks) + link text + "expires in 5 min"
  P->>H: pair (handshake v1, PHONE_API 3)
  H-->>C: event phone.pairAsk{name:"Pixel", compare:"482 913"}
  C-->>T: "Pixel shows 482 913. Allow? [y/N]"
  T->>C: y
  C->>H: call phone.answer{ask, ok:true}
  H-->>C: event phone.paired{name}
  C-->>T: "Paired with Pixel."  exit 0
```

- The QR code is drawn with `qrcode` in two-rows-per-character half blocks. `--no-qr` prints only the link. In JSON mode the QR is omitted and the link is in the document.
- Computers work as v2's `machine accept/add` (`cli/machines.js`): `computer accept` prints a link and answers the `pairAsk`; `computer add <link>` pairs from here.

---

## 12. Compatibility with the v2 CLI

**Promise:** every v2 command line that worked keeps working, with the same exit codes and JSON fields. v2 commands become **aliases** of canonical v3 commands, listed in `faustian help --all` and hidden from the short help. They are never removed.

| v2 command | v3 canonical | Changes |
|---|---|---|
| `status` | `status` | + fields; read-only, never launches (same) |
| `chats [--waiting] [--tool] [--folder] [--window] [--all-machines]` | `chat list` | + `--state` |
| `show <chat> [--last N]` | `chat show` | + `--before --all --full` |
| `follow <chat> [--last N] [--until idle]` | `chat follow` | + `--until end\|permission`, `--since`, reconnect |
| `permissions [<chat>]` | `perm list` | — |
| `accounts` | `account list` | + `--usage` |
| `projects` | `project list` | — |
| `send <chat> <text>\|- [--stdin] [--attach] [--queue] [--wait] [--timeout] [--on-permission]` | `chat send` | + `--steer`, `--on-permission reject`; Ctrl+C → 130 |
| `stop <chat>` | `chat stop` | — |
| `start --account A [--folder] [--prompt] [--continue] [--wait] [--timeout] [--on-permission]` | `chat start` | + `--prompt-file --nickname --mode --model`; no window needed |
| `allow\|reject\|decide <chat> …` | `perm allow\|reject\|decide` | + exit 11 on conflict |
| `mode\|model\|effort <chat> [value] [--yes]` | `chat mode\|model\|effort` | — |
| `auto-approve <chat> on\|off [--yes]` | `chat auto-approve` | — |
| `machines` / `machine accept\|add\|grants\|revoke\|rename\|access` | `computer list` / `computer …` | identical flags |
| `jobs`, `job …`, `runs`, `run …` | `job list`, `job …`, `run list`, `run …` | `job edit` gains `--set` |
| `open [path]`, `faustian <path>` | `open` | + `--line --new-window --wait` |
| `completion zsh\|bash\|fish` | `completion` | + `powershell`, `elvish` |
| `help [command]`, `--help`, `-h`, `--version`, `-v` | same | `-v` stays version at position 1 (v2), and means `--verbose` after a command |
| `__complete chats\|accounts` | `__complete …` | old form kept |
| `__jobs-tick`, `__mcp-server` (Store `launch.js`) | `daemon tick`, `mcp serve` | hidden aliases kept |
| `-m X` before the command | same | — |
| env `FAUSTIAN_MACHINE`, `FAUSTIAN_LAUNCH`, `FAUSTIAN_LAUNCH_COMMAND`, `FAUSTIAN_EDITOR`, `FAUSTIAN_CHAT(_TOKEN)`, `FAUSTIAN_MCP_TOKEN`, `NO_COLOR` | same | `FAUSTIAN_LAUNCH_COMMAND` kept for tests and snaps |

**Dispatch rule** (v2, `cli/faustian:72-80`): if the first word is a command or alias, run the CLI; otherwise open the app with the arguments. v3 adds new nouns (`chat`, `agent`, `account`, `project`, `item`, `plan`, `review`, `changes`, `device`, `docker`, `browser`, `preview`, `computer`, `phone`, `mcp`, `settings`, `update`, `daemon`, `usage`, `doctor`, `events`, `call`, `schema`, `whoami`, `version`, `driver`, `bench`, `perm`, `job`, …). A folder with one of those names now needs `./` (`faustian ./docker`). To soften this, when the first word is a **new** noun, it is the only argument, and a directory of that name exists in the current folder, the CLI runs the command and prints on stderr: `(to open the folder ./docker in Faustian, run: faustian ./docker)`.

**Identity:** during P1–P3 the binary is `faustian-preview` with root `~/.faustian-preview` (00 C5, 08 §2). `faustian` stays v2's command until P4. The channel is a build-time constant; `FAUSTIAN_HOME` overrides the root for tests. At P4 the v3 binary takes the `faustian` name, and `~/.faustian/bin/faustian-mcp` and `faustian-jobs` are rewritten to point at it (08 §6).

**Talking to a v2 hub:** see §5.4 (v2 mode, kept until P5).

---

## 13. Testing

### 13.1 Layers

| Layer | What | Tool | Lane |
|---|---|---|---|
| Unit | arg parsing (`Command::debug_assert`), exit map, renderers, JSON envelopes, field selection, QR, diff printer | `cargo nextest` | PR fast |
| Golden (CLI ↔ fake hub) | ~300 cases: each command × text/JSON × success/each error code. The fake hub replays recorded JSONL frames, so it is deterministic and needs no Node. | `trycmd` ([docs](https://docs.rs/trycmd)) for `.toml`/`.md` cases; `insta` ([insta.rs](https://insta.rs/)) for long text snapshots | PR fast |
| Schema | every JSON in the golden corpus validates against `schema/cli-output.v1.json`; v2's `cli/schema.json` checks pass; `schema-compat` against the last release | `jsonschema` crate | PR fast; release |
| Ops coverage | every op in `schema/ops.json` has a CLI path or a `none` reason; every `tool` op has an MCP tool | Rust test | PR fast |
| Contract (CLI ↔ real `faustiand`) | v2's `test/cli.test.js` and `test/machines-cli.test.js`, re-pointed with `FAUSTIAN_CLI=<rust bin>` (10 §3: "black-box contracts") | Node test runner, as v2 | PR full |
| Headless functional (§13.3) | the CLI drives real scenarios on `faustiand` with stub agents, no window | trycmd scripts + `faustian-test` harness | PR full, 3 OSes |
| Platform | Windows: named pipe owner check, UTF-8 console (`SetConsoleOutputCP`), Ctrl+C (`SetConsoleCtrlHandler`), MSIX alias launch. macOS: link install. Linux: snap command, systemd user unit | scripted | PR full / nightly |
| Completions | generate each script; run bash `complete -p faustian`, zsh `compinit` plus a `_faustian` call, fish `complete -C`, PowerShell `Register-ArgumentCompleter` smoke | shell scripts | nightly |
| Perf | instruction counts of `--version`, `chat list --json` and a 5,000-item `chat show --all` against the fake hub (fail at +5%, 09 T1); wall time on R-machines (B19) | `iai-callgrind`-style | PR (counts), nightly (wall) |
| Install smoke | each package: install → `faustian --version` → `faustian doctor` → `daemon start` → stub chat via CLI → uninstall leaves nothing outside the root (10 §5) | per artifact | release |

### 13.2 Golden case format

```toml
# tests/cli/chat-send-permission.toml
bin.name = "faustian"
args = ["chat", "send", "Recep", "deploy", "--wait", "--json"]
env.add = { FAUSTIAN_SOCKET = "{fakehub}", NO_COLOR = "1" }
fakehub = "fixtures/send-then-card.jsonl"   # frames the fake hub plays
status.code = 6
stdout = """
{"v":1,"type":"event","event":"sent","seq":0,"chat":"w1:c1","messageId":"m1"}
{"v":1,"type":"event","event":"permission","seq":3,"chat":"w1:c1","permission":{...}}
{"v":1,"type":"event","event":"end","seq":3,"chat":"w1:c1","reason":"permission","error":{"code":"permission","exit":6,"messageId":"m1"}}
"""
```

The fixtures are **recorded from the real hub** by `faustian -vvv --record FILE` (test builds), then reviewed. When the hub's behaviour changes, re-recording shows up as a reviewed diff, never a bulk accept (10's agent rules).

### 13.3 The CLI as the functional-test driver

About half of 10's ~40 functional scenarios are about behaviour, not pixels: permission flows, jobs, accounts, computer links, phone pairing with a fake phone, review accept, Docker, devices. They run **headless through the CLI** on every PR, on all three OSes, with no GPU, no window and no driver flakiness:

```sh
# tests/scenarios/perm-allow-from-cli.sh   (run by the harness with a scratch FAUSTIAN_HOME)
faustian daemon start --wait-ready
faustian account add --tool stub --label a --stub-script "$FIX/ask-permission.stub" --json
faustian chat start --account stub/a --prompt go --wait --on-permission fail --json > out1.jsonl
test $? -eq 6
card=$(jq -r 'select(.event=="permission").permission.id' out1.jsonl)
faustian perm allow a --card "$card" --json | jq -e '.ok'
faustian chat wait a --json | jq -e '.reply == "done"'
grep -q '"option":"allow_once"' "$STUB_AGENT_LOG"       # what the system did (10 §3)
faustian daemon stop
```

- `--tool stub` exists only when `FAUSTIAN_TEST_TOOLS=1` (test builds and CI), and runs 10's stub agent script language.
- The same scenario then runs **with the app** in the E2E lane: `faustian driver wait --test-id perm-card` and `faustian driver click --test-id perm-allow` replace the `perm allow` line. One script proves both the hub flow and the UI.
- `faustian driver …` (cargo feature `automation`) is a thin client of 10's automation socket: `query`, `click`, `type`, `key`, `wait --event E --timeout S`, `island --eval JS`, `screenshot -o F`, `events`. Release CLIs are built without it, and the same CI grep that checks the app checks the CLI binary for the driver marker (10 §2).
- 10's Rust `Harness` uses `faustian-link` and `faustian-driver-client` as libraries. The CLI is a thin shell over the same crates, so a scenario can be written in Rust or in shell and behaves the same.
- **Parity rows** (`acceptance/v2-parity.yaml`) for every v2 CLI behaviour cite these golden and scenario ids: ~60 rows from `cli.test.js` and `machines-cli.test.js` `PASS` names.

### 13.4 What gets re-pointed from v2

| v2 test | v3 |
|---|---|
| `test/cli.test.js` (the CLI against nothing, a real hub with fake windows, and a fake Link hub) | Contract suite, `FAUSTIAN_CLI` = Rust bin. "Fake windows" become `ui` clients. |
| `test/machines-cli.test.js` | Contract suite, the same way |
| `test/link-hub.test.js`, `link-terminal.test.js` | Hub suites (05); the CLI reuses their fixtures for golden recordings |
| `cli/schema.json` | Kept as a v2-compat check next to `schema/cli-output.v1.json` |

---

## 14. Distribution: on PATH everywhere

| Channel | What lands on PATH | How | Phase |
|---|---|---|---|
| macOS app (DMG, own updater) | `faustian-preview` → P4 `faustian` | The binary is in `Faustian.app/Contents/MacOS/faustian`. First run (and Settings → "Command line") offers to link it into `~/.local/bin` (no admin), else `/usr/local/bin` with one admin prompt, as v2's `install.js`. A moved app leaves a broken link, which `doctor --fix` repairs. | P1 |
| Homebrew | `faustian` | Own tap ([Taps](https://docs.brew.sh/Taps)). **Cask** `faustian` (the app) with the `binary` stanza pointing at the bundled CLI ([Cask Cookbook](https://docs.brew.sh/Cask-Cookbook#stanza-binary)), plus completions. **Formula** `faustian-server` (CLI + `faustiand` + Node runtime, no GUI) for headless Macs and Linuxbrew. | P3 |
| Windows MSIX (Store) | `faustian.exe` | An app execution alias straight to the **Rust CLI exe** inside the package ([uap5:AppExecutionAlias](https://learn.microsoft.com/en-us/uwp/schemas/appxpackage/uapmanifestschema/element-uap5-appexecutionalias)). v2's C# launcher and `launch.js` disappear. Whether `faustiand` started from the alias breaks away from the container depends on spike S9. | P1 |
| winget | `faustian` | Manifest for the Store product (msstore source) and a **portable zip** of `faustian-server` for servers and CI (`InstallerType: portable`, `Commands: [faustian]`) ([manifest docs](https://learn.microsoft.com/en-us/windows/package-manager/package/manifest)). | P3 |
| Windows zip (non-Store) | `faustian.exe` | The installer or "Command line" button adds `bin\` to the user PATH through `[Environment]::SetEnvironmentVariable` (v2 rule: never `setx`). | P1 |
| Linux tarball | `faustian` | `install.sh` links `bin/faustian` into `~/.local/bin` (v2 `build/linux/install.sh`). | P1 |
| snap | `faustian` | The snap's app named like the snap is exposed as the bare command ([snap commands](https://snapcraft.io/docs/commands-and-aliases)); classic confinement (08). **No Preview snap:** plan/12 §5 keeps Linux Preview on the tarball (and deb from P3); the `faustian` snap is published at cutover. | P4 |
| apt (deb repo) | `/usr/bin/faustian` | `faustian` (app) and `faustian-server` debs built with `cargo-deb` ([cargo-deb](https://github.com/kornelski/cargo-deb)), with completions, man pages and `/usr/lib/systemd/user/faustiand.service`. | P3 |
| Container | `faustian` in the image | `faustiand` image (§2.4) | P2 |
| rpm | — | only on demand (00 Q28) | — |

**The server bundle (`faustian-server`)** holds `faustian` (also `faustian-mcp` by argv0), `faustiand` (Node SEA + hub JS), and the pinned Node used for the Claude/Codex adapters. About 40–45 MB compressed per arch (08's 39 MB Node + ~5 MB Rust). It is built in the same release workflow as the app, signed the same way, with its own manifest entry in the updater feed.

---

## 15. Mapping from v2 (every CLI file or feature → v3 home)

| v2 | v3 home |
|---|---|
| `cli/faustian.js` `COMMANDS`, `parse` | `faustian-cli/src/cli.rs` (clap derive) + generated commands (§5.5) |
| `faustian.js` `EXIT`, `CliError`, `fromHub` regexes | `exit.rs` table keyed by the hub's typed `code` (regexes only in `compat_v2.rs`) |
| `makeContext`, `table`, `render.painter` | `output/{text,table,color}.rs` |
| `resolveChat`, `resolveAccount`, `resolveFolder`, `theirChat`, `theirFolder` | hub `resolve` module (§5.3); the CLI keeps only "make local path absolute" |
| `ready`, `launchCommand`, `startEditor`, `launchAndWait` | `cmd/open.rs` + `daemon.rs` (auto-start rules §2.2) |
| `Printer`, `subscribe`, `cmdFollow` | `cmd/chat.rs` follow + `faustian-link::stream` (adds `seq` resume) |
| `finishWait`, `outboxWait`, `startWatch`, `onCard`, `pickOption` | `cmd/chat.rs` wait + `cmd/perm.rs` |
| `confirmAutomatic`, `askYesNo` | `prompt.rs` (TTY only; `FAUSTIAN_AGENT` turns it off) |
| `cmdCompletion`, `complete` | `cmd/completion.rs` + `__complete` engine |
| `cli/machines.js` | `cmd/computer.rs` |
| `jobs/cli.js` | `cmd/job.rs` |
| `cli/schema.json` | `schema/cli-output.v1.json` (generated) + kept compat check |
| `cli/faustian`, `cli/faustian.cmd` dispatchers | gone: one native binary dispatches |
| `cli/launch.js`, `build/windows/launcher.cs` | gone: the MSIX alias targets the Rust exe |
| `cli/install.js` | the app's "Command line" setting (Rust, `faustian-app/src/cli_install.rs`) + `faustian doctor --fix` |
| `link/client.js` | `faustian-link` |
| `link/ops.js` (+ sub-tables) | `schema/ops.json` with `cli` blocks (owned with 05-deep) → `faustian-proto` codegen |
| `link/render.js` | `faustian-cli/src/render/` |
| `link/modes.js` (which modes are automatic) | hub-side, exposed in `chat.option` results as `automatic: true` |
| `mcp-server/server.js` | `faustian-mcp-core` in the same binary (`faustian mcp serve`) |
| `mcp-server/clients.js` (snippets, wrapper path) | `cmd/mcp.rs` `config` + hub `mcpClients.*` |
| `jobs/tick.js` (`__jobs-tick`) | `faustian daemon tick` |
| `remote/hub.js` `onClientMessage` rate limit and audit | hub (unchanged rules; terminal limit raised to 120/10 s) |
| `docs/plans/faustian-cli.md` open items (`reveal`, stale link, README) | `chat reveal` (P1), `doctor --fix` (P1), docs (P2) |

---

## 16. Edge cases (summary)

| Situation | Behaviour |
|---|---|
| Hub not running | read-only: exit 3; work-creating: auto-start `faustiand`; `--launch` also opens the app |
| App not open, command needs it | exit 9 `no-window`; `--launch` opens it and continues (v2-like) |
| Old hub (v2) | v2 mode, or exit 10 with an update hint |
| CLI older than hub | works; unknown ops via `faustian call`; `status` notes "CLI older than hub" |
| Ambiguous name | exit 4 `ambiguous` with candidates in JSON and in text |
| Card answered by someone else first | exit 11 `conflict`, winner's option in `detail` |
| Reject on a changed file | exit 11 `conflict`; the other hunks are still processed; JSON lists both groups |
| Remote computer offline | exit 8; `chat send --queue` → outbox (v2) |
| Ctrl+C during `--wait` | exit 130; `messageId` printed; `chat wait --message` resumes |
| Ctrl+C during `follow` | exit 0, `end{reason:"interrupted"}` (v2) |
| Output piped to `head` | exit 0 quietly on EPIPE |
| Non-TTY prompt needed | exit 5 `needs-confirmation`, never hangs |
| Huge chat | paged, streamed, bounded memory (§7.4) |
| Windows console with a legacy code page | the CLI sets UTF-8 output for its own process; JSON is always UTF-8 |
| Turkish locale | human messages in English at P1, Turkish from P3 (`LANG=tr*` or the `faustian.language` setting); JSON, `error.code` and exit codes are never translated |
| Path with spaces or non-UTF-8 bytes | `OsString` end to end; JSON as §4.1 |
| Squatted Windows pipe | owner check fails → exit 5 `unauthenticated`: "another user owns Faustian's pipe" |
| Clock change during `--timeout` | monotonic clock (`Instant`) for every deadline |

---

## 17. Open questions for the owner

1. **Change sets in the hub** (§9): may the agent-review model live in `faustiand`, so review and accept work from the CLI, the phone and headless? → **Recommended: yes.** Otherwise headless review is lost.
2. **Headless as a supported product** (`faustian-server` bundle, container image, Homebrew formula, apt): from P2 (closed beta), or only after 3.0? → **Recommended: tarball and container at P2, Homebrew/apt/winget at P3.**
3. **Tightening for non-TTY terminal callers** (§6.1): add `faustian.cli.confirmControl` (`never` default, `always` asks in the app/phone for control, permissions and destroy calls)? → **Recommended: yes, default `never` (v2 behaviour); suggest `always` in the docs for shared machines.**
4. **`--on-permission reject` for CI**, with deliberately no `allow`: agreed? → **Recommended: yes.**
5. **SSH as the only direct remote transport** (no new TCP listener for the CLI)? → **Recommended: yes.** Paired computers keep `-m`.
6. **Noun–verb canonical tree, with v2 verbs as permanent aliases**, and the new nouns shadowing folders of the same name? → **Recommended: yes**, with the stderr hint (§12).
7. **One binary for CLI and MCP helper** (`faustian mcp serve` / argv0 `faustian-mcp`)? → **Recommended: yes**; it saves a build, a signature and disk.
8. **The terminal may drive an agent's browser pages** (`browser open/click --chat C`), which v2 kept for agents only? → **Recommended: yes**, for scripted demos and tests; the card shows "driven from the terminal".
9. **Turkish CLI messages** from P3, or English only? → **Recommended: Turkish from P3**, the same string tables as the app.
10. **Stub tool in shipped builds** behind `FAUSTIAN_TEST_TOOLS=1`, so users can write their own CI scenarios? → **Recommended: no in 3.0**; test builds only.

---

## Sources

- v2 code read: `extension/cli/{faustian.js, machines.js, schema.json, launch.js, install.js, faustian, faustian.cmd}`, `extension/jobs/{cli.js, ops.js}`, `extension/link/{ops.js, client.js, machines.js, browser.js}`, `extension/docker/ops.js`, `extension/remote/{agents.js, hub.js}`, `extension/platform.js`, `extension/test/cli.test.js`, `docs/plans/faustian-cli.md`.
- v3 plan files: `plan/00-master-plan.md`, `plan/05-agents-terminal-hub.md`, `plan/08-platforms-release.md`, `plan/09-performance-budgets.md`, `plan/10-testing.md`.
- Benchmark notes: `/tmp/v3-bench/11-cli/notes.md`.
- CLI design: https://clig.dev/ · https://no-color.org/ · https://jsonlines.org/ · https://cli.github.com/manual/gh_help_formatting · https://www.gnu.org/software/coreutils/manual/html_node/timeout-invocation.html
- Rust crates: https://docs.rs/clap · https://docs.rs/clap_mangen · https://docs.rs/trycmd · https://insta.rs/ · https://docs.rs/schemars · https://docs.rs/qrcode · https://docs.rs/rmcp · https://docs.rs/tokio/latest/tokio/net/windows/named_pipe/index.html
- Completions model: https://github.com/spf13/cobra/blob/main/site/content/completions/_index.md
- JSON Schema: https://json-schema.org/draft/2020-12
- Local IPC security: https://learn.microsoft.com/en-us/windows/win32/ipc/named-pipe-security-and-access-rights · https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-getnamedpipeserverprocessid · https://man7.org/linux/man-pages/man7/unix.7.html · https://man.freebsd.org/cgi/man.cgi?query=getpeereid
- Remote over SSH: https://docs.docker.com/engine/security/protect-access/
- Services: https://developer.apple.com/library/archive/documentation/MacOSX/Conceptual/BPSystemStartup/Chapters/CreatingLaunchdJobs.html · https://www.freedesktop.org/software/systemd/man/latest/loginctl.html
- Distribution: https://docs.brew.sh/Taps · https://docs.brew.sh/Cask-Cookbook#stanza-binary · https://learn.microsoft.com/en-us/windows/package-manager/package/manifest · https://learn.microsoft.com/en-us/uwp/schemas/appxpackage/uapmanifestschema/element-uap5-appexecutionalias · https://snapcraft.io/docs/commands-and-aliases · https://github.com/kornelski/cargo-deb

---

## New project tasks

Sizes: S ≤ 2 days, M 3–5 days, L 1–2 weeks (split before starting). "Depends on" names tasks here, or master-plan spikes and deliverables (S5, S8, S9, P1-4 = master §5 P1 deliverable 4, T-x = 10's test tasks).

| id | title (Turkish) | size | phase | depends on | acceptance criteria |
|---|---|---|---|---|---|
| CLI-0.1 | Rust CLI denemesi: hub soketine bağlan, `status` ve `chats --json` | S | P0 | S5 | A throwaway Rust binary connects to the Node SEA hub on macOS, Windows (pipe) and Linux. `status --json` and `chats --json` pass v2's `cli/schema.json` checks. `--version` ≤ 5 ms and `chats --json` ≤ 30 ms measured on this Mac and recorded. |
| CLI-0.2 | Ops tablosunu JSON şemasına dök ve Rust tiplerini üret | M | P0 | S5 | `link/ops.js` and its sub-tables are exported to `schema/ops.json` with the `cli` block field. `faustian-proto` codegen compiles. A test proves the JS table and the JSON have the same ops, grants and args. |
| CLI-0.3 | v2 CLI çıktılarının altın derlemini kaydet | S | P0 | — | The v2 CLI is run against a fake hub for every command × text/JSON × each error. Recorded stdout, stderr and exit codes are checked in as the v2 compat corpus. v2 `schema.json` is converted to a JSON Schema draft. |
| CLI-0.4 | Windows denemesi: MSIX takma adı, adlandırılmış boru, Ctrl+C, UTF-8 | S | P0 | S9 | An MSIX app execution alias starts the Rust exe. The pipe server owner check works. Ctrl+C gives exit 130. Turkish text prints correctly in cmd and PowerShell. Starting a hub from the alias is reported as broken away or not. |
| CLI-0.5 | Yerel kimlik çerezi ve meydan okuma tasarımı (Node hub prototipi) | S | P0 | S5 | The hub writes `local.cookie` (0600 / user ACL) and sends a nonce. A client with the right HMAC is accepted; a wrong one gets `bye unauthenticated`. A pipe-squatting test on Windows is refused by the client. |
| CLI-1.1 | `faustian-proto` ve `faustian-link` crate'leri (unix, boru, ssh) | M | P1 | CLI-0.2, CLI-0.5 | `Link::connect/call/subscribe/follow` work over the Unix socket, named pipe and `ssh … dial-stdio`. Reconnect with seq resume. Unit and integration tests pass against the Node hub on 3 OSes. |
| CLI-1.2 | Komut ağacı, genel bayraklar, yardım, sürüm, çıkış kodları | M | P1 | CLI-1.1 | The clap tree of §3 compiles with `debug_assert`. Every global flag and env var works. `help --json` emits the full tree. The exit table of §4.4 is unit-tested for every hub error code. |
| CLI-1.3 | Çıktı katmanı: tablo, renk, JSON zarfı, JSONL, `--fields`, EPIPE | S | P1 | CLI-1.2 | Every document has `v`, `type` and `ok`; errors go to stdout with `--json`. `NO_COLOR` is respected. `faustian chat list \| head -1` exits 0. The schema is generated with schemars and checked in. |
| CLI-1.4 | Okuma komutları: status, chat list/show, perm list, account list, project list | S | P1 | CLI-1.3 | The v2 compat corpus passes for these commands. Read commands never start the hub (exit 3). |
| CLI-1.5 | `chat follow` akışı: seq ile sürdürme, yeniden bağlanma | M | P1 | CLI-1.4, P1-4 | Port of v2's `Printer`: no item missed or printed twice while the app and a fake phone watch. Killing and restarting the hub mid-stream resumes with `[reconnected]`. A 5,000-item chat streams with bounded memory (≤ 20 MB RSS). |
| CLI-1.6 | Yönlendirme: chat send/start/stop/wait, `--wait`, `--on-permission` | M | P1 | CLI-1.5 | v2 `cli.test.js` send/start cases pass. `--on-permission reject` rejects every card. Ctrl+C → 130 with messageId, and `chat wait --message` resumes. No window is needed. |
| CLI-1.7 | İzin kartları: perm allow/reject/decide/wait/watch, çakışma | M | P1 | CLI-1.6, `events.subscribe` in hub | `perm wait` returns the first card across chats. A double answer gives exit 11 with the winner. `perm watch` answers on a TTY and never prompts without one. Golden cases for every path. |
| CLI-1.8 | Sohbet seçenekleri: mode/model/effort/auto-approve ve onaylar | S | P1 | CLI-1.4 | Typing the nickname is required on a TTY and `--yes` in scripts. An agent caller is refused (exit 5). v2 cases pass. |
| CLI-1.9 | İşler: job/run komutları (v2 uyumlu) | M | P1 | CLI-1.3 | All `jobs/cli.js` behaviours pass in the compat corpus. `job run --wait` maps outcomes to 0/1/7. `job edit --set` works non-interactively. |
| CLI-1.10 | Bilgisayarlar: computer komutları, `-m` yönlendirme, `-H ssh://` | M | P1 | CLI-1.1 | `machines-cli.test.js` passes against the Rust bin. `-m` routes `ROUTABLE` ops and gives 8 when offline. `-H ssh://localhost` runs every command on a second test home. |
| CLI-1.11 | Daemon: start/stop/run/status/logs, `--ephemeral`, servis kurulumu | L | P1 | P1-4 | `daemon run --ephemeral -- cmd` returns cmd's exit code and leaves no files. The service install works with launchd, systemd `--user` (+linger) and Task Scheduler, and survives logout/reboot in VMs. The hub lock stops a double start. |
| CLI-1.12 | Hesaplar ve kullanım: account add/remove/login/logout, usage | M | P1 | CLI-1.4 | `account login` runs the tool's login in the user's TTY with the account env. `--env-pass` stores only the variable name (checked on disk). `usage --by day --json` matches the token log fixtures. |
| CLI-1.13 | Tek ikili: `faustian mcp serve` / `faustian-mcp`, MCP istemci jetonları | M | P1 | CLI-1.1, 05 faustian-mcp | MCP tools are generated from `schema/ops.json`. `test/link-hub.test.js` MCP flows pass. RSS ≤ 8 MB per chat. `mcp clients add` prints the token once, and `FAUSTIAN_TOKEN` limits grants. |
| CLI-1.14 | Uygulamayı açma: `faustian <yol>`, `open`, `--launch`, Preview kimliği | S | P1 | CLI-1.2 | The dispatch rule of §12 holds, with the folder hint. `open --wait` works as `$EDITOR`. The binary is `faustian-preview` with root `~/.faustian-preview` in Preview builds. |
| CLI-1.15 | Kabuk tamamlama (bash/zsh/fish/powershell/elvish) ve man sayfaları | S | P1 | CLI-1.2 | The `__complete` engine offers chats, accounts, jobs, devices, containers, computers and card ids within 300 ms, and nothing when the hub is down. Nightly smoke for 5 shells. `man faustian-chat` renders. |
| CLI-1.16 | Ayarlar: settings komutları ve hub'da settings işlemleri | M | P1 | P1-2 settings store | `settings set` validates against the schema (exit 2 on a type error). Safety-weakening keys need `--yes` and are refused to agents. The app sees the change within 200 ms. |
| CLI-1.17 | Güncelleme: update status/check/apply/channel | S | P1 | updater (P1-8) | `check` verifies the Ed25519 manifest. `apply` stages; on a server install `--restart-daemon` restarts and chats resume. Package-managed installs give exit 5 `managed` with a hint. |
| CLI-1.18 | İç gözlem: whoami, doctor, events, call, schema, version | M | P1 | CLI-1.7 | `doctor` reports every check in §3.3 and `--fix` repairs the PATH link. `call` reaches any op. `events --kind` streams JSONL with seq. `schema` prints all four schemas. |
| CLI-1.19 | Altın test düzeneği: sahte hub, trycmd, insta, şema doğrulama | M | P1 | CLI-1.3 | The fake hub replays recorded frames. ≥ 150 golden cases on PR fast (≤ 2 min). Every JSON output validates. Ops coverage test and `schema-compat` are in CI. |
| CLI-1.20 | v2 sözleşme takımı Rust CLI'ye karşı (cli/machines-cli testleri) | M | P1 | CLI-1.6, CLI-1.10 | `cli.test.js` and `machines-cli.test.js` pass with `FAUSTIAN_CLI` = the Rust bin on 3 OSes. Their PASS names are rows in `acceptance/v2-parity.yaml`. |
| CLI-1.21 | Başsız işlevsel hat: CLI ile senaryolar, stub ajan, 3 işletim sistemi | M | P1 | CLI-1.11, T-1.x stub agent | ≥ 12 scenarios (chats, cards, jobs, accounts, computers) run headless on PR full on macOS, Windows and Linux in ≤ 10 min. Each asserts the CLI output and the stub-agent log. |
| CLI-1.22 | PATH'e kurulum: macOS bağlantısı, Linux install.sh, Windows PATH/alias | M | P1 | S8 | On fresh VMs/users, after installing a Preview build, `faustian-preview status` works in a new terminal with at most one click (macOS) or none. Uninstall removes it. |
| CLI-1.23 | Yerel soket sertleştirme: çerez, Windows DACL, sahip kontrolü | M | P1 | CLI-0.5 | Wrong-UID or wrong-owner connections are refused on all OSes (scripted test with a second OS user in CI VMs). The cookie rotates on each hub start. The audit log records refusals. |
| CLI-2.1 | Ajan değişiklikleri: changes list/show/diff/accept/reject/ask | M | P2 | hub change-set service (04/05-deep), Q1 | With no app open, accept and reject work. Reject on a changed file gives 11 and leaves the file intact. With the app open and unsaved edits, the reject goes through the app buffer. `diff` prints a valid unified diff. |
| CLI-2.2 | Proje maddeleri, plan ve inceleme komutları | M | P2 | CLI-1.19 | Every `project.* item.* plan.* review.*` op has a command (generated or hand-written). Golden cases cover the accept/reopen/drop flows. |
| CLI-2.3 | Cihazlar ve cihaz çalıştırmaları komutları | M | P2 | CLI-1.19 | All ~30 device ops are reachable. `device run logs -f` streams. erase/delete ask a person. The live simulator test boots, screenshots and shuts down from the CLI on the Mac runner. |
| CLI-2.4 | Docker komutları ve `docker shell` | M | P2 | CLI-1.19 | Read, operate and destroy tiers behave as `docker/ops.js` says (destroy always asks a person). `docker shell` opens an interactive TTY. `docker logs -f` streams. Live Docker test nightly. |
| CLI-2.5 | Ajan tarayıcısı ve önizleme komutları | M | P2 | agent browser (P2-4) | `browser open/read/screenshot --chat` works headless against the hub's Chromium. `preview open` gives 9 without the app and works with it. The card shows "driven from the terminal". |
| CLI-2.6 | Telefon eşleme: terminalde QR, karşılaştırma kodu, erişim | M | P2 | hub `phone.*` ops | `phone pair` over SSH shows a scannable QR (checked with a decoder in the test) and pairs the fake phone (10's scenario). `phone list/revoke/access` work. |
| CLI-2.7 | `faustian driver` (automation özelliği) ve CLI+UI senaryoları | M | P2 | T-0.1 driver | The driver commands of §13.3 work on 3 OSes. Release binaries contain no driver marker (CI grep). Five scenarios run in both headless and UI form from one script. |
| CLI-2.8 | CLI performans bütçesi (B19) T1/T2'de | S | P2 | CLI-1.19, 09 harness | Instruction-count checks on PRs fail at +5%. Nightly wall time on R-mac and R-win stays under §5.1's budget for 7 nights. |
| CLI-2.9 | Ajanlar için rehber: `help --agents`, `help --json`, ortam değişkenleri | S | P2 | CLI-1.18 | The hub sets `FAUSTIAN_AGENT` and PATH for agents. An agent-run CLI never prompts (test). The `help --agents` page is ≤ 60 lines and golden-tested. |
| CLI-2.10 | Sunucu paketi (`faustian-server`) ve konteyner imajı | M | P2 | CLI-1.11, S8 | A tarball per arch (≤ 45 MB compressed) and a container image. `docker run … faustian daemon run` plus a stub scenario passes in CI. Signed like the app. |
| CLI-3.1 | Homebrew tap: cask (uygulama) ve formula (sunucu) | S | P3 | CLI-2.10 | `brew install --cask faustian` puts `faustian` and completions on PATH. `brew install faustian-server` runs headless. `brew audit` is clean. `update apply` refuses with a brew hint. |
| CLI-3.2 | winget bildirimleri: Store ürünü ve taşınabilir zip | S | P3 | CLI-2.10 | `winget install` of both works on a clean Windows 11 VM, and `faustian --version` runs in a new shell. The manifests are validated by `winget validate`. |
| CLI-3.3 | apt deposu: uygulama ve sunucu deb'leri, tamamlama, systemd birimi | M | P3 | CLI-2.10, 08 deb | `apt install faustian-server` on Ubuntu LTS installs `/usr/bin/faustian`, completions, man pages and the user unit. `daemon service install` uses the packaged unit. |
| CLI-3.4 | CLI insan mesajlarının Türkçesi | S | P3 | CLI-1.3 | With `LANG=tr_TR.UTF-8`, human messages and help are Turkish. JSON, codes and exit codes are unchanged (golden diff shows text-only changes). |
| CLI-3.5 | Yayın hattında şema uyumluluk kontrolü | S | P3 | CLI-1.19 | The release lane diffs `cli-output.v1.json` against the last release and fails on any removal or type change while `v` is unchanged. A `--json-version` pin test exists. |
| CLI-3.6 | `settings import --from vscode…` CLI biçimi | S | P3 | import wizard (P3-3) | A dry run prints the same coverage report as the wizard. Import writes the same settings (snapshot test). |
| CLI-4.1 | Kimlik devri: `faustian` adı, PATH bağlantıları, alarm ve MCP sarmalayıcısı | M | P4 | P4 cutover | After a v2 → v3 update on 3 OSes, `faustian` is v3. The v2 compat corpus passes on the release candidate. `~/.faustian/bin/faustian-mcp` and the jobs alarm point at v3, and a job runs once. |
| CLI-5.1 | v2 hub uyum kipini kaldır; altın testleri Rust hub geçişinde kullan | S | P5 | P5 hub port | `compat_v2.rs` is removed after v2's sunset. The golden and contract suites pass unchanged against the first Rust hub module. |
