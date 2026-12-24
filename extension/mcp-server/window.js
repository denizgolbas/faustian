// The window's side of the Faustian MCP server (see server.js and remote/agents.js): each chat's
// token, the `faustian` server handed to the chat's agent, and the requests the hub sends a window
// about its own chats: messages from agents and MCP clients, their replies, the shared hop counter
// and caps, the question "X wants to message Y. Allow?", stopping a turn, answering a permission
// question for an outside client, and starting an agent. Message text is never logged.
//
// Agents on the same work (the hub says which: the same folder or one inside the other, the same
// work-item project, one started by the other, or linked) are free while faustian.mcp.sameWorkFree
// is on: no question and none of the caps below, only a guard against loops (SAME_WORK_HOURLY,
// SAME_WORK_STARTS) that holds the agent and leaves one note in the bell. For everyone else the
// questions stay, grouped: one open question per chat pair or per starter, with "Always allow" for
// that pair or folder, and a Deny is kept for a while instead of being asked again at each call.
const fs = require('fs');
const os = require('os');
const path = require('path');
const crypto = require('crypto');
const vscode = require('vscode');
const modes = require('../link/modes');
const groups = require('../accountgroups');
const balance = require('../balance');

const HOME = os.homedir();
const SERVER = path.join(__dirname, 'server.js');
// None of these stops an agent: past each one the user is asked "Allow?" (see more), and Allow
// starts the count again, as the user writing to the chat does.
/** After this many messages an hour from one agent the user is asked. */
const HOURLY = 30;
/** After this many of an agent's messages waiting for a reply at once the user is asked. */
const WAITING = 4;
/** After this many agents started by one agent the user is asked. */
const STARTS = 3;
/** How long the user has to answer "X wants to message Y. Allow?" (the hub waits a little longer). */
const REACH_ASK = 120 * 1000;
/** Messages (send_message, @Name: lines) an hour from one chat to agents on the same work, past which it is held: a loop. */
const SAME_WORK_HOURLY = 200;
/** Agents one agent starts an hour in its own folder or project, past which it is held. */
const SAME_WORK_STARTS = 20;
const HOUR = 3600 * 1000;
/** Agents started by agents an hour into one work group (a folder tree or a project), counted across its chats. */
const GROUP_STARTS = 30;
/** Agents busy at once in one work group, past which agents' starts into it are held. */
const GROUP_RUNNING = 12;
/** How long a Deny (or no answer) to a grouped question stands before the same question is asked again. */
const DENY_FOR = 10 * 60 * 1000;
/** How long "Allow" (not "Always allow") lets one chat reach another. */
const ALLOW_FOR = HOUR;
/** Where "Always allow" for agents starting agents in a folder is kept. */
const ALWAYS_FILE = () => path.join(os.homedir(), '.faustian', 'mcp-always.json');
/** How long the window's "act without asking?" dialog waits for a script's --yes. */
const CONFIRM_FOR = 50 * 1000;
/** Modes in which an agent runs without permission questions (Claude Code, Codex, Gemini). */
const AUTOMATIC_MODE = /bypass|full.?access|yolo|dont.?ask/i;

/** What extension.js gives (see init). */
let host = null;
/** "Allow?" questions open now, so one question answers two calls for the same pair. */
const asking = new Map();
/** Grouped questions answered Deny (or not answered): key -> until when they are refused without asking. */
const denied = new Map();
/** Work groups whose starts are held and the user has had their one note: `key|why` -> until when. */
const heldGroups = new Map();
/** Work groups the user let go on past their limits ("Let it go on"): key -> until when. */
const groupGoOn = new Map();
/** Chat pairs the user allowed for a while ("Allow", not "Always allow"): `from>to` -> until when. */
const allowedPairs = new Map();

const t = (...a) => host.t(...a);
const log = (...a) => host.log(...a);
const cfg = () => vscode.workspace.getConfiguration('faustian.mcp');

function init(h) { host = h; }

/** The MCP settings the hub applies across windows. */
function settings() {
  return { agents: cfg().get('agents', true), reach: cfg().get('agentReach', 'ask'), mayStart: cfg().get('agentsMayStart', true), sameWorkFree: free(), browser: vscode.workspace.getConfiguration('faustian.browser').get('agents', true) };
}

/** Whether agents on the same work are free, and the questions grouped (faustian.mcp.sameWorkFree). */
const free = () => cfg().get('sameWorkFree', true) !== false;

/** True when a chat runs without permission questions: automatic approval or an automatic mode. */
const automatic = (s) => !!s.autoApprove || (s.options || []).some((o) => o.category === 'mode' && AUTOMATIC_MODE.test(String(o.current || '')));

/** What the hub needs to know of a chat beyond the phone's list: whom it is linked to. */
function chatInfo(s) {
  // `startedBy`: the chat that started it, so the hub sees chains of starts (same work) and the
  // lists nest it (chattree.js); also after a restart, from the kept starts. `startedByName`: who.
  // `listFlat`: the user wants every chat as a row of its own (faustian.chats.flatList), the phones too.
  const by = host.starterOf ? host.starterOf(s) : { agent: !!s.startedByAgent, parent: typeof s.startedByAgent === 'string' ? s.startedByAgent : '', name: '' };
  const parent = typeof s.startedByAgent === 'string' ? s.startedByAgent : by.parent;
  return { links: [...(host.links.get(s.id) || [])], automatic: automatic(s), ...(s.startedByAgent || by.agent ? { startedByAgent: true, ...(parent ? { startedBy: parent } : {}), ...(by.name ? { startedByName: String(by.name).slice(0, 60) } : {}) } : {}), ...(host.flatChats && host.flatChats() ? { listFlat: true } : {}), ...outcomeInfo(s) };
}

