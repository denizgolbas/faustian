// The hub's side of work items: the projects service (workitems/service.js) runs in the hub, the one
// writer of item files. Windows call it with `{ t: 'op' }` messages and get every change back as
// `{ t: 'project' }`; Link clients call it through the operation table. What only a window can do
// (open a chat, send a message to one) is asked of a window.
const path = require('path');
const os = require('os');
const fs = require('fs');
const { ProjectsService } = require('../workitems/service');
const gitm = require('../workitems/git');

/** The operations answered here; the others are the hub's own. */
const OPS = new Set(['project.list', 'project.overview', 'project.snapshot', 'project.create', 'project.delete', 'project.forget', 'project.commit', 'item.get', 'items.create', 'items.update',
  'item.claim', 'item.setStatus', 'item.flags', 'item.attach', 'item.requestReview', 'item.ask', 'item.answer', 'review.submit', 'item.start', 'item.bind',
  'item.continue', 'item.edit', 'item.move', 'item.delete', 'item.accept', 'item.reopen', 'item.drop', 'plan.start', 'plan.accept', 'plan.discard', 'plan.versions', 'plan.saveVersion', 'plan.dropVersion', 'review.start', 'item.chatClosed']);
const OPENS_CHAT = new Set(['item.start', 'plan.start', 'review.start']);
/**
 * What a phone may do with projects (docs/plans/mobile-app.md M2b): each operation and its level.
 * `see` reads; `manage` changes what is there (accept, reopen, answer, a plan, how children start);
 * `start` starts an agent. A phone acts as the user. Creating projects, deleting items, editing
 * texts and staff stay on the desktop. `item.mode` and `item.diff` are the phone's own: Sırayla /
 * Birlikte as one operation (the desktop rewrites the waits one by one), and an item's diff, which
 * the desktop reads with git itself. `project.forget` takes a project off the list and deletes no
 * file, so a phone may do it; deleting a project's files stays on the desktop.
 */
const PHONE_OPS = {
  'project.list': 'see', 'project.snapshot': 'see', 'item.get': 'see', 'plan.versions': 'see', 'item.diff': 'see',
  'item.accept': 'manage', 'item.reopen': 'manage', 'project.forget': 'manage', 'item.answer': 'manage', 'plan.accept': 'manage', 'plan.discard': 'manage', 'item.mode': 'manage',
  'item.start': 'start',
};
/** The arguments each phone operation may carry; anything else is dropped before the service sees it. */
const PHONE_ARGS = {
  'project.list': [], 'project.snapshot': ['project'], 'project.forget': ['project'], 'item.get': ['project', 'item'], 'plan.versions': ['project', 'item'], 'item.diff': ['project', 'item'],
  'item.accept': ['project', 'item', 'comment'], 'item.reopen': ['project', 'item', 'comment'], 'item.answer': ['project', 'item', 'answer'],
  'plan.accept': ['project', 'item'], 'plan.discard': ['project', 'item'], 'item.mode': ['project', 'item', 'mode'], 'item.start': ['project', 'item', 'account'],
};

let hub = null; // { windows(), toWindow, toWindows, ask, allChats, log }
let settings = {};
/** sessionId -> the chat's state, from the windows' chat lists. */
let live = new Map();

function log(what, data) {
  try { fs.appendFileSync(path.join(os.homedir(), '.faustian', 'remote', 'hub.log'), `${new Date().toISOString()} ${what}${data ? ' ' + JSON.stringify(data) : ''}\n`, { mode: 0o600 }); } catch { /* ignore */ }
}

/** How long the user has to answer "Allow?" in the window (see mcp-server/window.js). */
const MORE_ASK = 125 * 1000;

/** An agent wants more work items than usual: the user is asked in the window of its chat. */
async function askMore(caller, what, count) {
  const chat = hub && caller && caller.sessionId ? hub.allChats().find((x) => x.sessionId === caller.sessionId) : null;
  const win = chat ? hub.windows().get(chat.window) : null;
  if (!win) { return false; }
  const answer = await hub.ask(win, { kind: 'moreItems', chat: chat.id, what, count }, MORE_ASK).catch(() => null);
  return !!(answer && answer.ok && answer.data && answer.data.allowed);
}

const service = new ProjectsService({
  askMore,
  // Phones are told only which project changed; one that shows it asks for it again.
  onChange: (snapshot) => { if (hub) { hub.toWindows({ t: 'project', project: snapshot }); if (hub.toPhones) { hub.toPhones({ t: 'projectChanged', id: snapshot.id }); } } },
  onRemove: (id) => { if (hub) { hub.toWindows({ t: 'projectGone', id }); if (hub.toPhones) { hub.toPhones({ t: 'projectChanged', id, gone: true }); } } },
  liveState: (sessionId) => live.get(sessionId) || null,
  settings: () => settings,
  log,
});

