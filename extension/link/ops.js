// Faustian Link's table of operations: one entry for each thing a client (the MCP server, the CLI,
// later the phone and voice) may ask the hub. The MCP server builds its tools and the CLI its
// commands from this table, so both have the same names, arguments and limits. The hub checks
// arguments and grants against it; the rules themselves are kept by the hub and the windows.
//
// Argument types: 'string', 'integer', 'boolean'; `required` lists what must be given.
// Grants: read (see), message (steer), start (start agents), permissions (answer cards), control
// (chat options and automatic approval: the user's own terminal only).
// `tool` is the operation's name as an MCP tool (none: not offered as a tool); `agents: false`
// keeps it from the agents inside Faustian whatever their grants (see the hub). An argument with
// `cli: true` is for the user's terminal only and is left out of the MCP tool.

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
    description: 'The chats open in every Faustian window, with their state.',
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
    description: 'The agent accounts set up in Faustian.',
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
    description: 'Starts a new agent with one of the accounts (see list_accounts) in a folder, with a first message if given. An agent inside Faustian may start agents only in its own folder or a known project (see list_projects); the new agent and its starter can message each other.',
    args: {
      account: { type: 'string', required: true, description: 'The account\'s id or label (from list_accounts).' },
      folder: { type: 'string', required: true, description: 'The folder the agent works in.' },
      prompt: { type: 'string', maxLength: 100000, description: 'The first message.' },
      wait: { type: 'boolean', description: 'Wait for the reply to the first message (false by default).' },
      timeoutSeconds: { type: 'integer', min: 1, max: 600, description: 'How long to wait (45 by default).' },
      sessionId: { type: 'string', cli: true, maxLength: 200, description: 'Continue this earlier chat of the account instead of starting a new one.' },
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
    if (spec.type === 'string' && value.length > (spec.maxLength || 10000)) { return `${op.name}: ${name} is too long`; }
  }
  for (const name of Object.keys(args)) {
    if (!op.args[name]) { return `${op.name}: unknown argument ${name}`; }
  }
  return '';
}

module.exports = { OPS, byName, check };