/**
 * Where the chat's work stands beside its `state` (chatoutcome.js): `outcome` ('working', 'waiting',
 * 'children', 'interrupted', 'limit', 'done', 'ready'), `childrenRunning`, and for the limit `resetsAt`.
 */
function outcomeInfo(s) {
  if (!host.outcomeOf) { return {}; }
  const o = host.outcomeOf(s);
  return { outcome: o.key, ...(o.children ? { childrenRunning: o.children } : {}), ...(o.resetsAt ? { resetsAt: o.resetsAt } : {}) };
}

/**
 * A chat's tab opened: its token is made (a fresh one each time the agent starts), put in the
 * agent's environment and given to the hub, which tells from it which chat calls.
 */
function attach(session) {
  session.chatToken = crypto.randomBytes(24).toString('base64url');
  // A `faustian` server the agent's tool reads from its own settings finds the chat's token here,
  // and acts as this chat, never as the outside client whose token it was set up with. The
  // faustian command run by the agent sends both, so it gets no more than the agent.
  if (session.connection && session.connection.spec) { session.connection.spec.env = { ...session.connection.spec.env, FAUSTIAN_CHAT_TOKEN: session.chatToken, FAUSTIAN_CHAT: session.id }; }
  session.mcpIncoming = new Map();
  host.toHub({ t: 'chatToken', chat: session.id, token: session.chatToken });
}

/** A chat closed: its token goes, and whoever waits for its reply is told. */
function detach(session) {
  host.toHub({ t: 'chatTokenDrop', chat: session.id });
  for (const messageId of (session.mcpIncoming || new Map()).keys()) { host.toHub({ t: 'done', messageId, reply: '', state: 'closed' }); }
  session.mcpIncoming = new Map();
}

/** This window joined a hub (again): the open chats' tokens, which it keeps in memory only. */
function joined() {
  for (const s of host.sessions()) { if (s.chatToken) { host.toHub({ t: 'chatToken', chat: s.id, token: s.chatToken }); } }
}

/** The user wrote to a chat: its caps start again, as its hop counter does. */
function userWrote(session) {
  session.mcpUserAt = Date.now();
  session.mcpSent = [];
  session.mcpStarted = 0;
  session.mcpSameSent = [];
  session.mcpSameStarts = [];
  session.mcpHeld = {};
  // Questions the user said no to for this chat may be asked again.
  for (const key of [...denied.keys()]) { if (key.includes(session.id)) { denied.delete(key); } }
}

/**
 * The `faustian` server for a chat's agent (see mcp.js), or null when agents do not get it, or this
 * agent was started with its team off (the shell's new agent dialog, `noTeam`).
 */
function server(session) {
  if (!session || !session.chatToken || !settings().agents || session.noTeam) { return null; }
  return {
    name: 'faustian',
    command: process.execPath,
    args: [SERVER],
    env: [{ name: 'ELECTRON_RUN_AS_NODE', value: '1' }, { name: 'FAUSTIAN_CHAT_TOKEN', value: session.chatToken }],
  };
}

/** What Faustian adds to the agent's instructions when it has the `faustian` server. */
function note(session) {
  if (!session || !session.mcpGiven) { return ''; }
  return [
    'Other agents work alongside you in Faustian, each in its own chat. The tools of the `faustian` MCP server reach them:',
    'list_chats lists them (canMessage says whom you may message; "ask" means the user is asked first; sameWork marks agents on the same work as you, whom you reach freely), read_chat reads one, send_message sends one a message (with wait: true its reply comes back in the same call; otherwise it comes to your chat as a new message), wait_reply waits for a reply, start_agent starts a new agent in your folder, and stop stops a turn.',
    'Name a chat by its nickname. Message other agents only when it helps the task. Permission questions are answered by the user only.',
  ].join(' ');
}

const sessionNamed = (id) => host.sessionOf(id);
const closed = () => ({ ok: false, error: t('remoteNoChat') });
// `label`: a sender of another computer, named with it by the hub ("Deli Recep (Laptop)").
const fromLabel = (from) => (from.label ? String(from.label) : from.kind === 'client' ? t('mcpClientLabel', from.name) : from.kind === 'terminal' ? 'terminal' : from.nickname);

/**
 * An agent went past one of the usual amounts: the user is asked in this window whether it may go
 * on, without blocking the editor. One question answers every call waiting on the same thing; a
 * question left unanswered for two minutes counts as Deny, so a later call asks again.
 * @param {string} what which amount: the key of the question's text (`mcpMore…`) names it
 */
function more(session, what, text) {
  return question(`more:${session.id}:${what}`, text).then((allowed) => { log('mcp more', { chat: session.nickname, what, allowed }); return allowed; });
}

/** Questions open now that a phone may answer: id -> what to call with its answer. */
const phoneAsks = new Map();

/**
 * An "Allow?" question to the user: in this window, and on the paired phones through the hub, so
 * an agent does not wait for nothing while the user is away from the computer. The first answer
 * counts; one question answers every call waiting on the same `key`; left unanswered for two
 * minutes it counts as Deny, so a later call asks again.
 */
