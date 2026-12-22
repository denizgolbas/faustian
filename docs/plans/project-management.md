# Plan: hierarchical project management, run by agents and the user

Status: phases 1 to 3 are partly built. Built: the data model and files, the hub's projects service (one writer, `rev`, the watcher, the permission table, caps), roll-up, the Projects activity bar with the Work and To Review views, the item and review pages with diffs, Start, Continue, the planner with `faustian-items` blocks, `ITEM:` lines, review with accept and reopen, a reviewer agent, *Commit Project Changes*, and the work-item Link operations in `link/ops.js`. Not built yet: the MCP tools (they come with the MCP server), *Start All Ready Children* with its limits and queue, the chat chip and *Attach To Work Item*, *Move Project Files*, *Split*, *Open Pull Request*, *Merge*, *Remove Worktree*, and phases 4 to 6.

## Goal

A project in Faustian is a tree of work items. An agent can lay the tree out, other agents can be started on any branch of it, and the user and the agents mark progress on the same items:

- **A tree of work, any depth.** A project branches into items, items into smaller items, one level under another.
- **An agent sets it up.** "Plan this project" turns a goal into the tree. The user edits, reorders and splits it.
- **Click and start, click and continue.** Any item can be started with an agent and account of the user's choice, in its own git worktree and branch, with the item's context given to the agent. Continue resumes the item's last chat.
- **Status and flags set by both sides.** A fixed status set (todo, running, needs you, done, to review, accepted, reopened) and free flags. An agent may say "done"; only the user, or a reviewer the user named, says "accepted".
- **Progress you can see.** A parent turns green only when everything under it is accepted. Until then it shows a bar and a count, "3/5".
- **Its own button on the left.** An activity bar entry with the work tree, the review queue and inline Start, Continue and Review buttons.
- **On the phone too.** The tree with progress, start or continue a branch, accept or reopen, and a notification when an item waits for review.
- **On other computers too.** An item can be started on another paired Faustian machine, with that machine's accounts and folders; its results come back to the project.

The README already lists "projects panel with worktrees and task lists" under *Planned*; this plan is that panel.

Not in scope:
- a general issue tracker for teams (several people editing one project live, permissions per person);
- time tracking, estimates in hours, sprints and burndown charts;
- Gantt charts or calendars;
- replacing Jira or GitHub Issues. A later phase syncs with them; Faustian's own model stays the source of truth;
- how machines pair and talk to each other (see `docs/plans/multi-machine.md`);
- Windows.

## How this fits the other plans

This plan adds a **projects service** to the hub and **work-item operations** to Faustian Link. It designs neither of those layers.

- **Phone access** (`docs/plans/remote-access.md`, merged): the hub process and its owner-only socket `~/.faustian/remote/hub.sock`; the phone page; Web Push in its phase 2.
- **The Faustian MCP server** (`docs/plans/faustian-mcp.md`, branch `plan/faustian-mcp`): the hub core that runs whenever a window is open, roles in `hello`, chat tokens, and **Faustian Link** (`extension/link/`, the operation table in `link/ops.js`). The work-item tools for agents (create children, claim, update status and flags, attach results, ask for review) are Link operations, offered as MCP tools by that server. Its rules for reach, caps and labels apply.
- **The Faustian CLI** (`docs/plans/faustian-cli.md`, branch `plan/faustian-cli`): `resolve.js` for names, the `call`/`result` protocol, `needs-confirmation`. The CLI gets `faustian items` and `faustian item ...` as thin mappings.
- **Jobs** (`docs/plans/jobs.md`, branch `plan/jobs`): the headless runner, permission allowlists, limits and quota checks. "Run unattended" on an item is a job run; nothing here re-plans unattended safety.
- **Docker** (`docs/plans/docker.md`, branch `plan/docker`): compose projects per worktree. "Start services first" applies to an item's worktree as it does to a chat.
- **Simulators** (`docs/plans/simulators.md`, branch `plan/simulators`): a device per line of work. An item that needs a device leases one for its chat.
- **Multi-machine** (`docs/plans/multi-machine.md`, branch `plan/multi-machine`, being written): Faustian talking to Faustian on other computers and running agents there with that computer's own accounts. This plan only uses it: a machine is one more place an item can run. Pairing, the channel and its security are designed there.

## What exists to build on

- **The sidebar.** `package.json` has one activity bar container, `faustian`, with the Accounts, Chats, Notes, Previews and MCP views. `sidebar.js` (`SidePanel`) hosts webview views that can also open as an editor tab (`openTab`, as the MCP Servers tab does); `notes.js` is a native tree view (`registerTreeDataProvider('faustian.notes', ...)`).
- **Projects are folders.** `projects.js` keeps `~/.faustian/projects.json` (path and last use) and discovers git repositories under the usual code folders. There is no notion of tasks yet, and no git worktree code anywhere (`grep -i worktree` finds only a comment in `projects.js`).
- **Starting and resuming chats.**
  - `startChat(context, account, cwd, prompt)` opens a tab and sends a first message;
  - `resumeChat(context, accountId, sessionId, cwd)` reopens an earlier chat by the agent's session id, or reveals it if open;
  - `resumeWithOther` reopens a chat and hands it to another account.
