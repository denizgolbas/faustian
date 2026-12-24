# Plan: Faustian from the terminal

Status: the CLI is built (`extension/cli/`, on Faustian Link from the MCP work's phase 0): phase 1 in full, with a `chat.follow` Link operation for `follow`; phase 2 on the CLI side, where `send`, `stop`, `start`, `allow`/`reject`/`decide`, `mode`/`model`/`effort` and `auto-approve` call the Link operations `chat.send`, `reply.wait`, `chat.stop`, `agent.start`, `permission.answer`, `chat.option` and `chat.autoApprove`, which the hub now has (with the MCP server): the user's terminal may do all of them, a script's `--yes` for an automatic mode or automatic approval is confirmed in a dialog in the window (`faustian.cli.unattendedAutoApprove` skips it), and the `FAUSTIAN_CHAT` guard is in (Faustian sets the chat's id and token for its agents; a command with either gets no more than that agent); phase 3's command script, *Install 'faustian' Command* (into `~/.local/bin`; on Windows the app's `bin\` on the user's PATH) and completions.

The CLI audit (branch `fix/cli-audit`) added, over operations the hub already had or small new ones (see *What the audit added*): `reveal` and `close` (new `chat.reveal` and `chat.close`), `usage` (accounts' limits, and spending from a new `usage.history`), work items (`project`, `items`, `item`), devices (`devices`, `device`), a help for every command with its options (also as JSON), wrong usage told with exit 2 before connecting, and fixes listed there. Not done: a stale link after moving the app, the README and website sections.

## Goal

A `faustian` command that steers the chats running in Faustian from a terminal, and lets scripts do the same:

- list the open chats and what each is doing;
- show a chat, or follow it live;
- send a message, and optionally wait for the reply;
- answer a permission card;
- stop a turn;
- start an agent with a chosen account in a folder, with a first message;
- list accounts and known projects.

Every command has `--json` output for scripts. When Faustian is not running, the command says so clearly, and can start it.

Not in scope:
- a terminal chat UI (a TUI) that replaces the chat tab;
- running agents without the editor (a headless Faustian).

Planned out at first and built since: driving another computer's Faustian (`--machine`, docs/plans/multi-machine.md) and Windows (`faustian.cmd`, and the Store build's `faustian` alias through `cli/launch.js`).

This plan depends on the hub from phone access (PR #2, branch `feature/remote-access`, not yet merged). It reuses that hub's socket and its rules, and changes the hub in the ways listed below.

## What exists to build on

- **The hub.** `extension/remote/hub.js` is one small process per computer, run with the editor's own Node (`ELECTRON_RUN_AS_NODE=1`). It listens on a Unix socket, `~/.faustian/remote/hub.sock`, created owner-only (`0600`, in a `0700` folder), and speaks one JSON message per line.
- **Windows join it.** `extension/remote/client.js` connects each window and:
  - sends `hello` (the window's label and strings) and `chats` (its open chats: id, nickname, tool, account, folder, title, state, auto-approval, options);
  - sends `update` for each round of changes of a chat the hub follows;
  - answers `request` messages of kind `full` (a full snapshot), `post` (a chat message), `upload`, `accounts`, `folders` and `start`, with a `reply`.
- **One chat action function.** `chatAction` in `extension.js` handles what a chat screen asks (`send`, `cancel`, `decide`, `option`, `autoApprove` and the rest). The tab and the phone go through it, so a CLI can too.
- **An allowlist.** The hub lets through only `POSTABLE` kinds of `post`: `send`, `cancel`, `decide`, `option`, `unqueue`, `steerQueued`, `autoApprove`, `signin`, `link`, `mcpRefresh`. Editor-only actions (`openFile`, `openDiff`, `attach`, `dropFile`, `openLink`, `copy`, `handover`) are refused.
- **Snapshots for several viewers.** On that branch `session.snapshot()` no longer clears `dirty`; the chat's own loop does, once per round. A third viewer (the CLI) takes nothing away from the tab or the phone.
- **A launcher.** Linux builds already have `faustian` (`build/linux/faustian`, linked into `~/.local/bin` by `install.sh`), which starts the editor. The macOS app has VSCodium's `Contents/Resources/app/bin/codium`, patched by `build/build.sh` to point at `MacOS/Faustian`.

## What the hub lacks for a command line

1. **It only runs while phone access is on.** A window joins a hub only if one is already running, the hub is started by *Pair A Phone* or *Phone Access*, and `off` or the expiry time ends the whole process. A CLI needs it whenever a Faustian window is open.
2. **Every connection is taken for a window.** A CLI connecting today would be registered as a window with no chats, and asked to answer requests.
3. **No client role.** Following, posting and starting exist only for phones, inside the encrypted WebSocket handler (`onPhoneMessage`).
4. **Answers that scripts need are missing.** `post` replies only `ok`; `autoApprove` is a toggle; `start` takes no first message and returns only the chat id; the chat list has no agent session id and no open permission cards.

## The shared layer: Faustian Link

The CLI and the Faustian MCP server (planned separately) both talk to the hub. They share one library, **Faustian Link** (`extension/link/`, named and laid out in the MCP plan, `docs/plans/faustian-mcp.md`), so both see the same chats, resolve names the same way and obey the same rules. The MCP server is not planned here; only the layer it would share.

- **`connection.js`:** finds the socket, connects, says `hello` with the `cli` role, matches requests to replies, reconnects, and reports "Faustian is not running" as a typed error.
- **`operations.js`:** the operations, each with its name, its arguments, whether the hub's allowlist covers it, and whether it needs a confirmation. The CLI's commands, the MCP server's tools and, later, voice intents are thin mappings onto this table:

  | Operation | Arguments | Hub request | Confirmation |
  | --- | --- | --- | --- |
  | `status` | | `status` | |
  | `listChats` | filters (waiting, tool, folder) | `list` | |
  | `showChat` | chat, last N items | `full` | |
  | `followChat` | chat | `follow` / `unfollow` | |
  | `sendMessage` | chat, text, attachments, queue or steer | `post send` | |
  | `listPermissions` | chat (optional) | `full` | |
  | `answerPermission` | chat, card, allow / allow-always / reject or option id | `post decide` | |
  | `stopTurn` | chat | `post cancel` | |
  | `setOption` | chat, model / effort / mode, value | `post option` | when the mode is automatic |
  | `setAutoApprove` | chat, on or off | `post autoApprove` | when turning on |
  | `startChat` | account, folder, first message, earlier chat to continue | `start` | |
  | `listAccounts` | | `accounts` | |
  | `listProjects` | folder (optional) | `folders` | |
  | `revealChat` | chat | `reveal` | |

  As built, the table is `extension/link/ops.js` and its names are dotted: `hub.status`, `chats.list`, `chat.read`, `chat.follow`, `chat.send`, `reply.wait`, `permission.answer`, `chat.stop`, `chat.option`, `chat.autoApprove`, `agent.start`, `accounts.list`, `projects.list`, `chat.reveal`, `chat.close` and `usage.history`, plus the rows of work items, devices, jobs, Docker and other computers.

- **`resolve.js`:** turns what a person types or says into ids, the same way everywhere:
  - a chat by its full key (`<window>:<chat>`), a unique prefix of its id, its agent session id, or its nickname (case-insensitive, or the last word of it, as agents already address each other). Two matches is an error that lists both;
  - an account by id, label, or `tool/label` (`claude/work`);
  - a folder by path (relative to the current directory), `.`, or a known project's name.
- **`render.js`:** a snapshot item as text for a terminal (and, later, as one sentence for speech).

The library has no `vscode` dependency and no npm dependencies, so it runs under the editor's Node, under plain Node, and inside the MCP server.

## Changes to the hub and the protocol

### The hub runs while any window is open

- Each window starts the hub on activation if none answers (today it only joins one). The hub's core is the local socket; nothing listens on a port.
- The phone part (the `127.0.0.1` server, the connection methods, `cloudflared`, devices, keep-awake) starts only when phone access is turned on, and stops on *Turn Off Phone Access* or expiry. The process keeps running for the windows and the CLI.
- The hub exits five minutes after the last window leaves, as now. CLI connections do not keep it alive.
- `faustian.cli.enabled` (default on) lets a user refuse CLI connections; then the hub answers `hello` with the `cli` role by closing.

### Roles

- The first message decides the role: `{t: 'hello', v: 1, role: 'window' | 'cli', ...}`. A connection is not a window until it says so; `hello` without `role` is a window, so windows of the phone-access release keep working.
- A CLI hello carries `client` (`cli` or `mcp`), its process id, a short name for the log, and `chat` when it runs inside a Faustian chat (see Security).
- The hub answers `{t: 'welcome', role, v, version}` with the app version, so a CLI from a newer Faustian talking to an older hub still running can say "restart Faustian".

### Requests from a CLI

- `{t: 'call', id, op, args}` → `{t: 'result', id, ok, data}` or `{t: 'result', id, ok: false, code, error}`.
- `code` is a fixed word scripts can test: `no-window`, `no-chat`, `ambiguous`, `not-allowed`, `needs-confirmation`, `refused`, `timeout`, `failed`.
- Events while following: `{t: 'update', chat, msg}` (the same message the tab gets), `{t: 'chats', list}`, and `{t: 'gone', chat}` when a chat closes or its window does.
- **One handler for phones and CLIs.** The body of `onPhoneMessage` becomes `handleClient(client, m)`, used by both. The allowlist, the rate limit, follow counting and the log are one code path. A phone keeps its encryption; a CLI has none, being on the same computer.
- The rate limit for a CLI connection is higher than a phone's (for example 120 actions in 10 seconds instead of 30), to stop a runaway loop without getting in the way of scripts.

### What windows answer

In `client.js` and `chatAction`:

- **Chat list:** add `sessionId` (the agent's own id, which survives a window reload), `model`, `queued` (count) and `waiting` (the open permission cards: id, title, detail, options with id and kind).
- **`post` results:**
  - `send` says how the message went: `started`, `steered` (joined the running turn) or `queued`;
  - `decide` says whether the card was still open;
  - `autoApprove` takes an explicit `on` (true or false) instead of toggling. The tab keeps toggling by sending the opposite of the current value.
- **`start`:** takes an optional first message and an optional agent session id to continue an earlier chat (as `resumeChat` does), and returns the chat's key, nickname and folder.
- **`reveal`:** brings the chat's tab forward in its window. Allowed for a CLI, not for a phone.
- **`confirm`:** the window shows a modal question and returns the answer (see Security).

### Which window

- Chats live in windows; the hub merges them, so `faustian chats` lists every window's chats with the window's folder.
- `start`, `accounts` and `projects` go to a window chosen in this order: the window whose folder contains the target folder, then the window last focused (windows report focus to the hub), then any window. `--window <label>` picks one.

## Commands

The command is `faustian <command> [arguments] [options]`. Chats are named as in `resolve.js`; examples use nicknames.

| Command | What it does |
| --- | --- |
| `faustian status` | whether Faustian runs, its windows, how many chats are working or waiting, whether phone access is on |
| `faustian chats [--waiting] [--tool T] [--folder F]` | the open chats: nickname, tool and account, folder, state, title, open cards |
| `faustian show <chat> [--last N]` | the chat's timeline as text: messages, tool calls with their status, diffs as a summary (`+12 −3 src/x.js`), open cards |
| `faustian follow <chat>` | prints the timeline, then new items and the agent's text as it arrives, until Ctrl+C or `--until idle` |
| `faustian send <chat> <text>` | sends a message; `-` or `--stdin` reads it from standard input; `--attach <file>` adds `@<path>`; `--queue` waits for the turn instead of joining it |
| `faustian send ... --wait` | waits for the turn to end and prints the agent's reply |
| `faustian permissions [<chat>]` | the open permission cards, oldest first, with their options |
| `faustian allow <chat> [--card ID] [--always]` | answers the oldest open card (or that card) with allow once, or allow always |
| `faustian reject <chat> [--card ID]` | answers it with reject |
| `faustian decide <chat> --card ID --option ID` | any option, for agents with their own wording |
| `faustian stop <chat>` | stops the running turn |
| `faustian chat star\|unstar\|flag\|unflag <chat>` | the owner's marks (chatflags.js): follows a chat (it stays in Takipte at the top of the chat list) or flags it important, or clears the mark; `faustian chats` shows them as ★ and ! |
| `faustian start --account A [--folder F] [--prompt T] [--continue SESSION] [--wait]` | starts an agent and prints its nickname and key; without `--folder`, the current directory |
| `faustian accounts` | accounts: id, tool, label, colour, signed in or not |
| `faustian projects` | known projects, as in the folder picker |
| `faustian mode <chat> [value]`, `faustian model <chat> [value]`, `faustian effort <chat> [value]` | shows or changes the chat's option |
| `faustian auto-approve <chat> on\|off` | turns automatic approval on or off |
| `faustian reveal <chat>` | brings the chat's tab forward |
| `faustian close <chat>` | closes the chat as its tab's close button does; prints the session id that `start --continue` takes |
| `faustian usage [--account A] [--days 1\|7\|30]` | each account's usage limits (percent used, when they reset) and what it spent per day: turns, tokens, cost; with Faustian closed, the spending only |
| `faustian project [list]`, `faustian project new --title T [--folder F] [--goal G] [--base B] [--personal]`, `faustian project show [<project>]` | work-item projects (docs/plans/project-management.md): list them with their progress, make one |
| `faustian items [<project>] [--status S] [--item I] [--depth N]` | a project's tree: outline numbers, titles, statuses, progress, flags; the project of the current folder by default |
| `faustian item show\|add\|start\|continue\|accept\|reopen\|answer\|drop <item> [--project P]` | one work item: show it; add items (`add <title> [--parent I] [--criteria T]... [--size S] [--draft]`, or `add -` with a JSON list on standard input); start or continue its agent (`--account A`, `--main`); accept, reopen (`--comment T`), answer its question, drop it |
| `faustian devices [--platform P] [--booted] [--memory]` | simulators and emulators (docs/plans/simulators.md) |
| `faustian device boot\|shutdown\|apps\|screenshot\|open-url <device> ...` | boots or shuts one down, lists its apps, takes a screenshot (`--output FILE`, `-o`), opens a link on it; erasing and deleting stay in the editor |
| `faustian machines`, `faustian machine ...` | other computers (docs/plans/multi-machine.md) |
| `faustian jobs`, `faustian job ...`, `faustian runs`, `faustian run ...` | jobs and their runs (docs/plans/jobs.md) |
| `faustian help [<command>]`, `faustian <command> --help` | the commands; with one, its usage, its subcommands and every option described |
| `faustian open [path]`, `faustian <path>` | starts or focuses the editor, as the launcher does today |

### Waiting

`--wait` (on `send` and `start`) is what makes scripts possible:

- it follows the chat until its state returns to `idle`, then prints the reply (the agent items of that turn);
- `--timeout <seconds>` ends the wait with code 124;
- when a permission card opens while waiting, `--on-permission` decides: `fail` (the default in scripts: print the card and exit with code 6), `ask` (the default on a terminal: show the card and ask), or `wait` (keep waiting for someone to answer it in the editor or on the phone).

### Output for scripts

- `--json` prints one JSON document per command, with `"v": 1` at the top. Field names are stable; new fields may be added. `extension/cli/schema.json` lists each document's fields, and the tests check every command's output against it.
- An error is `{"v": 1, "ok": false, "error": {"code", "message", "exit"}}`: `code` a fixed word (`usage`, `not-running`, `no-chat`, `no-account`, `no-folder`, `no-project`, `no-item`, `no-job`, `no-device`, `ambiguous`, `not-allowed`, `needs-confirmation`, `permission`, `timeout`, `offline`, `busy`, `failed`), `exit` the exit code the command ends with.
- `faustian help --json` lists every command with its usage, its Link operation and its options; `faustian --version --json` gives `{"v": 1, "version"}`.
- `follow --json` and `--wait --json` print one JSON object per line: `{"event": "item", ...}`, `{"event": "state", ...}`, `{"event": "permission", ...}`, `{"event": "end", "reply": ...}`.
- Text output goes to standard output; messages about the command itself (connecting, launching) go to standard error, so `faustian send x --wait > reply.txt` keeps only the reply.
- Colours only on a terminal, and never with `NO_COLOR`.

Exit codes:

| Code | Meaning |
| --- | --- |
| 0 | done |
| 1 | failed (the window or the agent reported an error) |
| 2 | wrong usage |
| 3 | Faustian is not running |
| 4 | no such chat, account, folder, project, item, job or device, or more than one match |
| 5 | not allowed, or the confirmation was refused |
| 6 | a permission card is waiting (with `--wait --on-permission fail`) |
| 7 | the job's run was skipped |
| 8 | the other computer is offline |
| 124 | timed out |

Wrong usage (a missing or extra argument, an unknown option, short ones included, a flag's value of the wrong kind) is told before the command connects, so a script gets 2 whether Faustian runs or not. Command words are matched in any case, as Windows does. A window answers in the editor's language; the command gives its messages back in English (from `i18n.js`), so the messages and the codes that depend on them are the same whatever the language.

### When Faustian is not running

- If the socket is missing, or nobody answers on it, or the hub has no window: on a terminal the command asks "Faustian is not running. Start it? [Y/n]"; in a script it exits with code 3 and the message "Faustian is not running. Start it, or pass --launch."
- `--launch` (or `FAUSTIAN_LAUNCH=1`) starts it without asking: `open -b dev.faustian.editor` on macOS, the launcher on Linux; for `start --folder F`, the editor opens on that folder. The command then waits up to 30 seconds (`--launch-timeout`) for a window to join the hub, and goes on.
- `faustian status` never launches anything; it reports "not running" with exit code 3.
- A hub left over from a crash (a socket with nobody behind it) is handled the way windows handle it: the socket file is removed and a fresh hub is started by the window that launches.

## Installing the command

### Shipped inside the app

- The CLI is `extension/cli/faustian.js` plus Faustian Link. `build.sh` already copies `extension/` whole into the app, so nothing new is bundled.
- It runs with the editor's own Node, as the hub does and as VS Code's `code` runs its `cli.js`: `ELECTRON_RUN_AS_NODE=1 <Faustian executable> <app>/extensions/faustian/cli/faustian.js "$@"`. No Node.js install is needed for the command, and it updates with the app.
- One `faustian` script does both jobs. If the first argument is one of the commands above, it runs the CLI; otherwise it starts the editor as today, with any paths. A folder named like a command (`chats`) is opened with `./chats`. `faustian --help` lists the commands; `faustian --version` prints the app version.

### On macOS

- `build.sh` adds `Contents/Resources/app/bin/faustian`: the dispatch above, with VSCodium's `codium` launcher kept for opening the editor.
- *Faustian: Install 'faustian' Command* links it:
  - into `~/.local/bin` when that folder is on the `PATH` (no administrator rights);
  - otherwise into `/usr/local/bin`, asking for the administrator password once, as VS Code does.
- *Faustian: Uninstall 'faustian' Command* removes the link.
- Before building: check what VSCodium's own *Install 'codium' command in PATH* does after the rebrand (`applicationName` is `faustian`, the file is still `bin/codium`). It must either work with the new script or be hidden, so there are not two commands for one thing.
- Moving `Faustian.app` breaks the link; the command offers to fix it when it runs from a stale link.

What is built differs: the command goes into `~/.local/bin` only; when that folder is not on the `PATH`, Faustian says so and gives the line to add to the shell's profile, instead of asking for the administrator password for `/usr/local/bin` (VSCodium's own *Install 'faustian' command in PATH* still does that, and links the same script).

### On Windows

- `extension/cli/faustian.cmd` is copied into the app's `bin\` by `build/windows/rebrand.js`; *Install 'faustian' Command* puts that folder on the user's PATH (through PowerShell's `[Environment]`, never `setx`, which cuts a long PATH).
- The Microsoft Store build has `faustian` as an app execution alias; its `bin\faustian.exe` runs `cli/launch.js`, which routes like the scripts.
- The three dispatchers (`cli/faustian`, `faustian.cmd`, `cli/launch.js`) send the same words to the CLI: every command, `--help`, `--version`, and `-m`/`--machine` for a computer named before the command (`faustian -m desktop chats`). `cmd.exe` splits `--machine=desktop` at the `=`, so `--machine` is what it matches. Without the app next to it and without `node`, each says so instead of failing obscurely. `test/cli-audit.test.js` checks the three lists against the CLI's commands.

### On Linux

- `build/linux/faustian`, which `install.sh` already links into `~/.local/bin`, gets the same dispatch, running the CLI with `$DIR/codium` as Node.
- Nothing else is needed; the command exists as soon as Faustian is installed.

### Extras

- `faustian completion zsh|bash|fish` prints a completion script. Completing chat nicknames and account labels asks the hub, briefly, and gives nothing if Faustian is not running.
- The README and the website get a short "From the terminal" section.

## What the audit added

The audit ran every command against a real hub in a scratch home with a stand-in window, and against a fake Link hub, never the user's own `~/.faustian`.

New Link operations (add-only, in `link/ops.js`; no MCP tool):

| Operation | Grant | Answered by |
| --- | --- | --- |
| `chat.reveal` | `control`, never an agent | the chat's window (`mcp-server/window.js`, `reveal`), which brings the tab forward |
| `chat.close` | `control`, never an agent | the chat's window (`close`), which closes the tab as its close button does and gives the agent's session id |
| `usage.history` | `read` | the hub itself, from the token log (`remote/phonehistory.js`, as the phone's history screen); no window needed |

Fixed:
- `faustian machine ...` connected without the chat's variables, so an agent running it was taken for the user: it now carries `FAUSTIAN_CHAT` and the token like every other command, and pairing and grants (`agents: false`) are refused to agents.
- The hub allowed the user's terminal the same 30 calls in 10 seconds as a phone; it now allows it 120, as this plan says, so `faustian permissions` over many chats does not hit "too many requests".
- `help <unknown>` exited 0 with the general help; it exits 2. `help` and `--help` now describe every option of a command; `help --json` and `--version --json` exist.
- Missing arguments (`faustian send`) exited 3 when Faustian was closed, and extra ones were dropped silently; both are wrong usage now, told before connecting. An unknown short option (`-x`) was taken for a chat's name.
- A window's refusal in Turkish ("Bu sohbet kapanmış.") came out as it was, with exit 1; it comes out in English with exit 4.
- `accounts` showed only id, agent and label; it shows the group, whether signed in, the plan and the usage limits.
- `-m`/`--machine` before the command opened the editor from the dispatch scripts instead of running the CLI.
- `chats --folder` and the work-item commands compare folders through links too (`/tmp` is `/private/tmp` on macOS).

## Security

The threat is the same as for the phone: whoever controls a chat can make an agent run commands. The difference is who can reach the socket.

- **Who can connect.** The socket is owner-only in an owner-only folder, so only processes of the same user can connect. That is the authentication; there is no token. The hub checks the socket's mode and the folder's owner at start, and refuses to run when either is wrong.
- **What the socket does not protect against.** Every program running as you, including the agents Faustian starts, can connect. An agent that may run shell commands could run `faustian allow` on its own card. This is not a new power (such an agent could already edit its tool's settings), but it removes the point of asking. So:
  - Faustian sets `FAUSTIAN_CHAT=<chat key>` in every agent's environment;
  - the CLI sends it in its hello, and the hub refuses `decide`, `autoApprove` and automatic modes aimed at that same chat, and aimed at any chat when the caller is a chat in automatic approval;
  - this is a guard against mistakes, not a wall: an agent can clear the variable. The real boundary stays the agent's own permission to run commands. The README says so.
- **The same allowlist as the phone.** The hub checks `POSTABLE` for every client; the CLI does not get its own longer list. Editor-only actions stay out. Two additions are CLI-only and harmless: `reveal`, and `start` with a first message (the phone can send the same message a moment later anyway).
- **Automatic approval and automatic modes need a confirmation:**
  - on a terminal, the CLI says what it means ("Deli Recep will run commands without asking") and asks for the chat's nickname to be typed;
  - without a terminal (a script, an agent), `--yes` is required, and the window also asks in a modal dialog, which someone must answer at the computer. `faustian.cli.unattendedAutoApprove` (default off) skips the dialog for people who script this on purpose;
  - which modes count as automatic is a list per tool in Faustian Link (Claude's `bypassPermissions`, Codex's full access, and the like), shared with the phone's warning.
- **Folders.** `start` may use any folder, as for the phone. It is logged with its folder.
- **Audit.** Every CLI action goes to the hub's log as for phones: client (`cli` or `mcp`), process id, the chat it runs in if any, the chat it acts on and the kind. Never message text.
- **No secrets.** Nothing the CLI asks for or prints contains a token: accounts are listed without their directories' contents, MCP headers are never sent.

## Voice commands from the phone, later

Speaking to the phone ("tell Recep to run the tests", "allow", "what is waiting?") may come later. The CLI's design should make that cheap rather than build it now:

- **Intents are operations.** A spoken command becomes one row of `operations.js`: `sendMessage`, `answerPermission`, `stopTurn`, `startChat`, `listChats` with `waiting`. Nothing new reaches the hub; the phone already may do all of these.
- **Names are resolved the same way.** "Recep", "the Claude work account", "the faustian project" go through `resolve.js`, which already takes nicknames, last words of names, account labels and project names. Ambiguity comes back as a question ("Recep in faustian or Recep in site?").
- **Answers can be spoken.** `render.js` gives each result and each card a one-sentence form ("Recep wants to run `npm test`. Allow?"), which the phone can read aloud.
- **Risky intents confirm.** Automatic approval and automatic modes need the same confirmation, read back and answered "yes".
- **Where the words are turned into an intent** (in the phone page, with a small fixed grammar per language, or by an agent) is a question for that plan. The grammar's verbs should match the CLI's command names, so one list of words covers both.

## Phases

### Phase 0: the hub, ready for clients (about 2 days)

Requires PR #2 merged.

1. The hub runs while any window is open; the phone part starts and stops on its own.
2. Roles in `hello`, `welcome` with version, the `call` / `result` protocol, `handleClient` shared by phones and CLIs.
3. The window answers listed above: richer chat list, `post` results, explicit `autoApprove`, `start` with a first message, `reveal`, `confirm`.
4. `FAUSTIAN_CHAT` in agents' environments.

Done when:
- phone access behaves exactly as before, checked against PR #2's tests and by pairing a phone;
- with phone access off, no port is open (`lsof -i` shows nothing from the hub) and the socket is there;
- a test client on the socket with the `cli` role lists chats of two windows, follows one, and is refused `openFile`.

### Phase 1: Faustian Link and the reading commands (about 2 days)

1. `connection.js`, `resolve.js`, `render.js`, `operations.js`.
2. `faustian status`, `chats`, `show`, `follow`, `permissions`, `accounts`, `projects`, with `--json`.
3. The CLI entry and the dispatch script, on Linux and macOS, run with the editor's Node.

Done when:
- `faustian chats` answers in under 300 ms on an Apple Silicon Mac;
- `follow` shows an agent's text as it streams and a tool call change state, with no item missed or printed twice, while the tab and a phone watch the same chat;
- the JSON of every command matches a checked-in schema;
- with Faustian closed, every command exits with code 3 and the same message.

### Phase 2: steering and starting (about 2 days)

1. `send` (with `--stdin`, `--attach`, `--queue`), `allow`, `reject`, `decide`, `stop`, `mode`, `model`, `effort`, `auto-approve`, `start`, `reveal`.
2. `--wait`, `--on-permission`, `--timeout`, and the exit codes.
3. The confirmations, the `FAUSTIAN_CHAT` guard, the audit log.
4. `--launch` and the question on a terminal.

Done when, from a script with no terminal:
- `faustian start --account claude/work --folder . --prompt "..." --wait --json` starts a chat, the tab opens in the editor, and the reply is printed;
- `send --wait` ends with code 6 when a card opens, and `allow` answers it;
- `auto-approve on` without `--yes` exits with code 5, and with `--yes` waits for the editor's dialog;
- an agent running `faustian allow` on its own chat is refused;
- with Faustian closed, `--launch` starts it and the command completes.

### Phase 3: installation and polish (about 2 days)

1. `build.sh` writes the macOS script; the install and uninstall commands; the VSCodium shell command checked and either reused or hidden.
2. Completions.
3. README and website sections, in English and Turkish where the interface is.

Done when, on a fresh macOS user and a fresh Linux user, after installing a release: one command (macOS) or none (Linux) makes `faustian chats` work in a new terminal, and `faustian .` still opens the editor on the folder.

## Tests

- **Unit tests:**
  - `resolve.js`: nicknames, last words, prefixes, session ids, two matches;
  - `render.js` against snapshots of every item kind (`user`, `agent`, `thought`, `tool`, `permission`, `plan`, `subagent`, `signin`, `mcp`, `notice`);
  - the role handshake, including an old window without `role`;
  - the allowlist for each client, the rate limit, the `FAUSTIAN_CHAT` guard;
  - `--wait` with a fake hub: end of turn, a card, a timeout, a window closing.
- **With a stub agent in a test window over CDP**, as for other features: start, send, a card answered from the CLI, follow while the tab is open.
- **By hand:** macOS and Linux, from a terminal and from a script run by an agent in Faustian.

## Open questions

1. **Always-on hub.** Is a small hub process for every Faustian session acceptable, or should it start only on the first CLI call (which then needs every open window to notice and join, for example by watching the socket's folder)?
2. **On by default.** Should `faustian.cli.enabled` default to on, or should the first CLI call ask in the editor?
3. **Unattended automatic approval.** Is `--yes` plus a dialog in the editor right for scripts, or should `--yes` alone be enough when `faustian.cli.unattendedAutoApprove` is on, or should it never be possible without a person?
4. **Name clashes.** Command words win over folders of the same name (`faustian chats`). Is that acceptable, or should the CLI live under one word (`faustian agent chats`) to keep the launcher's old meaning untouched?
5. **Closed chats.** Should the CLI list and continue earlier chats (the Chats panel's list, `~/.faustian/chats.json`) in phase 2, or only open ones at first? For now `close` prints the session id, and `start --continue` takes it.
6. **Hand over and link.** `handover` is editor-only today and `link` is allowed for phones. Should the CLI offer both (`faustian handover <chat> --to <account>`, `faustian link <a> <b>`)?
7. **Order with the MCP server.** If the MCP server is built first, Faustian Link and Phase 0 move there, and this plan starts at Phase 1's commands.
