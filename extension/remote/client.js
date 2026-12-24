// The window's side of the hub (remote/hub.js): every window starts the hub if none runs and joins
// it, tells it which chats are open here, and answers what phones and Link clients (the MCP
// server, the CLI) ask for. For phone access it shows the pairing QR code, the approval of a new
// phone, the paired devices and a status bar item.
const fs = require('fs');
const os = require('os');
const net = require('net');
const path = require('path');
const { spawn } = require('child_process');
const { EventEmitter } = require('events');
const vscode = require('vscode');
const qr = require('./qr');
const { lineReader } = require('./lines');
const pages = require('./pages');
const { transcript } = require('../link/transcript');
const platform = require('../platform');
const { shownStatus } = require('../usage');
const balance = require('../balance');
const phoneFiles = require('./phonefiles');
const chatflags = require('../chatflags');
const ownerFile = require('./owner');

const HOME = os.homedir();
/** An access time that does not end (expiryHours 0): the latest time a Date holds. */
const NEVER = 8.64e15;
const SOCK = platform.hubSocket(HOME);
const SECRET = 'faustian.remote.namedTunnelToken';
/** The hub protocol this window speaks; an older hub is replaced (see remote/hub.js). */
const PROTOCOL = 3;
/** The hub's services this window uses; a hub without one of them is replaced as well. */
const NEEDS = ['mcp', 'projects', 'devices', 'docker', 'previews', 'jobs', 'machines'];
/** When this build's hub code was written to disk: a hub started from older code is replaced too. */
const BUILT = (() => { try { return fs.statSync(path.join(__dirname, 'hub.js')).mtimeMs; } catch { return 0; } })();

/** What extension.js gives: its helpers, so this file needs nothing of its internals. */
let host = null;
/** The phone's previews of this window's chats (remote/phonefiles.js). */
let previews = null;
let conn = null;
let windowId = '';
let status = { on: false, methods: [], phones: 0, addresses: [] };
let item = null;
let pairPanel = null;
let pairTimer = null;
let chatsTimer = null;
let reconnectWait = 1000;
let disposed = false;
const following = new Set();
const lastActivity = new Map();
const waiting = new Map(); // devices request -> resolve
/** Called when the hub's status changes (phones connect, pair or are removed): the Computers sidebar. */
const statusListeners = new Set();
const statusChanged = () => { for (const fn of statusListeners) { try { fn(status); } catch { /* the listener's own problem */ } } };
/** Work items (workitems/window.js): operations waiting for their result, and the handler of what the hub sends. */
const calls = new Map();
let nextCall = 1;
let projects = null;
/** Device events from the hub (lists, runs, frames) for devicesui.js; `connected` after each join. */
const devEvents = new EventEmitter();
const devCalls = new Map(); // id -> { resolve, reject, timer }
let devNext = 1;

const t = (...a) => host.t(...a);
const log = (...a) => host.log(...a);

function init(h) {
  host = h;
  previews = phoneFiles.create(h);
  item = vscode.window.createStatusBarItem(vscode.StatusBarAlignment.Right, 997);
  // The Computers sidebar lists phones and computers; Phone Access is in its title's menu.
  item.command = 'faustian.machines.show';
  host.context.subscriptions.push(item, { dispose: () => { disposed = true; if (conn) { conn.destroy(); } } });
  // Every window joins the hub, starting it when none runs: agents and Link clients need it whether
  // or not phone access is on.
  connect(true).catch(() => {});
}

/** The hub went away (it was replaced, or it stopped): join it again, starting a new one. */
function reconnectLater() {
  if (disposed) { return; }
  setTimeout(() => {
    if (disposed || (conn && !conn.destroyed)) { return; }
    connect(true).then((ok) => { reconnectWait = ok ? 1000 : Math.min(reconnectWait * 2, 60000); if (!ok) { reconnectLater(); } }).catch(() => reconnectLater());
  }, reconnectWait);
}

// ---------------------------------------------------------------- the hub

function send(msg) {
  // Faustian 3 owns the folder: whatever the hub on the socket is, it is never told to quit or turn off.
  if (managed && (msg.t === 'quit' || msg.t === 'off')) { return; }
  if (conn && !conn.destroyed) { conn.write(JSON.stringify(msg) + '\n'); }
}

function tryConnect() {
  return new Promise((resolve) => {
    const s = net.connect(SOCK);
    s.once('connect', () => resolve(s));
    s.once('error', () => resolve(null));
  });
}

/** A join in progress: callers at the same moment wait for it instead of joining twice. */
let joining = null;

/**
 * Connects to the hub; with `start`, starts it first when none is running. Two joins at once
 * (activation, a work item or a device call) would start two hubs and leave this window joined
 * twice, one of them a window that never answers; they share one instead.
 */
function connect(start) {
  if (conn && !conn.destroyed) { return Promise.resolve(true); }
  if (joining) {
    // A join that may not start the hub does not answer one that may: try again after it.
    return joining.start || !start ? joining : joining.then((ok) => ok || connect(true));
  }
  const p = join(start).finally(() => { if (joining === p) { joining = null; } });
  p.start = !!start;
  joining = p;
  return p;
}