- **Handover.** `handOver` and `transcriptOf` pass work to another account, from a summary the agent writes or from the transcript. A reopened item whose account is at its limit continues the same way.
- **Sending with a callback.** `session.send(text, { label, onDone })`: `label` shows who a message came from; `onDone` gets the reply when the turn ends. `session.onTurnEnd(reply)` runs at every turn end (today: previews and `autoRelay`). `session.state` is `starting | idle | running | permission | failed | ended`.
- **Agents that talk.** "Talks With" links (`toggleLink`, `introduce`, `autoRelay`, `relay`) with the `AUTO_RELAY_LIMIT` hop counter.
- **Chats come back.** `saveOpenChats` writes `~/.faustian/open-chats.json` (account, session id, folder, nickname, queue, links, auto-approval); `restoreOpenChats` reopens them.
- **`chatAction`** handles what a chat screen asks for, from the tab and from a phone.
- **Agent marks** (`agentmarks.js`) colour the lines an agent changed with its name.
- **Ignored folders in a project.** `saveDropped` keeps attachments in `<folder>/.faustian/attachments` with a `.gitignore` of `*`; the jobs plan puts worktrees in `<folder>/.faustian/worktrees/`.

## Decisions proposed

1. **The tree lives in the repository**, in `.faustian/project/`, one Markdown file per item with front matter, so it is diffable, reviewable in a pull request and shared with a clone. A project can instead be kept personal, in `~/.faustian/projects/<id>/`, in the same format.
2. **What is personal stays out of the repository.** Accounts, chat session ids, worktree paths, machines and live state are kept in `~/.faustian/projects/<id>/runtime.json`. The repository says "a Claude agent is on it"; only this computer knows which account and which chat.
3. **One writer: the hub.** Every change, from a window, an agent, the CLI, the phone or another machine, is an operation sent to the hub's projects service, which applies it, writes the file and tells everyone. Nobody else writes the files; a hand edit or a `git pull` is read back in.
4. **Status is a fixed set; flags are free.** Who may set what is a table enforced by the hub. An agent can never accept, and never change its own acceptance criteria.
5. **One item, one branch, one worktree.** "Start" makes a worktree on a branch of its own, based on the nearest ancestor's branch or the project's base branch.
6. **Agents act through Link.** The planner, the workers and the reviewers use work-item tools through the `faustian` MCP server. Agents without MCP use a short text protocol that Faustian reads at the end of a turn.
7. **Green means accepted.** A parent is complete only when every child under it is accepted (or dropped). "Done" by an agent counts as progress, not as complete.
8. **A native tree view** in its own activity bar container, with a webview item page and review page as editor tabs.
9. **Faustian's model is the source of truth.** Jira and GitHub Issues sync comes last and maps onto it.
10. **Machines are a place to run, not a new model.** Another machine runs an item's chat; the item, its status and its files stay with the project's home hub.

## The data model

### Project

