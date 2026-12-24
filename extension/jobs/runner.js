// A job's run: a chat without a window. The hub starts one runner per run (its own process, so a
// run that hangs or crashes takes only itself with it, and the hub can kill it):
//   ELECTRON_RUN_AS_NODE=1 <editor> jobs/runner.js <record file>
// It joins the hub like a window (`role: 'runner'`) and registers one chat, so the phone, the CLI,
// MCP clients and a window's viewer tab follow and steer it as any chat. It starts the agent the
// way a tab does (core/agents.js), applies the job's permission rules and limits, and at the end
// writes the run's record, its transcript and its line in runs.jsonl.
const fs = require('fs');
const os = require('os');
const net = require('net');
const path = require('path');
const crypto = require('crypto');
const { spawn } = require('child_process');
const platform = require('../platform');
const { lineReader } = require('../remote/lines');
const pages = require('../remote/pages');
const i18n = require('../i18n');
const { AgentSession } = require('../session');
const agents = require('../core/agents');
const mcp = require('../mcp');
const tokenlog = require('../tokenlog');
const { compact, transcript } = require('../link/transcript');
const store = require('./store');
const policy = require('./policy');

const RECORD = process.argv[2];
const SOCK = platform.hubSocket();
/** After a cancel, how long the agent has to end its turn before it is killed. */
const KILL_AFTER = Number(process.env.FAUSTIAN_JOBS_KILL_MS) || 30000;
/** How often the account's usage is looked at while a run goes on (stopAtQuota). */
const QUOTA_EVERY = Number(process.env.FAUSTIAN_JOBS_QUOTA_MS) || 5 * 60000;
const JOB_NOTE = 'This is an unattended job: nobody is watching this chat while it runs. Do the task, then end your turn. If you could not do the task, end your reply with a last line `OUTCOME: failed: <reason>`.';

let record = null;
let job = null;
let session = null;
let conn = null;
let following = false;
let finished = false;
let ended = null;
const chatId = crypto.randomUUID();
const chatToken = crypto.randomBytes(24).toString('base64url');
const timers = [];
const decisions = [];
let turns = 0;
let tokens = 0;
let cost = null;
let lastStop = '';
let lastReply = '';
let attended = false;
let needsYou = false;
let stopWhy = null; // { outcome, reason } set by a timeout, a cap or a cancel before the turn ends
let balanceWhy = ''; // the provider's words when a turn failed for want of balance or credit (balance.js)

function log(what, data) {
  try { fs.appendFileSync(path.join(os.homedir(), '.faustian', 'remote', 'hub.log'), `${new Date().toISOString()} runner ${what}${data ? ' ' + JSON.stringify(data) : ''}\n`, { mode: 0o600 }); } catch { /* ignore */ }
}

// ---------------------------------------------------------------- the hub

function send(msg) { if (conn && !conn.destroyed) { try { conn.write(JSON.stringify(msg) + '\n'); } catch { /* gone */ } } }

function chatEntry() {
  const s = session;
  const account = record.accountCard || {};
  return {
    id: chatId,
    sessionId: s ? s.sessionId : '',
    nickname: job.name,
    tool: account.tool || '',
    toolName: (agents.TOOLS[account.tool] || {}).name || account.tool || '',
    accountLabel: account.label || record.account,
    color: account.color || '',
    cwd: record.folder,
    project: path.basename(record.folder),
    title: `⏱ ${job.name}`,
    state: ended ? 'ended' : s ? s.state : 'starting',
    autoApprove: !!record.autoApprove,
    automatic: !!record.autoApprove,
    options: s ? (s.options || []).map((o) => ({ id: o.id, category: o.category, current: o.current || '', choices: (o.choices || []).map((c) => ({ value: c.value, name: c.name })) })) : [],
    lastActivity: Date.now(),
    job: job.id,
    run: record.run,
    needsYou,
  };
}

let chatsTimer = null;
function sendChats(now) {
  if (now) { clearTimeout(chatsTimer); chatsTimer = null; send({ t: 'chats', list: [chatEntry()] }); return; }
  if (chatsTimer) { return; }
  chatsTimer = setTimeout(() => { chatsTimer = null; send({ t: 'chats', list: [chatEntry()] }); }, 200);
}