/** Faustian 3 owns the data folder (remote/owner.js): this window neither starts, joins, replaces nor stops a hub. */
let managed = false;
/** Says once that the folder is managed by Faustian 3, and offers the way back. */
function standDown(found) {
  log(found.state === 'unknown' ? 'owner.json cannot be read: no hub is started or replaced' : 'data folder managed by Faustian 3: no hub is started or replaced', { owner: found.state, lock: found.lock, why: found.why });
  if (managed) { return; }
  managed = true;
  const rollBack = t('managedRollBack');
  // An owner.json that cannot be read is said so: it is not "managed by Faustian 3", it is not known whose the data is.
  const unreadable = found.state === 'unknown';
  const text = unreadable ? t('managedUnreadable', found.why || 'cannot be read') : `${t('managedByV3')} ${t('managedStillWrites')}`;
  vscode.window.showWarningMessage(text, ...(unreadable ? [] : [rollBack])).then((pick) => {
    if (pick !== rollBack) { return; }
    const dir = ownerFile.snapshotDir(path.join(HOME, '.faustian'), found);
    // Nothing is changed from here: the backup Faustian 3 made is shown, and the steps said.
    if (dir) { vscode.commands.executeCommand('revealFileInOS', vscode.Uri.file(dir)); }
    vscode.window.showInformationMessage(t('managedRollBackSteps', dir || t('managedNoBackup')), { modal: true });
  }, () => {});
}

async function join(start) {
  const found = ownerFile.read(path.join(HOME, '.faustian'));
  if (ownerFile.standsDown(found)) { standDown(found); return false; }
  managed = false;
  let s = await tryConnect();
  if (!s && start) {
    const hub = path.join(__dirname, 'hub.js');
    const child = spawn(process.execPath, [hub], { env: { ...process.env, ELECTRON_RUN_AS_NODE: '1' }, detached: true, stdio: 'ignore', windowsHide: true });
    child.unref();
    log('remote hub started', { pid: child.pid });
    for (let i = 0; i < 40 && !s; i++) { await new Promise((r) => setTimeout(r, 150)); s = await tryConnect(); }
  }
  if (!s) { return false; }
  conn = s;
  s.on('data', lineReader((line) => {
    let m; try { m = JSON.parse(line); } catch { return; }
    onHub(m).catch((err) => log('remote message failed', { error: err.message }));
  }));
  s.on('close', () => { conn = null; following.clear(); for (const [, c] of devCalls) { clearTimeout(c.timer); c.reject(new Error(t('devHubGone'))); } devCalls.clear(); status = { on: false, methods: [], phones: 0, addresses: [] }; showStatus(); statusChanged(); closePairing(); reconnectLater(); });
  s.on('error', () => {});
  // `strings` are in the editor's language; `languages` holds every language's, so that the hub can
  // give a phone the chat's strings in the phone's own language.
  send({ t: 'hello', role: 'window', label: vscode.workspace.name || path.basename(vscode.workspace.workspaceFolders?.[0]?.uri.fsPath || '') || 'Faustian', strings: host.strings(), ...(host.languages ? { languages: host.languages() } : {}) });
  await sendConfig(false);
  sendChats();
  // The chats' tokens are kept by the hub in memory only: a new hub is given them again.
  if (host.agentLink) { host.agentLink.joined(); }
  if (host.machines) { host.machines.joined(); }
  if (projects) { projects.connected(); }
  if (jobsUi) { jobsUi.connected(); }
  devEvents.emit('connected');
  return true;
}

/** The settings, to the hub. The time it turns off is only set when the user turns it on. */
async function sendConfig(turningOn) {
  const cfg = vscode.workspace.getConfiguration('faustian.remote');
  const config = {
    methods: cfg.get('methods', ['auto']),
    lanPort: cfg.get('lanPort', 47321),
    pageUrl: cfg.get('pageUrl', ''),
    keepAwake: cfg.get('keepAwake', true),
    namedHostname: cfg.get('namedTunnelHostname', ''),
    namedToken: (await host.context.secrets.get(SECRET)) || '',
  };
  config.whenExpired = cfg.get('whenExpired', 'pairing') === 'pairing' ? 'pairing' : 'all';
  // 0 hours: on until it is turned off (the latest time a Date holds).
  if (turningOn) { const hours = Number(cfg.get('expiryHours', 12)); config.expiresAt = hours === 0 ? NEVER : Date.now() + Math.max(1, hours || 12) * 3600 * 1000; }
  send({ t: 'config', config });
}