function question(key, text, offerAlways = false) {
  if (!asking.has(key)) {
    const allow = t('mcpReachAllow');
    const deny = t('mcpReachDeny');
    const always = t('mcpAlwaysAllow');
    const id = crypto.randomBytes(8).toString('hex');
    const phone = new Promise((r) => phoneAsks.set(id, r));
    try { host.toHub({ t: 'ask', id, text, allow, deny }); } catch { /* no hub: the window alone asks */ }
    // `always`: "Always allow", which the caller keeps for the pair or the folder.
    const buttons = offerAlways ? [allow, always, deny] : [allow, deny];
    const asked = Promise.race([
      vscode.window.showInformationMessage(text, ...buttons).then((pick) => (pick === allow ? true : offerAlways && pick === always ? 'always' : false)),
      phone,
      new Promise((r) => setTimeout(() => r(false), REACH_ASK)),
    ]);
    const over = () => { asking.delete(key); phoneAsks.delete(id); try { host.toHub({ t: 'askDone', id }); } catch { /* no hub */ } };
    asking.set(key, asked);
    asked.then(over, over);
  }
  return asking.get(key);
}

/**
 * A question grouped for a chat pair or a starter (faustian.mcp.sameWorkFree on): one open question
 * answers every call waiting on `key`, as `question` does, and a Deny or no answer is kept for
 * DENY_FOR, so the calls after it are refused without a new question. True, 'always' or false.
 */
async function grouped(key, text) {
  const until = denied.get(key);
  if (until && until > Date.now()) { return false; }
  denied.delete(key);
  const answer = await question(key, text, true);
  if (!answer) { denied.set(key, Date.now() + DENY_FOR); }
  return answer;
}

/**
 * An agent went past a usual amount for its messages to agents not on its work: the old question
 * (setting off), or one grouped question for the chat, whose "Always allow" frees the pair.
 */
async function askMore(session, what, text, toKey) {
  if (!free()) { return more(session, what, text); }
  const answer = await grouped(`msg:${session.id}`, text);
  if (answer === 'always' && toKey) { (session.mcpAlways = session.mcpAlways || new Set()).add(toKey); }
  log('mcp more', { chat: session.nickname, what, allowed: !!answer, always: answer === 'always' });
  return !!answer;
}

/**
 * The guard against loops between agents on the same work: past `max` in an hour the agent is held
 * and the user gets one note (in the bell while the shell shows its pages), not one per call. The
 * note's button, or the user writing to the chat, lets it go on.
 */
function held(session, what, text) {
  session.mcpHeld = session.mcpHeld || {};
  if (session.mcpHeld[what]) { return; }
  session.mcpHeld[what] = true;
  log('mcp held', { chat: session.nickname, what });
  session.append({ kind: 'notice', text });
  const goOn = t('mcpSameWorkGoOn');
  Promise.resolve(vscode.window.showInformationMessage(text, goOn)).then((pick) => {
    if (pick !== goOn) { return; }
    if (what === 'start') { session.mcpSameStarts = []; } else { session.mcpSameSent = []; }
    session.mcpHeld[what] = false;
    log('mcp held: go on', { chat: session.nickname, what });
  }, () => {});
}

/**
 * The cap of a work group (the hub counts it across chats and windows): past GROUP_STARTS starts
 * an hour or GROUP_RUNNING agents busy at once, an agent's start into it is held, with one note
 * for the whole group whose "Let it go on" lifts the cap for an hour. '' when it may start.
 */
function groupHold(caller, group) {
  if (!group || typeof group.key !== 'string') { return ''; }
  const now = Date.now();
  if ((groupGoOn.get(group.key) || 0) > now) { return ''; }
  const recent = (Array.isArray(group.startAges) ? group.startAges : []).filter((age) => age < HOUR).length;
  const running = Number(group.running) || 0;
  // Back under its limits: a later hold gets a note again.
  if (recent < GROUP_STARTS && running < GROUP_RUNNING) { heldGroups.delete(`${group.key}|starts`); heldGroups.delete(`${group.key}|running`); return ''; }
  const why = recent >= GROUP_STARTS ? 'starts' : 'running';
  const noteKey = `${group.key}|${why}`;
  log('mcp refused', { from: caller.nickname, why: `work group ${why}` });
  if (!((heldGroups.get(noteKey) || 0) > now)) {
    heldGroups.set(noteKey, now + HOUR);
    const text = why === 'starts' ? t('mcpGroupStartsHeld', caller.nickname, GROUP_STARTS) : t('mcpGroupRunningHeld', caller.nickname, GROUP_RUNNING);
    caller.append({ kind: 'notice', text });
    const goOn = t('mcpSameWorkGoOn');
    Promise.resolve(vscode.window.showInformationMessage(text, goOn)).then((pick) => {
      if (pick !== goOn) { return; }
      groupGoOn.set(group.key, Date.now() + HOUR);
      heldGroups.delete(noteKey);
      log('mcp held: go on', { chat: caller.nickname, what: 'work group' });
    }, () => {});
  }
  return why === 'starts'
    ? `${GROUP_STARTS} agents have been started on this work in the last hour, which looks like a runaway chain; Faustian holds more starts until the user lets it go on.`
    : `${GROUP_RUNNING} agents are already busy on this work; Faustian holds more starts until some finish or the user lets it go on.`;
}

/** Counts a message to an agent on the same work: '' when it may go, else why not (a loop, held). */
function sameWorkCharge(session, to) {
  const now = Date.now();
  session.mcpSameSent = (session.mcpSameSent || []).filter((x) => now - x < HOUR);
  if (session.mcpSameSent.length >= SAME_WORK_HOURLY) {
    held(session, 'msg', t('mcpSameWorkHeld', session.nickname, SAME_WORK_HOURLY));
    log('mcp refused', { from: session.nickname, to, why: 'same-work loop guard' });
    return `You have sent ${SAME_WORK_HOURLY} messages to agents on your work in the last hour, which looks like a loop; Faustian holds more until the user writes to your chat.`;
  }
  session.mcpSameSent.push(now);
  return '';
}

