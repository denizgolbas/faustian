// Faustian Link's table of operations: one entry for each thing a client (the MCP server, the CLI,
// later the phone and voice) may ask the hub. The MCP server builds its tools and the CLI its
// commands from this table, so both have the same names, arguments and limits. The hub checks
// arguments and grants against it; the rules themselves are kept by the hub and the windows.
//
// Argument types: 'string', 'integer', 'number', 'boolean', 'array', 'object'; `required` lists what must be given;
// `enum` the only values a string may have.
// Grants: read (see), message (steer), start (start agents), permissions (answer cards), control
// (chat options and automatic approval: the user's own terminal only), items (an agent's
// work-item tools: the hub checks each call against who may set what, see workitems/model.js),
// projects (the user's own project operations: the user's terminal only), devices (simulators,
// emulators and runs, see docs/plans/simulators.md: the user's terminal only for now), docker
// (start, stop and restart containers, see docker/ops.js for the tiers: the user's terminal only
// for now; Docker's read rows need only read, and its destroy tier is not offered over Link), jobs
// (list, run, cancel, pause and resume jobs) and jobsAdmin (create, change and delete them; see
// jobs/ops.js). `agentsIf: 'mayRunJobs'` gives an operation to agents only while the user lets
// agents run jobs (faustian.jobs.agentsMayRun); the hub checks it again. `agentGrant` lets the
// agents inside Faustian (chat tokens, never outside clients) call an operation with that grant
// instead of `grant`; project.create uses it, with `agentsIf: 'mayCreateProjects'`
// (faustian.projects.agentsMayCreate), and the projects service applies an agent's limits.
// `tool` is the operation's name as an MCP tool (none: not offered as a tool); `agents: false`
// keeps it from the agents inside Faustian whatever their grants (see the hub). An argument with
// `cli: true` is for the user's terminal only and is left out of the MCP tool.
// browser (an agent's own web pages in its chat's preview, see link/browser.js) is an agent's
// only, with `agentsIf: 'mayBrowse'` (faustian.browser.agents); the window checks it again.