async function onHub(m) {
  switch (m.t) {
    case 'welcome':
      windowId = m.window;
      // A hub from an older build (one that ran only for phone access, or one without a service
      // this window uses) is asked to end; the window then starts the current one.
      // So is a hub that an update of the app left running its old code.
      // Not when Faustian 3 owns the folder (owner.json, written since this window joined): that hub is
      // never sent quit or off, and this window leaves it.
      {
        const found = ownerFile.read(path.join(HOME, '.faustian'));
        if (ownerFile.standsDown(found)) { standDown(found); if (conn) { conn.destroy(); } break; }
      }
      if (!m.protocol || m.protocol < PROTOCOL || NEEDS.some((f) => !(m.features || []).includes(f)) || (BUILT && (m.built || 0) < BUILT)) {
        log('replacing an older hub', { protocol: m.protocol || 1, features: m.features || [], built: m.built || 0 });
        send({ t: m.protocol ? 'quit' : 'off' });
      }
      break;
    case 'status':
      status = m;
      showStatus();
      statusChanged();
      // The ways that are up changed while the code is shown (a tunnel came up, or went): a new
      // code is made, so the QR code leads to what works now.
      // The shell's dialog (pairHook) is given the new code the same way, for the way chosen there.
      if ((pairPanel || pairHook) && m.on && readyMethods(m) !== pairShown.ready) { pairShown.ready = readyMethods(m); send({ t: 'pairStart', method: pairShown.method }); }
      if (!m.on) { closePairing(); }
      break;
    case 'follow':
      if (m.on) { following.add(m.chat); } else { following.delete(m.chat); }
      break;
    case 'request': send({ t: 'reply', id: m.id, ...(await answer(m)) }); break;
    // A phone answered an "Allow?" question of this window (mcp-server/window.js).
    case 'askAnswer': if (host.agentLink && host.agentLink.answered) { host.agentLink.answered(String(m.id || ''), m.allow === true); } break;
    case 'pairing': showPairing(m.link, m.expires, m.method || ''); break;
    case 'paired': closePairing(); statusChanged(); if (pairHook) { try { pairHook({ paired: String(m.name || '') }); } catch { /* the hook's own problem */ } } vscode.window.showInformationMessage(t('remotePaired', m.name)); break;
    case 'approve': {
      // The shell's pairing dialog (shell/panels/pair.js) asks it when it is open; else a dialog of the editor.
      if (pairHook && pairHook({ approve: { id: String(m.id || ''), name: String(m.name || ''), compare: String(m.compare || '') }, answer: (ok) => send({ t: 'approveAnswer', id: m.id, ok: !!ok }) })) { break; }
      const yes = t('remoteApproveYes');
      const pick = await vscode.window.showWarningMessage(t('remoteApprove', m.name), { modal: true, detail: t('remoteApproveDetail', m.compare) }, yes);
      send({ t: 'approveAnswer', id: m.id, ok: pick === yes });
      break;
    }
    // The phone left, or nobody answered in time: the shell's dialog stops showing the digits.
    case 'approveDone': if (pairHook) { try { pairHook({ approveDone: String(m.id || '') }); } catch { /* the hook's own problem */ } } break;
    case 'opResult': { const done = calls.get(m.id); if (done) { calls.delete(m.id); done(m); } break; }
    case 'project': if (projects) { projects.changed(m.project); } break;
    case 'projectGone': if (projects && projects.gone) { projects.gone(m.id); } break;
    // An agent created a project (faustian.projects.agentsMayCreate): the user is told in this window.
    case 'projectByAgent': if (projects && projects.byAgent) { projects.byAgent(m); } break;
    case 'devReply': {
      const c = devCalls.get(m.id);
      if (c) { devCalls.delete(m.id); clearTimeout(c.timer); if (m.ok) { c.resolve(m.data); } else { c.reject(Object.assign(new Error(m.error || 'failed'), { data: m.data })); } }
      break;
    }
    case 'devEvent': case 'devFrame': devEvents.emit(m.t, m); break;
    case 'devices': {
      // The answer to the question with its id; a hub from before ids answers the oldest one asked.
      const key = typeof m.id === 'string' ? m.id : [...waiting.keys()].find((k) => String(k).startsWith('devices:'));
      const done = key && String(key).startsWith('devices:') ? waiting.get(key) : null;
      if (done) { done(m.list); }
      break;
    }
    case 'mcpClientsReply': { const done = waiting.get(m.id); if (done) { waiting.delete(m.id); done(m); } break; }
    // Jobs (jobs/window.js): replies, changes, notices and the runs a viewer tab follows.
    case 'jobsReply': case 'jobsChanged': case 'jobsNotice': case 'jobEvent': case 'watched': case 'watchGone': case 'runPostReply': if (jobsUi) { jobsUi.message(m); } break;
    // Other computers (remote/machines-window.js).
    default: if (host.machines) { host.machines.onHub(m); }
  }
}