/** The folders where the user said "Always allow" for agents starting agents. */
function alwaysFolders() {
  try { const data = JSON.parse(fs.readFileSync(ALWAYS_FILE(), 'utf8')); return Array.isArray(data.folders) ? data.folders.filter((f) => typeof f === 'string') : []; } catch { return []; }
}

function rememberFolder(folder) {
  // A carried row of Faustian 3's inventory: not written while Faustian 3 owns the folder (and said so).
  if (!require('../ownerguard').allow('mcpAlways')) { return; }
  const list = alwaysFolders();
  if (list.some((f) => require('../platform').samePath(f, folder))) { return; }
  try {
    fs.mkdirSync(path.dirname(ALWAYS_FILE()), { recursive: true, mode: 0o700 });
    fs.writeFileSync(ALWAYS_FILE(), JSON.stringify({ folders: [...list, folder] }, null, 2), { mode: 0o600 });
  } catch (err) { log('mcp always: not saved', { error: String(err.message || err) }); }
}

/** A phone answered a question of this window (the hub passes it on). */
function answered(id, allow) {
  const done = phoneAsks.get(id);
  if (!done) { return; }
  log('mcp question answered on a phone', { allowed: !!allow });
  done(!!allow);
}

/**
 * Counts one message of an agent: the hop counter it shares with `@Name:` lines (the user writing
 * sets it back to 0), the messages of the last hour, and those waiting for a reply. Past any of
 * them the user is asked, and Allow starts that count again. '' when the message may go, else why
 * not (the user said no, or did not answer).
 */
async function charge(session, pending, to, work = {}) {
  // Agents on the same work, or a pair the user always allowed: the loop guard only, and the hop
  // counter left as it is, so it still counts the messages to agents of other work.
  if (free() && (work.sameWork || (work.toKey && session.mcpAlways && session.mcpAlways.has(work.toKey)))) { return sameWorkCharge(session, to); }
  if (session.autoRelays >= host.limit) {
    if (!await askMore(session, 'hops', t('mcpMoreHops', session.nickname, session.autoRelays), work.toKey)) {
      session.append({ kind: 'notice', text: t('lLimit', host.limit) });
      log('mcp refused', { from: session.nickname, to, why: 'hop limit' });
      return `The user did not allow more automatic messages between agents after ${host.limit}. The user has to write to your chat before you message agents again.`;
    }
    session.autoRelays = 0;
  }
  const hour = () => { const now = Date.now(); session.mcpSent = (session.mcpSent || []).filter((x) => now - x < 3600 * 1000); return session.mcpSent; };
  if (hour().length >= HOURLY) {
    if (!await askMore(session, 'hour', t('mcpMoreHour', session.nickname, session.mcpSent.length), work.toKey)) {
      log('mcp refused', { from: session.nickname, to, why: 'hourly cap' });
      return `You have sent ${HOURLY} messages to agents in the last hour, and the user did not allow more; wait for the user to write to your chat.`;
    }
    session.mcpSent = [];
  }
  const waiting = () => (pending || []).filter((x) => x >= (session.mcpUserAt || 0)).length;
  if (waiting() >= WAITING) {
    if (!await askMore(session, 'waiting', t('mcpMoreWaiting', session.nickname, waiting()), work.toKey)) {
      log('mcp refused', { from: session.nickname, to, why: 'waiting cap' });
      return `${WAITING} of your messages are still waiting for a reply, and the user did not allow more; wait for those first (wait_reply).`;
    }
    // The ones waiting now no longer count.
    session.mcpUserAt = Date.now();
  }
  session.autoRelays += 1;
  hour().push(Date.now());
  return '';
}

/**
 * When an agent's messages still waiting for a reply were sent, in this window's clock: the hub
 * gives their ages (`pendingAges`), since its clock can be some milliseconds off this one (on
 * Windows each process reads the time its own way); a hub of an older build gives its own times.
 */
function pendingTimes(m) {
  if (!Array.isArray(m.pendingAges)) { return m.pending; }
  const now = Date.now();
  return m.pendingAges.map((age) => now - age);
}

/** Gives a message to a chat; its reply goes to the hub when the turn for it ends. */
function deliver(target, text, label, messageId) {
  const status = target.state === 'idle' ? 'delivered' : 'queued';
  if (messageId) { target.mcpIncoming.set(messageId, true); }
  target.send(text, {
    label,
    onDone: messageId ? (reply) => {
      if (!target.mcpIncoming.delete(messageId)) { return; }
      host.toHub({ t: 'done', messageId, reply, state: target.state });
    } : undefined,
    // Not delivered after all (the chat could not be woken): the sender's wait ends with why.
    onFail: messageId ? (why) => {
      if (!target.mcpIncoming.delete(messageId)) { return; }
      host.toHub({ t: 'done', messageId, reply: `Not delivered: ${why}`, state: 'failed' });
    } : undefined,
  });
  return status;
}

