// Faustian Link across computers (docs/plans/multi-machine.md): the column of the operations table
// for another computer. Each operation another computer may ask here maps to one grant; the grants
// are levels that include the ones below them (see < steer < start), kept by the computer that is
// acted on (remote/peers.js) and checked by its hub for every request. The other side only learns
// them, to hide what it may not do. Apart from the level, `agents` says whether the other computer's
// agents may start agents here and message chats here: off for every link until the user turns it on
// for that link, here (decision 2 in the plan). Also the Link operations about computers themselves, and the
// `machine` argument every routable operation takes.

/** The levels, lowest first: each includes those before it. */
const LEVELS = ['none', 'see', 'steer', 'start'];

/** What another computer may ask here, and the level it needs. */
const OP_GRANT = {
  'chats.list': 'see',
  'chat.read': 'see',
  'chat.follow': 'see',
  'chat.unfollow': 'see',
  'projects.list': 'see',
  'file.read': 'see',
  'file.list': 'see',
  'hub.status': 'see',
  'chat.send': 'steer',
  'chat.stop': 'steer',
  'chat.flag': 'steer',
  'permission.answer': 'steer',
  // The chat screen's own messages (a remote chat's tab), and files dropped into it.
  post: 'steer',
  upload: 'steer',
  // The accounts and their usage only to a computer that may start agents with them.
  'accounts.list': 'start',
  'agent.start': 'start',
  folders: 'start',
};

/**
 * What a remote chat's tab may send, with Steer: the phone's kinds, less the automatic ones
 * (automatic approval, signing in, reconnecting MCP servers). An `option` that turns on an
 * automatic mode and a card's "allow always" are refused by the target's window as well.
 */
const POST_KINDS = new Set(['send', 'cancel', 'decide', 'option', 'unqueue', 'steerQueued', 'link']);

/** The Link operations that may carry `machine` (the others are about this computer only). */
const ROUTABLE = new Set(Object.keys(OP_GRANT).filter((op) => !['post', 'upload', 'folders'].includes(op)).concat(['reply.wait']));

const rank = (level) => Math.max(0, LEVELS.indexOf(level));

/** Whether `grants` let another computer run `op` here. */
function allows(grants, op) {
  const need = OP_GRANT[op];
  if (!need) { return false; }
  return rank(grants && grants.level) >= rank(need);
}

/** The grants a new link starts with, on the computer acted on. */
function defaults(owner = 'self') {
  return owner === 'self'
    ? { level: 'steer', accounts: ['*'], folders: 'projects', phones: true, agents: false }
    : { level: 'see', accounts: [], folders: [], phones: false, agents: false };
}

/** What a link gives when the other side made it: nothing until the user says so. */
const NOTHING = { level: 'none', accounts: [], folders: [], phones: false, agents: false };

/**
 * Grants as the editor or the CLI set them, checked: only known levels, account ids and folder
 * paths as strings. `auto` is never accepted here (phase 4, set in the editor only).
 */
function clean(given, current = NOTHING) {
  const g = given && typeof given === 'object' ? given : {};
  const out = { ...NOTHING, ...current };
  if (LEVELS.includes(g.level)) { out.level = g.level; }
  if (Array.isArray(g.accounts)) { out.accounts = g.accounts.filter((x) => typeof x === 'string' && x.length < 200).slice(0, 100); }
  if (g.folders === 'any' || g.folders === 'projects') { out.folders = g.folders; } else if (Array.isArray(g.folders)) { out.folders = g.folders.filter((x) => typeof x === 'string' && x.length < 2000).slice(0, 100); }
  // phones: whether it may introduce its phones here; 'ask' asks each time (kept as chosen).
  if (typeof g.phones === 'boolean' || g.phones === 'ask') { out.phones = g.phones; }
  if (typeof g.agents === 'boolean') { out.agents = g.agents; }
  // askImportant: push, deleting and sending out, done from there, are confirmed here too (kept as chosen).
  if (typeof g.askImportant === 'boolean') { out.askImportant = g.askImportant; }
  out.agents = out.agents === true;
  return out;
}

/** Whether the grants let an account be used to start agents. */
const accountAllowed = (grants, id) => rank(grants.level) >= rank('start') && Array.isArray(grants.accounts) && (grants.accounts.includes('*') || grants.accounts.includes(id));