/** Joins the hub (starting it when none runs, as a window would); joins again when it goes away. */
function connect(attempt = 0) {
  const s = net.connect(SOCK);
  s.once('connect', () => {
    conn = s;
    s.write(JSON.stringify({ t: 'hello', role: 'runner', label: `⏱ ${job.name}`, run: { run: record.run, job: job.id, account: record.account, folder: record.folder, pid: process.pid, start: record.start, trigger: record.trigger } }) + '\n');
    send({ t: 'chats', list: [chatEntry()] });
    send({ t: 'chatToken', chat: chatId, token: chatToken });
    if (ended) { send({ t: 'runEnd', run: record.run, job: job.id, line: store.lineOf(ended) }); }
  });
  s.on('data', lineReader((line) => {
    let m; try { m = JSON.parse(line); } catch { return; }
    onHub(m).catch((err) => log('message failed', { run: record.run, error: err.message }));
  }));
  s.on('error', () => {});
  s.on('close', () => {
    const was = conn === s;
    if (was) { conn = null; following = false; }
    if (ended && was) { return; }
    // The hub was replaced or stopped: the run goes on, and joins the next one.
    const wait = Math.min(500 * 2 ** Math.min(attempt, 4), 8000);
    if (!was && attempt === 3) { startHub(); }
    setTimeout(() => connect(was ? 0 : attempt + 1), wait).unref();
  });
}

function startHub() {
  try {
    const child = spawn(process.execPath, [path.join(__dirname, '..', 'remote', 'hub.js')], { env: { ...process.env, ELECTRON_RUN_AS_NODE: '1' }, detached: true, stdio: 'ignore', windowsHide: true });
    child.unref();
    log('hub started by a runner', { run: record.run });
  } catch { /* the next try starts one */ }
}

async function onHub(m) {
  if (m.t === 'follow') { following = !!m.on; if (following) { flush(true); } return; }
  if (m.t !== 'request') { return; }
  const answer = await reply(m).catch((err) => ({ ok: false, error: err.message }));
  send({ t: 'reply', id: m.id, ...answer });
}

const no = (error) => ({ ok: false, error });

/** What the hub asks of this run's chat, as a window answers for its chats. */
async function reply(m) {
  if (m.chat && m.chat !== chatId) { return no(i18n.t('remoteNoChat')); }
  if (!session) { return no(i18n.t('jobStarting')); }
  switch (m.kind) {
    case 'full': return { ok: true, data: { type: 'update', full: true, ...snapshot(true) } };
    case 'tail': return { ok: true, data: pages.tailOf(snapshot(true), m.n) };
    case 'earlier': { const page = pages.pageBefore(session.items, m.before, m.n); return page ? { ok: true, data: page } : no('gone'); }
    case 'transcript': return { ok: true, data: transcript(session, m) };
    case 'post': return post(m.msg || {}, m.device ? `phone ${m.device}` : m.by || 'phone');
    case 'decide': {
      if (!m.from || (m.from.kind !== 'client' && m.from.kind !== 'terminal')) { return no('agents cannot answer permission questions'); }
      const item = session.items.find((i) => i.id === m.item && i.kind === 'permission');
      if (!item) { return no('no such permission question'); }
      if (item.decision) { return no(`already answered: ${item.decision}`); }
      const option = (item.options || []).find((o) => o.id === m.option);
      if (!option) { return no('no such option'); }
      if (!['allow_once', 'reject_once'].includes(option.kind)) { return no('a job\'s cards are answered once: "allow once" or "reject"'); }
      answered(item, option, m.from.kind === 'terminal' ? 'terminal' : `client ${m.from.name || ''}`.trim());
      return { ok: true, data: { chat: job.name, decision: item.decision, kind: option.kind } };
    }
    case 'message': {
      if (ended || !['idle', 'running', 'permission', 'starting'].includes(session.state)) { return no(i18n.t('lUnreachable', job.name)); }
      attend(m.from ? m.from.kind : 'link');
      const label = m.from && m.from.kind === 'chat' ? `${m.from.nickname} → ${job.name}` : m.from && m.from.kind === 'client' ? m.from.name : null;
      const busy = session.state !== 'idle';
      session.send(m.text, {
        label: label || undefined,
        onDone: m.messageId ? (text) => send({ t: 'done', messageId: m.messageId, reply: text, state: session.state }) : undefined,
        onFail: m.messageId ? (why) => send({ t: 'done', messageId: m.messageId, reply: `Not delivered: ${why}`, state: 'failed' }) : undefined,
      });
      return { ok: true, data: { status: busy ? 'queued' : 'sent', state: session.state } };
    }
    case 'deliver': session.send(i18n.t('relayReply', m.from, m.reply, m.text), { label: `${m.from} → ${job.name}` }); return { ok: true };
    case 'outgoing': return { ok: true, data: { nickname: job.name, toolName: chatEntry().toolName, hops: 0 } };
    case 'stop': case 'cancelRun': {
      stop('cancelled', m.by ? `by ${m.by}` : 'by someone');
      return { ok: true, data: { state: 'ended' } };
    }
    case 'reach': return no(i18n.t('jobNoQuestions'));
    case 'control': case 'startAgent': case 'setOption': return no(i18n.t('jobFixed'));
    default: return no('not for a job\'s chat');
  }
}