- A project belongs to a folder, normally a git repository's main checkout (the *home* folder).
- `project.json`:

  ```json
  { "v": 1, "id": "p7k2m9", "title": "Shop app v2", "baseBranch": "main",
    "review": "always", "depsNeed": "accepted", "branching": "nested",
    "defaults": { "tool": "claude", "mode": "default" } }
  ```

  - `id`: random, made once; it names the runtime folder, so two clones of one repository share the project but each computer keeps its own runtime;
  - `review`: `always` (every done item goes to review) or `onRequest`;
  - `depsNeed`: a dependency is satisfied when it is `accepted` (default) or already when `done`;
  - `branching`: `nested` (a child branches from its parent's branch when the parent has one) or `flat` (every item from `baseBranch`).
- The root of the tree is the project's goal item, created with the project.
- One project per folder. An item may name another folder (a second repository, such as a backend beside an app); see *Open questions*.

### Work item

One file per item: `.faustian/project/items/<id>.md`. Items are kept flat, with a `parent` field, so moving an item changes one line and no file is renamed.

```markdown
---
id: k3f9qa
parent: 7hd2mz
order: m
title: Login page
status: running
flags: [needs-design, risky]
owner: agent claude
folder: app
branch: faustian/login-page-k3f9qa
blockedBy: [p2xq8r]
pr: https://github.com/example/shop/pull/41
createdBy: planner
created: 2026-12-19T10:02:00Z
updated: 2026-12-19T14:40:12Z
rev: 7
---

Email and password sign-in on the web app, using the existing auth API.

## Acceptance

- [ ] Signing in with a valid account lands on the dashboard.
- [ ] A wrong password shows an error under the field, never a toast.
- [ ] The page passes the existing e2e suite.

## Result

Added `LoginPage` with form validation and the API call. Tests: 14 new, all passing.
```

| Field | Meaning |
| --- | --- |
| `id` | 6 random base32 characters; stable forever. Agents and links use it |
| `parent`, `order` | the tree. `order` is a sortable key (`a`, `m`, `t`, then `ma` between `m` and `t`), so reordering writes one file |
| `title`, body | the title; the description in prose; `## Acceptance` as a checklist; `## Result` written from the agent's report |
| `status` | the fixed set, below |
| `flags` | free words, set by the agent or the user |
| `owner` | `user`, `agent <tool>` or a person's name for a shared repository. Which account and which chat are in the runtime |
| `folder` | relative to the project's folder; omitted: the parent's |
| `branch` | the item's branch once started |
| `blockedBy` | ids of items that must be satisfied first (`depsNeed`) |
| `pr` | the pull request, when there is one |
| `createdBy` | `user`, `planner` or `agent`; drafts carry `draft: true` |
| `rev` | raised by the hub at every write; used to refuse stale edits |

- **Outline numbers** ("1.2.3") are computed from the order and shown in the tree; they change on reordering, so agents and links use ids. `resolve.js` (CLI plan) takes an id, an outline number or a unique title prefix.
- **The log:** `.faustian/project/items/<id>.log.jsonl`, append-only: status changes with who and when, comments, review findings, a criterion proposed by an agent. Faustian writes `.faustian/project/.gitattributes` with `*.jsonl merge=union`, so two branches that both added lines merge without a conflict.
- **The front matter** is a strict subset of YAML that Faustian writes itself (scalars, lists of scalars), read and written by `workitems/frontmatter.js` with no npm dependency, like `notes.js` reads skills. A file Faustian cannot read is shown in the tree as an error and is never overwritten.

### Runtime, per computer

`~/.faustian/projects/<project id>/runtime.json`, owner-only, written by the hub:

```json
{ "folder": "/Users/me/Projects/shop",
  "items": { "k3f9qa": {
    "machine": "local",
    "account": "claude-work",
    "worktree": "/Users/me/Projects/shop/.faustian/worktrees/k3f9qa",
    "chats": [ { "machine": "local", "account": "claude-work", "sessionId": "…", "nickname": "Deli Recep", "role": "worker", "started": 1766152920000, "ended": null } ],
    "question": null, "queued": false, "auto": false } } }
```

- `role` is `worker`, `planner` or `reviewer`.
- `machine` is `local` or the id of a paired machine (multi-machine plan). A machine's accounts and folders are its own: they are never copied into this file, only named.
- A chat started on an item is bound to it here; a chat attached by hand is added the same way.

### Statuses

| Status | Meaning | Set by |
| --- | --- | --- |
| `todo` | not started | created so; the user, or a reopen of a never-started item |
| `running` | started; an agent works on it, or did and will again | Start, Continue, claim |
| `needsYou` | shown, not stored: the item's chat waits for a permission card, or the agent asked a question (`ask_user`, kept in `question`) | live, from the chat's state; the question is stored in the runtime |
| `done` | the agent says it is finished | the agent working on it, or the user |
| `toReview` | a review is requested or under way | the agent (`request_review`), the user, or automatically when `review: always` |
| `accepted` | the user, or a reviewer the user named, accepts it | the user; a named reviewer with *may accept* |
| `reopened` | sent back with a comment; the comment goes to the agent | the user; a named reviewer with *may accept* |
| `dropped` | will not be done; left out of progress | the user only; an agent may propose it |

`blocked` is not a status: an item whose `blockedBy` is not satisfied shows a lock and cannot be started, whatever its status.

### Who may set what

The hub checks every operation against the caller: the user (a window, the phone, the CLI on a terminal), an agent working on the item (its chat token is bound to the item), another agent, or a named reviewer.

| Action | User | Agent on this item | Other agent | Named reviewer |
| --- | --- | --- | --- | --- |
| Create items | anywhere | children of its own item | no | no |
| Create drafts (planner) | | the planner chat: anywhere under the item it plans | no | no |
| Edit title, description | yes | its own item's description: append only | no | no |
| Edit acceptance criteria | yes | propose only; the user accepts the proposal | no | propose |
| Move, reorder, delete | yes | its own children while `todo` | no | no |
| `todo` → `running` (claim) | yes | when started on it; claim others only with `faustian.projects.agentsMayClaim` | same setting | no |
| → `done` | yes | yes | no | no |
| → `toReview` | yes | yes | no | no |
| → `accepted` | yes | **never** | never | only with *may accept* for that review |
| → `reopened` | yes | no | no | only with *may accept* |
| → `dropped` | yes | propose | no | propose |
| Flags | any | its own item and its children | no | its review item |
| Attach results | yes | yes | no | findings only |
| Start, continue an item | yes | its own children, within the MCP plan's caps on starting agents | no | no |

- An agent finishing its own item cannot also review it: a reviewer must be another chat, and the user picks it.
- *May accept* is given per review, in the review dialog, never as a project default; it is logged.
- Agent-created items carry `createdBy: agent` and are never auto-started unless the project's auto-start says so for agent items (off by default).

### Roll-up

- **Complete** (green check): every non-dropped child is complete, and the item itself is `accepted` when it has work of its own (a chat was started on it). A leaf is complete when `accepted`.
- **The count** ("3/5"): complete direct children out of non-dropped direct children.
- **The bar:** leaves under the item, split by state: accepted (green), done or to review (amber), running (blue), todo (empty). The tooltip says "12 of 20 tasks accepted, 3 waiting for review".
- **Bubbling:** a parent shows how many items under it need you and how many wait for review, as small counts beside the bar.
- Computed by the hub on every change and sent with the tree; never stored in the files.

## Storage and concurrent writes

### Where

| | In the repository (`.faustian/project/`) | Personal (`~/.faustian/projects/<id>/`) |
| --- | --- | --- |
| Diffable, reviewable in a PR | yes | no |
| Shared with a clone, survives a lost laptop | yes | no (backed up by *Back Up Faustian Data*) |
| Noise in `git status` of the main checkout | yes, until committed | none |
| Default | yes | chosen at *New Project*, or moved later with *Move Project Files* |

- Faustian never commits by itself. The Work view's title bar has *Commit Project Changes*, which commits only `.faustian/project/` in the home folder with a message listing what changed ("Login page: accepted; 2 items added").
- `.faustian/worktrees/` gets a `.gitignore` of `*`, as attachments do.

### Worktrees see the files too

A worktree on an item's branch has its own copy of `.faustian/project/`, as it was when the branch was made.
- The hub reads and writes only the home folder's copy. An agent in a worktree reads its item through Link, never from the files.
- The note given to every item agent says not to edit `.faustian/project/`.
- The review page shows changes to `.faustian/project/` in an item's diff as a warning, and *Merge* (below) leaves them out.

### One writer

- The **projects service** (`extension/workitems/service.js`) runs in the hub, beside the devices service of the simulators plan. It loads a project when a window, the phone, an agent or the CLI first asks for it, and keeps the tree in memory.
- Every change is an operation (`item.create`, `item.setStatus`, ...), applied one at a time per project, written with a temporary file and a rename, then broadcast to every window, phone and client following the project.
- A write may carry `expectRev`. A title edited in a window from a stale tree is refused, and the window shows the current text to retry.
- A file watcher on `.faustian/project/` reads back hand edits, `git pull` and branch switches in the home folder. Changes are operations, not whole files, so the hub re-reads the file and applies the operation to what is there now.
- While no hub runs (no window, no job), nothing writes. Windows do not fall back to writing themselves.

## Breakdown: "plan this project"

1. **New Project** (Work view title bar, or *Faustian: New Project*): a folder (the known projects first, from `projects.js`), a title, a goal (several lines), the base branch, and where to keep the files.
2. **Plan With An Agent** on the root, or **Break Down** on any item: pick an account. A planner chat starts in the home folder, in the tool's read-only or plan mode where one exists, with:
   - the goal, and, for an item, its ancestors and existing children;
   - how to size items: a leaf is work for one chat, roughly an hour or two; at most four levels under the item; every leaf has acceptance criteria; dependencies only where order matters;
   - the tools: `project_overview`, `create_items` (a nested batch), `update_items` (drafts only).
3. The planner's items arrive as **drafts**: shown in italics with a *Draft* tag, not counted in progress, not startable.
4. The user edits titles, criteria and order in the tree and the item page, drags to move, uses *Split* (two new siblings from one, by hand or by asking the planner) and *Merge Into Parent*, or tells the planner in its chat what to change. The planner can change drafts only.
5. **Accept Plan** turns every draft under the item into `todo`; **Discard Drafts** removes them. Both are one operation, logged.
6. **Without MCP:** the planner ends its reply with a fenced block, `faustian-items`, an indented outline with `- [ ]` criteria and `after:` lines for dependencies. Faustian reads it at the end of the turn and makes the same drafts.

## Starting work

### Start

*Start* on an item (inline button, item page, phone, CLI, or an agent on its own child):

1. **Checks:** not blocked, not a draft, the running limit has a slot (else the item is queued, below).
2. **Where and who:** a quick pick of accounts, last used for this project first, then *On Another Machine...*, which lists the paired machines and their accounts and folders (from the multi-machine plan). Mode, model and effort as in the composer. The account is remembered as the item's in the runtime.
3. **Worktree.** On this computer: `git worktree add <home>/.faustian/worktrees/<id> -b faustian/<slug>-<id> <base>`, where `<base>` is the nearest ancestor's branch (`branching: nested`) or `baseBranch`. An existing branch or worktree is reused. On another machine, that machine makes the worktree in its own clone of the repository (matched by remote URL, see *Machines*).
4. **Context.** The first message, labelled `▣ 1.2 Login page`, gives the agent:
   - the project goal and the chain of ancestors (title and description);
   - the item's description and acceptance criteria, numbered;
   - results of satisfied dependencies, and of done or accepted siblings (summary and files changed);
   - its branch and worktree, and that `.faustian/project/` is not to be edited;
   - how to report: the item tools, or the text protocol.

   Kept under 12,000 characters; long results are cut from the middle, as `transcriptOf` does.
5. **The chat** opens with `startChat` in the worktree (or through the other machine), is bound to the item in the runtime, and the item goes to `running`.

*Start* can also be given a different folder than a worktree (*Start In The Main Checkout*), for items that only read or plan.

### Continue

- Resumes the item's last worker chat with `resumeChat` in its worktree, or reveals it if open, on the machine it ran on.
- *Continue With Another Account* uses `resumeWithOther`: a handover to the new account in the same worktree.
- A reopened item continues the same way, with the review comment as the first message (labelled `Review → Deli Recep`).

### Several at once

- *Start* on a parent offers *Start All Ready Children*: every unblocked `todo` child, each with the account picked once or one per child.
- `faustian.projects.maxRunning` (3) and `faustian.projects.perAccount` (2) bound running items; machines have their own limits (multi-machine plan). An item over the limit is *queued* and starts when a slot frees, in tree order.

### Auto-start (optional)

- Per project, off by default: `autoStart: off | ready | readyAndAgentItems`.
- When a dependency is satisfied or a slot frees, the next unblocked `todo` items start with their remembered account or the project's default. Never without an account, never with automatic approval or an automatic mode unless the project opts in with the jobs plan's confirmation.
- The jobs plan's quota check (`minQuotaLeft`) runs before each automatic start; an account low on quota skips to the next item or waits.
- Auto-started chats open as tabs in the background (no focus taken), or as job runs when the item says *Unattended*.

### Unattended runs

*Run Unattended* starts the item as a job run (jobs plan): its runner, allowlist and limits, with the item's context as the prompt and the item's worktree as `worktree`. The run's `OUTCOME:` maps to `done` or to `needsYou` with the reason. The run appears in the item's chats and can be continued in a tab.

## Reporting from the agent

Link operations, offered as tools by the `faustian` MCP server. For a chat bound to an item, `item` defaults to its own.

| Operation | MCP tool | Who | What it does |
| --- | --- | --- | --- |
| `project.overview` | `project_overview` | any agent of the project | the tree: ids, outline numbers, titles, statuses, progress; one level or a subtree |
| `item.get` | `get_item` | any agent of the project | one item: description, criteria, results of its dependencies and siblings, log |
| `items.create` | `create_items` | planner (drafts); worker (children) | a nested batch; past 50 items in a call or 200 in a chat the user is asked "Allow?" in the chat's window |
| `items.update` | `update_items` | planner (drafts); worker (own description, append) | |
| `item.claim` | `claim_item` | an agent with `agentsMayClaim` | takes an unblocked, unowned `todo` item; binds the chat |
| `item.setStatus` | `set_status` | per the table | `done` requires a summary and, per criterion, met or not with a line of evidence |
| `item.flags` | `set_flags` | per the table | add or remove flags |
| `item.attach` | `attach_result` | worker | summary, PR link, notes, paths of produced files |
| `item.requestReview` | `request_review` | worker | `toReview`, with a note for the reviewer |
| `item.ask` | `ask_user` | worker | a question: the item shows *needs you* and the question, on the computer and the phone; the answer comes back as a message |
| `review.submit` | `submit_review` | the reviewer chat | findings (severity, file, line, text), criteria checked, a verdict; accepts or reopens only with *may accept* |
| `item.start` | `start_item` | worker, for its own children | as the MCP plan's starts: past the usual amount the user is asked |
| `project.create` | `create_project` | any agent inside Faustian, while `faustian.projects.agentsMayCreate` is on (built) | a new project of its own; see *Agents creating projects* below |

Operations for the user only (windows, phone, CLI, outside MCP clients with a `projects` grant, off by default): `project.create` (apart from an agent's own, below), `item.edit`, `item.move`, `item.delete`, `item.accept`, `item.reopen`, `item.drop`, `plan.accept`, `plan.discard`, `item.continue`, `review.start`.

### Agents creating projects

An agent inside Faustian (a chat token, or a command run in a chat) may create a project with `create_project` while `faustian.projects.agentsMayCreate` is on (on by default). The window sends the setting to the hub with the other project settings; `model.may` (`createProject`) and the hub's projects service check it, and the MCP server offers the tool only while it is on (`agentsIf: 'mayCreateProjects'`). Outside MCP clients never get it: they still need the `projects` grant, which they cannot be given. The user's terminal keeps creating anywhere, as the user.

- **Where.** The chat's own folder or a folder inside it, or a folder open in Faustian (the known projects and the open chats' folders, as `list_projects` gives them). Links are followed before comparing, so a link inside the chat's folder that leads elsewhere is refused. The folder must exist; the agent cannot create folders this way. Never the home folder; a chat working in the home folder or a drive's root gets only that folder itself, not everything under it.
- **How many.** Not limited (a cap of 3 a day per chat was removed at the owner's word); one project per folder as for the user.
- **Who made it.** The root item's `createdBy` is the agent's nickname, the root's log says `agent <nickname>` and the chat's key, and `project.json` has `createdBy: { agent, chat }`.
- **Where the files go.** In the repository by default, as for the user; `personal: true` keeps them in `~/.faustian/projects/<id>/`.
- **The user is told.** The agent's window shows "<Agent> created the project <title> in <folder>." with *Open* (the project in the Projects sidebar and its goal's page) and *Delete* (after asking, the project's files: its `.faustian/project/` folder, or its personal folder, and its runtime file; the folder itself and worktrees stay). The project is in the Projects sidebar at once.
- **What does not change.** An agent still never accepts an item, still cannot delete, move or drop projects or items beyond what the table above allows, and a planner's drafts still need *Accept Plan*. Deleting a project is a window's own operation (`project.delete`), not in the Link table.

- **Faustian checks what it can.** Files changed and commits come from `git diff --name-status <base>...<branch>` and `git log`, not from the agent's word. A `done` with no commits on the branch is kept, with a warning on the review page.
- **Without MCP:** the last lines of a reply may be `ITEM: done: <summary>`, `ITEM: review: <note>`, `ITEM: ask: <question>` or `ITEM: flag: +risky`, read by `onTurnEnd` as the jobs plan reads `OUTCOME:`.
- Every operation from an agent is logged in the item's log and in `faustian.log`, with the chat's nickname; never message text.

## Review

- **The queue.** The *To Review* view lists `done` and `toReview` items, oldest first, with the agent, the machine, the branch and the number of files changed.
- **The review page** (an editor tab):
  - the acceptance criteria, each with the agent's claim (met or not, evidence) and, once there is one, the reviewer's;
  - the agent's summary and notes;
  - files changed, each opening in the editor's own diff view (`vscode.diff` between the base and the branch); a whole-branch diff;
  - commits, the PR link with its checks (from `gh pr view --json` when `gh` is signed in);
  - reviewer findings, each opening its file at its line;
  - the item's log.
- **Open PR.** *Open Pull Request* pushes the branch and runs `gh pr create` from the worktree, against the base branch, with the item's title, description and criteria in the body. The agent may also open it and attach the link.
- **Reviewer agent.** *Ask An Agent To Review*: another account or tool (the user picks; the item's own chat is not offered). A reviewer chat starts in the item's worktree, in read-only or plan mode, with the criteria, the summary and the diff, and the tool `submit_review`. The dialog has *May accept or reopen* (off by default).
- **Accept.** The user accepts: the item turns `accepted`, roll-up updates, the chat gets a notice. The page offers next steps, none of them automatic:
  - *Merge*: merge the PR with `gh pr merge`, or the branch into its base locally, leaving `.faustian/project/` out;
  - *Remove Worktree* after merging;
  - auto-start of the items it unblocked.
- **Reopen.** A comment is required. It is written to the log and sent to the item's chat (resumed if closed, on its machine) as a message labelled `Review → <nickname>`. The item goes to `reopened`, then `running` when the agent takes it up.

## The interface

### The Projects activity bar entry

A second container in `package.json`, `faustian-projects`, with its own icon (`media/projects.svg`, the agent's head over a small tree), and two views:

- **Work** (`faustian.work`): a native tree view (`TreeDataProvider` with a `TreeDragAndDropController`).
  - Projects at the top level (the open folders' projects first), then the tree.
  - **Label:** outline number and title. **Description:** for a parent, the count and a text bar ("3/5 ▰▰▰▱▱"); for a running leaf, the nickname, the account and the machine when it is not this one ("Deli Recep · claude-work · studio-mac"); flags as short tags.
  - **Icons by status:** `circle-large-outline` (todo), `sync~spin` (running), `bell-dot` (needs you), `check` in amber (done), `eye` (to review), `pass-filled` in green (accepted), `issue-reopened` (reopened), `circle-slash` (dropped), `lock` (blocked). A parent's icon is a progress ring drawn as SVG (cached files, as `tabIcon` does), turning into a green filled check when complete.
  - **Inline buttons** by state (`contextValue`): *Start* on todo, *Continue* on running and reopened, *Review* on done and to review, *Open Chat* when a chat is open.
  - **Context menu:** Start With..., Start On Another Machine..., Run Unattended, Add Child, Break Down, Split, Edit, Flags, Blocked By..., Drop, Open Worktree, Open PR, Copy Id.
  - **Drag and drop** to move and reorder; dropping an item onto another as a dependency with the modifier key.
  - **Tooltips** in Markdown: status, owner, progress in words, the question when it needs you.
- **To Review** (`faustian.review`): the queue above.
- **Filters** in the title bar: *All*, *Mine* (owner `user`), *Running*, *Needs You*, *To Review*, *Blocked*; plus a search box (the tree's own filter on type).
- **Title bar:** New Project, Plan With An Agent, Commit Project Changes, Collapse All, Open Board.

### The item page

An editor tab (a webview, like the MCP Servers tab), opened by clicking an item: title and status chip; flags editor; description and criteria, editable in place or as the Markdown file; owner, account, machine; folder, branch, worktree; the chats with *Open* and *Continue*; results; dependencies; children with their progress; the review history; the log; buttons for what the status allows.

### The board (later in phase 1, optional)

*Open Board*: a tab with the tree as columns by status for one subtree, cards draggable between the user's columns (todo, accepted, reopened, dropped). Built from the same state; nothing new is stored.

### Chat and item, both ways

- A chat bound to an item shows a chip in its top bar: `▣ 1.2 Login page · running`. Clicking it opens the item page; the chat's `...` menu has *Attach To Work Item...* and *Detach*.
- The chat snapshot gains `item: { project, id, number, title, status }`; `saveOpenChats` keeps the item, so a restored chat is bound again.
- Agent marks show the item beside the name ("Deli Recep · 1.2").
- The Chats panel and the History tab get a *Work item* filter.

## Machines

How machines pair, reach each other and what may cross between them is the multi-machine plan's. This plan needs only these points from it:

- **An owner and a Start target can be a machine.** The runtime's `machine` names it; the account and folder are that machine's own, picked from what it lists.
- **The same repository there.** The other machine needs a clone of the project's repository, found by its remote URL among its known projects. The item's branch is made there and pushed to the shared remote, so the PR and the diff come from the remote. Without a shared remote, starting on that machine is refused with the reason.
- **Results come back over the same channel:** the agent's tool calls from the other machine reach this project's hub as Link operations, with the chat's identity carried by the multi-machine channel. `git diff` for the review page is run against the pushed branch here, or asked from the machine when the branch is not pushed yet.
- **The tree shows where.** A running item on another machine shows the machine's name in its description and on the item page; its chat opens here through the channel, as a phone or a job run is followed.
- **One writer still.** The other machine never writes this project's files; it only sends operations.
- When the machine is unreachable, its items show *machine offline* and keep their status; *Continue* offers to hand over to a local account.

## Phone

Through the hub's phone access, with a *Projects* screen beside the chat list:

- the tree with progress bars and counts, collapsed below the first level; items that need you and items to review on top;
- an item: status, summary, criteria, flags, the machine it runs on, its chat (opens the existing chat view);
- *Start* (account and machine picked as for a new agent) and *Continue*;
- *Accept*, and *Reopen* with a comment, typed or dictated;
- notifications (Web Push, remote access phase 2): "Login page is ready for review", "Login page needs you: <first words of the question>". Never descriptions, diffs or code.

The phone's calls are Link operations with the phone's grants; accepting from the phone is allowed (decided by the user being the one holding a paired phone), and logged as from that device.

## The command line

From the CLI plan's `resolve.js` and exit codes:
- `faustian items [<project>] [--status S] [--json]`;
- `faustian item show|start|continue|accept|reopen|flag <item> [--account A] [--machine M] [--comment T]`;
- `faustian project plan <project> --account A`.

An agent running `faustian item accept` on its own item is refused by the hub, as `faustian allow` on its own card is.

## Jira and GitHub Issues, later

- **Faustian stays the source of truth** for the tree, statuses and acceptance. A synced item carries `external: github:owner/repo#12` or `jira:SHOP-12` in its front matter.
- **Import:** a GitHub issue with its sub-issues, a milestone, or a Jira epic with its stories and sub-tasks, becomes a subtree, as drafts.
- **Export and update:** items become issues; status changes, the PR link and the result summary are pushed as fields or comments; a status mapping table per project (Faustian `accepted` → Jira *Done*, and so on).
- **From outside:** comments made in the issue appear in the item's log; a remote status change shows as a suggestion, never applied by itself.
- **How:** GitHub through `gh` (already used for PRs). Jira either through a REST token in the editor's secret storage, or through a sync agent chat that has the Atlassian MCP server and the item tools; see *Open questions*.

## Settings and commands

- `faustian.projects.maxRunning` (3), `faustian.projects.perAccount` (2).
- `faustian.projects.agentsMayClaim` (false).
- `faustian.projects.agentsMayCreate` (true): agents may create projects of their own (see *Agents creating projects*).
- `faustian.projects.contextChars` (12000).
- `faustian.projects.notify` (`["needsYou", "toReview"]`).
- Per project, in `project.json`: `review`, `depsNeed`, `branching`, `autoStart`, `defaults`.
- Commands: *Faustian: New Project*, *Faustian: Plan Project*, *Faustian: Work Items* (quick search by number or title, like `Cmd+Alt+J` for chats), *Faustian: Review Queue*, *Faustian: Commit Project Changes*, *Faustian: Move Project Files*.
- Status bar: the working-agents item adds "2 to review" when there are items waiting.

## Phases

### Phase 0: prerequisites

The hub core and Faustian Link phase 0 from the MCP plan (hub always on while a window is open, roles, `link/ops.js`). Phase 4 needs the jobs plan's runner; the machine parts need the multi-machine plan. Each phase below works without the ones after it.

### Phase 1: the model, the tree and starting by hand (about 1.5 weeks)

1. `workitems/frontmatter.js`, the item and project files, `runtime.json`, the log with its `.gitattributes`.
2. The projects service in the hub: load, operations, single writer, `rev`, the watcher, broadcast to windows.
3. The *Projects* activity bar container, the Work view with icons, progress rings, counts, filters, drag and drop; the item page.
4. Statuses and flags set by the user; roll-up; dependencies and the blocked lock.
5. *Start*: worktree and branch, context message, chat bound to the item; *Continue*; *Start All Ready Children* with the limits and the queue.
6. The chat chip, *Attach To Work Item*, the item in `saveOpenChats`.
7. *Commit Project Changes*, *Move Project Files*.

Done when:
- a project of 3 levels and 15 items made by hand shows correct counts and bars, and a parent turns green only once its last child is accepted;
- *Start* on a leaf makes `.faustian/worktrees/<id>` on `faustian/<slug>-<id>` from the parent's branch, opens a chat there with the context, and `git status` in the home folder shows nothing but `.faustian/project/` changes;
- closing the chat and Faustian, then *Continue*, resumes the same agent session in the worktree;
- two windows open on the project see each other's changes within a second, and a stale title edit is refused and shown;
- a hand edit of an item file and a `git pull` that changes items appear in the tree without a reload; a file with broken front matter shows as an error and is not overwritten;
- a fourth *Start* with `maxRunning: 3` queues and starts when one of the three is marked done.

### Phase 2: agents plan and report (about 1 week)

1. Link operations and MCP tools: `project_overview`, `get_item`, `create_items`, `update_items`, `claim_item`, `set_status`, `set_flags`, `attach_result`, `request_review`, `ask_user`, `start_item`.
2. Chat tokens bound to items; the permission table in the hub; caps.
3. The planner: *Plan With An Agent*, *Break Down*, drafts, *Accept Plan*, *Discard Drafts*, *Split*.
4. The text protocols: `faustian-items` blocks and `ITEM:` lines.
5. Git facts on `done`: files changed and commits from the branch.

Done when, with a stub agent and by hand with Claude Code and Codex:
- a planner turns a goal into a tree of drafts, the user edits two of them and accepts the plan;
- a worker marks its item done with a summary and per-criterion claims; the item shows the files changed from git;
- a worker's `set_status accepted`, and an edit to its own criteria, are refused and logged;
- an agent cannot create items outside its own subtree, or more than the caps;
- a Gemini or Antigravity chat without MCP reports with `ITEM: done:` and plans with a `faustian-items` block;
- `ask_user` shows *needs you* with the question, and the answer reaches the chat.

### Phase 3: review (about 1 week)

1. The To Review view and the review page with diffs, criteria, commits.
2. *Open Pull Request* and PR status through `gh`.
3. The reviewer agent with `submit_review`, findings, *may accept*.
4. Accept with *Merge* and *Remove Worktree*; reopen with the comment sent back to the chat.
5. Notifications on the computer.

Done when:
- a done item's diff opens file by file in the editor's diff view, and changes to `.faustian/project/` in it are flagged;
- a Codex reviewer reviews a Claude worker's item, its findings open at their lines, and without *may accept* its verdict is only a recommendation;
- reopening resumes the closed worker chat with the comment labelled `Review → <nickname>`, and the item goes back to running;
- accepting the last child turns the parent green in the editor and in a second window at once.

### Phase 4: running many, unattended, on other machines (about 1 week)

1. Auto-start with quota checks; *Run Unattended* through the jobs runner.
2. Machines as Start targets: the account picker, worktrees there, results and diffs back, the machine in the tree, *machine offline*.
3. The CLI commands, if the CLI exists by then.

Done when:
- with `autoStart: ready`, accepting an item starts the two items it unblocked, within the limits, and an account below `minQuotaLeft` is skipped;
- an unattended run of an item ends `done` with its result attached, or *needs you* with the reason;
- an item started on a second, paired machine with that machine's account shows the machine in the tree, its chat can be followed here, its `done` and its diff arrive here, and the review page shows the pushed branch.

### Phase 5: the phone (about 4 days)

1. The Projects screen: tree, item, Start, Continue, Accept, Reopen.
2. Web Push for *to review* and *needs you* (needs remote access phase 2).

Done when an item can be started, followed, accepted and reopened from an iPhone home screen app and Android Chrome, and a "ready for review" notification arrives with the page closed.

### Phase 6: Jira and GitHub Issues (about 1 week, when wanted)

Import as drafts, export, status mapping, comments in the log, suggestions for remote status changes.

Done when a Jira epic with stories and sub-tasks imports as a subtree, and accepting an item moves its Jira issue to the mapped status with the PR link in a comment.

## Tests

- **Unit tests:**
  - front matter: reading and writing round trips, strange titles (colons, quotes, Turkish letters), refusal of what it cannot read;
  - order keys: inserting between any two, many times;
  - the service: operations, `rev` conflicts, the watcher with a changed and a deleted file, two clients at once;
  - roll-up: counts, bars, dropped items, parents with own work, drafts left out;
  - dependencies: blocked, `depsNeed`, cycles refused;
  - the permission table, for every caller and action;
  - the context builder: the 12,000-character cut, ancestors, siblings, dependencies;
  - the text protocols: `ITEM:` lines and `faustian-items` blocks, malformed ones ignored with a notice;
  - worktree and branch naming, base branch choice, reuse of an existing one (on a temporary repository).
- **In a test window over CDP**, as for other features: a stub agent plans, two workers report, a reviewer reviews, the user accepts from the tree; a phone client accepts one.
- **By hand:** Claude Code and Codex as planner, worker and reviewer on a real repository; a second Mac as a machine once the multi-machine plan is in.

## Open questions

1. **Committing project changes.** By hand (proposed), or should Faustian commit `.faustian/project/` itself, perhaps on a separate ref (`refs/faustian/project`) so the main checkout never shows them as changes?
2. **Several repositories in one project** (an app and its backend). Per-item `folder` outside the home folder, or one project per repository with links between them?
3. **`done` and `toReview`.** Are both needed, or should every `done` simply be in the review queue (with `review: always`, they are close to one)?
4. **Progress count.** Direct children ("3/5", proposed) or leaves? The bar already counts leaves.
5. **Agents claiming work.** Off by default (proposed). Should an orchestrator agent, named by the user, be allowed to claim and start items across the whole project?
6. **Reviewer may accept.** Per review (proposed), or as a standing project setting for a trusted reviewer account?
7. **Front matter or JSON.** Markdown with front matter is proposed for readable diffs; is a restricted YAML subset safe enough, or should the front matter be JSON?
8. **Branch layout.** `nested` (children branch from the parent, PRs target the parent's branch) as default, or `flat`, which is simpler to merge but loses the integration step?
9. **Jira.** A REST token in secret storage, or a sync agent chat that uses the Atlassian MCP server the user already has?
10. **Machines without a shared remote.** Refuse (proposed), or let the other machine send a bundle (`git bundle`) over the multi-machine channel?