const OPS = [
  {
    name: 'whoami',
    grant: 'read',
    description: 'Who is calling, and what it may do.',
    args: {},
  },
  {
    name: 'chats.list',
    tool: 'list_chats',
    grant: 'read',
    description: 'The chats open in every Faustian window, with their state. A chat an agent started has startedBy: the starting chat\'s key (while it is open) and nickname. outcome says where its work stands once its turn is over: children (its turn ended but chats it started or its own background work still run; childrenRunning counts them), interrupted (the turn ended before it finished: cancelled, an error, the agent died, Faustian quit), limit (the account\'s usage limit; resetsAt), done, ready; working and waiting while a turn runs.',
    args: {
      window: { type: 'string', description: 'Only the chats of this window.' },
      state: { type: 'string', description: 'Only chats in this state: starting, idle, running, permission, failed or ended.' },
    },
  },
  {
    name: 'chat.read',
    tool: 'read_chat',
    grant: 'read',
    description: 'A page of a chat\'s transcript, newest last, in short text.',
    args: {
      chat: { type: 'string', required: true, description: 'The chat: its key (window:chat) or its nickname.' },
      before: { type: 'integer', min: 0, description: 'Only items before this position (from an earlier page\'s nextBefore).' },
      limit: { type: 'integer', min: 1, max: 100, description: 'How many items (20 by default).' },
      maxChars: { type: 'integer', min: 100, max: 20000, description: 'Longest text kept per item (2000 by default).' },
    },
  },
  {
    name: 'accounts.list',
    tool: 'list_accounts',
    grant: 'read',
    description: 'The agent accounts set up in Faustian, with each one\'s group, plan and usage limits (percent used, when the limit resets) where its tool reports them. An agent starts agents only with accounts of its own account\'s group. An account with a zero balance (balanceEmpty, balanceNote) is still usable: it runs free models; prefer one with credit for paid models.',
    args: {},
  },
  {
    name: 'projects.list',
    tool: 'list_projects',
    grant: 'read',
    description: 'The known projects, and the folders of open chats.',
    args: {},
  },
  {
    name: 'chat.send',
    tool: 'send_message',
    grant: 'message',
    description: 'Sends a message to a chat. With wait, waits for the reply (at most timeoutSeconds) and returns it; when it is not ready in time the answer is pending with a messageId for wait_reply. An agent inside Faustian that does not wait gets the reply in its own chat as a new message.',
    args: {
      chat: { type: 'string', required: true, description: 'The chat: its nickname (or the last word of it) or its key (window:chat).' },
      text: { type: 'string', required: true, maxLength: 100000, description: 'The message.' },
      wait: { type: 'boolean', description: 'Wait for the reply (false by default).' },
      timeoutSeconds: { type: 'integer', min: 1, max: 600, description: 'How long to wait for the reply (45 by default).' },
      // The user's own message joins a busy chat's turn unless it is queued; messages of agents and
      // MCP clients always wait for a turn of their own.
      queue: { type: 'boolean', cli: true, description: 'Wait for the running turn to end instead of joining it.' },
    },
  },
  {
    name: 'reply.wait',
    tool: 'wait_reply',
    grant: 'message',
    description: 'Waits for the reply to a message sent earlier with send_message or start_agent.',
    args: {
      messageId: { type: 'string', required: true, description: 'The messageId send_message or start_agent gave.' },
      timeoutSeconds: { type: 'integer', min: 1, max: 600, description: 'How long to wait (45 by default).' },
    },
  },
  {
    name: 'chat.stop',
    tool: 'stop',
    grant: 'message',
    description: 'Stops the turn a chat is running.',
    args: {
      chat: { type: 'string', required: true, description: 'The chat: its nickname or its key.' },
    },
  },
  {
    // The owner's marks on a chat (chatflags.js); list_chats gives them as starred and important.
    name: 'chat.flag',
    tool: 'set_chat_flag',
    grant: 'message',
    description: 'Marks a chat for the user, or clears the mark: starred (followed: it stays in the Takipte group at the top of the user\'s chat list) or important (a flag: it comes first in its group). list_chats gives both as starred and important. Mark a chat when the user asks for it, or when it plainly needs their attention.',
    args: {
      chat: { type: 'string', required: true, description: 'The chat: its nickname or its key.' },
      flag: { type: 'string', required: true, enum: ['starred', 'important'], description: 'starred or important.' },
      on: { type: 'boolean', required: true, description: 'Set the mark (true) or clear it (false).' },
    },
  },
  {
    name: 'permission.answer',
    tool: 'answer_permission',
    grant: 'permissions',
    agents: false,
    description: 'Answers a chat\'s open permission question: allow it once, or reject it. Read the chat first for the question\'s item and option ids.',
    args: {
      chat: { type: 'string', required: true, description: 'The chat: its nickname or its key.' },
      item: { type: 'string', required: true, description: 'The permission question\'s id (read_chat gives it).' },
      option: { type: 'string', required: true, description: 'The id of an "allow once" or "reject" option of that question.' },
    },
  },
  {
    name: 'agent.start',
    tool: 'start_agent',
    grant: 'start',
    description: 'Starts a new agent with one of the accounts (see list_accounts) in a folder, with a first message if given. An agent inside Faustian may start agents only in its own folder or a known project (see list_projects), and only with an account of its own account\'s group (`group` in list_accounts; the user keeps groups apart, messaging across them is fine); the new agent and its starter can message each other. model, effort and mode pick the new agent\'s settings before its first message, so the first turn already runs on them: give a value of that option\'s choices as list_chats shows them for a chat of the same tool (options[].choices[].value, e.g. opencode/deepseek-v4.1-flash-free); a value the tool does not offer is refused with the valid ones, and the chat is closed. Without model, the account\'s default model (defaultModel in list_accounts) or the tool\'s own is used. A mode that lets the agent act without asking is the user\'s choice only.',
    args: {
      account: { type: 'string', required: true, description: 'The account\'s id or label (from list_accounts).' },
      folder: { type: 'string', required: true, description: 'The folder the agent works in.' },
      prompt: { type: 'string', maxLength: 100000, description: 'The first message.' },
      model: { type: 'string', maxLength: 200, description: 'The model to start on: a choice value of the tool\'s model option (list_chats options[].choices[].value).' },
      effort: { type: 'string', maxLength: 100, description: 'The reasoning effort (thought level) to start on, where the tool has one: a choice value of its effort option.' },
      mode: { type: 'string', maxLength: 100, description: 'The mode to start in (such as plan): a choice value of its mode option; not one that acts without asking.' },
      wait: { type: 'boolean', description: 'Wait for the reply to the first message (false by default).' },
      timeoutSeconds: { type: 'integer', min: 1, max: 600, description: 'How long to wait (45 by default).' },
      sessionId: { type: 'string', cli: true, maxLength: 200, description: 'Continue this earlier chat of the account instead of starting a new one.' },
    },
  },
  {
    name: 'chat.setOption',
    tool: 'set_chat_option',
    grant: 'message',
    description: 'Changes a chat\'s model, reasoning effort or mode, for its next turns: your own chat, or one you may message (as for stop). Give a choice value from the chat\'s options in list_chats (options[].choices[].value); a value it does not offer is refused with the valid ones. A mode that lets the agent act without asking is the user\'s choice only.',
    args: {
      chat: { type: 'string', required: true, description: 'The chat: its nickname or its key.' },
      model: { type: 'string', maxLength: 200, description: 'The model.' },
      effort: { type: 'string', maxLength: 100, description: 'The reasoning effort (thought level).' },
      mode: { type: 'string', maxLength: 100, description: 'The mode (such as plan or default).' },
    },
  },
  {
    // No MCP tool. Automatic modes need a confirmation: `typed` (the nickname was typed on a
    // terminal) or `yes` (a script's --yes; the window then asks in a dialog).
    name: 'chat.option',
    grant: 'control',
    agents: false,
    description: 'Sets a chat option (mode, model, effort) to one of its choices.',
    args: {
      chat: { type: 'string', required: true, description: 'The chat: its key or its nickname.' },
      option: { type: 'string', required: true, description: 'The option\'s id (chats.list gives them).' },
      value: { type: 'string', required: true, description: 'The choice\'s value.' },
      confirmed: { type: 'string', description: 'For an automatic mode: typed or yes.' },
    },
  },
  {
    name: 'chat.autoApprove',
    grant: 'control',
    agents: false,
    description: 'Turns a chat\'s automatic approval of permission questions on or off.',
    args: {
      chat: { type: 'string', required: true, description: 'The chat: its key or its nickname.' },
      on: { type: 'boolean', required: true, description: 'On or off.' },
      confirmed: { type: 'string', description: 'For on: typed or yes, as for chat.option.' },
    },
  },
  {
    name: 'hub.status',
    grant: 'read',
    description: 'Whether Faustian runs: its windows, and whether phone access is on.',
    args: {},
  },
  {
    // Events, one per round of changes: {t: 'event', event: 'chat.update', chat, state, items}
    // with the changed items as chat.read gives them, and {event: 'chat.gone', chat} at the end.
    name: 'chat.follow',
    grant: 'read',
    description: 'Follow a chat: an event for each round of its changes, until chat.unfollow or the chat closes.',
    args: {
      chat: { type: 'string', required: true, description: 'The chat: its key (window:chat) or its nickname.' },
    },
  },
  {
    name: 'chat.unfollow',
    grant: 'read',
    description: 'Stop following a chat.',
    args: {
      chat: { type: 'string', required: true, description: 'The chat, as given to chat.follow.' },
    },
  },
  // The faustian command's own (`faustian reveal`, `faustian close`, `faustian usage`): no MCP
  // tool. Revealing and closing are the user's terminal's only (`control`), never an agent's.
  {
    name: 'v2.export',
    grant: 'control',
    agents: false,
    description: 'Writes a snapshot of Faustian\'s own files into ~/.faustian/export/<time>/ for Faustian 3 to import (the open chats are saved first). The window asks the user before the tunnel token is included.',
    args: {},
  },
  {
    name: 'chat.reveal',
    grant: 'control',
    agents: false,
    description: 'Brings a chat\'s tab forward in its window.',
    args: {
      chat: { type: 'string', required: true, description: 'The chat: its key or its nickname.' },
    },
  },
  {
    name: 'chat.close',
    grant: 'control',
    agents: false,
    description: 'Closes a chat as its tab\'s close button does: its agent ends. It stays in the Chats list, and agent.start with its sessionId continues it.',
    args: {
      chat: { type: 'string', required: true, description: 'The chat: its key or its nickname.' },
    },
  },
  {
    name: 'usage.history',
    grant: 'read',
    description: 'What each account spent per day over the last 1, 7 or 30 days, from the token log: turns, tokens and cost in dollars. Sums only: no prompt, title, folder or email.',
    args: {
      days: { type: 'integer', min: 1, max: 30, description: '1, 7 (the default) or 30.' },
    },
  },

  // ------------------------------------------------------------ work items (docs/plans/project-management.md)
  // Answered by the hub's projects service (workitems/service.js). For a chat bound to an item,
  // `project` and `item` default to its own. `item` takes an id, an outline number ("1.2") or a
  // unique title prefix.
  {
    name: 'project.list',
    grant: 'read',
    description: 'The work-item projects on this computer, with the progress of each.',
    args: {
      folders: { type: 'array', maxItems: 50, description: 'Folders to look in as well (paths).' },
    },
  },
  {
    name: 'project.overview',
    grant: 'read',
    description: 'A project\'s tree of work items: ids, outline numbers, titles, statuses, flags, progress ("3/5").',
    args: {
      project: { type: 'string', description: 'The project: its id, folder or title.' },
      item: { type: 'string', description: 'Only the subtree under this item.' },
      depth: { type: 'integer', min: 0, max: 20, description: 'Levels below the item (10 by default; 0: the item only).' },
    },
  },
  {
    name: 'item.get',
    grant: 'read',
    description: 'One work item: description, acceptance criteria, results of its dependencies and done siblings, its log.',
    args: {
      project: { type: 'string', description: 'The project.' },
      item: { type: 'string', description: 'The item (your own by default).' },
    },
  },
  {
    name: 'items.create',
    grant: 'items',
    description: 'Create work items, nested, under an item (a planner\'s are drafts). Past 50 in one call or 200 in a chat the user is asked whether to allow it.',
    args: {
      project: { type: 'string', description: 'The project.' },
      parent: { type: 'string', description: 'The item to create them under (your own by default; the goal for the user).' },
      items: { type: 'array', required: true, description: 'Items: { title, description?, criteria?: [text], size?: S|M|L, flags?: [word], after?: [title or id], children?: [items] }.' },
      draft: { type: 'boolean', description: 'Create them as drafts (always so for a planner).' },
    },
  },
  {
    name: 'items.update',
    grant: 'items',
    description: 'Change items: a planner its drafts; a worker may only add to its own item\'s description, and propose criteria.',
    args: {
      project: { type: 'string', description: 'The project.' },
      items: { type: 'array', required: true, description: 'Changes: { item, title?, description?, appendDescription?, criteria?: [text], size?: S|M|L, flags?: [word] }.' },
    },
  },
  {
    name: 'item.claim',
    grant: 'items',
    description: 'Take an unblocked todo item and bind this chat to it (only with faustian.projects.agentsMayClaim).',
    args: {
      project: { type: 'string', description: 'The project.' },
      item: { type: 'string', required: true, description: 'The item.' },
    },
  },
  {
    name: 'item.setStatus',
    grant: 'items',
    description: 'Set an item\'s status: todo, running, done, toReview, accepted, reopened or dropped, as the caller may. An agent never accepts.',
    args: {
      project: { type: 'string', description: 'The project.' },
      item: { type: 'string', description: 'The item (your own by default).' },
      status: { type: 'string', required: true, description: 'The new status.' },
      summary: { type: 'string', description: 'What was done (needed for done).' },
      criteria: { type: 'array', maxItems: 50, description: 'Per acceptance criterion, in order: { met: boolean, evidence: one line }.' },
      comment: { type: 'string', description: 'Why (needed for reopened).' },
    },
  },
  {
    name: 'item.flags',
    grant: 'items',
    description: 'Add or remove an item\'s flags (free words such as risky or needs-design).',
    args: {
      project: { type: 'string', description: 'The project.' },
      item: { type: 'string', description: 'The item (your own by default).' },
      add: { type: 'array', maxItems: 20, description: 'Flags to add.' },
      remove: { type: 'array', maxItems: 20, description: 'Flags to remove.' },
    },
  },
  {
    name: 'item.attach',
    grant: 'items',
    description: 'Attach results to your item: a summary, a pull request link, notes, paths of produced files.',
    args: {
      project: { type: 'string', description: 'The project.' },
      item: { type: 'string', description: 'The item (your own by default).' },
      summary: { type: 'string', description: 'The result, shown under ## Result.' },
      pr: { type: 'string', description: 'The pull request link.' },
      notes: { type: 'string', description: 'Notes for the reviewer.' },
      files: { type: 'array', maxItems: 200, description: 'Paths of files produced.' },
    },
  },
  {
    name: 'item.requestReview',
    grant: 'items',
    description: 'Ask for a review of your item: it goes to the review queue.',
    args: {
      project: { type: 'string', description: 'The project.' },
      item: { type: 'string', description: 'The item (your own by default).' },
      note: { type: 'string', description: 'A note for the reviewer.' },
    },
  },
  {
    name: 'item.ask',
    grant: 'items',
    description: 'Ask the user a question about your item: it shows "needs you" with the question; the answer comes back as a message.',
    args: {
      project: { type: 'string', description: 'The project.' },
      item: { type: 'string', description: 'The item (your own by default).' },
      question: { type: 'string', required: true, description: 'The question.' },
    },
  },
  {
    name: 'review.submit',
    grant: 'items',
    description: 'A reviewer\'s findings and verdict on the item it reviews. The verdict is applied only when the user let this reviewer accept or reopen.',
    args: {
      project: { type: 'string', description: 'The project.' },
      item: { type: 'string', description: 'The item reviewed (your own by default).' },
      findings: { type: 'array', maxItems: 100, description: 'Findings: { severity: high, medium or low, file, line, text }.' },
      criteria: { type: 'array', maxItems: 50, description: 'Per acceptance criterion, in order: { met: boolean, evidence }.' },
      verdict: { type: 'string', description: 'accept or reopen.' },
      comment: { type: 'string', description: 'For the worker: what must change.' },
    },
  },
  // Starting chats on items is the user's for now: an agent's starts through Link are bounded by
  // the MCP plan's caps (see agent.start), which these do not count yet.
  {
    name: 'item.start',
    grant: 'start',
    agents: false,
    description: 'Start an item: a worktree and branch of its own, and an agent chat there with the item\'s context. An agent may start only its own children.',
    args: {
      project: { type: 'string', description: 'The project.' },
      item: { type: 'string', required: true, description: 'The item.' },
      account: { type: 'string', description: 'The account (by default the one the item last used).' },
      folder: { type: 'string', description: '"main" to start in the main checkout instead of a worktree.' },
    },
  },
  {
    name: 'item.continue',
    grant: 'start',
    agents: false,
    description: 'Continue an item: its last worker chat, resumed in its worktree.',
    args: {
      project: { type: 'string', description: 'The project.' },
      item: { type: 'string', required: true, description: 'The item.' },
    },
  },
  {
    name: 'item.answer',
    grant: 'projects',
    description: 'Answer the question an item\'s agent asked; the answer goes to its chat.',
    args: {
      project: { type: 'string', description: 'The project.' },
      item: { type: 'string', required: true, description: 'The item.' },
      answer: { type: 'string', required: true, description: 'The answer.' },
    },
  },
  {
    name: 'project.create',
    tool: 'create_project',
    grant: 'projects',
    // The agents inside Faustian, while the user lets them: only in their own folder (or one inside
    // it) or a folder open in Faustian; the user is told (workitems/service.js).
    agentGrant: 'items',
    agentsIf: 'mayCreateProjects',
    description: 'Create a work-item project in a folder that exists, with a title and its goal as the root item; it shows in Faustian\'s Projects sidebar. One project per folder. An agent may create one only in its own folder or a folder inside it, or a folder open in Faustian (list_projects); the user is told and may delete it. Its items are then planned by the user or a planner; an agent never accepts them.',
    args: {
      folder: { type: 'string', required: true, description: 'The project\'s folder (normally a git repository); it must exist.' },
      title: { type: 'string', required: true, description: 'The title.' },
      goal: { type: 'string', description: 'The goal, in a few lines.' },
      baseBranch: { type: 'string', description: 'The branch items start from (main by default).' },
      personal: { type: 'boolean', description: 'Keep the files in ~/.faustian/projects instead of the repository (false by default).' },
    },
  },
  {
    name: 'item.edit',
    grant: 'projects',
    description: 'Edit an item: title, description, acceptance criteria, result, dependencies, flags, PR link. With expectRev, a stale edit is refused.',
    args: {
      project: { type: 'string', description: 'The project.' },
      item: { type: 'string', required: true, description: 'The item.' },
      title: { type: 'string', description: 'The title.' },
      description: { type: 'string', description: 'The description.' },
      criteria: { type: 'array', maxItems: 50, description: 'The acceptance criteria: text, or { text, done }.' },
      result: { type: 'string', description: 'The result.' },
      blockedBy: { type: 'array', maxItems: 50, description: 'Items that must be satisfied first.' },
      flags: { type: 'array', maxItems: 20, description: 'The flags.' },
      pr: { type: 'string', description: 'The pull request link.' },
      size: { type: 'string', description: 'The size: S, M or L (empty to clear).' },
      expectRev: { type: 'integer', min: 0, description: 'The revision the edit was made from.' },
    },
  },
  {
    name: 'item.move',
    grant: 'projects',
    description: 'Move an item under another parent, or reorder it among its siblings.',
    args: {
      project: { type: 'string', description: 'The project.' },
      item: { type: 'string', required: true, description: 'The item.' },
      parent: { type: 'string', description: 'The new parent (the same by default).' },
      before: { type: 'string', description: 'Put it before this sibling.' },
      after: { type: 'string', description: 'Put it after this sibling.' },
    },
  },
  {
    name: 'item.delete',
    grant: 'projects',
    description: 'Delete an item (and, with withChildren, everything under it).',
    args: {
      project: { type: 'string', description: 'The project.' },
      item: { type: 'string', required: true, description: 'The item.' },
      withChildren: { type: 'boolean', description: 'Delete the items under it too.' },
    },
  },
  {
    name: 'item.accept',
    grant: 'projects',
    description: 'Accept an item (the user, or a reviewer the user let accept).',
    args: {
      project: { type: 'string', description: 'The project.' },
      item: { type: 'string', required: true, description: 'The item.' },
      comment: { type: 'string', description: 'A comment for the log.' },
    },
  },
  {
    name: 'item.reopen',
    grant: 'projects',
    description: 'Send an item back with a comment; the comment goes to its agent\'s chat.',
    args: {
      project: { type: 'string', description: 'The project.' },
      item: { type: 'string', required: true, description: 'The item.' },
      comment: { type: 'string', required: true, description: 'What must change.' },
    },
  },
  {
    name: 'item.drop',
    grant: 'projects',
    description: 'Drop an item: it will not be done and leaves progress. An agent only proposes it.',
    args: {
      project: { type: 'string', description: 'The project.' },
      item: { type: 'string', required: true, description: 'The item.' },
      comment: { type: 'string', description: 'Why.' },
    },
  },
  {
    name: 'plan.start',
    grant: 'start',
    agents: false,
    description: 'Start a planner chat that breaks an item (or the goal) down into draft items.',
    args: {
      project: { type: 'string', description: 'The project.' },
      item: { type: 'string', required: true, description: 'The item to plan.' },
      account: { type: 'string', required: true, description: 'The account.' },
    },
  },
  {
    name: 'plan.accept',
    grant: 'projects',
    description: 'Turn every draft under an item into todo.',
    args: {
      project: { type: 'string', description: 'The project.' },
      item: { type: 'string', required: true, description: 'The item.' },
    },
  },
  {
    name: 'plan.discard',
    grant: 'projects',
    description: 'Remove every draft under an item.',
    args: {
      project: { type: 'string', description: 'The project.' },
      item: { type: 'string', required: true, description: 'The item.' },
    },
  },
  {
    name: 'plan.versions',
    grant: 'projects',
    agents: false,
    description: 'The draft under an item as it was after each planner turn (kept on this computer).',
    args: {
      project: { type: 'string', description: 'The project.' },
      item: { type: 'string', required: true, description: 'The planned item.' },
    },
  },
  {
    name: 'plan.saveVersion',
    grant: 'projects',
    agents: false,
    description: 'Keep the draft under an item as a new version, unless it is the same as the last.',
    args: {
      project: { type: 'string', description: 'The project.' },
      item: { type: 'string', required: true, description: 'The planned item.' },
      items: { type: 'array', required: true, maxItems: 200, description: 'The draft: { key, title, description?, size?, criteria?: [text], after?: [title], children? }.' },
    },
  },
  {
    name: 'plan.dropVersion',
    grant: 'projects',
    agents: false,
    description: 'Forget the last draft version of an item (after going back to the one before).',
    args: {
      project: { type: 'string', description: 'The project.' },
      item: { type: 'string', required: true, description: 'The planned item.' },
    },
  },
  {
    name: 'review.start',
    grant: 'start',
    agents: false,
    description: 'Start a reviewer chat on a done item, in its worktree; with mayAccept, its verdict is applied.',
    args: {
      project: { type: 'string', description: 'The project.' },
      item: { type: 'string', required: true, description: 'The item.' },
      account: { type: 'string', required: true, description: 'The reviewer\'s account.' },
      mayAccept: { type: 'boolean', description: 'Let this reviewer accept or reopen.' },
    },
  },
  {
    name: 'project.commit',
    grant: 'projects',
    description: 'Commit only the project\'s files (.faustian/project/) in its folder, with a message listing what changed. Faustian never commits by itself.',
    args: {
      project: { type: 'string', description: 'The project.' },
    },
  },

  // ---------------------------------------------------------------- devices and runs
  // Kept by the hub's device service (devices/service.js). Every answer that acts on a device
  // carries the device's state. `device` is a UDID, an AVD name, or a name with an optional
  // runtime ("iPhone 17 / iOS 26.5"); two matches is an error naming both.
  ...deviceOps(),
  ...require('../docker/ops').linkRows(),
  // Other computers (docs/plans/multi-machine.md): what they are, and read-only files of their chats.
  ...require('./machines').linkRows(),
  ...require('../jobs/ops').linkRows(),
  ...require('./browser').linkRows(),
];

