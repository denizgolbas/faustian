// The hub's side of the Faustian MCP server (see docs/plans/faustian-mcp.md): who a Link client is
// (an agent inside Faustian, by its chat's token or by FAUSTIAN_CHAT; an outside MCP client, by
// its client token; or, without either, the user's own terminal), whom an agent may reach, messages between
// chats with the store of their replies and the graph of who waits for whom, and the outside
// clients' tokens and grants. The windows keep the rules only they can apply (the hop counter, the
// caps per chat, the question to the user); this module keeps the ones that span windows.
const crypto = require('crypto');
const platform = require('../platform');

/** What an outside client may do until the user changes it (see the plan's grant table). */
const DEFAULT_GRANTS = { read: true, message: true, autoChats: false, start: false, permissions: false, jobs: false, jobsAdmin: false };
const GRANTS = Object.keys(DEFAULT_GRANTS);
/**
 * What an agent inside Faustian may ask for; never `permissions` or `autoChats`. `items` is safe
 * here because a chat token is bound to its chat: the projects service checks each call against
 * the item that chat works on (workitems/model.js), and an agent with no item may only read.
 */
// `browser`: an agent's own web pages in its chat's preview (link/browser.js); an agent's only, as
// outside clients and the terminal have no chat to show them in.
const AGENT_GRANTS = ['read', 'message', 'start', 'items', 'jobs', 'browser'];
/**
 * The user's own terminal (the faustian command, no token and no chat): trusted as the editor is,
 * so it may do all an outside client may, and set chat options and automatic approval (`control`),
 * for which the CLI and the window ask for confirmations; act as the user on work items (`items`,
 * `projects`); use simulators and emulators (`devices`); and start, stop and restart containers
 * (`docker`; Docker's read rows need only `read`, its destroy tier is not offered over Link). Only
 * processes of the same user reach the socket at all. Outside clients and agents cannot be given
 * `projects`, `devices` or `docker`: they are not among their grants (the MCP tools for them are
 * later work). One exception: project.create's `agentGrant` lets an agent create a project of its
 * own with `items`, within the limits of workitems/service.js, while faustian.projects.agentsMayCreate is on.
 */
const TERMINAL_GRANTS = [...GRANTS, 'control', 'items', 'projects', 'devices', 'docker'];
// Jobs: agents may list and read them (`jobs`), and run them only while faustian.jobs.agentsMayRun
// is on; creating, changing and deleting (`jobsAdmin`) is never theirs (the job operations say
// `agents: false`). Outside clients get either only when the user ticks it.
/** Replies are kept this long after they come, for `reply.wait`. */
const KEEP_REPLY = 60 * 60 * 1000;
/** A message whose reply never comes (the user took it out of the queue) is forgotten after this. */
const KEEP_PENDING = 6 * 60 * 60 * 1000;
/** How long the user has to answer "X wants to message Y. Allow?". */
const REACH_ASK = 120 * 1000;
/** How much longer a start with a model, effort or mode may take: the agent opens and takes them first. */
const START_OPTIONS_WAIT = 90 * 1000;
/** The model, effort and mode of a start or of set_chat_option, as given. */
const startOptions = (args) => Object.fromEntries(['model', 'effort', 'mode'].filter((k) => typeof args[k] === 'string' && args[k].trim()).map((k) => [k, args[k].trim()]));
const NOT_CONNECTED = 'not connected: run Faustian: Connect An MCP Client in Faustian and set the token it gives';

const hashOf = (token) => crypto.createHash('sha256').update(String(token)).digest('hex');
const newId = (n = 8) => crypto.randomBytes(n).toString('hex');

/**
 * @param {{windows: Map, clients: Set, ask: Function, toWindow: Function, allChats: Function, findChat: Function, log: Function, readJson: Function, writeJson: Function}} hub
 */