/** What a phone asks of this window. */
async function answer(m) {
  try {
    switch (m.kind) {
      case 'full': {
        const session = host.sessionOf(m.chat);
        if (!session) { return { ok: false, error: t('remoteNoChat') }; }
        return { ok: true, data: { type: 'update', full: true, ...session.snapshot(true) } };
      }
      // A phone opening a chat: its end only, which costs the same however long the chat is;
      // the earlier items come in pages when the phone scrolls up to them (remote/pages.js).
      case 'tail': {
        const session = host.sessionOf(m.chat);
        if (!session) { return { ok: false, error: t('remoteNoChat') }; }
        return { ok: true, data: pages.tailOf(session.snapshot(true), m.n) };
      }
      case 'earlier': {
        const session = host.sessionOf(m.chat);
        if (!session) { return { ok: false, error: t('remoteNoChat') }; }
        const page = pages.pageBefore(session.items, m.before, m.n);
        return page ? { ok: true, data: page } : { ok: false, error: 'gone' };
      }
      case 'post': {
        const session = host.sessionOf(m.chat);
        if (!session) { return { ok: false, error: t('remoteNoChat') }; }
        // From another computer: never a card's "allow always" or an automatic mode (the hub let the kind through).
        if (m.machine) {
          const no = machinePostRefusal(session, m.msg);
          if (no) { log('computer action refused', { chat: session.nickname, kind: m.msg.type, machine: m.machine.name, why: no }); return { ok: false, error: no }; }
          if (m.msg.type === 'send') { session.remoteBy = { machine: String(m.machine.id || ''), name: String(m.machine.name || '') }; }
        }
        log(m.machine ? 'computer action' : 'phone action', { chat: session.nickname, kind: m.msg.type, device: m.device });
        const done = await host.chatAction(session, { ...m.msg, viaRemote: true }, null);
        if (done && done.notSent) { return { ok: false, error: t('notSent', 1, t('notSentChat')) }; }
        return { ok: true };
      }
      case 'upload': {
        const session = host.sessionOf(m.chat);
        if (!session) { return { ok: false, error: t('remoteNoChat') }; }
        const saved = host.saveDropped(session.cwd, m.name, m.mime, m.data);
        return saved ? { ok: true, data: { insert: '@' + saved + ' ' } } : { ok: false, error: t('dropUnreadable') };
      }
      // The accounts with their limits (usage.js reads them for the accounts panel); no email or folder.
      case 'accounts':
        return { ok: true, data: host.accounts().map((a) => {
          const st = host.statusOf ? host.statusOf(a.id) : null;
          // A zero balance is said in words too (list_accounts): the account stays usable on free models.
          const line = balance.line(st, { lang: 'en', tool: a.tool });
          // Not signed in: why, and what to do, in words an agent can pass on (list_accounts).
          const why = st && st.auth !== 'ok' && st.note ? (require('../i18n').tables().en || {})[st.note] : '';
          return { id: a.id, tool: a.tool, toolName: host.toolName(a.tool), label: a.label, color: a.color || '', group: a.group || '', ...shownStatus(st), ...(line ? { balanceNote: line, usable: true } : {}), ...(why ? { signInNote: why } : {}), defaultModel: a.defaultModel || '' };
        }) };
      // Faustian 3's importer asks for a snapshot (v2.export, the user's terminal only): the window asks the user about the token.
      case 'v2export': {
        if (!host.exportForV3) { return { ok: false, error: 'not available in this window' }; }
        try { return { ok: true, data: await host.exportForV3() }; } catch (err) { return { ok: false, error: String(err.message || err).split('\n')[0].slice(0, 200) }; }
      }
      case 'folders': return { ok: true, data: folders(m.path) };
      // A phone's previews: read only, by the path rules of remote/files.js.
      case 'previews': case 'file': return previews.answer(m);
      case 'projects': return { ok: true, data: projectList() };
      case 'confirmDevice': {
        // A Link caller wants to erase or delete a device: only the user can allow it.
        const yes = t(m.what === 'erase' ? 'devEraseYes' : 'devDeleteYes');
        const pick = await vscode.window.showWarningMessage(t(m.what === 'erase' ? 'devEraseAsk' : 'devDeleteAsk', m.device), { modal: true, detail: t('devAskedBy', m.caller || 'Link', m.runtime || '') }, yes);
        return { ok: true, data: { yes: pick === yes } };
      }
      case 'docker': return host.docker ? host.docker(m.op, m.args, m.grants) : { ok: false, error: 'Docker is not available in this window' };
      case 'transcript': {
        const session = host.sessionOf(m.chat);
        if (!session) { return { ok: false, error: t('remoteNoChat') }; }
        return { ok: true, data: transcript(session, m) };
      }
      // Messages between agents and from MCP clients (mcp-server/window.js).
      case 'message': case 'outgoing': case 'reach': case 'stop': case 'decide': case 'startAgent': case 'setOption': case 'deliver': case 'control': case 'moreItems': case 'browser': case 'reveal': case 'close':
        return await host.agentLink.answer(m);
      // A chat's marks (chatflags.js), from an agent (set_chat_flag; the hub checked its reach), the
      // user's terminal (faustian chat star|flag), another computer or a phone.
      case 'flag': return setFlag(m);
      case 'itemChat': return projects ? projects.openChat(m.start) : { ok: false, error: 'work items are not ready' };
      case 'itemDeliver': return projects ? projects.deliver(m.deliver) : { ok: false, error: 'work items are not ready' };
      case 'start': {
        const account = host.accounts().find((a) => a.id === m.account);
        const folder = typeof m.folder === 'string' ? path.resolve(m.folder) : '';
        if (!account) { return { ok: false, error: t('remoteNoAccount') }; }
        if (!folder || !isDir(folder)) { return { ok: false, error: t('remoteNoFolder') }; }
        log('phone start', { account: account.id, folder });
        const session = host.startChat(account, folder);
        return session ? { ok: true, data: { chat: session.id } } : { ok: false, error: t('remoteStartFailed') };
      }
      default: return (host.machines && host.machines.answer(m)) || { ok: false, error: 'unknown request' };
    }
  } catch (err) {
    return { ok: false, error: err.message };
  }
}

/** Sets or clears a chat's mark: `flag` is starred or important, `on` whether it is set. */
function setFlag(m) {
  const session = host.sessionOf(m.chat);
  if (!session) { return { ok: false, error: t('remoteNoChat') }; }
  if (!chatflags.FLAGS.includes(m.flag)) { return { ok: false, error: `no such mark: ${String(m.flag).slice(0, 40)} (starred or important)` }; }
  const marks = host.setChatFlag ? host.setChatFlag(session, m.flag, m.on === true) : chatflags.set(session, m.flag, m.on === true);
  const from = m.from && typeof m.from === 'object' ? m.from : {};
  log('chat marked', { chat: session.nickname, flag: m.flag, on: m.on === true, by: from.kind === 'chat' ? from.nickname : from.kind || 'phone' });
  chatsChanged();
  return { ok: true, data: { nickname: session.nickname, ...marks } };
}

function isDir(p) { try { return fs.statSync(p).isDirectory(); } catch { return false; } }

