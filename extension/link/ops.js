// Faustian Link's table of operations: one entry for each thing a client (the MCP server, the CLI,
// later the phone and voice) may ask the hub. The MCP server builds its tools and the CLI its
// commands from this table, so both have the same names, arguments and limits. The hub checks
// arguments and grants against it; the rules themselves are kept by the hub and the windows.
//
// Argument types: 'string', 'integer', 'boolean', 'array', 'object'; `required` lists what must be given.
// Grants: read (see), message (steer), start (start agents), permissions (answer cards), items (an
// agent's work-item tools: the hub checks each call against who may set what, see
// workitems/model.js), projects (the user's own project operations; off for outside clients).

const OPS = [
  {
    name: 'whoami',
    grant: 'read',
    description: 'Who is calling, and what it may do.',
    args: {},
  },
  {
    name: 'chats.list',
    grant: 'read',
    description: 'The chats open in every Faustian window, with their state.',
    args: {
      window: { type: 'string', description: 'Only the chats of this window.' },
      state: { type: 'string', description: 'Only chats in this state: starting, idle, running, permission, failed or ended.' },
    },
  },
  {
    name: 'chat.read',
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
    grant: 'read',
    description: 'The agent accounts set up in Faustian.',
    args: {},
  },
  {
    name: 'projects.list',
    grant: 'read',
    description: 'The known projects, and the folders of open chats.',
    args: {},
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
    description: 'Create work items, nested, under an item (a planner\'s are drafts). At most 50 per call and 200 per chat.',
    args: {
      project: { type: 'string', description: 'The project.' },
      parent: { type: 'string', description: 'The item to create them under (your own by default; the goal for the user).' },
      items: { type: 'array', required: true, maxItems: 50, description: 'Items: { title, description?, criteria?: [text], flags?: [word], after?: [title or id], children?: [items] }.' },
      draft: { type: 'boolean', description: 'Create them as drafts (always so for a planner).' },
    },
  },
  {
    name: 'items.update',
    grant: 'items',
    description: 'Change items: a planner its drafts; a worker may only add to its own item\'s description, and propose criteria.',
    args: {
      project: { type: 'string', description: 'The project.' },
      items: { type: 'array', required: true, maxItems: 50, description: 'Changes: { item, title?, description?, appendDescription?, criteria?: [text], flags?: [word] }.' },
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
  {
    name: 'item.start',
    grant: 'start',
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
    grant: 'projects',
    description: 'Create a project in a folder, with its goal as the root item.',
    args: {
      folder: { type: 'string', required: true, description: 'The project\'s folder (normally a git repository).' },
      title: { type: 'string', required: true, description: 'The title.' },
      goal: { type: 'string', description: 'The goal, in a few lines.' },
      baseBranch: { type: 'string', description: 'The branch items start from (main by default).' },
      personal: { type: 'boolean', description: 'Keep the files in ~/.faustian/projects instead of the repository.' },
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
    name: 'review.start',
    grant: 'start',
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
];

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
    if (spec.type === 'string' && value.length > 10000) { return `${op.name}: ${name} is too long`; }
  }
  for (const name of Object.keys(args)) {
    if (!op.args[name]) { return `${op.name}: unknown argument ${name}`; }
  }
  return '';
}

module.exports = { OPS, byName, check };