/** Whether the other computer's agents may start agents and message chats here (off unless turned on). */
const agentsAllowed = (grants) => !!(grants && grants.agents === true);

/** The operations about computers, for link/ops.js. */
function linkRows() {
  return [
    {
      name: 'machines.list',
      tool: 'list_machines',
      grant: 'read',
      description: 'The other computers this Faustian is linked to: name, online, and what this computer may do there (see, steer, start).',
      args: {},
    },
    {
      name: 'machine.grants',
      grant: 'read',
      description: 'What this computer lets another computer do here, and what that computer lets this one do there.',
      args: { computer: { type: 'string', required: true, description: 'The computer: its name or id.' } },
    },
    {
      // For the user's remote tab (a read-only file of another computer's chat), not for agents:
      // an agent asks the remote agent instead, which reads under its own permission cards.
      name: 'file.read',
      grant: 'read',
      agents: false,
      description: 'Reads a file of a chat\'s folder, read-only: text and images, 2 MB at most, never keys or secrets.',
      args: {
        chat: { type: 'string', required: true, description: 'The chat whose folder the file is in.' },
        path: { type: 'string', required: true, description: 'The file, absolute or relative to the chat\'s folder.' },
      },
    },
    {
      name: 'file.list',
      grant: 'read',
      agents: false,
      description: 'The files and folders of a chat\'s folder, read-only.',
      args: {
        chat: { type: 'string', required: true, description: 'The chat whose folder is listed.' },
        path: { type: 'string', description: 'A folder inside the chat\'s folder (the folder itself by default).' },
      },
    },
    // Pairing and managing computers from a terminal (`faustian machine ...`, for a computer
    // without a screen): the user's own terminal only (`control`), never an agent, no MCP tool.
    // The computer is named by `computer`, not `machine`, which would send the call there.
    ...[
      ['machine.accept', 'Starts letting one computer in: a pairing link for five minutes. The pairing question then comes to this client as a machine.pairAsk event.', { other: { type: 'boolean', description: 'Someone else\'s computer (not built yet).' }, name: { type: 'string', description: 'This computer\'s name, for one without a window.' } }],
      ['machine.answer', 'Answers a machine.pairAsk event: pair, or not.', { ask: { type: 'string', required: true, description: 'The question\'s id.' }, ok: { type: 'boolean', required: true, description: 'Pair.' } }],
      ['machine.add', 'Pairs with the computer of a pairing link; the six digits come to this client as a machine.pairAsk event.', { link: { type: 'string', required: true, description: 'The pairing link (faustian-pair:...).' } }],
      ['machine.setGrants', 'Sets what another computer may do here.', { computer: { type: 'string', required: true, description: 'The computer.' }, level: { type: 'string', description: 'none, see, steer or start.' }, anyFolder: { type: 'boolean', description: 'With start: any folder, not only known projects.' }, agents: { type: 'boolean', description: 'Whether its agents may start agents and message chats here (off by default).' } }],
      ['machine.revoke', 'Unpairs a computer, on both sides.', { computer: { type: 'string', required: true, description: 'The computer.' } }],
      ['machine.rename', 'Renames a computer, here only.', { computer: { type: 'string', required: true, description: 'The computer.' }, name: { type: 'string', required: true, description: 'Its new name.' } }],
      ['machine.access', 'Turns computer access on (for some hours) or off.', { on: { type: 'boolean', required: true, description: 'On or off.' }, hours: { type: 'integer', description: 'How long (faustian.machines.expiryHours by default).' } }],
    ].map(([name, description, args]) => ({ name, grant: 'control', agents: false, description, args })),
  ];
}

/** Link operations answered by the hub's computer links (remote/peers.js), never sent to another computer. */
const MANAGE = new Set(['machines.list', 'machine.grants', 'machine.accept', 'machine.answer', 'machine.add', 'machine.setGrants', 'machine.revoke', 'machine.rename', 'machine.access']);

/** The `machine` argument as the MCP tools and the CLI offer it. */
const MACHINE_ARG = { type: 'string', description: 'Another computer linked to this Faustian (its name, see list_machines); this computer when left out.' };

module.exports = { LEVELS, OP_GRANT, POST_KINDS, ROUTABLE, allows, defaults, clean, accountAllowed, agentsAllowed, linkRows, MACHINE_ARG, MANAGE, NOTHING, rank };