/** What the hub asks this window about agents and MCP clients. */
async function answer(m) {
  switch (m.kind) {
    case 'outgoing': {
      const session = sessionNamed(m.chat);
      if (!session) { return closed(); }
      const no = await charge(session, pendingTimes(m), m.to, { sameWork: !!m.sameWork, toKey: m.toKey || '' });
      if (no) { return { ok: false, error: no }; }
      log('mcp message sent', { from: session.nickname, to: m.to, count: session.autoRelays });
      return { ok: true, data: { hops: session.autoRelays, nickname: session.nickname, toolName: host.toolName(session.account.tool) } };
    }
    case 'message': {
      const target = sessionNamed(m.chat);
      if (!target) { return closed(); }
      if (!['idle', 'running', 'permission', 'starting'].includes(target.state)) { return { ok: false, error: t('lUnreachable', target.nickname) }; }
      // A chat that runs whatever it is asked without a card is only for those allowed to.
      if (m.from.kind === 'client' && !m.autoChats && automatic(target)) {
        log('mcp refused', { from: fromLabel(m.from), to: target.nickname, why: 'automatic chat' });
        return { ok: false, error: `${target.nickname} runs without permission questions (automatic approval or an automatic mode); messaging it needs the autoChats grant.` };
      }
      if (m.from.kind === 'terminal') { return fromTerminal(target, m); }
      let text = m.text;
      let label = fromLabel(m.from);
      if (m.from.kind === 'chat') {
        // As `@Name:` relays: the sender's counter goes with the message.
        target.autoRelays = Number.isInteger(m.hops) ? m.hops : target.autoRelays;
        text = t('relayAsk', m.from.nickname, m.from.toolName || '', m.text);
        label = `${m.from.nickname} → ${target.nickname}`;
      }
      const status = deliver(target, text, label, m.messageId);
      log('mcp message in', { from: fromLabel(m.from), to: target.nickname, status, state: target.state });
      return { ok: true, data: { status, state: target.state } };
    }
    case 'deliver': {
      // The reply to an agent's message nobody waited for: a new message in its chat, as relays do.
      const session = sessionNamed(m.chat);
      if (!session) { return closed(); }
      session.send(t('relayReply', m.from, m.reply, m.text), { label: `${m.from} → ${session.nickname}` });
      log('mcp reply delivered', { from: m.from, to: session.nickname });
      return { ok: true };
    }
    case 'reach': return reach(m);
    case 'stop': {
      const session = sessionNamed(m.chat);
      if (!session) { return closed(); }
      log('mcp stop', { from: fromLabel(m.from), chat: session.nickname, state: session.state });
      await host.chatAction(session, { type: 'cancel' });
      // The agent answers a stop in a moment; the state after it is what the caller wants to know.
      for (let i = 0; i < 30 && ['running', 'permission'].includes(session.state); i++) { await new Promise((r) => setTimeout(r, 100)); }
      return { ok: true, data: { state: session.state } };
    }
    case 'decide': {
      const session = sessionNamed(m.chat);
      if (!session) { return closed(); }
      // The hub lets only the user's terminal and outside clients with the permissions grant this
      // far; agents never.
      if (m.from.kind !== 'client' && m.from.kind !== 'terminal') { return { ok: false, error: 'agents cannot answer permission questions' }; }
      const item = session.items.find((i) => i.id === m.item && i.kind === 'permission');
      if (!item) { return { ok: false, error: 'no such permission question' }; }
      if (item.decision) { return { ok: false, error: `already answered: ${item.decision}` }; }
      const option = (item.options || []).find((o) => o.id === m.option);
      if (!option) { return { ok: false, error: 'no such option' }; }
      // "Allow always" would be kept in the agent's own settings, as automatic approval: the user's choice only.
      if (m.from.kind === 'client' && !['allow_once', 'reject_once'].includes(option.kind)) { return { ok: false, error: 'only "allow once" and "reject" can be chosen through MCP' }; }
      await host.chatAction(session, { type: 'decide', item: item.id, option: option.id });
      log('mcp permission answered', { from: fromLabel(m.from), chat: session.nickname, kind: option.kind });
      return { ok: true, data: { chat: session.nickname, decision: item.decision, kind: option.kind } };
    }
    case 'startAgent': return startAgent(m);
    case 'setOption': return setChatOption(m);
    // The user's terminal (faustian reveal, faustian close; the hub lets only it this far).
    case 'reveal': case 'close': {
      const session = sessionNamed(m.chat);
      if (!session) { return closed(); }
      if (m.from.kind !== 'terminal') { return { ok: false, error: `only the user can ${m.kind} a chat` }; }
      const act = m.kind === 'reveal' ? host.revealChat : host.closeChat;
      if (!act) { return { ok: false, error: `this window cannot ${m.kind} chats` }; }
      log(`terminal ${m.kind}`, { chat: session.nickname, state: session.state });
      await act(session);
      return { ok: true, data: { nickname: session.nickname, ...(m.kind === 'close' ? { sessionId: session.sessionId || '' } : {}) } };
    }
    case 'moreItems': {
      // The hub's projects service: an agent creates more work items than usual (workitems/service.js).
      const session = sessionNamed(m.chat);
      if (!session) { return closed(); }
      const allowed = await more(session, m.what === 'chat' ? 'itemsChat' : 'itemsCall', t(m.what === 'chat' ? 'mcpMoreItemsChat' : 'mcpMoreItemsCall', session.nickname, Number(m.count) || 0));
      return { ok: true, data: { allowed } };
    }
    case 'control': return control(m);
    // An agent's own web pages in its chat's preview (link/browser.js, agentbrowser.js).
    case 'browser': {
      const session = sessionNamed(m.chat);
      if (!session) { return { ok: false, error: t('remoteNoChat') }; }
      if (!host.browse) { return { ok: false, error: 'this window has no browser for agents' }; }
      return await host.browse(session, String(m.op || ''), m.args && typeof m.args === 'object' ? m.args : {});
    }
    default: return { ok: false, error: 'unknown request' };
  }
}