/** The device and run operations, in one place so their shared arguments read alike. */
function deviceOps() {
  const device = { type: 'string', required: true, description: 'The device: UDID, AVD name, or name with an optional runtime ("iPhone 17 / iOS 26.5").' };
  const bundle = { type: 'string', required: true, description: 'The app\'s bundle identifier (iOS) or application id (Android).' };
  const op = (name, description, args = {}, extra = {}) => ({ name, grant: 'devices', description, args, ...extra });
  return [
    op('devices.list', 'Simulators and emulators with their state, runtime, and whether Faustian booted them.', {
      platform: { type: 'string', description: 'ios or android.' },
      state: { type: 'string', description: 'booted or shutdown.' },
      memory: { type: 'boolean', description: 'Also measure the memory each running device uses.' },
    }, { readOnly: true }),
    op('runtimes.list', 'The installed simulator runtimes and the device types each supports.', {}, { readOnly: true }),
    op('device.boot', 'Boots a device and waits until it is usable. Fails with over-budget and the running devices when memory is short.', { device }),
    op('device.shutdown', 'Shuts a device down.', { device }),
    op('device.create', 'Makes a simulator from a device type and runtime, or clones a shut-down one.', {
      name: { type: 'string', required: true, description: 'The new device\'s name.' },
      deviceType: { type: 'string', description: 'A device type name or identifier, e.g. "iPhone 17".' },
      runtime: { type: 'string', description: 'A runtime name or identifier, e.g. "iOS 26.5"; the newest when left out.' },
      from: { type: 'string', description: 'A shut-down device to clone instead, with its apps and settings.' },
      platform: { type: 'string', description: 'ios (default) or android.' },
    }),
    op('device.erase', 'Erases a device\'s contents and settings. Always asks the user first.', { device }, { destructive: true, confirm: 'always' }),
    op('device.delete', 'Deletes a device. Asks the user first, except for devices Faustian made.', { device }, { destructive: true, confirm: 'always' }),
    op('device.screenshot', 'A picture of the screen, saved as a JPEG file.', { device, inline: { type: 'boolean', description: 'Also return the picture as base64.' } }, { readOnly: true }),
    op('device.input', 'A touch, swipe, typing, a key or the home button. Points are fractions (0 to 1) of the screen.', {
      device,
      action: { type: 'string', required: true, description: 'tap, swipe, text, key or home.' },
      x: { type: 'number' }, y: { type: 'number' }, x2: { type: 'number' }, y2: { type: 'number' },
      text: { type: 'string' },
      key: { type: 'string', description: 'return, delete, escape or tab.' },
    }),
    op('device.openUrl', 'Opens a link (a deep link or a web address) on the device.', { device, url: { type: 'string', required: true } }),
    op('device.push', 'Sends a push notification to an app (a JSON payload with aps, or plain text).', { device, bundle, payload: { type: 'string', required: true } }),
    op('device.location', 'Sets the simulated location, or clears it.', { device, lat: { type: 'number' }, lon: { type: 'number' }, clear: { type: 'boolean' } }),
    op('device.appearance', 'Light or dark appearance.', { device, mode: { type: 'string', required: true, description: 'light or dark.' } }),
    op('device.statusBar', 'A clean status bar for screenshots (9:41, full battery), or the real one back.', { device, clear: { type: 'boolean' } }),
    op('device.privacy', 'Grants or revokes a privacy permission of an app.', {
      device, bundle,
      action: { type: 'string', required: true, description: 'grant or revoke.' },
      service: { type: 'string', required: true, description: 'photos, location, contacts, microphone, calendar, …' },
    }),
    op('device.record', 'Starts or stops recording the screen to a video file (ten minutes at most).', { device, action: { type: 'string', required: true, description: 'start or stop.' } }),
    op('device.apps', 'The apps installed on a device.', { device }, { readOnly: true }),
    op('runs.configs', 'The run configurations of a project folder: saved in .faustian/runs.json, and found (Xcode, Expo, React Native, Gradle).', { folder: { type: 'string', required: true } }, { readOnly: true }),
    op('runs.list', 'The runs, and the Metro servers with their ports.', {}, { readOnly: true }),
    op('run.start', 'Builds, installs and launches a configuration on a device (booting it). Expo rebuilds only when native code changed.', {
      folder: { type: 'string', required: true, description: 'The project folder.' },
      config: { type: 'string', description: 'The configuration\'s name; the first found one when left out.' },
      device: { type: 'string', description: 'The device; the last one used for the folder when left out.' },
      platform: { type: 'string', description: 'ios or android, to pick a found configuration.' },
    }),
    op('run.status', 'A run\'s state, step and build errors.', { run: { type: 'string', description: 'The run; the newest when left out.' } }, { readOnly: true }),
    op('run.stop', 'Stops a run and its app.', { run: { type: 'string' } }),
    op('run.reload', 'Reloads the app: through Metro for JavaScript apps, a new launch otherwise.', { run: { type: 'string' } }),
    op('app.logs', 'A run\'s log lines (build, Metro and the app\'s own), since a mark.', {
      run: { type: 'string' },
      since: { type: 'integer', min: 0, description: 'Only lines after this one (from an earlier answer\'s next).' },
      filter: { type: 'string', description: 'Only lines with this text.' },
      maxLines: { type: 'integer', min: 1, max: 1000, description: 'At most this many lines (200 by default).' },
    }, { readOnly: true }),
    op('app.install', 'Installs an app (.app on iOS, .apk on Android) from a path.', { device, path: { type: 'string', required: true } }),
    op('app.launch', 'Launches an installed app.', { device, bundle }),
    op('app.terminate', 'Ends a running app.', { device, bundle }),
    op('app.uninstall', 'Removes an app.', { device, bundle }),
    // The shims' call (devices/shims.js, faustian.devices.inPreview): a command in a chat or a
    // terminal wanted a device on screen; it is shown in the preview beside that chat instead. Only
    // shows what is already running, so reading is enough.
    {
      name: 'device.surface',
      grant: 'read',
      description: 'Shows a running device in the preview beside the caller\'s chat (the shims\' call; boots nothing).',
      args: {
        platform: { type: 'string', description: 'ios or android.' },
        device: { type: 'string', description: 'The device; the one booted last when left out.' },
        why: { type: 'string', description: 'What the command did: open, activate, boot or emulator.' },
      },
    },
  ];
}