/** A post from a chat screen (a phone, a window's viewer tab): what a job's chat lets through. */
async function post(msg, by) {
  switch (msg.type) {
    case 'send':
      if (typeof msg.text !== 'string' || !msg.text.trim()) { return no('empty'); }
      attend(by);
      session.send(msg.text);
      return { ok: true };
    case 'cancel': stop('cancelled', `by ${by}`); return { ok: true };
    case 'decide': {
      const item = session.items.find((i) => i.id === msg.item && i.kind === 'permission');
      const option = item && (item.options || []).find((o) => o.id === msg.option);
      if (!item || !option || item.decision) { return no('no such permission question'); }
      if (option.kind === 'allow_always' || option.kind === 'reject_always') { return no('a job\'s cards are answered once'); }
      answered(item, option, by);
      return { ok: true };
    }
    case 'unqueue': if (Number.isInteger(msg.index)) { session.queued.splice(msg.index, 1); session.onChange(); } return { ok: true };
    case 'steerQueued': session.steerQueued(msg.index); return { ok: true };
    default: return no(i18n.t('jobFixed'));
  }
}

/** Someone wrote to the run: from now on its cards wait for a person, and the record says so. */
function attend(by) {
  if (!attended) { attended = true; log('attended', { run: record.run, by }); session.append({ kind: 'notice', text: i18n.t('jobAttended') }); }
}

function answered(item, option, by) {
  const entry = decisions.find((d) => d.item === item.id);
  if (entry) { entry.answer = option.kind; entry.by = by; } else { decisions.push({ item: item.id, what: item.title, verdict: 'asked', answer: option.kind, by, at: Date.now() }); }
  session.decide(item.id, option.id);
  if (!session.items.some((i) => i.kind === 'permission' && !i.decision)) { setNeedsYou(false); }
  log('permission answered', { run: record.run, by, kind: option.kind });
}

function setNeedsYou(on) {
  if (needsYou === on) { return; }
  needsYou = on;
  send({ t: 'runState', run: record.run, needsYou: on });
  sendChats(true);
}

// ---------------------------------------------------------------- the chat's updates

let flushTimer = null;
function snapshot(full) {
  const snap = session.snapshot(full);
  snap.meta.job = { id: job.id, name: job.name, run: record.run, needsYou, attended };
  return snap;
}
function flush(full) {
  flushTimer = null;
  if (!session) { return; }
  const update = snapshot(full);
  session.dirty.clear();
  if (following) { send({ t: 'update', chat: chatId, msg: { type: 'update', full: !!full, ...update } }); }
  sendChats(false);
}
function changed() { if (!flushTimer) { flushTimer = setTimeout(() => flush(false), 60); } }

// ---------------------------------------------------------------- the prompt