function init(h) { hub = h; }

// project.delete is a window's only (the user's Delete on the notice of an agent's project, or
// Projeyi kaldır with its files), and so is item.chatClosed (a window closed a finished item's chat);
// project.forget is a window's and a phone's. They are not in the Link table, so no Link client
// reaches them.
const WINDOW_ONLY = new Set(['project.delete', 'project.forget', 'item.chatClosed']);
const handles = (name) => OPS.has(name) && !WINDOW_ONLY.has(name);

/** Whether agents may create projects now (faustian.projects.agentsMayCreate), for whoami and the tool list. */
const mayCreate = () => !!settings.agentsMayCreate;

/** The folders open in Faustian, as list_projects gives them: every window's known projects and open chats' folders. */
async function knownFolders() {
  const wins = [...hub.windows().values()].filter((w) => !w.runner);
  const answers = await Promise.all(wins.map((w) => hub.ask(w, { kind: 'projects' }, 5000).catch(() => null)));
  const folders = answers.flatMap((a) => (a && a.ok && Array.isArray(a.data) ? a.data.map((p) => p && p.path) : []));
  return [...new Set([...folders, ...hub.allChats().map((c) => c.cwd)].filter((f) => typeof f === 'string' && f))];
}

/** The windows' chats changed: which bound chats wait for the user now. */
function chatsChanged() {
  if (!hub) { return; }
  const next = new Map();
  for (const win of hub.windows().values()) { for (const chat of win.chats) { if (chat.sessionId) { next.set(chat.sessionId, chat.state); } } }
  live = next;
  service.chatsChanged();
}

/**
 * An operation from a window: the user, or (with `as`, a chat's session id) an agent whose reply the
 * window read with the text protocol. Windows are trusted to say which chat wrote what.
 */
async function fromWindow(win, m) {
  if (m.op === 'settings') { settings = m.args && typeof m.args === 'object' ? m.args : {}; return { ok: true }; }
  if (!OPS.has(m.op)) { return { ok: false, error: `unknown operation: ${m.op}` }; }
  const caller = m.as ? { kind: 'agent', sessionId: String(m.as) } : { kind: 'user', by: 'user' };
  return service.run(caller, m.op, m.args && typeof m.args === 'object' ? m.args : {});
}

/**
 * An operation from a Link client, as the hub's roles see it (`who`, see remote/agents.js). An agent
 * (a chat token, or a command run in a chat) acts as that chat, so the rules of workitems/model.js
 * apply to its bound item; the user's terminal (the `projects` grant) acts as the user; any other
 * caller as an agent with no item, which may only read.
 */
async function fromClient(client, name, args, who) {
  let caller = { kind: 'agent', by: `client ${client.name}` };
  let chat = null;
  if (who.kind === 'chat') {
    chat = hub.allChats().find((x) => x.key === who.key) || null;
    caller = chat && chat.sessionId ? { kind: 'agent', sessionId: chat.sessionId } : caller;
    // An agent's project: the service checks the folder against the chat's own and the known ones.
    if (name === 'project.create') { caller = { ...caller, chat: { key: who.key, nickname: chat ? chat.nickname : '', cwd: chat ? chat.cwd : '', known: await knownFolders() } }; }
  } else if (who.grants.has('projects')) {
    caller = { kind: 'user', by: `client ${client.name}` };
  }
  const result = await service.run(caller, name, args);
  if (!result.ok || !result.data) { return result; }
  const data = result.data;
  if (name === 'project.create' && caller.chat) {
    // The user hears of it in the agent's window (or the first one), with Open and Delete.
    const win = who.win && !who.win.runner && hub.windows().has(who.win.id) ? who.win : firstWindow();
    if (win) { hub.toWindow(win, { t: 'projectByAgent', by: caller.chat.nickname || caller.chat.key, project: { id: data.id, title: data.title, folder: data.folder, personal: data.personal, dir: data.dir } }); }
    log('project created by agent', { chat: caller.chat.key, project: data.id });
  }
  return finish(name, result);
}

/** What an operation's answer asks of a window: a message to the item's chat, or a chat to open. */
async function finish(name, result) {
  const data = result.data;
  if (data.deliver) {
    const win = firstWindow();
    if (win) { hub.ask(win, { kind: 'itemDeliver', deliver: data.deliver }).catch(() => {}); }
    delete data.deliver;
  }
  if (OPENS_CHAT.has(name)) {
    // The chat opens in a window: the first one, as a phone's start does.
    const win = firstWindow();
    if (!win) { return { ok: false, error: 'no Faustian window is open to show the chat' }; }
    const opened = await hub.ask(win, { kind: 'itemChat', start: data });
    if (!opened.ok) { return opened; }
    return { ok: true, data: { project: data.project, item: data.item, branch: data.branch, chat: `${win.id}:${opened.data.chat}` } };
  }
  return result;
}

