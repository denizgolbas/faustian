# Plan: a Faustian MCP server

Status: phases 0 to 2 are built. Phase 1: `extension/mcp-server/server.js` (stdio, no SDK), the tools on Link operations, the built-in `faustian` server for every chat with its token, the note to the agent, reach (`faustian.mcp.agentReach`), the shared hop counter, circles, caps, labels, the reply store (`remote/agents.js`). Phase 2: `~/.faustian/bin/faustian-mcp`, *Connect An MCP Client* and *MCP Clients*, hashed client tokens and grants, `answer_permission` (allow once or reject). Also built: the user's terminal and the `FAUSTIAN_CHAT` guard (below), for the CLI. Not built: the README and website section, phase 3 (resources and progress notifications), a "signed in" flag in `list_accounts`; not tried with Claude Desktop, Codex or a real agent, only with stub agents and the test window. One change from the text: the hub logs every call (`hub.log`); `faustian.log` has what each window did.

This plan builds on the hub from phone access (`docs/plans/remote-access.md`, PR #2, branch `feature/remote-access`). It cannot land before that does.

## Goal

An MCP server through which any MCP client can see and steer the chats running in Faustian:

- **the agents inside Faustian themselves.** An agent in one tab asks an agent in another tab a question, hands it part of the work, waits for its reply, or starts a new agent with another account;
- **outside tools** such as Claude Desktop, Claude Code in a terminal, Codex or Cursor: "what are my agents doing?", "tell the Codex chat in `shop` to run the tests", "what is Temel waiting for?".

What a client can do:

- list the open chats of every window, with what each is doing;
- read a chat's recent transcript, a page at a time;
- send a message, and either wait for the reply or not;
- start an agent with a chosen account in a folder;
- stop a turn;
- answer a permission card (outside clients only, off by default);
- list the accounts and the known projects.

Not in scope:
- the Faustian CLI (planned separately; it shares the layer below, see *Faustian Link*);
- MCP over the network: the server is a local stdio process, for clients on the same computer;
- voice commands (later; see *Voice commands, later*);
- Windows.

## What exists to build on

- **Agents already message each other**, inside one window (`extension.js`):
  - per chat, the user picks which other open agents it may message ("Talks With", `toggleLink`, kept in `links` and in `saveOpenChats`);
  - `introduce` tells the agent, in front of its next prompt, whom it can message;
  - `autoRelay` reads `@Name: message` lines at the end of a reply and calls `relay`, which sends the text to the target with `session.send(text, { label: 'A → B', onDone })` and sends the reply back to the sender as its next prompt;
  - a counter, `autoRelays`, carried from sender to target and reset when the user writes, stops after `AUTO_RELAY_LIMIT` (8) automatic messages.

  The MCP server is the structured form of the same thing: a tool call instead of a line of text, a reply returned to the tool call instead of a new prompt, and the same links, labels and counter.
- **`AgentSession` already has what the tools need** (`session.js`):
  - `send(text, { label, onDone })`: `label` shows above the message who sent it; `onDone` gets the agent's text reply when that turn ends. A message with a label or `onDone` never joins a running turn; it waits in `queued` for a turn of its own;
  - `cancel()`, `decide(itemId, optionId)`, `state` (`starting | idle | running | permission | failed | ended`), `items` (the transcript), `snapshot(full)`, `queued`.
- **`chatAction`** is already shared by the chat tab and the phone, so a new caller does not need a third code path for `cancel` and `decide`.
- **Handover** (`handOver`, `transcriptOf`, `startChat(context, account, cwd, prompt)`): a chat can already be started in a folder with a first message.
- **`mcp.js`** hands every new chat its MCP servers: `AgentSession.mcpFor(account, cwd, caps)` calls `mcp.forSession`, which returns ACP `mcpServers` entries (`{ name, command, args, env }` for stdio). A name given twice is settled by the first.
- **The hub** (`extension/remote/hub.js`, PR #2): one process per computer, on the editor's own Node (`ELECTRON_RUN_AS_NODE=1`), with an owner-only Unix socket at `~/.faustian/remote/hub.sock` (mode 0600, NDJSON). Every window joins it (`extension/remote/client.js`) and:
  - sends `hello`, then `chats` (its open chats) and `update` (rounds of changes of followed chats);
  - answers `request` messages of kind `full`, `post`, `upload`, `accounts`, `folders` and `start` with `reply`;
  - chats are addressed across windows as `<window id>:<chat id>`.

## What the hub needs first

Two things in the PR #2 hub stand in the way and change before anything else.

1. **The hub only runs while phone access is on.** A window joins it only if it is already running, `turnOff` and expiry end the process, and `sendStatus` always says `on: true`. Agents need the socket whenever Faustian is open. So the hub is split:
   - **the core** (socket, windows, clients, the chat list, routing of requests): started by the first window at activation, whatever the phone setting; it stops a few minutes after the last window and the last client are gone, as now;
   - **phone access** (methods, `cloudflared`, pairing, devices, expiry, keep-awake): moves to `remote/phones.js` inside the hub and turns on and off without ending the process. Turning it off or its expiry closes the phones and the ports, not the socket.
2. **Every connection is taken for a window.** Anyone who can open the socket can register chats, answer requests or send `off`. The first message now names a role:
   - `{ t: 'hello', role: 'window', ... }`: as today;
   - `{ t: 'hello', role: 'client', token, client: { name, version } }`: an MCP server process or, later, the CLI. A client cannot register chats, answer requests or touch phone access; it can only call operations, below.

   A connection that names no role is treated as a window during the change, so a window of an older build still works.

## Faustian Link: the shared client layer

The MCP server and the Faustian CLI are two front ends over one library, **Faustian Link** (`extension/link/`). Neither talks to the socket in its own way.

- **`link/client.js`:** connects to `hub.sock`, says `hello` as a client, and offers:
  - `call(op, args) → Promise<result>`;
  - `on('event', ...)` for what the hub pushes (chat list changed, a chat changed, a reply arrived);
  - reconnecting when the hub restarts (a window reload does not restart it).
- **`link/ops.js`:** the table of operations, one entry each: name, description, argument schema, result schema, and the grant it needs. The MCP server builds its tool list from this table and the CLI its commands, so both have the same names, arguments, limits and errors.
- **Where the rules are kept.** Not in Link. Anything on this computer running as the user can open the socket, including an agent's own shell, so the hub and the windows enforce every rule; Link only describes them.

Operations (names as Link has them; the MCP tool names follow in the next section):

| Operation | Hub routes it to | Notes |
| --- | --- | --- |
| `whoami` | the hub | the caller's role, client name or chat, and its grants |
| `chats.list` | the hub (its chat list) | every window's chats |
| `chat.read` | the chat's window, request `transcript` (new) | a compact transcript page, not the full snapshot with diffs |
| `chat.send` | the chat's window, request `message` (new) | with sender, label, hop count and an id for the reply |
| `reply.wait` | the hub | waits for a reply event of a message sent earlier |
| `chat.stop` | the chat's window, request `post` with `cancel` | |
| `permission.answer` | the chat's window, request `post` with `decide` | outside clients only |
| `agent.start` | a window, request `start` with a first message | |
| `accounts.list` | a window, request `accounts` | |
| `projects.list` | a window, request `projects` (new) | known projects and the folders of open chats |

Every request the hub sends a window carries `from`: `{ kind: 'chat', chat: '<key>' }` or `{ kind: 'client', id, name }`, so the window can apply its own rules and write the label.

New window replies and events:
- `transcript`: items of `session.items`, newest last, compacted (below);
- `message`: answered at once with `{ messageId, state }` (delivered now, queued, or refused and why); when the target's turn for that message ends, the window sends `{ t: 'done', messageId, reply, state }`, and the hub passes it to whoever waits for it.

## The MCP server

`extension/mcp-server/server.js`: a stdio MCP server, run with the editor's Node like the hub. JSON-RPC 2.0, one message per line, written by hand like `acp.js` and `remote/ws.js` (no SDK, nothing to install). It speaks the current MCP version and accepts 2025-06-18, with structured results (`structuredContent` and `outputSchema`) and a text copy for clients that only read text.

Every chat starts one, so the process is kept thin: `server.js` only forwards its lines over the hub's socket (`{t: 'mcp', m}` on a Link connection that says hello with its token), and the hub runs the protocol (`mcp-server/protocol.js`) as that caller, its tool calls going through the same rules, limits and log as any Link call. The ops table and the protocol are then loaded once in the hub, not once per chat. With a hub of an older build (no `mcpServe` feature), or none, `server.js` runs `protocol.js` itself over its own Link connection, as before; a call on its way when the hub goes is answered here, and the next line tries the hub again, telling it the version spoken at initialize. Most of each process's memory is the editor's Node runtime itself (about 45 MB resident, most of it pages shared with the other processes, about 13 MB its own), which this does not change.

On start it connects through Link. When the hub is not there (Faustian is not running), the server still starts and every tool answers "Faustian is not running", so a client's server list does not show a failure.

### Tools

| Tool | Arguments | Result |
| --- | --- | --- |
| `list_chats` | `window?`, `state?` | per chat: `id`, `nickname`, tool and account, folder, title, `state`, `waitingPermission`, `autoApprove`, last activity, `you` (the caller's own chat), `canMessage` |
| `read_chat` | `chat`, `before?`, `limit?` (20, at most 100), `maxChars?` (per item, 2000) | `items` (oldest first), `nextBefore` for the page before, `state`, the open permission card if any |
| `send_message` | `chat`, `text`, `wait?` (false), `timeoutSeconds?` (45, at most 600) | `messageId`; `delivered` or `queued`; with `wait`, the `reply`, or `status: pending` when it is not ready in time |
| `wait_reply` | `messageId`, `timeoutSeconds?` | the reply, or `pending` again |
| `start_agent` | `account`, `folder`, `prompt?`, `wait?`, `timeoutSeconds?` | the new chat's `id` and `nickname`; with `wait` and a prompt, its first reply |
| `stop` | `chat` | the state after stopping |
| `answer_permission` | `chat`, `item`, `option` | the decision as shown in the chat |
| `list_accounts` | none | `id`, tool, label, colour, whether it is signed in; never directories or keys |
| `list_projects` | none | the known projects and the folders of open chats |
| `create_project` | `folder`, `title`, `goal?`, `baseBranch?`, `personal?` | the new work-item project; agents only, while `faustian.projects.agentsMayCreate` is on, in their own folder (or one inside it) or a folder `list_projects` gives (see `project-management.md`, *Agents creating projects*) |

- **Chat handles.** `chat` takes the `<window>:<chat>` key or a nickname ("Varyemez Temel", or its last word, as `@Name:` lines do). A nickname that matches chats in two windows is an error listing both keys. Keys change when a window reloads; nicknames are kept across reloads, so they are what agents should use.
- **What a transcript item looks like.** Short and textual, so a page fits in a model's context:
  - `user` (with `from` when it has a label), `agent`: the text, cut at `maxChars` with a note of how much was left out;
  - `tool`: title, kind, status and, for edits, the paths changed; no diffs and no output beyond a few lines;
  - `permission`: title, detail, options (`id`, label, kind), decision;
  - `subagent`: task and status; `notice`: the text.
- **Waiting.** A tool call that waits holds a client's request open. Codex stops waiting for a tool after about a minute by default, and other clients have limits of their own, so `send_message` waits at most `timeoutSeconds` (45 by default) and then answers `pending` with the `messageId`; the caller goes on with `wait_reply`. While it waits the server sends MCP progress notifications with the target's state ("queued", "running", "waiting for permission"), which keeps clients that reset their timer on progress waiting longer.
- **Not waiting.** For an agent inside Faustian the reply still comes back: as today's relay does, it arrives in the sender's chat as a new message once the target's turn ends (labelled `B → A`). For an outside client it is kept by the hub for an hour, for `wait_reply`.

### Resources and notifications

Tools are enough for every use above; resources come in phase 3, for clients that show them:

- `faustian://chats`: the chat list; `notifications/resources/list_changed` when a chat opens or closes;
- `faustian://chat/{key}`: the latest page of a chat; with `resources/subscribe`, `notifications/resources/updated` when it changes state (finished a turn, waiting for permission). Updates are sent on state changes only, never per streamed word.
- No MCP prompts.

## Registration

### For the agents Faustian starts

- `AgentSession.mcpFor` gains the session (`mcpFor(account, cwd, caps, session)`), and the extension puts a `faustian` entry first in what `mcp.forSession` returns, so a server of the same name found elsewhere does not replace it:

  ```js
  { name: 'faustian', command: process.execPath, args: [<extension>/mcp-server/server.js],
    env: [{ name: 'ELECTRON_RUN_AS_NODE', value: '1' }, { name: 'FAUSTIAN_CHAT_TOKEN', value: <token> }] }
  ```

- **The chat token.** Made fresh for each chat when its agent starts (a new one when the chat is reopened), registered by the window with the hub (`{ t: 'chatToken', chat, token }`, kept only in memory) and dropped when the chat closes. The hub knows from it which chat is calling. The token is also put in the agent process's own environment, so a `faustian` server the agent's tool reads from its own settings (for example one the user added to Claude Code for terminal use) finds it, and the server always prefers the chat's token to an outside client's token: an agent inside Faustian is never treated as an outside client by accident.
- **On and off.** `faustian.mcp.agents` (default on). The MCP Servers panel shows the `faustian` server at the top as built in: it can be turned off, or given to chosen accounts, like any other.
- **Which tools an agent sees.** `tools/list` answers by role: an agent never sees `answer_permission` at all.
- **The agent is told.** `introduce` (and `AgentSession.systemNote`) say, when the server is given, that other agents can be reached with the `faustian` tools, and the `@Name:` instructions stay for agents whose tool takes no MCP servers.

### For outside clients

- **A stable command.** At activation Faustian writes `~/.faustian/bin/faustian-mcp` (owner-only), a small script that runs the current build's Node with `mcp-server/server.js`, so the command clients keep does not change when Faustian is updated or moved.
- **Connecting a client:** *Faustian: Connect An MCP Client*:
  1. asks for a name ("Claude Desktop") and shows the grants with their defaults (below);
  2. makes a client token, kept by the hub only as a hash (`~/.faustian/remote/clients.json`, owner-only);
  3. shows, once, the setting to paste, with a copy button for each of:
     - Claude Desktop: `claude_desktop_config.json`
       ```json
       { "mcpServers": { "faustian": { "command": "/Users/<you>/.faustian/bin/faustian-mcp", "env": { "FAUSTIAN_MCP_TOKEN": "…" } } } }
       ```
     - Claude Code: `claude mcp add faustian -e FAUSTIAN_MCP_TOKEN=… -- ~/.faustian/bin/faustian-mcp`;
     - Codex: a `[mcp_servers.faustian]` block for `~/.codex/config.toml`;
     - Cursor and others: the same command and variable.

  The token is never written to a log, shown again or sent anywhere.
- **Managing them:** *Faustian: MCP Clients* lists the clients, when each was last connected, and its grants; a grant can be changed and a client removed. Removing one closes its connections at once.
- If the Faustian CLI ships with a `faustian` command, `faustian mcp` can run the same server; the plan does not wait for it.

## Safety

The threat is the same as for the phone: whoever steers a chat can make an agent run commands. Two things are new: callers that are themselves agents, which can be talked into things by what they read, and loops between agents.

What the rules can and cannot do: the socket is owner-only, so every process of the user can open it, an agent's shell included. The hub's rules stop an agent from doing through the `faustian` tools what it may not do; they do not stop an agent that is allowed to run any shell command from writing to the socket by hand, any more than they stop it from editing the user's files. That is guarded where it is today: by the chat's permission cards.

### An agent never approves permissions

- `answer_permission` is not offered to agents and the hub refuses `permission.answer` from a chat token, for every chat, not only the caller's own: an agent that could approve another agent's command could get its own work done through it.
- No operation turns on automatic approval or changes a chat's mode or model; there is no MCP tool for either, for any caller. Those stay with the user, in the tab or on the phone.
- `answer_permission` (outside clients, when granted) offers only "allow once" and "reject" options; never "allow always", which the agent would keep in its own settings, as automatic approval already does.

### Whom an agent may reach

- An agent may read, message and stop:
  - the chats it is linked to (the existing "Talks With" links);
  - the chats it started with `start_agent`, which are linked both ways when they start.
- Any other chat: `faustian.mcp.agentReach` decides.
  - `ask` (default): the window of the target asks, without blocking the editor, "Deli Recep wants to message Varyemez Temel. Allow?". Allow links them, as the chat menu would; Deny answers the tool call with a refusal. Asking for a chat in another window asks in that window, and the link is kept by the hub while both chats are open.
  - `linked`: refused without asking;
  - `all`: allowed without asking.
- `list_chats` shows every chat, with `canMessage`, so the agent knows whom it may reach.

### Loops and caps

- **One counter for both ways of messaging.** A message from an agent carries a hop count: the sender's `autoRelays` plus one; the target takes it over, as `relay` does today, and the user writing to a chat sets it back to 0. `@Name:` lines and `send_message` count together, against `AUTO_RELAY_LIMIT` (8). At 8 the user is asked in the window ("Deli Recep has sent 8 messages to other agents without you. Let it continue?"); Allow starts the count again, and Deny or no answer in two minutes refuses the call with the reason and shows "Stopped after 8 automatic messages" in the chat.
- **Waiting in a circle.** The hub keeps who is waiting for whom (`send_message` with `wait`). A message that would close a circle (B asks A with `wait` while A is waiting for B) is refused at once: "Deli Recep is waiting for your reply; answer in your reply instead". Without `wait` it is queued as usual, which cannot lock.
- **Amounts past which the user is asked**, per chat (none of them stops an agent on its own; the owner's word: no limit nobody asked for). Allow starts the count again, as the user writing to the chat does; Deny or no answer in two minutes refuses the call:
  - 4 messages waiting for a reply at once;
  - 30 agent messages an hour;
  - 3 agents started with `start_agent`; an agent started by an agent asks once before it starts its first.
- **Account groups** (the owner's rule, to keep the use of personal and work accounts apart): the user puts each account in a group on its card (*Group*); accounts with no group are a group of their own. An agent starts agents only with accounts of its own account's group, on this computer and on another one (the caller's group goes with the call and is compared with the account's there). This is a rule, not an amount: nobody is asked, the call is refused with both groups named and the accounts it may use. Messaging across groups is not limited, and the user starts any account from anywhere.
- **Starting agents from an agent:** only in the caller's own folder or a known project, never anywhere on disk; `faustian.mcp.agentsMayStart` (default on) turns it off.
- **Caps per outside client:** 30 calls in 10 seconds, as for phones.

### Who sent it, in the chat

- Every message that does not come from the user carries a `label`, already shown above the message:
  - from an agent: `Deli Recep → Varyemez Temel`, as relays are labelled today;
  - from an outside client: `Claude Desktop (MCP)`, with the name given when the client was connected (not the name the client reports about itself);
  - its reply going back: `Varyemez Temel → Deli Recep`.
- A chat started by `start_agent` begins with a notice: started by whom, with which account.
- `faustian.log` records every call: caller, operation, chat, result; never message text. The hub's log records clients connecting and refusals.

### Outside clients: what is on and off

| Grant | Tools | Default |
| --- | --- | --- |
| `read` | `list_chats`, `read_chat`, `list_accounts`, `list_projects` | on |
| `message` | `send_message`, `wait_reply`, `stop` | on |
| `autoChats` | messaging a chat that runs without permission cards (automatic approval or an automatic mode) | off |
| `start` | `start_agent` | off |
| `permissions` | `answer_permission` | off |

- Tools of a grant that is off are not listed in `tools/list`; a call to one anyway is refused by the hub.
- `create_project` is never an outside client's: it needs the `projects` grant, which only the user's terminal has; the agents inside Faustian reach it with their `items` grant (`agentGrant` in `link/ops.js`).
- A message to a chat in automatic approval or an automatic mode is refused without `autoChats`: it would run whatever the client asks without anyone seeing a card.
- With no token, or one that was removed, the server answers every tool with "not connected: run Faustian: Connect An MCP Client".

### The user's terminal (the `faustian` command)

- A Link client with neither a token nor a chat is the user's own terminal, trusted as the editor is: every grant above, and `control` (`chat.option`, `chat.autoApprove`, which have no MCP tool), which no outside client or agent gets. Its messages are the user's own (no label; they set the hop counter and caps back; they join a running turn unless `--queue`), it may answer any option of a card, "allow always" too, and start agents in any folder, also continuing an earlier chat (`sessionId`).
- Automatic modes and automatic approval need a confirmation: the nickname typed on a terminal (`confirmed: 'typed'`), or a script's `--yes` (`'yes'`), which the window confirms in a modal dialog unless `faustian.cli.unattendedAutoApprove` is on.
- An agent's shell gets no more than the agent: Faustian puts `FAUSTIAN_CHAT` (the chat's id) and the chat's token in every agent's environment, the CLI sends both, and the hub then treats the command as that chat (agent rules, no `permissions`, no `control`). A chat that is gone leaves it reading only. This guards against mistakes; an agent can clear the variables, and its own permission to run commands stays the boundary.
- The MCP server without a token is never taken for the terminal.

## Voice commands, later

Phone access could later take spoken commands. The MCP tools are the place to land them: speech becomes text, text becomes one of the same operations, and the same rules apply.

1. **Speech to text** on the phone (the browser's speech recognition where it is good enough) or on the computer (a local model), sent over the existing encrypted channel.
2. **Text to intent:**
   - first, a small fixed grammar for the frequent commands: "allow", "reject", "stop Temel", "what is Recep doing", "tell Temel to run the tests";
   - for the rest, a model given the operation table from Link as its tools, as an MCP client: either a short-lived agent with an account the user picks, or a "dispatcher" chat that has the `faustian` server.
3. **Intent to operation:** the hub runs it with the phone's device grants, which are the phone's allowlist from PR #2 written as Link grants.
4. **Confirmation:** anything that approves, starts an agent or messages an automatic chat is read back and waits for a tap; a spoken "allow" alone never approves.

Nothing here is built for voice; the only requirement on this plan is that the phone's calls and the MCP tools end up as one operation table.

## Settings and commands

- `faustian.mcp.agents` (true): give the `faustian` server to the agents Faustian starts.
- `faustian.mcp.agentReach` (`ask`): `ask`, `linked` or `all`.
- `faustian.mcp.agentsMayStart` (true).
- Commands: *Faustian: Connect An MCP Client*, *Faustian: MCP Clients*.
- The MCP Servers panel lists `faustian` as built in, with its accounts.

## Phases

### Phase 0: the hub core and Faustian Link (about 3 days)

1. Split the hub into the core and phone access; every window joins at activation; roles in `hello`.
2. Link: `client.js`, `ops.js` and the read operations (`whoami`, `chats.list`, `chat.read`, `accounts.list`, `projects.list`), with the new window requests `transcript` and `projects`.
3. A test script that lists the chats of two windows through Link.

Done when:
- phone access behaves exactly as in PR #2: pairing, expiry and turning off still work, and turning it off leaves the socket up;
- with phone access off, two windows' chats are listed through Link;
- a connection that says `role: client` cannot register chats or answer requests;
- the hub exits a few minutes after the last window and client are gone.

### Phase 1: agents talk through MCP (about 1 week)

1. `mcp-server/server.js` with `list_chats`, `read_chat`, `send_message`, `wait_reply`, `start_agent`, `stop`, `list_accounts`, `list_projects`.
2. The `message` request and `done` event in the window, on `session.send` with `label` and `onDone`; the hub's reply store and wait-for graph.
3. Registration through `mcpFor`, chat tokens, `faustian.mcp.agents`, the panel entry, the note to the agent.
4. Reach (`ask`, `linked`, `all`), the shared hop counter, circles, caps, labels and logging.

Done when, with a stub agent and by hand with Claude Code and Codex:
- a Claude Code chat asks a Codex chat in another tab a question with `send_message` and `wait: true` and gets the answer in the same tool call;
- the same across two windows;
- a reply longer than the wait comes back through `wait_reply`, and, without waiting, as a labelled message in the sender's chat;
- two agents told to keep messaging each other stop at 8, and the chat says why; writing to the chat lets them go on;
- B asking A with `wait` while A waits for B is refused at once;
- no agent can list or call `answer_permission`, and the hub refuses `permission.answer` sent by hand with a chat token;
- an agent reaching an unlinked chat triggers the question in the right window; Deny refuses the call;
- `start_agent` from an agent opens a chat in the caller's folder with the notice, and a fourth start is refused;
- with Faustian closed, every tool answers "Faustian is not running".

### Phase 2: outside clients (about 4 days)

1. `~/.faustian/bin/faustian-mcp`, *Connect An MCP Client* with the snippets, *MCP Clients*, client tokens and grants in the hub.
2. `answer_permission` for clients with the `permissions` grant; `autoChats`.
3. README and website section; the `faustian` server in the MCP Servers panel.

Done when:
- Claude Desktop and Claude Code in a terminal, set up from the snippets, list chats, read one, send a message and wait for its reply;
- tools of grants that are off are not listed and are refused when called anyway;
- removing a client cuts it off within a second;
- an outside client cannot message a chat in automatic approval without `autoChats`;
- a `faustian` server added to Claude Code with an outside token, then used by a Claude chat inside Faustian, acts as that chat, not as the outside client;
- no token appears in `faustian.log`, `hub.log` or any output.

### Phase 3: resources and notifications (about 2 days)

1. `faustian://chats` and `faustian://chat/{key}`, with subscriptions and updates on state changes.
2. Progress notifications while waiting, checked against Claude Code and Codex timeouts.

Done when a client that subscribes is told within a second that a chat finished its turn or waits for permission, and nothing is sent while a reply is streaming.

## Tests

- **Unit tests:** Link's framing and reconnecting; the ops table against the MCP tool list; role checks in the hub; reach rules; the hop counter across `@Name:` and `send_message`; the wait-for circle; caps; transcript paging and cutting; chat handles (keys, nicknames, the last word, two windows with one nickname).
- **The MCP server against a recorded client:** `initialize`, `tools/list` per role, every tool's errors, a version older than the current one.
- **In a test window over CDP**, as for other features: two chats with a stub agent that calls the `faustian` tools, across two windows.
- **By hand:** Claude Code and Codex inside Faustian; Claude Desktop, Claude Code and Codex outside it.

## Decisions proposed

1. **One hub core, always on** while a window is open; phone access becomes a part of it that turns on and off.
2. **Faustian Link** (`extension/link/`) is the one client of the hub socket and holds the operation table; the MCP server and the CLI are front ends to it. Rules are enforced by the hub and the windows, never only in Link.
3. **Agents never answer permissions**, theirs or anyone's, and no caller turns on automatic approval or changes a mode through MCP.
4. **Agent messages reuse the relay model:** links for reach, labels for the sender, one hop counter with the existing limit of 8.
5. **Waiting is bounded** (45 seconds by default, then `wait_reply`), so no client's tool timeout loses a reply.
6. **Outside clients connect with a token** made by a command in Faustian; reading and messaging are on, starting agents, answering permissions and messaging automatic chats are off until granted.

## Open questions

1. **Reach default:** `ask` (proposed), or `all`, as the user may expect from "agents can talk to each other"?
2. **Starting agents from agents:** on by default with caps, or off until turned on? It spends another account's usage.
3. **Does an agent's own tool pass its environment to the MCP servers it reads by itself?** The chat token in the agent's environment (for a `faustian` server the user added to Claude Code) depends on it; to be checked per tool in phase 1, or the guarantee is dropped for that tool.
4. **Tool timeouts:** can Faustian give Codex (and others) a longer timeout for the `faustian` server through ACP, which has no field for it today?
5. **Outside clients without Faustian running:** should `start_agent` launch Faustian, or only answer that it is not running (proposed)?
6. **Stable chat ids:** keys change on reload and nicknames are only unique per window. Should the hub give each chat an id that survives reloads (from the agent's own session id)?
7. **The phone's allowlist as grants:** move PR #2's `POSTABLE` into Link's table in this work, or leave it until voice needs it?