/**
 * Why a chat screen's message from another computer is refused here, or '': "allow always" on a
 * card and an automatic mode let the agent act without asking, which only this computer's user
 * may choose (docs/plans/multi-machine.md, Security).
 */
function machinePostRefusal(session, msg) {
  if (msg.type === 'decide') {
    const item = (session.items || []).find((i) => i.id === msg.item && i.kind === 'permission');
    const option = item && (item.options || []).find((o) => o.id === msg.option);
    if (option && !['allow_once', 'reject_once'].includes(option.kind)) { return 'only "allow once" and "reject" can be chosen from another computer'; }
  }
  if (msg.type === 'option') {
    const option = (session.options || []).find((o) => o.id === msg.id);
    const choices = option ? option.choices || option.options || [] : [];
    if (option && require('../link/modes').isAutomatic({ ...option, choices }, msg.value)) { return 'an automatic mode cannot be chosen from another computer'; }
  }
  return '';
}
const display = (p) => platform.tildePath(p, HOME);

/** A folder for the phone's folder picker: its subfolders, and the known projects at the start. */
function folders(at) {
  const dir = typeof at === 'string' && at ? path.resolve(at) : HOME;
  if (!isDir(dir)) { throw new Error(t('remoteNoFolder')); }
  let entries = [];
  try { entries = fs.readdirSync(dir, { withFileTypes: true }); } catch { /* unreadable: no subfolders */ }
  const list = entries.filter((e) => e.isDirectory() && !e.name.startsWith('.')).map((e) => e.name).sort((a, b) => a.localeCompare(b)).slice(0, 300);
  const parent = path.dirname(dir);
  return {
    path: dir,
    display: display(dir),
    parent: parent !== dir ? parent : null,
    folders: list.map((name) => ({ name, path: path.join(dir, name) })),
    projects: at ? [] : host.projects().slice(0, 30).map((p) => ({ name: path.basename(p.path), path: p.path, display: display(p.path) })),
  };
}

/** The known projects and the folders of open chats, for Link. */
function projectList() {
  const known = host.projects().map((p) => ({ name: path.basename(p.path), path: p.path, display: display(p.path) }));
  const open = [...new Set(host.sessions().map((s) => s.cwd).filter(Boolean))].map((p) => ({ name: path.basename(p), path: p, display: display(p) }));
  const seen = new Set();
  return [...open.map((p) => ({ ...p, open: true })), ...known].filter((p) => (seen.has(p.path) ? false : seen.add(p.path)));
}

// ---------------------------------------------------------------- chats

/** The open chats, for the phones' list. Sent a moment after they change. */
function chatsChanged() {
  if (!conn || chatsTimer) { return; }
  chatsTimer = setTimeout(() => { chatsTimer = null; sendChats(); }, 300);
}

function sendChats() {
  if (!conn) { return; }
  send({
    t: 'chats',
    list: host.sessions().map((s) => ({
      id: s.id,
      sessionId: s.sessionId || s.reopening || '',
      nickname: s.nickname,
      tool: s.account.tool,
      // The logo of the model's vendor for a router tool's chat (vendors.js); the tool's own otherwise.
      logo: require('../vendors').logoFor(s.account.tool, ((s.options || []).find((o) => o.category === 'model') || {}).current || ''),
      toolName: host.toolName(s.account.tool),
      accountLabel: s.account.label,
      color: s.account.color || '',
      group: (host.accounts().find((a) => a.id === s.account.id) || s.account).group || '',
      cwd: s.cwd,
      project: path.basename(s.cwd || ''),
      title: host.titleOf(s),
      state: s.state,
      ...(s.sleeping && !s.waking ? { sleeping: true } : {}),
      autoApprove: !!s.autoApprove,
      options: (s.options || []).map((o) => ({ id: o.id, category: o.category, current: o.current || '', choices: (o.choices || o.options || []).map((c) => ({ value: c.value, name: c.name })) })),
      lastActivity: lastActivity.get(s.id) || 0,
      // The owner's marks (chatflags.js): followed (Takipte) and important.
      ...chatflags.of(s),
      ...(host.agentLink ? host.agentLink.chatInfo(s) : {}),
    })),
    ...(host.agentLink ? { mcp: host.agentLink.settings() } : {}),
  });
}

/** A connection method's error in the user's language, when it is one Faustian has words for. */
const methodError = (error) => { const cf = require('./methods/cloudflare'); return error === cf.NOT_PUBLISHED ? t('remoteNotPublished') : error === cf.NOT_YET ? t('remoteNotYet') : error === cf.REFUSED ? t('remoteRefused') : error; };

/** A round of changes of a chat: to the phones following it, and its line in their list. */
function chatUpdated(session, msg) {
  if (!conn) { return; }
  lastActivity.set(session.id, Date.now());
  if (following.has(session.id)) { send({ t: 'update', chat: session.id, msg }); }
  chatsChanged();
}

// ---------------------------------------------------------------- the user's side

function showStatus() {
  if (!item) { return; }
  if (!status.on && !status.machines && !status.computers) { item.hide(); return; }
  // Phones, then other computers (docs/plans/multi-machine.md): "📱 1 · 🖥 2".
  item.text = [status.on ? `$(device-mobile)${status.phones ? ` ${status.phones}` : ''}` : '', status.machines || status.computers ? `$(vm)${status.computers ? ` ${status.computers}` : ''}` : ''].filter(Boolean).join(' · ');
  const methods = (status.methods || []).map((x) => `${t(`remoteMethod.${x.name}`)}: ${t(`remoteState.${x.state}`)}${x.error ? ` (${methodError(x.error)})` : ''}`);
  item.tooltip = [status.on ? t('remoteOnTip', status.phones || 0) : t('remoteOffTip'), status.machines || status.computers ? t('mcStatusTip', status.computers || 0) : '', ...methods, status.expiresAt && status.expiresAt < NEVER ? t('remoteUntil', new Date(status.expiresAt).toLocaleTimeString()) : ''].filter(Boolean).join('\n');
  item.show();
}