function firstWindow() { return hub ? [...hub.windows().values()].find((w) => !w.runner) || null : null; }

/**
 * An operation from a paired phone (`{ t: 'op', name, args }`, remote/hub.js): only those in
 * PHONE_OPS, with only their own arguments. The phone acts as the user.
 */
async function fromPhone(device, name, args) {
  if (!Object.prototype.hasOwnProperty.call(PHONE_OPS, name)) { return { ok: false, error: 'not allowed from a phone' }; }
  const given = args && typeof args === 'object' ? args : {};
  const clean = {};
  for (const k of PHONE_ARGS[name]) { if (given[k] !== undefined) { clean[k] = given[k]; } }
  const caller = { kind: 'user', by: `phone ${String((device && device.name) || '').slice(0, 60)}`.trim() };
  if (name === 'project.list') { return service.run(caller, name, { full: true }); }
  if (name === 'item.mode') { return setMode(caller, clean); }
  if (name === 'item.diff') { return itemDiff(caller, clean); }
  const result = await service.run(caller, name, clean);
  if (!result.ok || !result.data) { return result; }
  return finish(name, result);
}

/** The project and item an operation names, from the service's own copy, or an error answer. */
async function itemRef(caller, args) {
  const r = await service.run(caller, 'item.get', { project: args.project, item: args.item });
  if (!r.ok) { return { error: r }; }
  const p = [...service.projects.values()].find((x) => x.items.has(r.data.id));
  return p ? { p, it: r.data } : { error: { ok: false, error: 'no such item' } };
}

/**
 * Sırayla: each child of the item waits for the one before it; Birlikte: no child waits for a
 * sibling. Waits on items outside the siblings are kept (shell/areas/projeler.js chain does the same).
 */
async function setMode(caller, args) {
  if (!['seq', 'par'].includes(args.mode)) { return { ok: false, error: 'mode must be seq or par' }; }
  const got = await itemRef(caller, args);
  if (got.error) { return got.error; }
  const { p, it } = got;
  const kids = [...p.items.values()].filter((x) => !x.error && x.parent === it.id && !x.draft && x.status !== 'dropped')
    .sort((a, b) => (a.order < b.order ? -1 : a.order > b.order ? 1 : a.id < b.id ? -1 : 1));
  const ids = new Set(kids.map((k) => k.id));
  let changed = 0;
  for (let n = 0; n < kids.length; n++) {
    const own = (kids[n].blockedBy || []).filter((id) => !ids.has(id));
    const next = args.mode === 'seq' && n > 0 ? [...own, kids[n - 1].id] : own;
    if (next.join() === (kids[n].blockedBy || []).join()) { continue; }
    const r = await service.run(caller, 'item.edit', { project: p.id, item: kids[n].id, blockedBy: next });
    if (!r.ok) { return r; }
    changed++;
  }
  log('phone set how children start', { project: p.id, item: it.id, mode: args.mode, changed });
  return { ok: true, data: { mode: args.mode, changed } };
}

/** An item's branch against its base, as files of numbered lines (git.js parseDiff). */
async function itemDiff(caller, args) {
  const got = await itemRef(caller, args);
  if (got.error) { return got.error; }
  const { p, it } = got;
  const rt = p.runtime.items[it.id] || {};
  const base = rt.base || p.config.baseBranch || 'main';
  if (!it.branch) { return { ok: true, data: { base, branch: '', files: [], why: 'noBranch' } }; }
  if (!p.folder || !fs.existsSync(p.folder)) { return { ok: true, data: { base, branch: it.branch, files: [], why: 'noFolder' } }; }
  const files = gitm.parseDiff(await gitm.branchDiff(p.folder, base, it.branch));
  return { ok: true, data: { base, branch: it.branch, files } };
}

/**
 * The work-item project a chat is bound to (by its agent's session id), with the folders its work
 * happens in: the project's folder and the item's worktree. null for a chat bound to no item, and
 * for one whose item's chat has ended. For "same work" (remote/agents.js).
 */
function workOf(sessionId) {
  if (!sessionId) { return null; }
  for (const p of service.projects.values()) {
    for (const r of Object.values(p.runtime.items || {})) {
      const chat = (r.chats || []).find((c) => c.sessionId === sessionId && !c.ended);
      if (chat) { return { project: p.id, folders: [p.folder, r.worktree].filter((f) => typeof f === 'string' && f) }; }
    }
  }
  return null;
}

module.exports = { init, handles, mayCreate, chatsChanged, fromWindow, fromClient, fromPhone, workOf, PHONE_OPS, service };