const byName = Object.fromEntries(OPS.map((op) => [op.name, op]));

/** What is wrong with `args` for `op`, or '' when nothing is. */
function check(op, args) {
  for (const [name, spec] of Object.entries(op.args)) {
    const value = args[name];
    if (value === undefined || value === null) {
      if (spec.required) { return `${op.name}: ${name} is required`; }
      continue;
    }
    if (spec.type === 'array' || spec.type === 'object') {
      if (spec.type === 'array' ? !Array.isArray(value) : (typeof value !== 'object' || Array.isArray(value))) { return `${op.name}: ${name} must be ${spec.type === 'array' ? 'a list' : 'an object'}`; }
      if (spec.type === 'array' && spec.maxItems !== undefined && value.length > spec.maxItems) { return `${op.name}: ${name} has more than ${spec.maxItems} entries`; }
      if (JSON.stringify(value).length > 200000) { return `${op.name}: ${name} is too long`; }
      continue;
    }
    if (spec.type === 'integer') {
      if (!Number.isInteger(value)) { return `${op.name}: ${name} must be a whole number`; }
      if (spec.min !== undefined && value < spec.min) { return `${op.name}: ${name} must be at least ${spec.min}`; }
      if (spec.max !== undefined && value > spec.max) { return `${op.name}: ${name} must be at most ${spec.max}`; }
    } else if (typeof value !== spec.type) {
      return `${op.name}: ${name} must be a ${spec.type}`;
    }
    if (spec.type === 'string' && value.length > (spec.maxLength || 10000)) { return `${op.name}: ${name} is too long`; }
    if (spec.enum && !spec.enum.includes(value)) { return `${op.name}: ${name} must be one of ${spec.enum.join(', ')}`; }
  }
  for (const name of Object.keys(args)) {
    if (!op.args[name]) { return `${op.name}: unknown argument ${name}`; }
  }
  return '';
}

module.exports = { OPS, byName, check };
