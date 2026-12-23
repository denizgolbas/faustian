// The Computers sidebar (its own activity bar icon): this computer with Computer Access, every
// linked computer with what this one may do there and its chats, and the paired phones. The rows
// are worked out by model() from what the window already knows (remote/machines-window.js for the
// computers, the hub's device list for the phones), so they can be checked without the editor;
// ComputersTree turns them into the editor's tree items. The actions are machinesui.js's.

const LEVEL = { none: 'mcLevelNone', see: 'mcLevelSee', steer: 'mcLevelSteer', start: 'mcLevelStart' };
/** The states counted as running, as the Computers page counts them. */
const RUNNING = new Set(['running', 'permission']);
/** A chat's icon by its state, as the Chats panel's badge says it; an idle chat a plain one. */
const CHAT_ICON = { sleeping: 'circle-large-outline', starting: 'loading~spin', running: 'sync~spin', permission: 'bell-dot', failed: 'error', ended: 'circle-slash' };
const CHAT_COLOR = { permission: 'charts.yellow', failed: 'errorForeground', ended: 'disabledForeground' };
/** The badge each state wears; an idle chat wears none. */
const BADGES = { starting: 'run', running: 'run', permission: 'wait', failed: 'bad', ended: '', sleeping: '' };

/**
 * Another computer's chat as the Chats panel draws it, laid out like a chat of this computer:
 * the title, then who (the agent's name when the title is not it, the tool, the account) and the
 * project; the state as a small badge. The name is said once.
 */
function chatRow(x) {
  const nickname = String(x.nickname || '');
  const title = String(x.title || '') || nickname;
  // A sleeping chat (its agent stopped to free memory) is idle, and says it sleeps.
  const state = x.sleeping && x.state === 'idle' ? 'sleeping' : String(x.state || '');
  return {
    key: x.key, title, nickname,
    who: [nickname !== title ? nickname : '', x.toolName, x.account].filter(Boolean).join(' · '),
    project: String(x.project || ''),
    state,
    badge: Object.prototype.hasOwnProperty.call(BADGES, state) ? BADGES[state] : null,
    color: x.color || '',
  };
}

/**
 * Why a computer could not be reached, as a word key (i18n-machines.js mcWhy.*): the known errors
 * of remote/ws.js, remote/peers.js and Node's sockets, never shown as they came. '' for no error.
 */
const WHY = [
  [/timed? ?out|ETIMEDOUT/i, 'timeout'],
  [/ECONNREFUSED|refused/i, 'refused'],
  [/EHOSTUNREACH|ENETUNREACH|unreachable/i, 'unreachable'],
  [/ENOTFOUND|EAI_AGAIN|getaddrinfo/i, 'notFound'],
  [/ECONNRESET|socket hang up|closed/i, 'reset'],
  [/^off$|not accepting/i, 'off'],
  [/unknown-machine|revoked|not paired/i, 'revoked'],
  [/no answer/i, 'timeout'],
  [/bad address|not a WebSocket/i, 'badAddress'],
  [/handshake|wrong key|signature|fingerprint|certificate/i, 'identity'],
  [/version|protocol/i, 'version'],
];
function whyKey(error) {
  const s = String(error || '').trim();
  if (!s) { return ''; }
  const hit = WHY.find(([re]) => re.test(s));
  return `mcWhy.${hit ? hit[1] : 'unknown'}`;
}

const ON = 'charts.green';
const OFF = 'disabledForeground';

/**
 * The rows of the Computers sidebar, top level first, each with its children.
 * @param {{name: string, access: {on: boolean, expiresAt?: number}, list: any[], phones: any[]}} s
 *   this computer's name and access, the linked computers (machines-window.js's list), the paired phones.
 * @param {{t: Function, when: (ms: number) => string}} f the words, and how a time is written.
 * @returns {object[]} nothing at all while no computer and no phone is linked: the welcome shows then.
 */
function model(s, { t, when }) {
  const list = s.list || [];
  const phones = s.phones || [];
  if (!list.length && !phones.length) { return []; }
  const access = s.access || { on: false };
  const until = access.expiresAt && access.expiresAt < 8.64e15 ? when(access.expiresAt) : '';
  const rows = [{
    kind: 'here', id: 'here', label: s.name,
    // Access with no end time (0 hours: the latest time a Date holds) has no time to say.
    description: `${t('mcThisComputer')} · ${access.on ? (until ? t('mcTreeAccessOn', until) : t('mcTreeAccessOnEver')) : t('mcTreeAccessOff')}`,
    tooltip: `${t('mcThisComputer')}: ${s.name}\n${access.on ? (until ? t('mcAccessOnTip', until) : t('mcAccessOnEverTip')) : t('mcAccessOffTip')}`,
    icon: 'device-desktop', color: access.on ? ON : undefined,
    contextValue: `here ${access.on ? 'accessOn' : 'accessOff'}`,
  }];
  if (!list.length) {
    rows.push({ kind: 'none', id: 'none', label: t('mcNone'), tooltip: t('mcNoneHint'), icon: 'info', contextValue: 'none', command: { command: 'faustian.machines.letIn', args: [] } });
  }
  for (const m of list) { rows.push(computer(m, { t, when })); }
  if (phones.length) {
    rows.push({
      kind: 'phones', id: 'phones', label: t('mcTreePhones'), description: String(phones.length), icon: 'device-mobile', contextValue: 'phones',
      children: phones.map((p) => ({
        kind: 'phone', id: `phone:${p.id}`, phone: p.id, label: p.name,
        description: p.online ? t('mcOnline') : t('remoteLastSeen', when(p.lastSeen || p.created)),
        tooltip: `${p.name}\n${t('remoteRevokeHint')}`,
        icon: p.online ? 'circle-filled' : 'circle-outline', color: p.online ? ON : OFF, contextValue: 'phone',
      })),
    });
  }
  return rows;
}

