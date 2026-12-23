// The hub's side of work items: the projects service (workitems/service.js) runs in the hub, the one
// writer of item files. Windows call it with `{ t: 'op' }` messages and get every change back as
// `{ t: 'project' }`; Link clients call it through the operation table. What only a window can do
// (open a chat, send a message to one) is asked of a window.
const path = require('path');
const os = require('os');
const fs = require('fs');
const { ProjectsService } = require('../workitems/service');

/** The operations answered here; the others are the hub's own. */
const OPS = new Set(['project.list', 'project.overview', 'project.snapshot', 'project.create', 'project.delete', 'project.commit', 'item.get', 'items.create', 'items.update',
  'item.claim', 'item.setStatus', 'item.flags', 'item.attach', 'item.requestReview', 'item.ask', 'item.answer', 'review.submit', 'item.start', 'item.bind',
  'item.continue', 'item.edit', 'item.move', 'item.delete', 'item.accept', 'item.reopen', 'item.drop', 'plan.start', 'plan.accept', 'plan.discard', 'plan.versions', 'plan.saveVersion', 'plan.dropVersion', 'review.start']);
const OPENS_CHAT = new Set(['item.start', 'plan.start', 'review.start']);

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
  onChange: (snapshot) => { if (hub) { hub.toWindows({ t: 'project', project: snapshot }); } },
  onRemove: (id) => { if (hub) { hub.toWindows({ t: 'projectGone', id }); } },
  liveState: (sessionId) => live.get(sessionId) || null,
  settings: () => settings,
  log,
});

function init(h) { hub = h; }

// project.delete is a window's only (the user's Delete on the notice of an agent's project): it is
// not in the Link table, so no Link client reaches it.
const handles = (name) => OPS.has(name) && name !== 'project.delete';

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

module.exports = { init, handles, mayCreate, chatsChanged, fromWindow, fromClient, service };