const pad = (n) => String(n).padStart(2, '0');
const day = (d) => `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;

/** The prompt with its placeholders filled; input from outside is wrapped as data. */
function promptText() {
  let text = job.prompt || '';
  if (job.promptFile) { text = fs.readFileSync(path.resolve(record.folder, platform.expandHome(job.promptFile)), 'utf8'); }
  const now = new Date(record.start);
  const input = record.input ? String(record.input) : '';
  const wrapped = !input ? '' : record.inputTrusted ? input : i18n.t('jobInputWrap', record.inputFrom || 'outside', input);
  const values = {
    date: day(now),
    yesterday: day(new Date(now.getTime() - 86400000)),
    now: `${day(now)} ${pad(now.getHours())}:${pad(now.getMinutes())}`,
    lastRun: record.lastRun ? new Date(record.lastRun).toISOString() : '',
    input: wrapped,
    job: job.name,
  };
  const used = /\{\{\s*input\s*\}\}/.test(text);
  text = text.replace(/\{\{\s*(\w+)\s*\}\}/g, (all, k) => (Object.prototype.hasOwnProperty.call(values, k) ? values[k] : all));
  if (input && !used) { text += `\n\n${wrapped}`; }
  // An agent that takes no system note gets the job's line after the prompt.
  const note = (session.capabilities.sessionCapabilities || {}).systemPrompt;
  if (!note) { text += `\n\n${JOB_NOTE}`; }
  return text;
}

/** The agent's own options (mode, model, effort) as the job names them; a value it does not offer fails the run. */
async function setOptions() {
  // A run asked for on a free model (after a balance failure) keeps the free model the session picked.
  const model = record.freeModel ? '' : job.model;
  const wanted = [['mode', job.mode, (o) => o.category === 'mode' || /mode/i.test(o.id)], ['model', model, (o) => o.category === 'model' || /model/i.test(o.id)], ['effort', job.effort, (o) => /thought|effort|reason/i.test(`${o.category} ${o.id}`)]];
  for (const [name, value, isIt] of wanted) {
    if (!value) { continue; }
    const option = session.options.find(isIt);
    const choice = option && option.choices.find((c) => c.value === value || c.name.toLowerCase() === String(value).toLowerCase());
    if (!choice) { return `${name}: ${value} is not offered by this agent now`; }
    if (option.current === choice.value) { continue; }
    await session.setOption(option.id, choice.value);
    const after = session.options.find((o) => o.id === option.id);
    if (!after || after.current !== choice.value) { return `${name}: the agent did not take ${value}`; }
  }
  return '';
}

// ---------------------------------------------------------------- limits and the end

/** The account's highest usage percent in its last reading, or null when there is none. */
function quotaPercent(accountId) {
  const r = store.readQuota()[accountId];
  if (!r || !Array.isArray(r.windows)) { return null; }
  const now = Date.now();
  const live = r.windows.filter((w) => typeof w.percent === 'number' && (!w.resetsAt || w.resetsAt > now));
  return live.length ? Math.max(...live.map((w) => w.percent)) : null;
}

/** Stops the run from outside the turn (a timeout, a cap, a cancel): cancel, then kill if it will not end. */
function stop(outcome, reason) {
  if (finished || stopWhy) { return; }
  stopWhy = { outcome, reason };
  log('stopping', { run: record.run, outcome, reason });
  if (!session || !['running', 'permission'].includes(session.state)) { finish(outcome, reason); return; }
  session.append({ kind: 'notice', text: i18n.t('jobStopping', reason) });
  session.cancel();
  // A turn that ends after the cancel finishes the run (see onTurnEnd); one that does not is killed.
  timers.push(setTimeout(() => finish(outcome, reason), KILL_AFTER));
}

/** The outcome of the last turn: the agent's own `OUTCOME:` line, or how the turn stopped. */
function turnOutcome() {
  if (lastStop === 'end_turn') {
    const lastLine = lastReply.trim().split('\n').filter((l) => l.trim()).pop() || '';
    const m = /^\**OUTCOME:\s*failed\b:?\s*(.*?)\**$/i.exec(lastLine.trim());
    return m ? { outcome: 'failed', reason: `the agent: ${m[1] || 'failed'}`.slice(0, 300) } : { outcome: 'done', reason: '' };
  }
  if (lastStop === 'cancelled') { return { outcome: 'cancelled', reason: '' }; }
  // Out of balance or credit: said as such, so the run's page offers a free model or another account.
  if (balanceWhy) { return { outcome: 'failed', reason: `balance: ${balanceWhy}` }; }
  return { outcome: 'failed', reason: lastStop || 'the turn ended in an error' };
}

function onTurnEnd(reply) {
  lastReply = reply;
  if (finished) { return; }
  if (stopWhy) { finish(stopWhy.outcome, stopWhy.reason); return; }
  const lim = job.limits;
  if (lim.maxTokens && tokens > lim.maxTokens) { finish('failed', `maxTokens: ${tokens} tokens`); return; }
  if (lim.maxCost !== null && lim.maxCost !== undefined && cost && cost.amount > lim.maxCost) { finish('failed', `maxCost: ${cost.amount.toFixed(2)} ${cost.currency}`); return; }
  // More messages waiting (someone wrote while it ran): they go, within maxTurns.
  if (session.queued.length) {
    if (turns >= lim.maxTurns) { finish('failed', `maxTurns: ${turns}`); }
    return;
  }
  const r = turnOutcome();
  finish(r.outcome, r.reason);
}

/** Ends the run once: the agent is closed, the record and transcript written, the hub told. */
function finish(outcome, reason) {
  if (finished) { return; }
  finished = true;
  for (const t of timers) { clearTimeout(t); }
  if (session) { session.close(); }
  const end = Date.now();
  ended = {
    ...record, outcome, reason: String(reason || '').slice(0, 500), end, turns, tokens, cost,
    sessionId: session ? session.sessionId : '', nickname: job.name, attended, decisions,
    reply: lastReply.slice(-20000),
  };
  // Faustian 3 owns the jobs' records now: a run that was still going is not written down here, and the user is told.
  const keep = require('../ownerguard').allow('jobRun');
  if (!keep) {
    log('run result not written: the data folder is managed by Faustian 3', { run: record.run, job: job.id });
    // This process has no window to say so: a line for the next window to show (notices.js).
    require('../notices').add({ kind: 'jobRunNotRecorded', job: job.id, name: String(job.name || job.id).slice(0, 80), run: record.run, outcome, reason: String(reason || '').slice(0, 200) });
  }
  try { if (keep) { store.writeRecord(ended); } } catch (err) { log('record not written', { run: record.run, error: err.message }); }
  try {
    if (!keep) { throw new Error('not kept'); }
    const lines = session ? session.items.map((i, n) => JSON.stringify(compact(i, n, 4000))).join('\n') + '\n' : '';
    fs.writeFileSync(store.transcriptFile(job.id, record.run), lines, { mode: 0o600 });
  } catch { /* the record is what counts */ }
  try { if (keep) { store.appendRun(store.lineOf(ended)); } } catch { /* the record is still there */ }
  log('run ended', { run: record.run, job: job.id, outcome, reason: String(reason || '').slice(0, 120), turns, tokens });
  sendChats(true);
  send({ t: 'runEnd', run: record.run, job: job.id, line: store.lineOf(ended) });
  // The hub hears of the end before the chat goes; then the process ends.
  setTimeout(() => { if (conn) { conn.end(); } process.exit(0); }, conn ? 400 : 0);
}

// ---------------------------------------------------------------- start

function permissionRules() {
  const perms = job.permissions;
  return (call) => {
    // Written to by someone: later cards wait for a person.
    if (attended) { return null; }
    const d = policy.decide(perms, call, record.folder);
    const what = policy.summary(call, record.folder);
    if (d.verdict === 'allow') { decisions.push({ what, verdict: 'allow', rule: d.rule, answer: 'allow_once', by: 'policy', at: Date.now() }); return { answer: 'allow', label: i18n.t('jobAllowedBy', d.rule) }; }
    if (d.verdict === 'deny') { decisions.push({ what, verdict: 'deny', rule: d.rule, answer: 'reject_once', by: 'policy', at: Date.now() }); return { answer: 'reject', label: i18n.t('jobDeniedBy', d.rule) }; }
    if (perms.otherwise === 'reject') { decisions.push({ what, verdict: 'unlisted', answer: 'reject_once', by: 'policy', at: Date.now() }); return { answer: 'reject', label: i18n.t('jobNotListed') }; }
    if (perms.otherwise === 'fail') {
      decisions.push({ what, verdict: 'unlisted', answer: 'fail', by: 'policy', at: Date.now() });
      setImmediate(() => stop('failed', `permission not listed: ${what}`));
      return { answer: 'reject', label: i18n.t('jobNotListed') };
    }
    return null;
  };
}

/** A card waits for a person: the run needs you; after askMinutes it is answered as the job says. */
function onPermission(item, call) {
  const what = policy.summary(call, record.folder);
  if (!decisions.some((d) => d.item === item.id)) { decisions.push({ item: item.id, what, verdict: attended ? 'attended' : 'unlisted', answer: null, by: null, at: Date.now() }); }
  setNeedsYou(true);
  log('needs you', { run: record.run, job: job.id, kind: policy.kindOf(call) });
  if (attended) { return; }
  const minutes = job.permissions.askMinutes;
  timers.push(setTimeout(() => {
    if (item.decision || finished) { return; }
    log('nobody answered', { run: record.run, after: job.permissions.afterAsk });
    const entry = decisions.find((d) => d.item === item.id);
    if (job.permissions.afterAsk === 'fail') {
      if (entry) { entry.answer = 'fail'; entry.by = 'timeout'; }
      stop('failed', `nobody answered: ${what}`);
      return;
    }
    const reject = item.options.find((o) => o.kind === 'reject_once');
    if (entry) { entry.answer = 'reject_once'; entry.by = 'timeout'; }
    if (reject) { session.decide(item.id, reject.id); } else { session.cancel(); }
    item.decision = i18n.t('jobAskTimedOut');
    session.touch(item);
    if (!session.items.some((i) => i.kind === 'permission' && !i.decision)) { setNeedsYou(false); }
  }, minutes * 60000));
}

async function main() {
  record = store.readJson(RECORD, null);
  if (!record) { process.exit(1); }
  job = record.definition;
  i18n.setLanguage(record.lang || 'en');
  record.pid = process.pid;
  connect();
  const account = agents.readAccounts().find((a) => a.id === record.account);
  if (!account) { finish('failed', `account: no account ${record.account}`); return; }
  record.accountCard = { id: account.id, tool: account.tool, label: account.label, color: account.color || '' };
  let command;
  try {
    // Tests run a stand-in agent (test/stub-agent.js) instead of a real one.
    command = process.env.FAUSTIAN_TEST_AGENT
      ? { executable: process.execPath, args: [process.env.FAUSTIAN_TEST_AGENT], env: { ELECTRON_RUN_AS_NODE: '1', STUB_AGENT_TOOL: account.tool } }
      : agents.commandFor(account);
  } catch (err) { finish('failed', `the agent could not start: ${err.message}`); return; }
  command.env = { ...command.env, FAUSTIAN_CHAT_TOKEN: chatToken, FAUSTIAN_CHAT: chatId, FAUSTIAN_JOB: job.id, FAUSTIAN_RUN: record.run };
  AgentSession.log = (what, data) => log(what, { run: record.run, ...(data || {}) });
  // The account's balance as the windows last read it (quota.json): with a zero balance, or on a run
  // asked for on a free model, the chat starts on the free model the agent offers (session.js).
  AgentSession.balanceOf = (acc) => {
    const r = store.readQuota()[acc.id] || null;
    return record.freeModel ? { ...(r || {}), balanceEmpty: true } : r;
  };
  AgentSession.systemNote = () => JOB_NOTE;
  // The agent gets its MCP servers as in a tab, Faustian's own with this chat's token. Servers that
  // need a sign-in are not asked for: there is nobody to sign in.
  mcp.setBuiltin({ name: 'faustian', command: process.execPath, args: [path.join(__dirname, '..', 'mcp-server', 'server.js')] });
  const builtin = { name: 'faustian', command: process.execPath, args: [path.join(__dirname, '..', 'mcp-server', 'server.js')], env: [{ name: 'ELECTRON_RUN_AS_NODE', value: '1' }, { name: 'FAUSTIAN_CHAT_TOKEN', value: chatToken }] };
  AgentSession.mcpFor = (acc, cwd, caps) => { try { return mcp.forSession(acc, cwd, caps, agents.nativeMcp(acc), { path: agents.SEARCH_PATH, builtin }); } catch { return []; } };
  session = new AgentSession({ account, nickname: job.name, cwd: record.folder, command });
  session.autoApprove = !!record.autoApprove;
  session.policy = record.autoApprove ? null : permissionRules();
  session.onPermission = onPermission;
  session.onBalance = (item) => { balanceWhy = String((item && item.reason) || 'no balance or credit left').slice(0, 300); log('balance used up', { run: record.run }); };
  session.elicitation = (params) => { session.append({ kind: 'notice', text: i18n.t('jobNoSignIn', String((params && params.message) || '')) }); return Promise.resolve({ action: 'decline' }); };
  session.onOpenUrl = () => false;
  session.onChange = changed;
  session.onTurnUsage = (turn) => {
    turns++;
    lastStop = turn.stop;
    const t = tokenlog.tokensOf(turn.usage, turn.quota);
    tokens += (t && t.total) || 0;
    if (turn.cost) { cost = { amount: ((cost && cost.amount) || 0) + turn.cost.amount, currency: turn.cost.currency }; }
    if (turn.stop !== 'error') {
      tokenlog.record({ account: account.id, accountName: `${(agents.TOOLS[account.tool] || {}).name || account.tool} · ${account.label}`, tool: account.tool, tab: `⏱ ${job.name}`, nickname: job.name, chat: session.sessionId, cwd: record.folder, model: session.modelName() || null, stop: turn.stop, ms: turn.ms, tokens: t, cost: turn.cost, job: job.id, run: record.run });
    }
  };
  session.onTurnEnd = onTurnEnd;
  session.onSessionId = () => sendChats(true);
  const exited = session.exited.bind(session);
  session.exited = (code, stderr) => { exited(code, stderr); if (!finished && !stopWhy) { lastStop = 'exited'; finish('failed', balanceWhy ? `balance: ${balanceWhy}` : `the agent exited (${code})${stderr ? `: ${String(stderr).trim().split('\n').pop().slice(0, 200)}` : ''}`); } };

  timers.push(setTimeout(() => stop('failed', `timeout: ${job.limits.timeoutMinutes} min`), job.limits.timeoutMinutes * 60000));
  timers.push(setInterval(() => {
    const pct = quotaPercent(account.id);
    if (pct !== null && pct >= job.limits.stopAtQuota) { stop('failed', `quota: ${Math.round(pct)}% used`); }
  }, QUOTA_EVERY));

  log('run started', { run: record.run, job: job.id, account: account.id, trigger: record.trigger });
  try { await session.connect(); } catch (err) { finish('failed', `the agent could not start: ${err.message}`); return; }
  await session.open();
  if (finished) { return; }
  if (session.state !== 'idle') { finish('failed', 'the agent could not open a chat'); return; }
  const bad = await setOptions();
  if (bad) { finish('failed', bad); return; }
  let text;
  try { text = promptText(); } catch (err) { finish('failed', `promptFile: ${err.message}`); return; }
  if (stopWhy) { finish(stopWhy.outcome, stopWhy.reason); return; }
  session.send(text, { label: `⏱ ${job.name}` });
}

process.on('SIGTERM', () => { stop('cancelled', 'stopped'); setTimeout(() => finish('cancelled', 'stopped'), 2000); });
process.on('uncaughtException', (err) => { log('runner failed', { run: record && record.run, error: String(err && err.stack || err).slice(0, 400) }); if (record && job) { finish('failed', `the runner failed: ${err.message}`); } else { process.exit(1); } });
main();