/** A linked computer: online or since when, what this computer may do there, how many run; its chats. */
function computer(m, { t, when }) {
  const chats = m.chats || [];
  const canThere = (m.theirGrants || {}).level || 'none';
  const canHere = (m.grants || {}).level || 'none';
  const seen = m.since || m.lastSeen;
  const status = m.online ? t('mcOnline') : seen ? t('mcOfflineSince', when(seen)) : t('mcNeverSeen');
  const running = chats.filter((x) => RUNNING.has(x.state)).length;
  const mine = m.owner === 'self';
  const flags = ['computer', m.online ? 'online' : 'offline'];
  // Start An Agent There only where this computer may start agents, and while it can be reached.
  if (m.online && canThere === 'start') { flags.push('start'); }
  if (mine) { flags.push(m.keepAccepting ? 'kept' : 'keep'); }
  return {
    kind: 'computer', id: `computer:${m.id}`, machine: m.id, label: m.name,
    description: [status, t('mcTreeCan', t(LEVEL[canThere] || LEVEL.none)), m.online || running ? t('mcRunningAgents', running) : ''].filter(Boolean).join(' · '),
    tooltip: [m.name, status, t('mcCanThere', t(LEVEL[canThere] || LEVEL.none)), t('mcCanHere', t(LEVEL[canHere] || LEVEL.none)),
      m.version ? t('mcVersion', m.version) : '', m.error && !m.online ? t('mcError', t(whyKey(m.error))) : ''].filter(Boolean).join('\n'),
    icon: m.online ? 'circle-filled' : 'circle-outline', color: m.online ? ON : OFF,
    contextValue: flags.join(' '),
    expanded: true,
    children: chats.length ? chats.map((x) => chat(m, x, { t })) : [{ kind: 'empty', id: `computer:${m.id}:none`, label: t('mcTreeNoChats'), contextValue: 'noChats' }],
  };
}

/** Another computer's chat, with the Chats panel's row: the title, its state, who and the project. */
function chat(m, x, { t }) {
  const row = chatRow(x);
  const state = row.badge !== null && row.badge !== undefined ? t(`mcSt${row.state}`) : '';
  return {
    kind: 'chat', id: `chat:${row.key}`, key: row.key, machine: m.id, label: row.title,
    description: [state, row.who, row.project].filter(Boolean).join(' · '),
    tooltip: [row.title, row.who, row.project, `${m.name}${state ? ` · ${state}` : ''}`].filter(Boolean).join('\n'),
    icon: CHAT_ICON[row.state] || 'comment', color: CHAT_COLOR[row.state],
    contextValue: 'chat',
    command: { command: 'faustian.machines.openChat', args: [row.key] },
  };
}

/** The tree the editor shows: model() as tree items, drawn again whenever `refresh` is called. */
class ComputersTree {
  /** @param {() => object} state what model() takes; @param {object} f its helpers */
  constructor(state, f) {
    const vscode = require('vscode');
    this.vscode = vscode;
    this.state = state;
    this.f = f;
    this.emitter = new vscode.EventEmitter();
    this.onDidChangeTreeData = this.emitter.event;
    this.rows = [];
  }

  refresh() { this.emitter.fire(); }

  getChildren(node) {
    if (node) { return node.children || []; }
    this.rows = model(this.state(), this.f);
    return this.rows;
  }

  getTreeItem(node) {
    const vscode = this.vscode;
    const collapse = !node.children ? vscode.TreeItemCollapsibleState.None
      : node.expanded === false ? vscode.TreeItemCollapsibleState.Collapsed : vscode.TreeItemCollapsibleState.Expanded;
    const item = new vscode.TreeItem(node.label, collapse);
    item.id = node.id;
    if (node.description) { item.description = node.description; }
    if (node.tooltip) { item.tooltip = node.tooltip; }
    if (node.icon) { item.iconPath = new vscode.ThemeIcon(node.icon, node.color ? new vscode.ThemeColor(node.color) : undefined); }
    item.contextValue = node.contextValue;
    if (node.command) { item.command = { command: node.command.command, title: node.label, arguments: node.command.args }; }
    return item;
  }
}

module.exports = { model, chatRow, whyKey, ComputersTree };
