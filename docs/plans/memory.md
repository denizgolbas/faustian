# Plan: memory

Status: parts 1 (idle chats sleep) and 2 (hidden chat tabs keep no page) are built on `feature/memory`. Parts 3 and 4 are a plan only.

## Why

On the owner's Mac, six open chats took about 6.1 GB. Each idle Claude chat held about 650 MB:

| Part | RSS |
|---|---|
| claude CLI | ~300 MB |
| ACP adapter (`claude-agent-acp` on Node) | ~130 MB |
| user MCP server (Playwright) | ~126 MB |
| faustian-mcp (Electron's Node) | ~64 MB |
| the chat's tab (webview kept with `retainContextWhenHidden`) | ~130 MB |

Almost all of it belongs to agents that are doing nothing, and to tabs nobody is looking at.

## Measurements

Built app (`build/build.sh`, darwin-arm64), scratch home and profile, one account, six chats started with `faustian start --prompt "hello N"`, one tab visible, no user MCP servers. RSS by process group from `ps`, summed over the app's process tree and the hub.

| | processes | total | agents (adapter / CLI / faustian-mcp) | editor renderers |
|---|---|---|---|---|
| before (main at ec7cbca), 6 chats | 29 | 4210 MB | 676 / 1555 / 357 MB | 663 MB (2) |
| after, 6 chats awake | 27 | 3929 MB | 681 / 1480 / 354 MB | 561 MB (1) |
| after, 6 chats asleep (setting 1 minute) | 9 | 1418 MB | none | 561 MB (1) |
| after, one chat woken by `faustian send` | 12 | 1842 MB | 114 / 251 / 59 MB | 561 MB (1) |

- A Claude chat's agent here is about 420 MB (adapter ~113, CLI ~250, faustian-mcp ~59); with a user MCP server like Playwright it is the ~650 MB above. The sleeper logged 417 to 506 MB freed per chat.
- Six sleeping chats: 4210 MB down to 1418 MB (−2.8 GB, −66 %).
- Waking with the agent's own `session/resume`: 378 ms in the app (317 ms in a direct probe) from the message to the agent being ready. The message is then sent as usual.
- An idle Claude agent uses 0.25 to 0.37 % of one core, well under the 2 % limit.
- Hidden tabs: the renderer went from 663 MB in two processes to 561 MB in one. In this editor most webviews share the window's renderer, so the saving per tab is smaller than the 130 MB seen on the owner's Mac, where each tab had its own process.

### Drawing a long chat

Headless Chrome, `media/chat.js` with a made-up chat (ms for the whole chat / ms per streamed update):

| items | before | after, last 200 drawn | after, all drawn |
|---|---|---|---|
| 500 | 37 / 1.9 | 14 / 0.3 | 26 / 0.3 |
| 1000 | 51 / 7.4 | 15 / 0.3 | 45 / 0.5 |
| 3000 | 205 / 68 | 15 / 0.4 | 130 / 1.4 |
| 5000 | 432 / 197 | 16 / 0.4 | 222 / 2.1 |

In the app, a 3000-item chat (stand-in agent) is drawn in 24 ms the first time and 13 to 15 ms each time its tab is shown again (the `chat drawn` log line). Before, every streamed update re-checked the whole log with `querySelector`; now items are kept in a map, which is why updates went from 68 ms to under half a millisecond at 3000 items.

## 1. Idle chats sleep (built)

A sleeping chat's agent is stopped: the adapter, the CLI and its MCP servers. The chat stays open and looks the same, with a quiet "sleeping" mark on its tab icon (a ring), in the Chats panel, on the phone and on other computers. Anything that needs the agent wakes it.

- **Setting.** `faustian.chats.sleepAfterMinutes`, default 15; 0 never sleeps.
- **Which tools.** `extension/sleep.js` `SLEEPS`: only Claude for now. A chat also needs the agent to advertise `sessionCapabilities.resume` or `loadSession`. Codex (`codex-acp` 2.13) advertises both but is untested, so it stays off; Gemini, Grok, OpenCode and Antigravity stay off until their resume is tried.
- **State.** `session.sleeping` is a flag; the state stays `idle`, so relays, the MCP server and the hub that check for `idle` work unchanged. Waking sets `starting` with `session.waking`, and the tab shows "waking…". `snapshot().meta` carries `sleeping` and `waking`; the hub's chat list, the phone and the Computers tree show a `sleeping` state.
- **Waking.** `session.send` while asleep queues the message and calls `wake()`; so do `setOption` (mode, model, effort) and every relay and MCP `send_message`, which go through `send`. `wake()` starts the same command again (same account env and chat token), connects, and asks `session/resume` with the same session id and MCP servers. If the agent refuses (Claude refuses a chat it never answered: "Resource not found") and it has `loadSession`, it falls back to `session/load` with the playback muted, so nothing shows twice. Then the model and the other options are set back, and the queued messages go out. If both fail, the chat shows a notice and goes to `failed`, as a dead agent does today.
- **Usage.** Nothing is replayed into the token log: `resume` replays nothing and a muted `load` drops `usage_update`. Turns are counted once (tested).

### When a chat may sleep

All of these must hold, checked every 30 seconds by `Sleeper` (`extension/sleep.js`). Anything that fails, or any error while checking, keeps the chat awake.

1. The chat: idle; something was said in it; no permission or sign-in card waiting; nothing queued; no tool call pending or in progress; no subagent running; no compaction running; no `wait_reply` waiting on it; not followed by a phone, another computer or a remote tab; not running a job; not bound to a running work item.
2. The process tree: the agent's tree holds only the adapter, the agent binary, and its known MCP servers (the chat's own list, the folder's `.mcp.json` and the account's `.claude.json`) with their own children. Anything else (npm, a dev server, pytest, docker, a shell, anything unknown) keeps it awake. macOS and Linux use `ps`; Windows uses `Get-CimInstance Win32_Process`.
3. CPU: the tree used under 2 % of one core over the last 50 seconds or more.
4. Idle for the whole setting.