/**
 * An agent wants to reach a chat it is not linked to (faustian.mcp.agentReach is `ask`): the user
 * is asked in this window, without blocking the editor. Allow links them as the chat menu would.
 */
async function reach(m) {
  const target = sessionNamed(m.chat);
  if (!target) { return closed(); }
  const pair = `${m.from.key}>${target.id}`;
  let allowed;
  if (free()) {
    // One question for the pair: "Allow" lets it for an hour, "Always allow" links the two.
    const until = allowedPairs.get(pair);
    if (until && until > Date.now()) { return { ok: true, data: {} }; }
    allowedPairs.delete(pair);
    allowed = await grouped(`reach:${pair}`, t('mcpReachAsk', m.from.nickname, target.nickname));
    log('mcp reach', { from: m.from.nickname, to: target.nickname, allowed: !!allowed, always: allowed === 'always' });
    if (!allowed) { return { ok: false, error: `The user did not allow you to reach ${target.nickname}.` }; }
    if (allowed !== 'always') { allowedPairs.set(pair, Date.now() + ALLOW_FOR); return { ok: true, data: {} }; }
  } else {
    // The hub stops waiting after two minutes; a question left unanswered that long counts as Deny.
    allowed = await question(pair, t('mcpReachAsk', m.from.nickname, target.nickname));
    log('mcp reach', { from: m.from.nickname, to: target.nickname, allowed });
    if (!allowed) { return { ok: false, error: `The user did not allow you to reach ${target.nickname}.` }; }
  }
  const from = sessionNamed(m.from.chat);
  if (from) { host.link(from.id, target.id); return { ok: true, data: {} }; }
  // The sender is in another window: the hub keeps the link while both chats are open.
  target.append({ kind: 'notice', text: t('mcpReachedFrom', m.from.nickname) });
  return { ok: true, data: { cross: true } };
}

