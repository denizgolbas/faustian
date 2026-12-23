// The screens of Faustian across computers (docs/plans/multi-machine.md): Let Another Computer In,
// Add A Computer, Computer Access, the Computers page (media/machines.js), a chat of another
// computer in a tab (the chat page, media/chat.js, fed by that computer's updates), its read-only
// files and diffs, the New Agent "Where?" step and starting an agent there, and what the Chats
// panel and the chat tabs show of computers. The hub's side is remote/peers.js; the window's
// answers to it are remote/machines-window.js, which this module creates.
const os = require('os');
const vscode = require('vscode');
const { SidePanel } = require('./sidebar');
const { ComputersTree, chatRow } = require('./computerstree');
const machinesWindow = require('./remote/machines-window');

let host = null;
let t = (k) => k;
/** @type {ReturnType<typeof machinesWindow.create>|null} */
let machines = null;
/** @type {SidePanel|null} */
let page = null;
/** The Computers sidebar (computerstree.js), and the paired phones it lists. */
let tree = null;
let phones = [];
let phonesTimer = null;
/** Bumped by each reading and each removal: a reading that started before a newer one (or a removal) is dropped. */
let phonesRound = 0;
/** Told when the phone list changes (the shell's Computers page). */
const phonesListeners = new Set();
/** The pairing link made last, while it lasts, for the Computers page. */
let pairing = null;
/** Open tabs of other computers' chats, by key (`<computer id>:<their window>:<their chat>`). */
const tabs = new Map();
/** Texts of read-only files and diff sides, by the path of their faustian-remote: address. */
const texts = new Map();
const SCHEME = 'faustian-remote';

/** The settings the hub's computers part needs (faustian.machines.*). */
function settings() {
  const c = vscode.workspace.getConfiguration('faustian.machines');
  return {
    name: c.get('name') || '',
    // 0 is "until turned off", so only a missing value takes the default.
    expiryHours: c.get('expiryHours') ?? 12,
    whenExpired: vscode.workspace.getConfiguration('faustian.remote').get('whenExpired') === 'pairing' ? 'pairing' : 'all',
    agentReach: c.get('agentReach') || 'ask',
    outboxHours: c.get('outboxHours') ?? 1,
    privateNetworks: !!c.get('privateNetworks'),
    discovery: c.get('discovery') !== false,
    denyFiles: c.get('denyFiles') || [],
  };
}

/**
 * @param {vscode.ExtensionContext} context
 * @param {{t: Function, log: Function, remote: () => any, accounts: Function, toolName: Function,
 *   statusOf?: Function, sessionOf: Function, chatHtml: Function, chatsChanged: Function,
 *   frontChat?: () => ({key: string, nickname: string}|null)}} h
 * @returns the window's part (remote/machines-window.js), for remote/client.js.
 */