function create(hub) {
  const { windows, clients, ask, toWindow, allChats, findChat, log } = hub;
  /** The work-item project a chat is bound to, by its session id (remote/projects.js workOf). */
  const workOf = hub.workOf || (() => null);
  /** Outside clients: `{id, name, hash, grants, created, lastSeen}`; the token itself is never kept. */
  let records = hub.readJson('clients.json', []);
  if (!Array.isArray(records)) { records = []; }
  const saveRecords = () => hub.writeJson('clients.json', records);
  /** Messages sent through Link, by id, until their reply has been kept long enough. */
  const messages = new Map();
  /** Who waits for whom: chat key → (chat key → number of waits). Only while a call waits. */
  const waits = new Map();
  /** Links made by the user's "Allow" across windows (`from>to`); a window keeps its own. */
  const crossLinks = new Set();

  // ------------------------------------------------------------ who calls

  /**
   * Who a Link client is, read again at every call: a chat closes and its token goes, a client is
   * removed and its token stops working at once.
   */
  function who(client) {
    const token = client.token;
    if (!token) {
      // A command an agent runs (FAUSTIAN_CHAT in its environment) gets no more than the agent; a
      // chat that is gone leaves it reading only. This guards against mistakes, not against an
      // agent clearing the variable: its own permission to run commands stays the boundary.
      if (client.chatMark) {
        for (const win of windows.values()) {
          const hit = (win.chats || []).find((c) => c.id === client.chatMark || `${win.id}:${c.id}` === client.chatMark);
          if (hit) { return asChat(win, hit.id); }
        }
        return { kind: 'local', id: `conn:${client.id}`, label: client.name, grants: new Set(['read']) };
      }
      // The MCP server without a token is an outside client not connected yet, never the user.
      if (/^faustian-mcp\b/.test(client.name)) { return { kind: 'unknown', id: `conn:${client.id}`, label: client.name, grants: new Set() }; }
      return { kind: 'terminal', id: 'terminal', label: 'terminal', grants: new Set(TERMINAL_GRANTS) };
    }
    for (const win of windows.values()) {
      const chat = win.tokens && win.tokens.get(token);
      if (chat) { return asChat(win, chat); }
    }
    const hash = hashOf(token);
    const record = records.find((r) => r.hash === hash);
    if (record) { return { kind: 'client', id: `client:${record.id}`, record, label: `${record.name} (MCP)`, grants: new Set(GRANTS.filter((g) => record.grants[g])) }; }
    return { kind: 'unknown', id: `conn:${client.id}`, label: client.name, grants: new Set() };
  }

  /** A chat as a caller: an agent's grants, or reading only when its window turned agents off. */
  function asChat(win, chat) {
    const key = `${win.id}:${chat}`;
    const off = win.mcp && win.mcp.agents === false;
    return { kind: 'chat', id: `chat:${key}`, key, win, chat, label: key, grants: new Set(off ? ['read'] : AGENT_GRANTS) };
  }

  /** A client said hello: noted for the log and the client list. */
  function joined(client) {
    const w = who(client);
    if (w.kind === 'client') { w.record.lastSeen = Date.now(); saveRecords(); log('mcp client connected', { client: w.record.id, name: w.record.name }); }
    if (w.kind === 'chat') { log('agent connected', { chat: w.key }); }
    if (w.kind === 'unknown') { log('refused', { why: 'unknown token', client: client.id }); }
  }

  /** The refusal the hub gives a call before looking at the operation, or ''. */
  function refusal(w, op) {
    if (w.kind === 'unknown') { return NOT_CONNECTED; }
    if (w.kind === 'chat' && op.agents === false) { return `${op.name}: agents cannot do this; only the user can (in the chat tab or on the phone)`; }
    // `agentGrant`: an agent inside Faustian reaches the operation with that grant instead (the
    // service then applies the agent's own rules); outside clients still need `grant`.
    const asAgent = w.kind === 'chat' && op.agentGrant && w.grants.has(op.agentGrant);
    if (!w.grants.has(op.grant) && !asAgent) { return `not allowed: ${op.name} needs the ${op.grant} grant`; }
    return '';
  }

  function refuse(w, op, why) {
    log('refused', { caller: w.kind === 'client' ? w.record.name : w.label, op, why: String(why).slice(0, 200) });
    return { ok: false, error: why };
  }

  // ------------------------------------------------------------ reach

  const entry = (key) => allChats().find((x) => x.key === key) || null;

  /** Whether a window lets agents on the same work reach each other freely (faustian.mcp.sameWorkFree). */
  const sameWorkOn = (win) => !(win && win.mcp && win.mcp.sameWorkFree === false);

  /** Whether `up` started `chat`, itself or through agents it started (in one window: a start opens there). */
  function startedBy(chat, up) {
    const all = allChats();
    const seen = new Set();
    let at = chat;
    while (at && at.startedBy && !seen.has(at.key)) {
      seen.add(at.key);
      if (at.window === up.window && at.startedBy === up.id) { return true; }
      const parent = at.startedBy;
      at = all.find((x) => x.window === at.window && x.id === parent) || null;
    }
    return false;
  }

  /**
   * Why two chats count as working on the same thing, or '': (a) the same folder, or one inside
   * the other; (b) bound to items of the same work-item project; (c) one started the other, also
   * through a chain; (d) linked, either way (Talks With, or the user's Always across windows).
   */
  function sameWork(fromKey, toKey) {
    const from = entry(fromKey);
    const to = entry(toKey);
    if (!from || !to || fromKey === toKey) { return ''; }
    if (crossLinks.has(`${fromKey}>${toKey}`) || crossLinks.has(`${toKey}>${fromKey}`)) { return 'linked'; }
    if (from.window === to.window && ((Array.isArray(from.links) && from.links.includes(to.id)) || (Array.isArray(to.links) && to.links.includes(from.id)))) { return 'linked'; }
    if (startedBy(from, to) || startedBy(to, from)) { return 'started'; }
    if (platform.sameWorkFolder(from.cwd, to.cwd)) { return 'folder'; }
    const a = workOf(from.sessionId);
    const b = a && workOf(to.sessionId);
    if (a && b && a.project === b.project) { return 'project'; }
    return '';
  }

  /** Whether the chat of `w` may reach `targetKey`: true, false, or 'ask' (the user is asked). */
  function canReach(w, targetKey) {
    if (w.kind !== 'chat') { return true; }
    if (targetKey === w.key) { return true; }
    const from = entry(w.key);
    const to = entry(targetKey);
    if (!from || !to) { return false; }
    if (crossLinks.has(`${w.key}>${targetKey}`)) { return true; }
    if (from.window === to.window && Array.isArray(from.links) && from.links.includes(to.id)) { return true; }
    const toWin = windows.get(to.window);
    // Agents on the same work are free: no question, whatever agentReach says.
    if (sameWorkOn(toWin) && sameWork(w.key, targetKey)) { return true; }
    const reach = (toWin && toWin.mcp && toWin.mcp.reach) || 'ask';
    return reach === 'all' ? true : reach === 'linked' ? false : 'ask';
  }

  /**
   * '' when the agent may read, message or stop the target; else why not. Asks the user in the
   * target's window when the rule is `ask`; "Allow" links the two chats, as the chat menu would.
   */
  async function reach(w, target, op) {
    if (w.kind !== 'chat') { return ''; }
    const targetKey = `${target.win.id}:${target.chat}`;
    const can = canReach(w, targetKey);
    if (can === true) { return ''; }
    const to = entry(targetKey);
    const toName = to ? to.nickname : targetKey;
    if (can === false) { return `${toName} is not linked to your chat, and Faustian is set to let agents reach linked chats only. Ask the user to link them (Talks With in the chat menu).`; }
    const from = entry(w.key);
    const answer = await ask(target.win, { kind: 'reach', chat: target.chat, op, from: { kind: 'chat', key: w.key, chat: w.chat, window: w.win.id, nickname: from ? from.nickname : w.key } }, REACH_ASK + 5000);
    if (!answer.ok) { return answer.error || `the user did not allow you to reach ${toName}`; }
    if (answer.data && answer.data.cross) { crossLinks.add(`${w.key}>${targetKey}`); }
    return '';
  }

  /** The list of chats as a caller sees it: its own chat, and whom it may message. */
  function decorate(w, list) {
    if (w.kind !== 'chat') { return list; }
    return list.map((x) => {
      const can = canReach(w, x.key);
      const same = x.key !== w.key && sameWorkOn(windows.get(x.window)) ? sameWork(w.key, x.key) : '';
      return { ...x, you: x.key === w.key, canMessage: x.key === w.key ? false : can, ...(same ? { sameWork: same } : {}) };
    });
  }

  // ------------------------------------------------------------ waiting

  function addWait(from, to, n) {
    const m = waits.get(from) || new Map();
    const count = (m.get(to) || 0) + n;
    if (count > 0) { m.set(to, count); } else { m.delete(to); }
    if (m.size) { waits.set(from, m); } else { waits.delete(from); }
  }

  /**
   * True when `from` waiting for `to` would close a circle: `to` already waits (maybe through
   * others) for `from`. A chat no longer running cannot be waiting, whatever was left behind.
   */
  function closesCircle(from, to) {
    const busy = new Set(allChats().filter((x) => x.state === 'running' || x.state === 'permission').map((x) => x.key));
    const seen = new Set();
    const stack = [to];
    while (stack.length) {
      const at = stack.pop();
      if (at === from) { return true; }
      if (seen.has(at) || !busy.has(at)) { continue; }
      seen.add(at);
      for (const next of (waits.get(at) || new Map()).keys()) { stack.push(next); }
    }
    return false;
  }

  /** What a caller gets for a message: the reply, or that it is not ready yet. */
  function outcome(msg) {
    if (!msg.done) { return { status: 'pending' }; }
    if (msg.state === 'closed') { return { status: 'closed', note: 'the chat was closed before it replied' }; }
    if (msg.state === 'failed') { return { status: 'failed', note: msg.reply || 'the message was not delivered' }; }
    return { status: 'replied', reply: msg.reply, state: msg.state, ...(msg.deliveredToChat ? { alsoDeliveredToChat: true } : {}) };
  }

  /** Waits at most `seconds` for a message's reply. */
  function waitFor(msg, w, client, seconds) {
    if (msg.done) { return Promise.resolve(outcome(msg)); }
    return new Promise((resolve) => {
      const waiter = { client, key: w.kind === 'chat' ? w.key : null, finish: null };
      if (waiter.key) { addWait(waiter.key, msg.to, 1); }
      const timer = setTimeout(() => waiter.finish(), seconds * 1000);
      waiter.finish = () => {
        clearTimeout(timer);
        if (!msg.waiters.delete(waiter)) { return; }
        if (waiter.key) { addWait(waiter.key, msg.to, -1); }
        // Nobody waits any more: a reply coming later goes to the sender's chat.
        if (!msg.done) { msg.awaited = false; }
        resolve(msg.done ? outcome(msg) : {
          status: 'pending',
          note: w.kind === 'chat'
            ? 'No reply yet. It will come to your chat as a new message when it is ready; or call wait_reply with this messageId.'
            : 'No reply yet; call wait_reply with this messageId.',
        });
      };
      msg.waiters.add(waiter);
    });
  }

  /**
   * A reply came (or the chat closed): to whoever waits, else, for an agent, into its chat. A fast
   * reply can come before the sender's wait begins (`awaited`): the wait then finds it done.
   */
  function replied(msg, reply, state) {
    if (msg.done) { return; }
    msg.done = true;
    msg.reply = String(reply || '');
    msg.state = state || 'idle';
    msg.doneAt = Date.now();
    if (msg.waiters.size) {
      for (const waiter of [...msg.waiters]) { waiter.finish(); }
    } else if (msg.fromKey && state !== 'closed' && !msg.awaited) {
      // Nobody waits: an agent gets it as today's relays do, as a new message in its own chat.
      const from = findChat(msg.fromKey);
      if (!from.error) {
        msg.deliveredToChat = true;
        ask(from.win, { kind: 'deliver', chat: from.chat, from: msg.toName, reply: msg.reply, text: msg.text }).then((a) => {
          if (!a.ok) { log('reply not delivered', { to: msg.fromKey, error: a.error }); }
        });
      }
    }
    msg.text = '';
  }

  // ------------------------------------------------------------ operations

  /** The pending messages of an agent (their times), for its cap of messages waiting for a reply. */
  const pendingOf = (w) => [...messages.values()].filter((m) => m.from === w.id && !m.done && m.to).map((m) => m.created);
  /** The same as ages (ms since each was sent), for the window to set against its own clock. */
  const pendingAges = (w) => { const now = Date.now(); return pendingOf(w).map((at) => Math.max(0, now - at)); };

  /** The sender as the window that delivers the message sees it. */
  const fromOf = (w) => (w.kind === 'chat'
    ? { kind: 'chat', key: w.key, chat: w.chat, window: w.win.id, nickname: (entry(w.key) || {}).nickname || w.key }
    : w.kind === 'terminal' ? { kind: 'terminal' }
      : { kind: 'client', id: w.record ? w.record.id : '', name: w.record ? w.record.name : w.label });

  /**
   * Counts a message of an agent in its own window: the hop counter it shares with `@Name:` lines,
   * and its caps. Gives the sender's nickname and tool, or why it may not send.
   */
  async function outgoing(w, toName, starting, toKey) {
    // `sameWork`: the sender's window then counts it against the loop guard only, not its caps.
    const same = toKey ? sameWork(w.key, toKey) : '';
    const answer = await ask(w.win, { kind: 'outgoing', chat: w.chat, to: toName, toKey: toKey || '', ...(same ? { sameWork: same } : {}), starting: !!starting, pending: pendingOf(w), pendingAges: pendingAges(w) }, REACH_ASK + 5000);
    return answer;
  }

  async function send(w, client, args) {
    const target = findChat(args.chat);
    if (target.error) { return { ok: false, error: target.error }; }
    const targetKey = `${target.win.id}:${target.chat}`;
    const to = entry(targetKey);
    const toName = to ? to.nickname : targetKey;
    let from = fromOf(w);
    let hops = null;
    if (w.kind === 'chat') {
      if (targetKey === w.key) { return refuse(w, 'chat.send', 'that is your own chat'); }
      const no = await reach(w, target, 'message');
      if (no) { return refuse(w, 'chat.send', no); }
      if (args.wait && closesCircle(w.key, targetKey)) { return refuse(w, 'chat.send', `${toName} is waiting for your reply; answer in your reply instead`); }
      const out = await outgoing(w, toName, false, targetKey);
      if (!out.ok) { return refuse(w, 'chat.send', out.error); }
      from = { ...from, nickname: out.data.nickname, toolName: out.data.toolName };
      hops = out.data.hops;
    }
    const msg = { id: newId(), from: w.id, fromKey: w.kind === 'chat' ? w.key : null, to: targetKey, toWin: target.win.id, toName, text: args.text, created: Date.now(), done: false, waiters: new Set(), awaited: !!args.wait };
    messages.set(msg.id, msg);
    const answer = await ask(target.win, { kind: 'message', chat: target.chat, text: args.text, from, hops, messageId: msg.id, autoChats: w.kind !== 'client' || w.grants.has('autoChats'), ...(w.kind === 'terminal' && args.queue ? { queue: true } : {}) });
    if (!answer.ok) { messages.delete(msg.id); return refuse(w, 'chat.send', answer.error); }
    if (answer.data.status === 'steered') {
      // The user's message joined the running turn: its reply is that turn's, with no id of its own.
      messages.delete(msg.id);
      return { ok: true, data: { chat: targetKey, nickname: toName, status: 'steered', state: answer.data.state } };
    }
    const result = { messageId: msg.id, chat: targetKey, nickname: toName, status: answer.data.status, state: answer.data.state };
    if (w.kind === 'terminal' && !args.wait) { return { ok: true, data: result }; }
    if (!args.wait) {
      return { ok: true, data: { ...result, note: w.kind === 'chat' ? 'The reply will come to your chat as a new message when it is ready.' : 'Call wait_reply with this messageId for the reply.' } };
    }
    return { ok: true, data: { ...result, ...(await waitFor(msg, w, client, args.timeoutSeconds || 45)) } };
  }

  async function waitReply(w, client, args) {
    const msg = messages.get(args.messageId);
    if (!msg || msg.from !== w.id) { return { ok: false, error: 'no such message (a reply is kept for an hour)' }; }
    if (w.kind === 'chat' && !msg.done && closesCircle(w.key, msg.to)) { return refuse(w, 'reply.wait', `${msg.toName} is waiting for your reply; answer in your reply instead`); }
    return { ok: true, data: { messageId: msg.id, chat: msg.to, nickname: msg.toName, ...(await waitFor(msg, w, client, args.timeoutSeconds || 45)) } };
  }

  async function stop(w, args) {
    const target = findChat(args.chat);
    if (target.error) { return { ok: false, error: target.error }; }
    const no = await reach(w, target, 'stop');
    if (no) { return refuse(w, 'chat.stop', no); }
    const answer = await ask(target.win, { kind: 'stop', chat: target.chat, from: fromOf(w) });
    return answer.ok ? { ok: true, data: { chat: `${target.win.id}:${target.chat}`, ...answer.data } } : answer;
  }

  /** Marks a chat for the user (chatflags.js): an agent only a chat it can reach, as for stop. */
  async function flag(w, args) {
    const target = findChat(args.chat);
    if (target.error) { return { ok: false, error: target.error }; }
    const no = await reach(w, target, 'stop');
    if (no) { return refuse(w, 'chat.flag', no); }
    const answer = await ask(target.win, { kind: 'flag', chat: target.chat, flag: args.flag, on: args.on === true, from: fromOf(w) });
    return answer.ok ? { ok: true, data: { chat: `${target.win.id}:${target.chat}`, ...answer.data } } : answer;
  }

  /** `faustian reveal` and `faustian close`: the user's terminal only (the hub checks `control`). */
  async function tabAction(w, kind, op, args) {
    const target = findChat(args.chat);
    if (target.error) { return { ok: false, error: target.error }; }
    const answer = await ask(target.win, { kind, chat: target.chat, from: fromOf(w) });
    if (!answer.ok) { return refuse(w, op, answer.error); }
    log(op === 'chat.close' ? 'chat closed' : 'chat revealed', { caller: w.label, chat: `${target.win.id}:${target.chat}` });
    return { ok: true, data: { chat: `${target.win.id}:${target.chat}`, ...(answer.data || {}) } };
  }

  async function decide(w, args) {
    const target = findChat(args.chat);
    if (target.error) { return { ok: false, error: target.error }; }
    const answer = await ask(target.win, { kind: 'decide', chat: target.chat, item: args.item, option: args.option, from: fromOf(w) });
    if (!answer.ok) { return refuse(w, 'permission.answer', answer.error); }
    log('permission answered', { client: w.record ? w.record.id : w.label, chat: `${target.win.id}:${target.chat}` });
    return answer;
  }

  /** Agents started by agents: `{folder, project, at}`, kept an hour, for the cap per work group. */
  let starts = [];
  const STARTS_KEPT = 60 * 60 * 1000;

  /**
   * The work group a start by an agent goes into, counted across all its chats and windows: the
   * caller's work-item project when the folder is one of its folders, else the folder tree. Gives
   * the group's key, the ages of the starts into it in the last hour, and how many of its agents
   * are busy now (running, waiting for permission, starting).
   */
  function groupOf(w, folder) {
    const me = entry(w.key);
    const work = me ? workOf(me.sessionId) : null;
    const project = work && work.folders.some((f) => platform.isInside(folder, f)) ? work.project : '';
    const inGroup = (cwd, sessionId) => {
      if (project) { const other = workOf(sessionId); if (other && other.project === project) { return true; } }
      return platform.sameWorkFolder(cwd, folder);
    };
    // A folder tree's key: the widest folder of it that holds the start's folder.
    const tops = [folder, ...allChats().map((x) => x.cwd).filter((c) => c && platform.sameWorkFolder(c, folder) && platform.isInside(folder, c))];
    const key = project ? `project:${project}` : `folder:${platform.pathKey(tops.sort((a, b) => a.length - b.length)[0])}`;
    const now = Date.now();
    starts = starts.filter((x) => now - x.at < STARTS_KEPT);
    const startAges = starts.filter((x) => (project && x.project === project) || platform.sameWorkFolder(x.folder, folder)).map((x) => now - x.at);
    const running = allChats().filter((x) => ['running', 'permission', 'starting'].includes(x.state) && inGroup(x.cwd, x.sessionId)).length;
    return { key, project, startAges, running };
  }

  /** The folders of the work-item project an agent's chat is bound to (its own new agents there are the same work). */
  function workFoldersOf(w) {
    const me = entry(w.key);
    const work = me ? workOf(me.sessionId) : null;
    return work ? work.folders : [];
  }

  async function start(w, client, args) {
    // An agent's new agent opens next to it; others open in a window already working in that folder.
    const editors = [...windows.values()].filter((x) => !x.runner);
    const win = w.kind === 'chat' ? w.win : editors.find((x) => (x.chats || []).some((c) => c.cwd === args.folder)) || editors[0];
    if (!win) { return { ok: false, error: 'no Faustian window is open' }; }
    const group = w.kind === 'chat' && typeof args.folder === 'string' && args.folder ? groupOf(w, require('path').resolve(platform.expandHome(args.folder, require('os').homedir()))) : null;
    const msg = args.prompt ? { id: newId(), from: w.id, fromKey: w.kind === 'chat' ? w.key : null, to: '', toWin: win.id, toName: '', text: args.prompt, created: Date.now(), done: false, waiters: new Set(), awaited: !!args.wait } : null;
    if (msg) { messages.set(msg.id, msg); }
    const answer = await ask(win, {
      kind: 'startAgent', account: args.account, folder: args.folder, prompt: args.prompt || '', messageId: msg ? msg.id : null, ...startOptions(args),
      from: fromOf(w), ...(w.kind === 'chat' ? { pending: pendingOf(w), pendingAges: pendingAges(w), workFolders: workFoldersOf(w), ...(group ? { group: { key: group.key, startAges: group.startAges, running: group.running } } : {}) } : {}),
      ...(w.kind === 'terminal' && args.sessionId ? { sessionId: args.sessionId } : {}),
      // An agent past its usual amounts waits for the user's "Allow?" (two questions at most).
    }, (w.kind === 'chat' ? REACH_ASK + 15000 : 30000) + (Object.keys(startOptions(args)).length ? START_OPTIONS_WAIT : 0));
    if (!answer.ok) { if (msg) { messages.delete(msg.id); } return refuse(w, 'agent.start', answer.error); }
    const key = `${win.id}:${answer.data.chat}`;
    if (group) { starts.push({ folder: answer.data.folder, project: group.project, at: Date.now() }); }
    log('agent started', { by: w.kind === 'client' ? w.record.name : w.label, chat: key, folder: answer.data.folder });
    const result = { chat: key, nickname: answer.data.nickname, account: answer.data.account, folder: answer.data.folder, ...(answer.data.options ? { options: answer.data.options } : {}) };
    if (!msg) { return { ok: true, data: result }; }
    msg.to = key;
    msg.toName = answer.data.nickname;
    if (!args.wait) { return { ok: true, data: { ...result, messageId: msg.id, status: 'queued' } }; }
    return { ok: true, data: { ...result, messageId: msg.id, ...(await waitFor(msg, w, client, args.timeoutSeconds || 45)) } };
  }

  /**
   * A chat's model, effort or mode set by an agent or an outside client (set_chat_option): only for
   * a chat the caller may reach, as for stop; the window checks the values and refuses automatic modes.
   */
  async function setOption(w, args) {
    const target = findChat(args.chat);
    if (target.error) { return { ok: false, error: target.error }; }
    const no = await reach(w, target, 'control');
    if (no) { return refuse(w, 'chat.setOption', no); }
    const answer = await ask(target.win, { kind: 'setOption', chat: target.chat, ...startOptions(args), from: fromOf(w), autoChats: w.kind !== 'client' || w.grants.has('autoChats') }, 30000);
    if (!answer.ok) { return refuse(w, 'chat.setOption', answer.error); }
    log('chat changed', { by: w.label, chat: `${target.win.id}:${target.chat}`, what: 'options', ...answer.data.applied });
    return { ok: true, data: { chat: `${target.win.id}:${target.chat}`, ...answer.data } };
  }

  /**
   * A chat option or automatic approval, from the user's terminal only (the `control` grant). The
   * window applies it, and asks in a dialog for what lets the agent act without asking when the
   * terminal could not ask (`confirmed: 'yes'`); that dialog may take a while.
   */
  async function control(w, what, args) {
    const target = findChat(args.chat);
    if (target.error) { return { ok: false, error: target.error }; }
    const answer = await ask(target.win, { kind: 'control', what, chat: target.chat, option: args.option, value: args.value, on: args.on, confirmed: args.confirmed || '', from: fromOf(w) }, 60000);
    if (!answer.ok) { return refuse(w, `chat.${what}`, answer.error); }
    log('chat changed', { by: w.label, chat: `${target.win.id}:${target.chat}`, what, ...(what === 'option' ? { option: args.option, value: String(args.value).slice(0, 60) } : { on: !!args.on }) });
    return { ok: true, data: { chat: `${target.win.id}:${target.chat}`, ...answer.data } };
  }

  /**
   * An agent's own web pages (link/browser.js): only an agent inside Faustian, only in its own chat's
   * preview, in its own window; the window checks faustian.browser.agents and that the page is the
   * agent's. A job's headless run has no preview.
   */
  async function browse(w, name, args) {
    if (w.kind !== 'chat') { return { ok: false, error: `${name}: only an agent inside Faustian has a browser (its pages show in its chat's preview)` }; }
    if (w.win.runner) { return { ok: false, error: `${name}: a job's run has no preview to show pages in` }; }
    const answer = await ask(w.win, { kind: 'browser', chat: w.chat, op: name, args }, 90000);
    if (!answer.ok) { return refuse(w, name, answer.error); }
    return answer;
  }

  /** Runs the operations of this module; null for one it does not have. */
  function run(w, client, name, args) {
    if (name.startsWith('browser.')) { return browse(w, name, args); }
    switch (name) {
      case 'chat.send': return send(w, client, args);
      case 'reply.wait': return waitReply(w, client, args);
      case 'chat.stop': return stop(w, args);
      case 'chat.flag': return flag(w, args);
      case 'permission.answer': return decide(w, args);
      case 'agent.start': return start(w, client, args);
      case 'chat.option': return control(w, 'option', args);
      case 'chat.setOption': return setOption(w, args);
      case 'chat.autoApprove': return control(w, 'autoApprove', args);
      case 'chat.reveal': return tabAction(w, 'reveal', name, args);
      case 'chat.close': return tabAction(w, 'close', name, args);
      default: return null;
    }
  }

  // ------------------------------------------------------------ windows and clients

  /** Messages from windows this module handles; false for the others. */
  function onWindowMessage(win, m) {
    switch (m.t) {
      case 'chatToken':
        // A chat's token, kept in memory only and gone with the chat or the window.
        if (!win.tokens) { win.tokens = new Map(); }
        if (typeof m.token === 'string' && m.token.length >= 20 && typeof m.chat === 'string') { win.tokens.set(m.token, m.chat); }
        return true;
      case 'chatTokenDrop':
        if (win.tokens) { for (const [token, chat] of win.tokens) { if (chat === m.chat) { win.tokens.delete(token); } } }
        return true;
      case 'done': {
        const msg = messages.get(m.messageId);
        if (msg && msg.toWin === win.id) { replied(msg, m.reply, m.state); }
        return true;
      }
      case 'mcpClients': toWindow(win, { t: 'mcpClientsReply', id: m.id, ...manage(m) }); return true;
      default: return false;
    }
  }

  /** A window closed: what was sent to its chats will not be answered. */
  function windowGone(win) {
    for (const msg of messages.values()) { if (msg.toWin === win.id && !msg.done) { replied(msg, '', 'closed'); } }
    for (const link of [...crossLinks]) { if (link.startsWith(`${win.id}:`) || link.includes(`>${win.id}:`)) { crossLinks.delete(link); } }
  }

  /** A client closed: its waiting calls end, so it no longer counts as waiting for anyone. */
  function clientGone(client) {
    for (const msg of messages.values()) { for (const waiter of [...msg.waiters]) { if (waiter.client === client) { waiter.finish(); } } }
  }

  /** The outside clients, managed from a window's commands. Tokens are given once, on adding. */
  function manage(m) {
    const clean = (grants) => Object.fromEntries(GRANTS.map((g) => [g, grants && typeof grants[g] === 'boolean' ? grants[g] : DEFAULT_GRANTS[g]]));
    const online = (id) => [...clients].filter((c) => who(c).id === `client:${id}`).length;
    switch (m.op) {
      case 'list': return { ok: true, data: records.map(({ hash, ...r }) => ({ ...r, online: online(r.id) })) };
      case 'add': {
        const name = String(m.name || '').trim().slice(0, 60);
        if (!name) { return { ok: false, error: 'a name is needed' }; }
        const token = `fmcp_${crypto.randomBytes(32).toString('base64url')}`;
        const record = { id: newId(6), name, hash: hashOf(token), grants: clean(m.grants), created: Date.now(), lastSeen: 0 };
        records.push(record);
        saveRecords();
        log('mcp client added', { client: record.id, name, grants: record.grants });
        return { ok: true, data: { id: record.id, name, token } };
      }
      case 'update': {
        const record = records.find((r) => r.id === m.client);
        if (!record) { return { ok: false, error: 'no such client' }; }
        record.grants = clean({ ...record.grants, ...m.grants });
        saveRecords();
        log('mcp client changed', { client: record.id, grants: record.grants });
        return { ok: true, data: { id: record.id, grants: record.grants } };
      }
      case 'remove': {
        const record = records.find((r) => r.id === m.client);
        if (!record) { return { ok: false, error: 'no such client' }; }
        records = records.filter((r) => r !== record);
        saveRecords();
        // Its connections close at once; the token no longer names anyone. They are told why first,
        // so a call already on its way is answered "not connected", not "Faustian is not running".
        for (const c of [...clients]) {
          if (!c.token || hashOf(c.token) !== record.hash) { continue; }
          try { c.conn.end(JSON.stringify({ t: 'bye', code: 'NOT_CONNECTED', error: NOT_CONNECTED }) + '\n'); } catch { /* gone */ }
          setTimeout(() => c.conn.destroy(), 1000).unref();
        }
        log('mcp client removed', { client: record.id, name: record.name });
        return { ok: true };
      }
      default: return { ok: false, error: 'unknown request' };
    }
  }

  /** Forgets replies kept long enough and messages whose reply will not come. */
  function sweep() {
    const now = Date.now();
    for (const [id, msg] of messages) {
      if ((msg.done && now - msg.doneAt > KEEP_REPLY) || (!msg.done && !msg.waiters.size && now - msg.created > KEEP_PENDING)) { messages.delete(id); }
    }
  }
  setInterval(sweep, 60000).unref();

  /** A call came: an outside client's last connection is noted, at most once a minute. */
  function seen(w) {
    if (w.kind === 'client' && Date.now() - (w.record.lastSeen || 0) > 60000) { w.record.lastSeen = Date.now(); saveRecords(); }
  }

  return { who, joined, refusal, decorate, reach, sameWork, run, onWindowMessage, windowGone, clientGone, seen, messages, waits, NOT_CONNECTED,
    // For messages to another computer's chats (remote/peers.js), kept here like the others.
    replied, waitFor };
}

module.exports = { create, DEFAULT_GRANTS, GRANTS, hashOf };
