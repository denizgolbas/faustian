// Faustian Link's table of operations: one entry for each thing a client (the MCP server, the CLI,
// later the phone and voice) may ask the hub. The MCP server builds its tools and the CLI its
// commands from this table, so both have the same names, arguments and limits. The hub checks
// arguments and grants against it; the rules themselves are kept by the hub and the windows.
//
// Argument types: 'string', 'integer', 'boolean'; `required` lists what must be given.
// Grants: read (see), message (steer), start (start agents), permissions (answer cards).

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