/** Starts an agent for an agent of this window or for an outside client. */
async function startAgent(m) {
  const byAgent = m.from.kind === 'chat';
  let sameStart = false;
  const caller = byAgent ? sessionNamed(m.from.chat) : null;
  if (byAgent && !caller) { return closed(); }
  if (byAgent && !settings().mayStart) { return { ok: false, error: 'Faustian is set not to let agents start agents (faustian.mcp.agentsMayStart).' }; }
  // With the setting off, the questions come first, as they always did.
  if (byAgent && !free()) { const no = await startQuestions(caller, null); if (no) { return { ok: false, error: no }; } }
  const wanted = String(m.account || '').trim().toLowerCase();
  const account = host.accounts().find((a) => a.id === m.account || a.label.toLowerCase() === wanted || `${host.toolName(a.tool)} · ${a.label}`.toLowerCase() === wanted);
  if (!account) { return { ok: false, error: `${t('remoteNoAccount')} (list_accounts)` }; }
  if (byAgent) {
    // Only within its own group of accounts (the user's, on the accounts panel): groups keep whose
    // tokens pay for what apart. The caller's group is read now, not as it was when its chat opened.
    const mine = host.accounts().find((a) => a.id === caller.account.id) || caller.account;
    const no = groups.refusal(mine, account, host.accounts());
    if (no) { log('mcp refused', { from: caller.nickname, why: 'another group', account: account.id }); return { ok: false, error: no }; }
  }
  // An agent of another computer says its account's group; the same rule holds across computers.
  if (m.from.kind === 'client' && typeof m.fromGroup === 'string') {
    const no = groups.refusal(m.fromGroup, account, host.accounts());
    if (no) { log('mcp refused', { from: fromLabel(m.from), why: 'another group', account: account.id }); return { ok: false, error: no }; }
  }
  const raw = String(m.folder || '').trim();
  const folder = path.resolve(require('../platform').expandHome(raw, HOME));
  let isDir = false;
  try { isDir = fs.statSync(folder).isDirectory(); } catch { /* missing */ }
  if (!raw || !isDir) { return { ok: false, error: t('remoteNoFolder') }; }
  if (byAgent) {
    // Never anywhere on disk: the caller's own folder or a project the user already works in.
    // Compared as the system does: on Windows case and slashes do not matter.
    const allowed = [caller.cwd, ...host.projects().map((p) => p.path)].filter(Boolean);
    if (!allowed.some((p) => require('../platform').samePath(p, folder))) { return { ok: false, error: 'An agent may start agents only in its own folder or a known project (list_projects).' }; }
    if (free()) {
      // In its own folder or its work-item project's (folder or worktree): the same work, free but
      // for the loop guard. Elsewhere: one grouped question for the starter.
      const plat = require('../platform');
      const same = plat.sameWorkFolder(caller.cwd, folder) || (Array.isArray(m.workFolders) ? m.workFolders : []).some((f) => typeof f === 'string' && plat.isInside(folder, f));
      if (same) {
        const now = Date.now();
        caller.mcpSameStarts = (caller.mcpSameStarts || []).filter((x) => now - x < HOUR);
        if (caller.mcpSameStarts.length >= SAME_WORK_STARTS) {
          held(caller, 'start', t('mcpSameWorkStartsHeld', caller.nickname, SAME_WORK_STARTS));
          log('mcp refused', { from: caller.nickname, why: 'same-work start guard' });
          return { ok: false, error: `You have started ${SAME_WORK_STARTS} agents in the last hour, which looks like a loop; Faustian holds more until the user writes to your chat.` };
        }
        const groupNo = groupHold(caller, m.group);
        if (groupNo) { return { ok: false, error: groupNo }; }
        if (m.prompt) { const no = sameWorkCharge(caller, 'a new agent'); if (no) { return { ok: false, error: no }; } }
        caller.mcpSameStarts.push(now);
        sameStart = true;
      } else {
        const no = await startQuestions(caller, folder);
        if (no) { return { ok: false, error: no }; }
        if (m.prompt) { const no2 = await charge(caller, pendingTimes(m), 'a new agent'); if (no2) { return { ok: false, error: no2 }; } }
      }
    } else if (m.prompt) { const no = await charge(caller, pendingTimes(m), 'a new agent'); if (no) { return { ok: false, error: no }; } }
  }
  const terminal = m.from.kind === 'terminal';
  const options = startWanted(m);
  const session = host.startChat(account, folder, terminal && m.sessionId ? m.sessionId : undefined);
  if (!session) { return { ok: false, error: t('remoteStartFailed') }; }
  // The model, effort and mode asked for are set before the first message goes, so the first turn
  // runs on them; a value the agent does not offer closes the new chat and says the valid ones.
  let applied = null;
  if (options) {
    const result = await Promise.race([session.startWith(options), new Promise((r) => setTimeout(() => r({ ok: false, error: 'the agent did not open in time' }), START_OPTIONS_FOR))]);
    if (!result.ok) {
      log('mcp start options refused', { account: account.id, error: String(result.error).slice(0, 200) });
      try { if (host.closeChat) { await host.closeChat(session); } else { session.close(); } } catch { /* already gone */ }
      return { ok: false, error: `${host.toolName(account.tool)} · ${account.label}: ${result.error}. The new chat was closed.` };
    }
    applied = result.applied;
  }
  const accountName = `${host.toolName(account.tool)} · ${account.label}`;
  const by = byAgent ? caller.nickname : terminal ? 'terminal' : fromLabel(m.from);
  session.append({ kind: 'notice', text: terminal ? t('mcpStartedFromTerminal', accountName) : t('mcpStartedBy', by, accountName) });
  log('mcp agent started', { by, account: account.id, folder, prompt: !!m.prompt });
  // Who started it, for the lists (chattree.js): an agent of this window nests the chat under its
  // own; an outside agent's (an MCP client, another computer's agent) goes with the agents' chats.
  // A person (the terminal, the owner on another computer) starts an owner's chat.
  if (byAgent) { session.startedBy = { chat: caller.id, name: caller.nickname }; }
  else if (m.from.kind === 'client' && !m.from.person) { session.startedBy = { chat: '', name: by }; }
  if (session.startedBy && host.noteStarts) { host.noteStarts(session); }
  if (byAgent) {
    // A start on its own work does not count towards the question after STARTS.
    if (!sameStart) { caller.mcpStarted = (caller.mcpStarted || 0) + 1; }
    session.startedByAgent = caller.id;
    // The two can message each other from the start.
    host.link(caller.id, session.id);
    host.link(session.id, caller.id);
  }
  if (m.prompt) {
    if (byAgent) {
      session.autoRelays = caller.autoRelays;
      deliver(session, t('relayAsk', caller.nickname, host.toolName(caller.account.tool), m.prompt), `${caller.nickname} → ${session.nickname}`, m.messageId);
    } else if (terminal) {
      deliver(session, m.prompt, null, m.messageId);
    } else {
      deliver(session, m.prompt, fromLabel(m.from), m.messageId);
    }
  }
  // A zero balance never refuses a start: the agent runs on a free model, and the caller is told so.
  const broke = host.statusOf ? balance.line(host.statusOf(account.id), { lang: 'en', tool: account.tool }) : '';
  return { ok: true, data: { chat: session.id, nickname: session.nickname, account: accountName, folder, ...(applied && Object.keys(applied).length ? { options: applied } : {}), ...(broke ? { balance: `${broke}: the new agent starts on a free model when its tool offers one` } : {}) } };
}

/** How long a start with a model, effort or mode waits for the agent to open and take them. */
const START_OPTIONS_FOR = 90 * 1000;

/** The model, effort and mode a start asks for (`{model, effort, mode}`), or null for none. */
function startWanted(m) {
  const wanted = {};
  for (const kind of ['model', 'effort', 'mode']) { if (typeof m[kind] === 'string' && m[kind].trim()) { wanted[kind] = m[kind].trim(); } }
  return Object.keys(wanted).length ? wanted : null;
}

/**
 * An agent or an outside client sets a chat's model, effort or mode (set_chat_option). The hub let
 * it this far only for a chat it may reach (as for stop). A mode that lets the agent act without
 * asking is the user's choice only, and a chat that already runs so is for those with autoChats.
 */
async function setChatOption(m) {
  const session = sessionNamed(m.chat);
  if (!session) { return closed(); }
  if (m.from.kind === 'client' && !m.autoChats && automatic(session)) { return { ok: false, error: `${session.nickname} runs without permission questions; changing it needs the autoChats grant.` }; }
  const wanted = startWanted(m);
  if (!wanted) { return { ok: false, error: 'give a model, an effort or a mode' }; }
  if (session.state === 'starting') { return { ok: false, error: `${session.nickname} is still starting; try again in a moment` }; }
  const result = await modes.applyChoices(wanted, { options: () => session.options || [], set: (id, value) => session.setOption(id, value), automatic: false });
  log('mcp option set', { from: fromLabel(m.from), chat: session.nickname, ok: result.ok, ...result.applied });
  if (!result.ok) { return { ok: false, error: `${session.nickname}: ${result.error}` }; }
  const now = Object.fromEntries(['model', 'effort', 'mode'].map((k) => [k, (modes.optionOf(session.options, k) || {}).current]).filter(([, v]) => v));
  return { ok: true, data: { nickname: session.nickname, applied: result.applied, current: now } };
}