The Resources view shows each chat's reason for staying awake ("awake: background process node vite", "awake: a tool call is still running", "awake: followed live"…), the sleeping chats with the memory they freed, and a line on the RAM gauge.

After a chat sleeps, anything in its tree still alive three seconds later with the same name is killed, so MCP servers that ignore their stdin closing do not linger.

## 2. Hidden chat tabs keep no page (built)

Chat tabs, the remote chat tab, the run tab and History no longer use `retainContextWhenHidden`. When a tab shows again its page is made again and asks for the chat; the extension sends the whole chat (it always has it) with the tab's kept view:

- the composer draft, saved on every keystroke and kept across restarts in `open-chats.json`;
- where the log was scrolled (the item at the top and its offset, or "at the bottom");
- which boxes were opened;
- how many earlier items were drawn.

Nothing streamed while the tab was hidden is lost, because the page is drawn from the extension's copy. Open permission cards come back because they are items of the chat. A page draws the last 200 items and the rest on scrolling up (or with "Earlier messages").

Still kept when hidden, on purpose:

- **Preview** (`preview.js`): a live page from a dev server, with its own state (forms, scroll, a running app) that cannot be sent again. At most one.
- **File viewers** (`viewers.js`): images, PDFs and the like, cheap to keep, slow to decode again.
- **Sidebar tabs** (`sidebar.js`) and **work item pages** (`workitems/page.js`): small pages, at most one each, with forms that would lose their input.

## 3. One adapter for several chats (plan)

Today every chat starts its own adapter (~113 to 130 MB of Node) that starts its own CLI. `claude-agent-acp` keeps a map of sessions and accepts many `session/new` on one connection, so one adapter per account could serve all of that account's chats. It has to be per account, not per tool, because the account is in the adapter's environment (`CLAUDE_CONFIG_DIR`).

Saving: about 113 MB for every chat but the first of each account. With six Claude chats on one account, ~570 MB.

What changes:

- A small `AdapterPool` (one ACP connection per account) replaces the connection each `AgentSession` owns today. Notifications, permission requests and replies are routed by `sessionId`. The per-chat token that faustian-mcp gets stays per chat, because it is in each session's `mcpServers` env, not in the adapter's.
- Stopping or sleeping a chat sends `session/close` (the adapter advertises it) instead of killing a process. The adapter itself stops when its last session closes.
- The sleep tree check has to find one chat's CLI among the adapter's children. The CLI is started with the session's working folder and gets its MCP servers on the command line; matching on that is fragile, so the adapter should report its CLI pid per session (a small change upstream, or a `_meta` field).
- Risk: one adapter crash takes down every chat of that account at once. Each chat would then wake on its next message with `session/resume`, as a sleeping chat does today, so the cost is a short delay, not lost work.
- Codex, Gemini and the others keep one process per chat until each is checked for several sessions on one connection.

## 4. MCP servers on demand, faustian-mcp without a process (plan)

Each chat starts faustian-mcp (~58 MB on Electron's Node) and every MCP server in the user's configuration (Playwright ~126 MB), whether the chat uses them or not.

**faustian-mcp.** Running it on plain Node saves little: 51 MB against 58 MB measured, and Faustian does not ship plain Node. Better: `claude-agent-acp` advertises `mcpCapabilities.acp`, servers that the client serves over the ACP connection itself (`mcp/message`). Faustian would give the agent a server of type `acp` and answer its calls in the window, where `mcp-server/window.js` already does the work for the stdio server. That removes the process entirely: ~58 MB per chat, ~350 MB for six. The stdio server stays for agents without that capability and for MCP clients outside Faustian.

**User MCP servers.** The CLI starts every configured server at session start. A server could instead be started on its first call:

- Faustian gives the agent a stand-in for each stdio server, served over `acp` as above, which answers `initialize` and `tools/list` from a list kept from the last real start, and starts the real server only on the first `tools/call`.
- The list is kept per server command and refreshed whenever the real server runs; when there is no list yet, the server starts as today.
- Servers the user configured in the account's own `.claude.json` are read by the CLI itself, not given by Faustian; to make those lazy Faustian would have to pass them itself and tell the CLI not to load them (`--strict-mcp-config` or the adapter's equivalent). That needs checking first.
- Saving: the whole server for every chat that never uses it, ~126 MB per chat for Playwright.

## What is left

- Chats brought back when Faustian starts are started awake; they could start asleep, with only their transcript loaded.
- Codex and the other tools: turn on in `SLEEPS` after trying resume with each.
- Parts 3 and 4 above.