async function pair() {
  if (!status.on && !(await turnOn())) { return; }
  send({ t: 'pairStart', method: pairPanel ? pairShown.method : '' });
}

/**
 * A code for one way only (the shell's pairing dialog: Aynı Wi-Fi, Hızlı tünel, Adlı tünel), or for
 * every way that is up (''). The way is kept, so the codes made before this one runs out and when
 * the ways that are up change are for it too.
 */
async function pairWith(method) {
  pairShown.method = String(method || '');
  if (!status.on && !(await turnOn())) { return; }
  send({ t: 'pairStart', method: pairShown.method });
}

/**
 * The shell's pairing dialog, while it is open: it is given the link to show (as a QR code), the
 * phone's approval with the digits to compare, and "paired". It returns true when it showed it.
 */
let pairHook = null;
function onPairing(fn) { pairHook = typeof fn === 'function' ? fn : null; }

/** The ways that are up, as one word: to see when they change. */
const readyMethods = (s) => (s.methods || []).filter((x) => x.state === 'ready').map((x) => x.name).join();
/** What the pairing page shows now: the way chosen ('' for every way) and the ways that were up. */
let pairShown = { method: '', ready: '' };

function showPairing(link, expires, method) {
  pairShown = { method: method || '', ready: readyMethods(status) };
  if (pairHook && pairHook({ link, expires, method: method || '' })) {
    // A code lasts two minutes; a new one is asked for before it runs out, while the dialog shows it.
    clearTimeout(pairTimer);
    pairTimer = setTimeout(() => { if (pairHook && conn) { send({ t: 'pairStart', method: pairShown.method }); } }, Math.max(10000, expires - Date.now() - 15000));
    return;
  }
  if (!pairPanel) {
    pairPanel = vscode.window.createWebviewPanel('faustian.remotePair', t('remotePairTitle'), vscode.ViewColumn.Active, { enableScripts: true });
    pairPanel.onDidDispose(() => { pairPanel = null; clearTimeout(pairTimer); });
    // The page's buttons: a code for one way only, or for every way that is up.
    pairPanel.webview.onDidReceiveMessage((m) => { if (m && m.type === 'method' && conn) { send({ t: 'pairStart', method: String(m.method || '') }); } });
  }
  const svg = qr.svg(link, { dark: '#0b0b0d', light: '#ffffff' });
  const nonce = Math.random().toString(36).slice(2);
  const esc = (s) => String(s).replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c]));
  const list = status.methods || [];
  const up = (name) => list.some((x) => x.name === name && x.state === 'ready');
  const methods = list.map((x) => `<li>${esc(t(`remoteMethod.${x.name}`))}: ${esc(t(`remoteState.${x.state}`))}${x.urls && x.urls.length ? ` · <code>${esc(x.urls[0])}</code>` : ''}${x.error ? ` · ${esc(methodError(x.error))}` : ''}</li>`).join('');
  // One button per way, and one for all of them: the QR code then leads only to the way chosen.
  const button = (name, label, on) => `<button data-method="${esc(name)}" class="${pairShown.method === name ? 'on' : ''}"${on ? '' : ' disabled'}>${esc(label)}</button>`;
  const choose = list.length > 1 ? `<div class="ways"><span>${esc(t('remotePairWay'))}</span>${button('', t('remotePairAny'), true)}${list.map((x) => button(x.name, t(`remoteMethod.${x.name}`), x.state === 'ready')).join('')}</div>` : '';
  // No way that is up for this code: no QR code, a word instead.
  const none = list.length > 0 && (pairShown.method ? !up(pairShown.method) : !list.some((x) => x.state === 'ready'));
  pairPanel.webview.html = `<!DOCTYPE html><html><head><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src data:; style-src 'unsafe-inline'; script-src 'nonce-${nonce}';">
<style>body{font-family:var(--vscode-font-family);color:var(--vscode-foreground);display:flex;flex-direction:column;align-items:center;padding:28px;gap:14px;text-align:center}
.qr{background:#fff;padding:16px;border-radius:14px;width:300px;height:300px}.qr svg{width:100%;height:100%}
.wait{width:300px;height:300px;display:flex;align-items:center;justify-content:center;border:1px dashed var(--vscode-descriptionForeground);border-radius:14px;padding:16px;box-sizing:border-box;color:var(--vscode-descriptionForeground);line-height:1.5}
.ways{display:flex;flex-wrap:wrap;gap:6px;align-items:center;justify-content:center;font-size:12px;color:var(--vscode-descriptionForeground)}
.ways button{font:inherit;padding:4px 12px;border-radius:14px;border:1px solid var(--vscode-button-border,var(--vscode-descriptionForeground));background:transparent;color:var(--vscode-foreground);cursor:pointer}
.ways button.on{background:var(--vscode-button-background);color:var(--vscode-button-foreground);border-color:transparent}.ways button:disabled{opacity:.45;cursor:default}
p{max-width:520px;line-height:1.5;margin:0;color:var(--vscode-descriptionForeground)}h2{margin:0}ul{list-style:none;padding:0;margin:0;font-size:12px;color:var(--vscode-descriptionForeground)}code{font-size:11px}</style></head>
<body><h2>${esc(t('remotePairTitle'))}</h2>${choose}${none ? `<div class="wait">${esc(t('remotePairNoWay'))}</div>` : `<div class="qr">${svg}</div>`}<p>${esc(t('remotePairHow'))}</p><p id="left"></p><ul>${methods}</ul>
<script nonce="${nonce}">const vscode=acquireVsCodeApi();for(const b of document.querySelectorAll('button[data-method]')){b.onclick=()=>vscode.postMessage({type:'method',method:b.dataset.method});}
const end=${Number(expires)};const el=document.getElementById('left');const tick=()=>{const s=Math.max(0,Math.round((end-Date.now())/1000));el.textContent=${JSON.stringify(t('remotePairLeft'))}.replace('{0}',s);};tick();setInterval(tick,1000);</script></body></html>`;
  pairPanel.reveal();
  // A code lasts two minutes; a new one is shown before it runs out.
  clearTimeout(pairTimer);
  pairTimer = setTimeout(() => { if (pairPanel && conn) { send({ t: 'pairStart', method: pairShown.method }); } }, Math.max(10000, expires - Date.now() - 15000));
}