function init(context, h) {
  host = { ...h, extensionUri: context.extensionUri };
  t = h.t;
  machines = machinesWindow.create({
    t, log: h.log, toHub: (m) => h.remote().toHub(m), accounts: h.accounts, toolName: h.toolName,
    statusOf: h.statusOf, sessionOf: h.sessionOf, settings,
  });
  page = new SidePanel(context.extensionUri, 'machines', state, onAction);
  page.script = 'machines.js';
  tree = new ComputersTree(treeState, { t, when });
  machines.onChange(() => {
    page.refresh();
    tree.refresh();
    h.chatsChanged();
    for (const tab of tabs.values()) { redraw(tab); }
  });
  context.subscriptions.push(
    vscode.commands.registerCommand('faustian.machines.letIn', () => letIn()),
    vscode.commands.registerCommand('faustian.machines.add', () => add()),
    vscode.commands.registerCommand('faustian.machines.show', () => show()),
    vscode.commands.registerCommand('faustian.machines.openPage', () => openPage()),
    vscode.commands.registerCommand('faustian.machines.access', () => accessMenu()),
    vscode.window.createTreeView('faustian.computers', { treeDataProvider: tree, showCollapseAll: true }),
    // The sidebar's actions: the row they were picked on says which computer, chat or phone.
    vscode.commands.registerCommand('faustian.machines.refresh', () => { machines.reload(); phonesLater(0); }),
    vscode.commands.registerCommand('faustian.machines.accessOn', () => setAccess(true)),
    vscode.commands.registerCommand('faustian.machines.accessOff', () => setAccess(false)),
    vscode.commands.registerCommand('faustian.machines.grants', (n) => onAction({ type: 'grants', id: idOf(n) })),
    vscode.commands.registerCommand('faustian.machines.rename', (n) => onAction({ type: 'rename', id: idOf(n) })),
    vscode.commands.registerCommand('faustian.machines.keepOn', (n) => keep(idOf(n), true)),
    vscode.commands.registerCommand('faustian.machines.keepOff', (n) => keep(idOf(n), false)),
    vscode.commands.registerCommand('faustian.machines.reconnectLink', (n) => onAction({ type: 'reconnectLink', id: idOf(n) })),
    vscode.commands.registerCommand('faustian.machines.reconnect', (n) => onAction({ type: 'reconnect', id: idOf(n) })),
    vscode.commands.registerCommand('faustian.machines.unpair', (n) => onAction({ type: 'unpair', id: idOf(n) })),
    vscode.commands.registerCommand('faustian.machines.startThere', (n) => startThere(idOf(n))),
    vscode.commands.registerCommand('faustian.machines.openChat', (key) => openRemote(typeof key === 'string' ? key : key && key.key)),
    vscode.commands.registerCommand('faustian.remote.removePhone', async (n) => { if (n && n.phone && await h.remote().removePhone(n.phone, n.label)) { dropPhone(n.phone); } }),
    vscode.workspace.registerTextDocumentContentProvider(SCHEME, { provideTextDocumentContent: (uri) => texts.get(uri.path) ?? '' }),
    vscode.workspace.onDidChangeConfiguration((e) => { if (e.affectsConfiguration('faustian.machines') || e.affectsConfiguration('faustian.remote.whenExpired')) { machines.request('settings', { settings: settings() }, 5000); } }),
  );
  // Phones are read again when the hub's status changes (one connects, pairs or is removed).
  const remote = h.remote();
  if (remote && remote.onStatus) { context.subscriptions.push(remote.onStatus(() => phonesLater(300))); }
  return machines;
}

const list = () => (machines ? machines.list() : []);
const hereName = () => machines.name() || os.hostname().replace(/\.local$/, '');
/** A computer's id from a row of the sidebar (or the id itself). */
const idOf = (n) => (typeof n === 'string' ? n : n && n.machine) || '';
const byId = (id) => list().find((m) => m.id === id) || null;
const when = (ms) => (ms && ms < 8.64e15 ? new Date(ms).toLocaleString() : '');
const fail = (r) => vscode.window.showWarningMessage(r.error || t('mcNoHub'));

// ------------------------------------------------------------ pairing and access

