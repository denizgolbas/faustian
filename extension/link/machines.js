// Faustian Link across computers (docs/plans/multi-machine.md): the column of the operations table
// for another computer. Each operation another computer may ask here maps to one grant; the grants
// are levels that include the ones below them (see < steer < start), kept by the computer that is
// acted on (remote/peers.js) and checked by its hub for every request. The other side only learns
// them, to hide what it may not do. Also the Link operations about computers themselves, and the
// `machine` argument every routable operation takes.

/** The levels, lowest first: each includes those before it. */
const LEVELS = ['none', 'see', 'steer', 'start'];

/** What another computer may ask here, and the level it needs. */
const OP_GRANT = {
  'chats.list': 'see',
  'chat.read': 'see',
  'chat.follow': 'see',
  'chat.unfollow': 'see',
  'accounts.list': 'see',
  'projects.list': 'see',
  'file.read': 'see',
  'file.list': 'see',
  'hub.status': 'see',
  'chat.send': 'steer',
  'chat.stop': 'steer',
  'permission.answer': 'steer',
  // The chat screen's own messages (a remote chat's tab), and files dropped into it.
  post: 'steer',
  upload: 'steer',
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
    ? { level: 'steer', accounts: ['*'], folders: 'projects', phones: true }
    : { level: 'see', accounts: [], folders: [], phones: false };
}

/** What a link gives when the other side made it: nothing until the user says so. */
const NOTHING = { level: 'none', accounts: [], folders: [], phones: false };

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
  if (typeof g.phones === 'boolean') { out.phones = g.phones; }
  return out;
}

/** Whether the grants let an account be used to start agents. */
const accountAllowed = (grants, id) => rank(grants.level) >= rank('start') && Array.isArray(grants.accounts) && (grants.accounts.includes('*') || grants.accounts.includes(id));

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
      args: { machine: { type: 'string', required: true, description: 'The computer: its name or id.' } },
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
  ];
}

/** The `machine` argument as the MCP tools and the CLI offer it. */
const MACHINE_ARG = { type: 'string', description: 'Another computer linked to this Faustian (its name, see list_machines); this computer when left out.' };

module.exports = { LEVELS, OP_GRANT, POST_KINDS, ROUTABLE, allows, defaults, clean, accountAllowed, linkRows, MACHINE_ARG, NOTHING, rank };