/**
 * The questions before an agent starts an agent not on its own work: once for an agent started by
 * an agent, and after STARTS. With faustian.mcp.sameWorkFree on, one grouped question for the
 * starter, whose "Always allow" is kept for the folder (`folder`; null with the setting off). ''
 * when it may start, else why not.
 */
async function startQuestions(caller, folder) {
  const grouping = folder !== null && free();
  if (grouping && alwaysFolders().some((f) => require('../platform').samePath(f, folder))) { return ''; }
  const ask = async (what, text) => {
    if (!grouping) { return more(caller, what, text); }
    const answer = await grouped(`start:${caller.id}`, text);
    if (answer === 'always') { rememberFolder(folder); log('mcp always allow starts', { chat: caller.nickname }); }
    return answer;
  };
  // An agent started by an agent starts one only when the user says so; asked once for the chat.
  if (caller.startedByAgent && !caller.mayStartToo) {
    const answer = await ask('nested', t('mcpMoreNested', caller.nickname));
    if (!answer) { return 'You were started by another agent, and the user did not allow you to start agents.'; }
    caller.mayStartToo = true;
    if (answer === 'always') { return ''; }
  }
  if ((caller.mcpStarted || 0) >= STARTS) {
    if (!await ask('starts', t('mcpMoreStarts', caller.nickname, caller.mcpStarted))) { return `You have started ${STARTS} agents, and the user did not allow more; the user has to write to your chat before you start more.`; }
    caller.mcpStarted = 0;
  }
  return '';
}

/**
 * A message the user sent from the terminal: the user's own, as typed in the tab. It sets the hop
 * counter and the caps back, joins a running turn unless it is queued (or the agent cannot take
 * it), and otherwise gets a turn whose reply reply.wait gives.
 */
function fromTerminal(target, m) {
  target.autoRelays = 0;
  userWrote(target);
  if (!m.queue && target.canSteer && ['running', 'permission'].includes(target.state)) {
    target.send(m.text);
    log('cli message in', { to: target.nickname, status: 'steered' });
    return { ok: true, data: { status: 'steered', state: target.state } };
  }
  const status = deliver(target, m.text, null, m.messageId);
  log('cli message in', { to: target.nickname, status, state: target.state });
  return { ok: true, data: { status, state: target.state } };
}

/**
 * Whether the user confirmed letting an agent act without asking: typed on a terminal, or else
 * (a script's --yes) in a dialog here, which someone must answer at the computer, unless
 * faustian.cli.unattendedAutoApprove says not to ask.
 */
async function confirmedHere(confirmed, text) {
  if (confirmed === 'typed') { return true; }
  if (confirmed !== 'yes') { return false; }
  if (vscode.workspace.getConfiguration('faustian.cli').get('unattendedAutoApprove', false)) { return true; }
  const yes = t('cliConfirmAllow');
  const pick = await Promise.race([
    vscode.window.showWarningMessage(text, { modal: true, detail: t('cliConfirmDetail') }, yes),
    // The terminal's call ends after a minute; a dialog left open that long counts as No.
    new Promise((r) => setTimeout(() => r(undefined), CONFIRM_FOR)),
  ]);
  return pick === yes;
}

/** A chat option or automatic approval set from the user's terminal (chat.option, chat.autoApprove). */
async function control(m) {
  const session = sessionNamed(m.chat);
  if (!session) { return closed(); }
  if (m.from.kind !== 'terminal') { return { ok: false, error: 'only the user can change this' }; }
  if (m.what === 'autoApprove') {
    const on = !!m.on;
    if (on && !session.autoApprove && !(await confirmedHere(m.confirmed, t('cliConfirmAutoApprove', session.nickname)))) { return { ok: false, error: 'not confirmed; nothing changed' }; }
    if (on !== !!session.autoApprove) { session.setAutoApprove(on); }
    log('auto approve', { chat: session.nickname, on, from: 'terminal' });
    return { ok: true, data: { autoApprove: !!session.autoApprove } };
  }
  const option = (session.options || []).find((o) => o.id === m.option);
  if (!option) { return { ok: false, error: `no such option: ${m.option}` }; }
  const choices = option.choices || option.options || [];
  const choice = choices.find((c) => c.value === m.value);
  if (!choice) { return { ok: false, error: `no such choice: ${m.value}` }; }
  if (modes.isAutomatic({ ...option, choices }, m.value) && !(await confirmedHere(m.confirmed, t('cliConfirmMode', session.nickname, choice.name || choice.value)))) {
    return { ok: false, error: 'not confirmed; nothing changed' };
  }
  await session.setOption(option.id, m.value);
  const now = (session.options || []).find((o) => o.id === option.id);
  log('option set', { chat: session.nickname, option: option.id, value: m.value, from: 'terminal' });
  return { ok: true, data: { option: option.id, current: now ? now.current : m.value } };
}

module.exports = { init, settings, chatInfo, attach, detach, joined, userWrote, server, note, answer, automatic, more, answered, sameWorkCharge, SAME_WORK_HOURLY, SAME_WORK_STARTS, GROUP_STARTS, GROUP_RUNNING };