function closePairing() { clearTimeout(pairTimer); if (pairPanel) { pairPanel.dispose(); } }
/** The shell's dialog closed: no new codes for it. */
function stopPairing() { pairHook = null; clearTimeout(pairTimer); if (!pairPanel) { pairShown.method = ''; } }

/**
 * The paired phones; two askers at once (the sidebar and Phone Devices) share one question. Each
 * question has its own id and its own timer, so a question that timed out (or was answered) can
 * never take the place of a later one: the later one would wait for good, and every asker after
 * it would share that wait (the phone lists would stay as they were, a removed phone included).
 */
let devicesAsked = null;
let devicesSeq = 0;
function devices() {
  if (!conn) { return Promise.resolve([]); }
  if (devicesAsked) { return devicesAsked; }
  const key = `devices:${++devicesSeq}`;
  const asked = new Promise((resolve) => {
    const timer = setTimeout(() => done([]), 3000);
    function done(list) { clearTimeout(timer); waiting.delete(key); resolve(Array.isArray(list) ? list : []); }
    waiting.set(key, done);
    send({ t: 'devices', id: key });
  }).finally(() => { if (devicesAsked === asked) { devicesAsked = null; } });
  devicesAsked = asked;
  return asked;
}

/** Removes a paired phone after asking: it can no longer connect until it is paired again. */
async function removePhone(id, name) {
  const yes = t('remoteRevokeYes');
  if ((await vscode.window.showWarningMessage(t('remoteRevokeAsk', name), { modal: true }, yes)) !== yes) { return false; }
  send({ t: 'revoke', device: id });
  // A question sent before the revoke is answered with the phone still in it: askers from now on ask again.
  devicesAsked = null;
  setTimeout(statusChanged, 300);
  return true;
}

async function showDevices() {
  const list = await devices();
  // Paired computers are listed too (docs/plans/multi-machine.md); they are managed on the Computers page.
  const computers = host && host.machines ? host.machines.list() : [];
  if (!list.length && !computers.length) { vscode.window.showInformationMessage(t('remoteNoDevices')); return; }
  const pick = await vscode.window.showQuickPick([...list.map((d) => ({
    label: `${d.online ? '$(circle-filled) ' : ''}${d.name}`,
    description: [({ ios: t('remoteAppIos'), android: t('remoteAppAndroid') })[d.client && d.client.os] || '', t('remoteLastSeen', new Date(d.lastSeen).toLocaleString())].filter(Boolean).join(' · '),
    detail: t('remoteRevokeHint'),
    id: d.id,
  })), ...computers.map((m) => ({
    label: `$(vm) ${m.online ? '$(circle-filled) ' : ''}${m.name}`,
    description: m.online ? t('mcOnline') : t('mcLastSeen', new Date(m.lastSeen || m.created).toLocaleString()),
    detail: t('mcComputers'),
    computer: m.id,
  }))], { placeHolder: t('remoteDevicesTitle') });
  if (!pick) { return; }
  if (pick.computer) { vscode.commands.executeCommand('faustian.machines.show'); return; }
  await removePhone(pick.id, pick.label.replace(/^\$\([^)]*\) /, ''));
}

async function turnOn() {
  if (!(await connect(true))) { vscode.window.showErrorMessage(t('remoteHubFailed')); return false; }
  await sendConfig(true);
  return true;
}

function turnOff() { send({ t: 'off' }); }

/** The named tunnel's token from the editor's secret storage ('' when none), for the export to Faustian 3 (the user is asked first). */
async function namedToken() { return (await host.context.secrets.get(SECRET)) || ''; }

