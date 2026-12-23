// The window's side of Faustian across computers (docs/plans/multi-machine.md; the hub's side is
// remote/peers.js). It keeps the list of linked computers as the hub tells it, asks the user to
// confirm a pairing with the six digits both screens show, and answers what the hub asks this
// window for another computer: the accounts with their usage (never a folder or a key), a chat's
// folder listing, and marking a chat started from another computer (for the token log). The
// screens (machinesui.js) and the CLI build on it; it needs nothing of the editor but its dialogs.
const fs = require('fs');
const path = require('path');
const vscode = require('vscode');
const files = require('./files');

/**
 * @param {{t: Function, log: Function, toHub: Function, accounts: Function, toolName: Function,
 *   statusOf?: Function, sessionOf: Function, settings?: Function}} host
 */
function create(host) {
  const t = (...a) => host.t(...a);
  let list = [];
  let access = { on: false, expiresAt: 0, pairing: false };
  let name = '';
  const listeners = new Set();
  const replies = new Map();
  /** Per remote chat key: the tab's handler of updates, offline, gone and outbox events. */
  const tabs = new Map();
  let next = 1;
  /** `pair(ask, answer)`: the shell's pairing dialog, while it is open; true when it shows the ask. */
  const hooks = { pair: null, paired: null, pairDone: null };

  const emit = () => { for (const fn of listeners) { try { fn(); } catch { /* a listener's own problem */ } } };

  /** Asks the hub's computers part something; resolves with `{ok, data, error, code}`. */
  function request(op, extra = {}, timeout = 60000) {
    return new Promise((resolve) => {
      const id = `m${next++}`;
      const timer = setTimeout(() => { replies.delete(id); resolve({ ok: false, error: t('mcNoHub') }); }, timeout);
      replies.set(id, (m) => { clearTimeout(timer); resolve(m); });
      if (!host.toHub({ t: 'machine', id, op, ...extra })) { clearTimeout(timer); replies.delete(id); resolve({ ok: false, error: t('mcNoHub') }); }
    });
  }

  /** The window joined a hub (again): it gets the settings, and the list is read. */
  async function joined() {
    if (host.settings) { await request('settings', { settings: host.settings() }, 5000); }
    await reload();
  }

  /** Reads the list again (Refresh in the Computers sidebar). */
  async function reload() {
    const r = await request('list', {}, 5000);
    if (r.ok) { list = r.data.list; access = r.data.access; name = r.data.name; emit(); }
    return r;
  }

  /** What the hub sends about computers. True when it was one of ours. */
  function onHub(m) {
    if (m.t === 'machineReply') { const done = replies.get(m.id); if (done) { replies.delete(m.id); done(m); } return true; }
    if (m.t !== 'machineEvent') { return false; }
    switch (m.event) {
      case 'machines': list = m.list || []; access = m.access || access; emit(); break;
      case 'pairAsk': askPair(m); break;
      case 'pairDone': if (hooks.pairDone) { try { hooks.pairDone(String(m.id || '')); } catch { /* the hook's own problem */ } } break;
      case 'paired': if (hooks.paired) { try { hooks.paired(String(m.name || ''), String(m.id || '')); } catch { /* the hook's own problem */ } } vscode.window.showInformationMessage(t('mcPaired', m.name)); break;
      case 'removed': removed(m); break;
      case 'update': case 'offline': case 'gone': case 'outboxSent': case 'outboxFailed': case 'outboxExpired': {
        const tab = tabs.get(m.key);
        if (tab) { tab(m); } else if (m.event === 'outboxExpired') { vscode.window.showWarningMessage(t('mcOutboxExpired', m.text || '')); }
        break;
      }
      default:
    }
    return true;
  }

  /** Both screens show the same six digits; pairing goes on only when both users say yes. */
  async function askPair(m) {
    // The shell's pairing dialog (shell/panels/pair.js) asks it when it is open.
    if (hooks.pair && hooks.pair({ name: String(m.name || ''), compare: String(m.compare || ''), side: m.side === 'target' ? 'target' : 'caller' }, (ok) => request('pairAnswer', { ask: m.id, ok: !!ok }, 5000))) { return; }
    const yes = t('mcPairYes');
    const question = m.side === 'target' ? t('mcPairAskTarget', m.name) : t('mcPairAskCaller', m.name);
    const detail = m.side === 'target' ? t('mcPairAskTargetDetail', m.compare) : t('mcPairAskCallerDetail', m.compare);
    const pick = await vscode.window.showWarningMessage(question, { modal: true, detail }, yes);
    await request('pairAnswer', { ask: m.id, ok: pick === yes }, 5000);
  }

  async function removed(m) {
    if (m.why === 'by-them') { vscode.window.showWarningMessage(t('mcRemovedByThem', m.name)); }
    const started = Array.isArray(m.started) ? m.started : [];
    if (!started.length) { return; }
    const stop = t('mcStopStartedYes');
    const pick = await vscode.window.showWarningMessage(t('mcStopStarted', started.length, m.name), { modal: true, detail: t('mcStopStartedDetail', m.name) }, stop);
    if (pick === stop) { await request('stopStarted', { chats: started }); }
  }

  // ------------------------------------------------------------ what the hub asks this window

  /** The accounts another computer may see: id, tool, label, colour, signed in, usage left. */
  function accountsForMachine() {
    return host.accounts().map((a) => {
      const st = host.statusOf ? host.statusOf(a.id) : null;
      return {
        id: a.id, tool: a.tool, toolName: host.toolName(a.tool), label: a.label, color: a.color || '',
        signedIn: st ? st.auth === 'ok' : true, plan: st && st.plan ? st.plan : '',
        usage: st && Array.isArray(st.windows) ? st.windows.map((w) => ({ name: w.name, percent: w.percent, resetsAt: w.resetsAt || 0 })) : [],
      };
    });
  }

  /** A folder of a chat for another computer: inside the chat's own folder only, secrets left out. */
  function fileList(m) {
    const session = host.sessionOf(m.chat);
    if (!session) { return { ok: false, error: t('remoteNoChat') }; }
    const roots = files.rootsOf([session.cwd]);
    let real = null;
    try { real = fs.realpathSync.native(path.resolve(session.cwd, String(m.path || '.'))); } catch { return { ok: false, error: 'missing', code: 'missing' }; }
    const inside = (dir) => roots.some((r) => real === r || real.startsWith(r + path.sep));
    if (!inside() || files.denied(real)) { return { ok: false, error: 'outside', code: 'outside' }; }
    let entries = [];
    try { entries = fs.readdirSync(real, { withFileTypes: true }); } catch { return { ok: false, error: 'unreadable' }; }
    const deny = host.accounts().map((a) => a.directory).filter(Boolean);
    const out = entries
      .filter((e) => !e.name.startsWith('.git') && (e.isDirectory() || e.isFile()))
      .map((e) => ({ name: e.name, path: path.join(real, e.name), dir: e.isDirectory() }))
      .filter((e) => !files.denied(e.path, deny))
      .sort((a, b) => (a.dir === b.dir ? a.name.localeCompare(b.name) : a.dir ? -1 : 1))
      .slice(0, 500);
    return { ok: true, data: { path: real, root: roots[0] || '', entries: out } };
  }

  /** Requests from the hub that are about other computers; null for the others. */
  function answer(m) {
    switch (m.kind) {
      case 'machineAccounts': return { ok: true, data: accountsForMachine() };
      case 'fileList': return fileList(m);
      case 'machineMark': {
        // A chat started here from another computer: its turns are counted with that computer's name.
        const session = host.sessionOf(m.chat);
        if (session && m.by) { session.remoteBy = { machine: String(m.by.machine || ''), name: String(m.by.name || '') }; }
        return { ok: true };
      }
      default: return null;
    }
  }

  return {
    request, joined, reload, onHub, answer, hooks,
    list: () => list, access: () => access, name: () => name,
    onChange: (fn) => { listeners.add(fn); return { dispose: () => listeners.delete(fn) }; },
    /** A remote chat tab's handler of the hub's events for it. */
    tab: (key, fn) => { if (fn) { tabs.set(key, fn); } else { tabs.delete(key); } },
    byId: (id) => list.find((x) => x.id === id) || null,
  };
}

module.exports = { create };
