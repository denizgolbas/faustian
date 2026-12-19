// The hub's side of work items: the projects service (workitems/service.js) runs in the hub, the one
// writer of item files. Windows call it with `{ t: 'op' }` messages and get every change back as
// `{ t: 'project' }`; Link clients call it through the operation table. What only a window can do
// (open a chat, send a message to one) is asked of a window.
const path = require('path');
const os = require('os');
const fs = require('fs');
const { ProjectsService } = require('../workitems/service');

/** The operations answered here; the others are the hub's own. */
const OPS = new Set(['project.list', 'project.overview', 'project.snapshot', 'project.create', 'project.commit', 'item.get', 'items.create', 'items.update',
  'item.claim', 'item.setStatus', 'item.flags', 'item.attach', 'item.requestReview', 'item.ask', 'item.answer', 'review.submit', 'item.start', 'item.bind',
  'item.continue', 'item.edit', 'item.move', 'item.delete', 'item.accept', 'item.reopen', 'item.drop', 'plan.start', 'plan.accept', 'plan.discard', 'review.start']);
const OPENS_CHAT = new Set(['item.start', 'plan.start', 'review.start']);

let hub = null; // { windows(), toWindow, toWindows, ask, allChats, log }
let settings = {};
/** sessionId -> the chat's state, from the windows' chat lists. */
let live = new Map();

function log(what, data) {
  try { fs.appendFileSync(path.join(os.homedir(), '.faustian', 'remote', 'hub.log'), `${new Date().toISOString()} ${what}${data ? ' ' + JSON.stringify(data) : ''}\n`, { mode: 0o600 }); } catch { /* ignore */ }
}

const service = new ProjectsService({
  onChange: (snapshot) => { if (hub) { hub.toWindows({ t: 'project', project: snapshot }); } },
  liveState: (sessionId) => live.get(sessionId) || null,
  settings: () => settings,
  log,
});

function init(h) { hub = h; }

const handles = (name) => OPS.has(name);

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
  if (who.kind === 'chat') {
    const chat = hub.allChats().find((x) => x.key === who.key);
    caller = chat && chat.sessionId ? { kind: 'agent', sessionId: chat.sessionId } : caller;
  } else if (who.grants.has('projects')) {
    caller = { kind: 'user', by: `client ${client.name}` };
  }
  const result = await service.run(caller, name, args);
  if (!result.ok || !result.data) { return result; }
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

module.exports = { init, handles, chatsChanged, fromWindow, fromClient, service };