async function menu() {
  const on = !!(conn && status.on);
  const pick = await vscode.window.showQuickPick([
    { label: `$(device-mobile) ${t('remotePair')}`, run: pair },
    on ? { label: `$(debug-stop) ${t('remoteTurnOff')}`, run: turnOff } : { label: `$(play) ${t('remoteTurnOn')}`, run: turnOn },
    { label: `$(list-unordered) ${t('remoteDevices')}`, run: showDevices },
    // The status bar's item counts computers too: their screens are one step away.
    ...(host && host.machines ? [{ label: `$(vm) ${t('mcAccess')}`, run: () => vscode.commands.executeCommand('faustian.machines.access') }] : []),
    { label: `$(key) ${t('remoteNamedToken')}`, run: setNamedToken },
    { label: `$(gear) ${t('remoteSettings')}`, run: () => vscode.commands.executeCommand('workbench.action.openSettings', 'faustian.remote') },
  ], { placeHolder: on ? t('remoteOnTip', status.phones || 0) : t('remoteOffTip') });
  if (pick) { await pick.run(); }
}

/** The named tunnel's token, kept in the editor's secret storage; never shown again. */
async function setNamedToken() {
  const token = await vscode.window.showInputBox({ title: t('remoteNamedToken'), prompt: t('remoteNamedTokenPrompt'), password: true, ignoreFocusOut: true });
  if (token === undefined) { return; }
  if (token.trim()) { await host.context.secrets.store(SECRET, token.trim()); } else { await host.context.secrets.delete(SECRET); }
  if (conn) { await sendConfig(false); }
  vscode.window.showInformationMessage(t(token.trim() ? 'remoteNamedTokenSaved' : 'remoteNamedTokenCleared'));
}

/** Settings changed while the hub runs: it gets them at once. */
function settingsChanged(e) {
  if (conn && e.affectsConfiguration('faustian.remote')) { sendConfig(false); }
}

/** Sends a message to the hub when this window is joined to it; false when it is not. */
function toHub(msg) { if (!conn || conn.destroyed) { return false; } send(msg); return true; }

/** Asks the hub something of its own (the MCP clients) and waits for the answer. */
function hubRequest(msg, timeout = 5000) {
  return new Promise((resolve) => {
    const id = Math.random().toString(36).slice(2);
    const timer = setTimeout(() => { waiting.delete(id); resolve({ ok: false, error: t('mcpNoHub') }); }, timeout);
    waiting.set(id, (m) => { clearTimeout(timer); resolve(m); });
    if (!toHub({ ...msg, id })) { clearTimeout(timer); waiting.delete(id); resolve({ ok: false, error: t('mcpNoHub') }); }
  });
}

/**
 * Runs a work-item operation in the hub's projects service. `as`: the session id of the chat whose
 * reply asked for it (the text protocol), so the hub checks it as that agent.
 * @returns {Promise<{ok: boolean, data?: any, error?: string, current?: object}>}
 */
async function call(op, args, as) {
  if (!(await connect(true))) { return { ok: false, error: t('remoteHubFailed') }; }
  return new Promise((resolve) => {
    const id = nextCall++;
    const timer = setTimeout(() => { calls.delete(id); resolve({ ok: false, error: 'the hub did not answer' }); }, 120000);
    calls.set(id, (m) => { clearTimeout(timer); resolve(m); });
    send({ t: 'op', id, op, args: args || {}, ...(as ? { as } : {}) });
  });
}

/** Work items take what the hub sends about projects, and answer its requests to open chats. */
function useProjects(handler) { projects = handler; if (conn) { handler.connected(); } }

/**
 * Calls the hub's device service (devices/service.js). `confirmed` says the user has already
 * agreed to an erase or delete in this window.
 */
async function devCall(op, args = {}, { confirmed = false, timeout = 15 * 60 * 1000 } = {}) {
  if (!conn && !(await connect(true))) { throw new Error(t('remoteHubFailed')); }
  return new Promise((resolve, reject) => {
    const id = devNext++;
    const timer = setTimeout(() => { devCalls.delete(id); reject(new Error(`${op}: no answer in time`)); }, timeout);
    devCalls.set(id, { resolve, reject, timer });
    send({ t: 'dev', id, op, args, confirmed });
  });
}

/** Jobs take what the hub sends about them (jobs/window.js); `ready` joins the hub, starting it if needed. */
let jobsUi = null;
function useJobs(handler) { jobsUi = handler; if (conn) { handler.connected(); } }
const hubReady = () => connect(true);

/** Sends a device message (watch, ack, list, config) when the hub is there. */
function devSend(msg) { send(msg); }
const devConnected = () => !!(conn && !conn.destroyed);

/** The paired phones, from the hub (name, last seen, online); called again when the status changes. */
const phones = () => devices();
const onStatus = (fn) => { statusListeners.add(fn); return { dispose: () => statusListeners.delete(fn) }; };

/** True while a phone, another computer, a Link client or another window's tab follows the chat live. */
function followed(chatId) { return following.has(chatId); }

/** The hub's status as last told: phone access on, its ways in (methods), phones connected. */
const statusNow = () => status;

/**
 * For tests only, and only when FAUSTIAN_TEST_HOOKS=1 is in the environment when this file loads (the
 * test files set it; the editor never does): the stand-down alone. The first line of defence (leaving
 * the hub) closes the connection at once, so the second (send() refusing quit/off) is only reachable
 * this way. Without the variable the export is not there at all.
 */
const testHooks = process.env.FAUSTIAN_TEST_HOOKS === '1' ? { standDownForTest: (found) => standDown(found) } : {};

module.exports = { ...testHooks, namedToken, followed, phones, onStatus, removePhone, useJobs, hubReady, call, useProjects, devCall, devSend, devEvents, devConnected, init, chatUpdated, chatsChanged, pair, pairWith, menu, showDevices, turnOn, turnOff, setNamedToken, settingsChanged, toHub, hubRequest, onPairing, stopPairing, statusNow };