/** Let Another Computer In: a pairing link, copied, for five minutes. */
async function letIn() {
  const r = await machines.request('accept', { owner: 'self' });
  if (!r.ok) { fail(r); return; }
  pairing = r.data;
  page.refresh();
  if (!/^faustian-pair:[^#]+#/.test(r.data.link)) { vscode.window.showWarningMessage(t('mcNoAddresses')); return; }
  await vscode.env.clipboard.writeText(r.data.link);
  const minutes = Math.max(1, Math.round((r.data.expires - Date.now()) / 60000));
  const pick = await vscode.window.showInformationMessage(t('mcPairCopied', minutes), { detail: t('mcPairHow') }, t('mcPairCopy'), t('mcComputers'));
  if (pick === t('mcPairCopy')) { await vscode.env.clipboard.writeText(r.data.link); }
  if (pick === t('mcComputers')) { openPage(); }
}

/** Add A Computer: a pairing link (or a reconnect link) from the other computer. */
async function add(given) {
  const text = given || await vscode.window.showInputBox({ prompt: t('mcAddPrompt'), placeHolder: 'faustian-pair:…', ignoreFocusOut: true });
  if (!text) { return; }
  if (/[#&]l=/.test(text)) {
    const r = await machines.request('reconnect', { link: text.trim() }, 30000);
    if (r.ok) { vscode.window.showInformationMessage(t('mcAddReconnected', (r.data && r.data.name) || '')); } else { vscode.window.showWarningMessage(t('mcAddFailed', r.error || '')); }
    return;
  }
  const r = await vscode.window.withProgress({ location: vscode.ProgressLocation.Notification, title: t('mcAddBusy') }, () => machines.request('add', { link: text.trim() }, 200000));
  if (!r.ok) { vscode.window.showWarningMessage(t('mcAddFailed', r.error || '')); }
}

async function accessMenu() {
  const a = machines.access();
  const items = [
    a.on ? { label: `$(debug-stop) ${t('mcAccessOff')}`, off: true } : { label: `$(vm-active) ${t('mcAccessOn')}`, on: true },
    { label: `$(vm-connect) ${t('mcLetIn')}`, letIn: true },
    { label: `$(add) ${t('mcAdd')}`, add: true },
    { label: `$(vm) ${t('mcComputers')}`, show: true },
  ];
  const pick = await vscode.window.showQuickPick(items, { placeHolder: a.on ? t('mcAccessOnTip', when(a.expiresAt)) : t('mcAccessOffTip') });
  if (!pick) { return; }
  if (pick.on || pick.off) { const r = await machines.request('access', { on: !!pick.on, hours: settings().expiryHours }); if (!r.ok) { fail(r); } }
  if (pick.letIn) { letIn(); }
  if (pick.add) { add(); }
  if (pick.show) { show(); }
}

async function setAccess(on) {
  const r = await machines.request('access', { on, hours: settings().expiryHours });
  if (!r.ok) { fail(r); }
}

async function keep(id, on) {
  if (!byId(id)) { return; }
  const r = await machines.request('keepAccepting', { machine: id, on });
  if (!r.ok) { fail(r); }
}

// ------------------------------------------------------------ the Computers sidebar

/** What the sidebar draws (computerstree.model): this computer, the linked ones, the phones. */
function treeState() {
  return { name: hereName(), access: machines.access(), list: list(), phones };
}

/** Reads the paired phones again a moment later; a burst of status changes asks once. */
function phonesLater(ms) {
  clearTimeout(phonesTimer);
  phonesTimer = setTimeout(async () => {
    const round = ++phonesRound;
    const remote = host.remote();
    const next = remote && remote.phones ? await remote.phones() : [];
    if (round !== phonesRound) { return; }
    if (JSON.stringify(next) !== JSON.stringify(phones)) { setPhones(next); }
  }, ms);
}

function setPhones(next) {
  phones = next;
  if (tree) { tree.refresh(); }
  for (const fn of phonesListeners) { try { fn(phones); } catch { /* the listener's own problem */ } }
}

/**
 * A phone the user has just removed leaves the lists at once (the sidebar, the shell's Computers
 * page), and the list is read again from the hub a moment later to confirm. A reading under way
 * from before the removal is dropped: it may still have the phone.
 */
function dropPhone(id, ms = 500) {
  phonesRound++;
  if (phones.some((p) => p.id === id)) { setPhones(phones.filter((p) => p.id !== id)); }
  phonesLater(ms);
}

/** Calls `fn` when the phone list changes; gives something to dispose. */
function onPhones(fn) { phonesListeners.add(fn); return { dispose: () => phonesListeners.delete(fn) }; }

/** Computers: the sidebar comes forward (the Chats panel's monitor icon, the status bar item). */
function show() { return vscode.commands.executeCommand('faustian.computers.focus'); }

// ------------------------------------------------------------ the Computers page

function openPage() { page.openTab(t('mcComputersTitle')); }

function state() {
  const a = machines.access();
  return {
    name: hereName(),
    access: a,
    pairing: pairing && pairing.expires > Date.now() && a.pairing ? { link: pairing.link, expires: pairing.expires } : null,
    list: list().map((m) => ({
      id: m.id, name: m.name, mine: m.owner === 'self', online: m.online, lastSeen: m.lastSeen, since: m.since, created: m.created,
      keepAccepting: m.keepAccepting, version: m.version, address: m.address, error: m.error,
      canHere: m.grants.level, canThere: (m.theirGrants || {}).level || 'none', foldersHere: m.grants.folders, agentsHere: !!m.grants.agents,
      chats: (m.chats || []).map((x) => ({ key: x.key, nickname: x.nickname, title: x.title || '', state: x.state, ...(x.sleeping ? { sleeping: true } : {}), tool: x.tool, toolName: x.toolName, account: x.account, project: x.project || '' })),
      outbox: m.outbox || [], startedHere: m.startedHere || 0,
    })),
  };
}

async function onAction(m) {
  const target = m.id ? byId(m.id) : null;
  switch (m.type) {
    case 'letIn': return letIn();
    case 'add': return add();
    case 'access': return accessMenu();
    case 'copyLink': if (pairing) { await vscode.env.clipboard.writeText(pairing.link); vscode.window.showInformationMessage(t('mcPairCopied', Math.max(1, Math.round((pairing.expires - Date.now()) / 60000)))); } return undefined;
    case 'open': return openRemote(m.key);
    case 'withdraw': { const r = await machines.request('withdraw', { oid: m.oid }); if (!r.ok) { fail(r); } return undefined; }
    default:
  }
  if (!target) { return undefined; }
  switch (m.type) {
    case 'rename': {
      // What the hub refuses (remote/peers.js rename) is said here, in the user's language, as it is typed.
      const bad = (v) => { const n = v.trim(); return !n || n.includes(':') || /^[0-9a-f]{8}$/.test(n) || list().some((x) => x.id !== target.id && x.name.toLowerCase() === n.toLowerCase()); };
      const name = await vscode.window.showInputBox({ prompt: t('mcRenameAsk', target.name), value: target.name, validateInput: (v) => (bad(v) ? t('mcRenameBad') : '') });
      if (name && name.trim() !== target.name) { const r = await machines.request('rename', { machine: target.id, name: name.trim() }); if (!r.ok) { vscode.window.showWarningMessage(r.error === t('mcNoHub') ? r.error : t('mcRenameBad')); } }
      return undefined;
    }
    case 'unpair': {
      const yes = t('mcUnpairYes');
      if (await vscode.window.showWarningMessage(t('mcUnpairAsk', target.name), { modal: true }, yes) === yes) { const r = await machines.request('revoke', { machine: target.id }); if (!r.ok) { fail(r); } }
      return undefined;
    }
    case 'grants': return grants(target);
    case 'keep': { const r = await machines.request('keepAccepting', { machine: target.id, on: !target.keepAccepting }); if (!r.ok) { fail(r); } return undefined; }
    case 'reconnectLink': {
      const r = await machines.request('reconnectLink', { machine: target.id });
      if (!r.ok) { fail(r); return undefined; }
      await vscode.env.clipboard.writeText(r.data.link);
      vscode.window.showInformationMessage(t('mcReconnectLinkDone', target.name));
      return undefined;
    }
    case 'reconnect': return machines.request('dial', { machine: target.id });
    default: return undefined;
  }
}

/**
 * What It May Do Here: one level, and for Start whether any folder or known projects only; and,
 * apart from the level, whether its agents may start agents and message chats here (off by default).
 */
async function grants(target) {
  const levels = ['none', 'see', 'steer', 'start'];
  const name = { none: 'mcLevelNone', see: 'mcLevelSee', steer: 'mcLevelSteer', start: 'mcLevelStart' };
  const agentsOn = !!target.grants.agents;
  const pick = await vscode.window.showQuickPick([
    ...levels.map((l) => ({ label: `${target.grants.level === l ? '$(check) ' : ''}${t(name[l])}`, detail: t(`${name[l]}Hint`, target.name), level: l })),
    { label: '', kind: vscode.QuickPickItemKind ? vscode.QuickPickItemKind.Separator : -1 },
    { label: `${agentsOn ? '$(check) ' : ''}${t('mcAgentsHere')}`, detail: t('mcAgentsHereHint', target.name), agents: !agentsOn },
  ], { placeHolder: t('mcGrantsTitle', target.name) });
  if (!pick) { return; }
  if (pick.agents !== undefined) {
    const r = await machines.request('grants', { machine: target.id, grants: { agents: pick.agents } });
    if (!r.ok) { fail(r); return; }
    vscode.window.showInformationMessage(t(pick.agents ? 'mcAgentsSavedOn' : 'mcAgentsSavedOff', target.name));
    return;
  }
  if (!pick.level) { return; }
  const g = { level: pick.level, accounts: ['*'] };
  if (pick.level === 'start') {
    const folders = await vscode.window.showQuickPick([{ label: t('mcFoldersProjects'), value: 'projects' }, { label: t('mcFoldersAny'), value: 'any' }], { placeHolder: t('mcPickFolder', t('mcThisComputer')) });
    if (!folders) { return; }
    g.folders = folders.value;
  }
  const r = await machines.request('grants', { machine: target.id, grants: g });
  if (!r.ok) { fail(r); return; }
  vscode.window.showInformationMessage(t('mcGrantsSaved', target.name, t(name[pick.level])));
}

// ------------------------------------------------------------ what other screens show

/** The chip of this computer on its own chats' tabs: only once another computer is linked. */
function chipHere() {
  if (!list().length) { return null; }
  return { name: hereName(), online: true, here: true };
}

/** For the Chats panel: this computer's name and the other computers with their open chats. */
function forChats() {
  if (!list().length) { return null; }
  return {
    here: chipHere().name,
    list: list().map((m) => ({
      id: m.id, name: m.name, online: m.online, lastSeen: m.lastSeen, since: m.since, canThere: (m.theirGrants || {}).level || 'none',
      chats: (m.chats || []).map(chatRow),
    })),
  };
}

// The row of another computer's chat (chatRow) is computerstree.js's: the sidebar draws it too.

// ------------------------------------------------------------ another computer's chat in a tab

const splitKey = (key) => { const at = String(key).indexOf(':'); return at > 0 ? { id: key.slice(0, at), theirs: key.slice(at + 1) } : null; };

function openRemote(key, known) {
  const open = tabs.get(key);
  if (open) { open.panel.reveal(); return open; }
  const k = splitKey(key);
  const m = k && byId(k.id);
  if (!m) { return null; }
  const chat = (m.chats || []).find((x) => x.key === key) || known || { nickname: k.theirs };
  // A hidden tab keeps no page: the page is made again when it shows, from the chat kept here
  // (tab.items, tab.order, tab.meta) and the view it had (chatview.js).
  const panel = vscode.window.createWebviewPanel('faustianRemoteChat', `${chat.nickname} · ${m.name}`, vscode.ViewColumn.Active, { enableScripts: true, localResourceRoots: [vscode.Uri.joinPath(host.extensionUri, 'media')] });
  panel.iconPath = new vscode.ThemeIcon('vm');
  panel.webview.html = host.chatHtml(panel.webview, host.extensionUri);
  const tab = { key, id: k.id, theirs: k.theirs, panel, nickname: chat.nickname, items: new Map(), order: [], meta: null, ready: false, gone: false };
  tabs.set(key, tab);
  machines.tab(key, (ev) => onTabEvent(tab, ev));
  panel.webview.onDidReceiveMessage((msg) => fromTab(tab, msg));
  panel.onDidChangeViewState(() => { if (!panel.visible) { tab.ready = false; } });
  panel.onDidDispose(() => { tabs.delete(key); machines.tab(key, null); machines.request('follow', { key, on: false }, 5000); });
  host.log('computer chat opened', { machine: k.id });
  return tab;
}

/** The tab's meta: the other computer's, with its chip, a banner when offline or gone, read-only with See. */
function decorate(tab) {
  const m = byId(tab.id);
  const online = !!(m && m.online);
  const see = m && ['see', 'none'].includes((m.theirGrants || {}).level);
  let banner = '';
  if (tab.gone) { banner = t('mcTabGone', m ? m.name : ''); } else if (!online) { banner = t('mcTabOffline', m ? m.name : '', when(m && (m.since || m.lastSeen))); } else if (see) { banner = t('mcTabSeeOnly', m.name); }
  return {
    ...tab.meta,
    // Another computer's accounts and chats are not this one's to hand over to or link with here.
    accounts: [], peers: [], commands: tab.meta.commands || [], options: tab.meta.options || [],
    machine: { name: m ? m.name : '', online, here: false },
    remote: { banner, readOnly: tab.gone || !!see },
  };
}

function post(tab, full) {
  if (!tab.ready || !tab.meta) { return; }
  const items = full ? [...tab.items.values()] : [];
  tab.panel.webview.postMessage({ type: 'update', full: !!full, meta: decorate(tab), order: tab.order, items, ...(full && tab.view ? { view: tab.view } : {}) });
}

function redraw(tab) {
  const m = byId(tab.id);
  if (m) { tab.panel.title = `${tab.nickname} · ${m.name}`; }
  post(tab, false);
}

function onTabEvent(tab, ev) {
  if (ev.event === 'update' && ev.msg) {
    const u = ev.msg;
    if (u.full) { tab.items.clear(); }
    for (const item of u.items || []) { tab.items.set(item.id, item); }
    if (u.meta) { tab.meta = u.meta; tab.nickname = u.meta.nickname || tab.nickname; }
    if (u.order) { tab.order = u.order; }
    tab.gone = false;
    if (tab.ready && tab.meta) { tab.panel.webview.postMessage({ type: 'update', full: !!u.full, meta: decorate(tab), order: tab.order, items: u.items || [] }); }
    return;
  }
  if (ev.event === 'gone') { tab.gone = true; post(tab, false); return; }
  if (ev.event === 'offline') { post(tab, false); return; }
  if (ev.event === 'outboxSent') { return; }
  if (ev.event === 'outboxExpired') { vscode.window.showWarningMessage(t('mcOutboxExpired', ev.text || '')); return; }
  if (ev.event === 'outboxFailed') { vscode.window.showWarningMessage(t('mcOutboxFailed', ev.error || '')); }
}

async function fromTab(tab, m) {
  const name = (byId(tab.id) || {}).name || '';
  switch (m.type) {
    case 'ready': {
      tab.ready = true;
      if (tab.meta) { post(tab, true); }
      // The page is made again each time the tab shows; the chat is followed once.
      if (tab.followed) { return; }
      tab.followed = true;
      const r = await machines.request('follow', { key: tab.key, on: true }, 30000);
      if (!r.ok && !tab.meta) { tab.meta = emptyMeta(tab); post(tab, true); }
      return;
    }
    case 'send': case 'cancel': case 'decide': case 'option': case 'unqueue': case 'steerQueued': case 'dropFile': {
      const r = await machines.request('post', { key: tab.key, msg: m }, 60000);
      if (!r.ok) { vscode.window.showWarningMessage(r.code === 'OFFLINE' ? t('mcOffline', name) : (r.error || t('mcNoHub'))); return; }
      if (r.data && r.data.outbox) {
        const withdraw = t('mcOutboxWithdraw');
        if (await vscode.window.showInformationMessage(t('mcOutbox', name, String(m.text || '').slice(0, 80)), withdraw) === withdraw) { await machines.request('withdraw', { oid: r.data.outbox }); }
      }
      return;
    }
    case 'openFile': return openFile(tab, m.path);
    case 'openDiff': return openDiff(tab, m.item, m.index);
    case 'openLink': if (/^https?:\/\//.test(String(m.url || ''))) { vscode.env.openExternal(vscode.Uri.parse(m.url)); } return;
    case 'copy': if (m.text) { vscode.env.clipboard.writeText(String(m.text)); } return;
    case 'view': tab.view = require('./chatview').cleanView(m); return;
    case 'rendered': host.log('computer chat drawn', { items: Number(m.items) || 0, drawn: Number(m.drawn) || 0, ms: Number(m.ms) || 0 }); return;
    default: vscode.window.showInformationMessage(t('mcNotThere'));
  }
}

/** Until the other computer answers: enough for the chat page to draw. */
function emptyMeta(tab) {
  return { nickname: tab.nickname, account: { id: '', tool: 'claude', label: '' }, sessionId: null, cwd: '', project: '', state: 'idle', options: [], commands: [], queued: [], canSteer: false, steerable: [], peers: [], accounts: [], usage: null, autoApprove: false };
}

/** A file of the chat's folder on the other computer, read-only (file.read: text and images, 2 MB). */
async function openFile(tab, file) {
  const m = byId(tab.id);
  if (!m) { return; }
  const r = await machines.request('call', { machine: tab.id, callOp: 'file.read', args: { chat: tab.theirs, path: String(file || '') } }, 60000);
  if (!r.ok) { vscode.window.showWarningMessage(r.code === 'denied' || r.error === 'denied' ? t('mcFileRefused', file) : (r.code === 'OFFLINE' ? t('mcOffline', m.name) : r.error || '')); return; }
  const d = r.data || {};
  const base = d.name || String(file).split(/[\\/]/).pop();
  if (d.kind === 'image' && d.data) {
    const panel = vscode.window.createWebviewPanel('faustianRemoteImage', t('mcFileReadOnly', base, m.name), vscode.ViewColumn.Beside, {});
    const mime = /^image\/[a-z+.-]+$/.test(d.mime || '') ? d.mime : 'image/png';
    panel.webview.html = `<!DOCTYPE html><html><head><meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src data:;"></head><body style="margin:0;display:grid;place-items:center;min-height:100vh"><img style="max-width:100%" src="data:${mime};base64,${d.data}"></body></html>`;
    return;
  }
  const key = `/${tab.id}/${Date.now().toString(36)}/${base}`;
  texts.set(key, String(d.text || ''));
  const doc = await vscode.workspace.openTextDocument(vscode.Uri.from({ scheme: SCHEME, path: key }));
  await vscode.window.showTextDocument(doc, { viewColumn: vscode.ViewColumn.Beside, preview: true });
}

/** A diff of an edit the other computer's agent made, from the items its tab already has. */
function openDiff(tab, itemId, index) {
  const item = tab.items.get(itemId);
  const diff = item && item.diffs && item.diffs[index];
  if (!diff) { return; }
  const name = String(diff.path || '').split(/[\\/]/).pop();
  const stamp = `/${tab.id}/${itemId}-${index}`;
  texts.set(`${stamp}/before/${name}`, diff.oldText || '');
  texts.set(`${stamp}/after/${name}`, diff.newText || '');
  const uri = (side) => vscode.Uri.from({ scheme: SCHEME, path: `${stamp}/${side}/${name}` });
  const m = byId(tab.id);
  vscode.commands.executeCommand('vscode.diff', uri('before'), uri('after'), t('mcDiffTitle', name, m ? m.name : ''), { viewColumn: vscode.ViewColumn.Beside, preview: true });
}

// ------------------------------------------------------------ New Agent: where?

/**
 * Asks where a new agent runs when another computer is linked; this computer first. Resolves with
 * 'here', a computer's id, or null when the user went back.
 */
async function pickWhere() {
  const others = list();
  if (!others.length) { return 'here'; }
  const items = [
    { label: `$(device-desktop) ${t('mcThisComputer')}`, description: t('mcWhereHere'), id: 'here' },
    ...others.map((m) => {
      const can = (m.theirGrants || {}).level === 'start';
      return { label: `$(vm) ${m.name}`, description: !m.online ? t('mcWhereOffline') : !can ? t('mcWhereNoStart') : t('mcWhereThere', m.name), id: m.id, no: !m.online ? t('mcOffline', m.name) : !can ? `${m.name}: ${t('mcWhereNoStart')}` : '' };
    }),
  ];
  const pick = await vscode.window.showQuickPick(items, { placeHolder: t('mcWhere') });
  if (!pick) { return null; }
  if (pick.no) { vscode.window.showWarningMessage(pick.no); return null; }
  return pick.id;
}

/** Starts an agent on another computer: its account, one of its folders, the first message. */
async function startThere(id) {
  const m = byId(id);
  if (!m) { return null; }
  const callThere = (callOp, args = {}, timeout = 30000) => machines.request('call', { machine: id, callOp, args }, timeout);
  const accounts = await callThere('accounts.list');
  if (!accounts.ok) { fail(accounts); return null; }
  const account = await vscode.window.showQuickPick((accounts.data || []).filter((a) => a.canStart !== false).map((a) => ({
    label: `${a.toolName || a.tool} · ${a.label}`,
    // A zero balance is said, never hidden or refused: the account runs free models there.
    description: a.signedIn === false ? t('mcSignedOut') : a.balanceEmpty ? t('balanceZeroFree', String(a.balance || '0.00 USD')) : (a.usage || []).map((u) => `${u.name} ${Math.round(u.percent)}%`).join(' · '),
    detail: t('mcUsageThere', m.name), account: a,
  })), { placeHolder: t('mcPickAccount', m.name) });
  if (!account) { return null; }
  const projects = await callThere('projects.list');
  const folders = projects.ok ? projects.data || [] : [];
  const folder = await vscode.window.showQuickPick(folders.map((p) => ({ label: p.name, description: p.display || p.path, path: p.path })), { placeHolder: t('mcPickFolder', m.name) });
  if (!folder) { return null; }
  const prompt = await vscode.window.showInputBox({ prompt: t('mcPrompt'), ignoreFocusOut: true });
  if (prompt === undefined) { return null; }
  const front = host.frontChat ? host.frontChat() : null;
  let reportTo = null;
  if (front && prompt) {
    const yes = await vscode.window.showQuickPick([{ label: t('mcReportBack', front.nickname), detail: t('mcReportBackHint'), on: true }, { label: t('mcNoReport'), on: false }], { placeHolder: t('mcReportBack', front.nickname) });
    if (!yes) { return null; }
    if (yes.on) { reportTo = front.key; }
  }
  const r = await vscode.window.withProgress({ location: vscode.ProgressLocation.Notification, title: t('mcStarting', account.label, m.name) },
    () => callThere('agent.start', { account: account.account.id, folder: folder.path, ...(prompt ? { prompt } : {}), ...(reportTo ? { reportTo } : {}) }, 150000));
  if (!r.ok) { vscode.window.showErrorMessage(t('mcStartFailed', m.name, r.error || '')); return null; }
  const d = r.data || {};
  const key = d.key || (typeof d.chat === 'string' && d.chat.startsWith(`${id}:`) ? d.chat : d.chat ? `${id}:${d.chat}` : '');
  return key ? openRemote(key, { nickname: d.nickname || '' }) : null;
}

/** The window's part (remote/machines-window.js), for the shell's Computers page and pairing dialog. */
const machinesPart = () => machines;

module.exports = { state, onAction, grants: (id) => { const m = byId(id); return m ? grants(m) : undefined; }, machinesPart, phonesNow: () => phones, refreshPhones: () => phonesLater(0), dropPhone, onPhones, init, chipHere, forChats, chatRow, openRemote, pickWhere, startThere, show, openPage, settings, treeState, tree: () => tree };
