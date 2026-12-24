// The jobs in a window: the Jobs panel, its commands, a tab that follows a run, the notices.
// The hub runs the jobs (jobs/service.js); a window shows them, sends Faustian's jobs settings and
// the accounts' usage readings, and confirms automatic approval, which only the user may do, here.
'use strict';
const vscode = require('vscode');
const { ChatMirror, cleanView } = require('../chatview');
const { runHtml, skipReason, reasonWords } = require('./runview');

let deps = null;
let t = require('../i18n').t;
const replies = new Map();
let nextId = 1;

/** Asks the hub's jobs service (starting the hub when none runs). */
async function request(op, args = {}, timeout = 60000) {
  if (!(await deps.remote.hubReady())) { return { ok: false, error: t('remoteHubFailed') }; }
  return new Promise((resolve) => {
    const id = `j${nextId++}`;
    const timer = setTimeout(() => { replies.delete(id); resolve({ ok: false, error: t('jobsNoAnswer') }); }, timeout);
    replies.set(id, (m) => { clearTimeout(timer); resolve(m); });
    deps.remote.toHub({ t: 'jobs', id, op, args });
  });
}

/** Faustian's jobs settings (faustian.jobs.*), as the hub keeps them in ~/.faustian/jobs/settings.json. */
function settings() {
  const c = vscode.workspace.getConfiguration('faustian.jobs');
  return {
    enabled: c.get('enabled', true),
    whenClosedDefault: c.get('runWhenClosed', true),
    maxConcurrent: c.get('maxConcurrent', 2),
    perAccount: c.get('perAccount', 1),
    maxTimeoutMinutes: c.get('maxTimeoutMinutes', 240),
    dailyTokens: c.get('dailyTokens', 20000000),
    dailyCost: c.get('dailyCost', null),
    minQuotaLeft: c.get('minQuotaLeft', 25),
    maxChain: 5,
    agentsMayRun: c.get('agentsMayRun', false),
    keepAwake: c.get('keepAwake', true),
    quietHours: c.get('quietHours', ''),
    keepTranscriptsDays: c.get('keepTranscriptsDays', 90),
  };
}

function sendConfig() { deps.remote.toHub({ t: 'jobsConfig', settings: settings(), lang: deps.lang() }); }

/**
 * The accounts' usage readings, for the checks before a run starts (minQuotaLeft, fallbacks) and
 * stopAtQuota. Called after the accounts panel reads them.
 * @param {Map<string, {auth: string, windows: {name: string, percent: number, resetsAt: number|null}[], updatedAt: number|null}>} statuses
 */
function quota(statuses) {
  const accounts = {};
  for (const [id, st] of statuses) {
    if (!st) { continue; }
    accounts[id] = {
      at: st.updatedAt || Date.now(), auth: st.auth || '', windows: (st.windows || []).map((w) => ({ name: w.name, percent: w.percent, resetsAt: w.resetsAt || null })),
      // A zero balance: the account stays eligible (free models), ranked after accounts with credit.
      ...(st.balanceEmpty ? { balanceEmpty: true, balance: String(st.balance || st.plan || '').slice(0, 60) } : {}),
    };
  }
  deps.remote.toHub({ t: 'jobsQuota', accounts });
}

// ---------------------------------------------------------------- the Jobs panel

const when = (ms) => (ms ? new Date(ms).toLocaleString(deps.lang() === 'tr' ? 'tr-TR' : undefined, { dateStyle: 'short', timeStyle: 'short' }) : '');
const OUTCOME_ICON = { done: 'pass', failed: 'error', cancelled: 'circle-slash', skipped: 'debug-step-over', running: 'sync~spin', needsYou: 'bell-dot', queued: 'clock' };

class JobsTree {
  constructor() {
    this.emitter = new vscode.EventEmitter();
    this.onDidChangeTreeData = this.emitter.event;
    this.overview = null;
  }

  refresh() { this.overview = null; this.emitter.fire(); }

  async getChildren(node) {
    if (node && node.job) {
      const r = await request('jobs.history', { job: node.job.id, limit: 10 });
      return r.ok ? r.data.map((run) => ({ run })) : [];
    }
    if (node) { return []; }
    const r = await request('jobs.overview');
    if (!r.ok) { return [{ note: r.error }]; }
    this.overview = r.data;
    const top = [];
    if (r.data.alarm && r.data.alarm.note) { top.push({ note: t(r.data.alarm.note === 'noLinger' ? 'jobsNoLinger' : 'jobsBackgroundOff'), warn: true }); }
    if (r.data.pausedAll) { top.push({ note: t('jobsAllPaused') }); }
    if (!r.data.settings.enabled) { top.push({ note: t('jobsOff') }); }
    return [...top, ...r.data.jobs.map((job) => ({ job }))];
  }

  getTreeItem(node) {
    if (node.note) {
      const item = new vscode.TreeItem(node.note);
      item.iconPath = new vscode.ThemeIcon(node.warn ? 'warning' : 'info');
      item.tooltip = node.note;
      return item;
    }
    if (node.run) {
      const r = node.run;
      const item = new vscode.TreeItem(`${when(r.start || r.queued || r.end)} · ${t(`jobOutcome.${r.outcome}`)}`);
      item.description = reasonWords(r.outcome, r.reason, t);
      item.tooltip = [r.run, item.description].filter(Boolean).join('\n');
      item.iconPath = new vscode.ThemeIcon(OUTCOME_ICON[r.outcome] || 'circle-outline');
      item.contextValue = r.outcome === 'running' || r.outcome === 'needsYou' ? 'jobRun active' : 'jobRun';
      item.command = { command: 'faustian.jobs.openRun', title: t('jobsOpenRun'), arguments: [node] };
      return item;
    }
    const j = node.job;
    const item = new vscode.TreeItem(j.name, vscode.TreeItemCollapsibleState.Collapsed);
    const parts = [j.schedule || t('jobLaunched')];
    if (j.next) { parts.push(t('jobNext', when(j.next))); }
    item.description = parts.join(' · ');
    const state = j.problems.length ? 'invalid' : j.needsYou ? 'needsYou' : j.running.length ? 'running' : j.paused || !j.enabled ? 'paused' : 'ready';
    item.iconPath = new vscode.ThemeIcon({ invalid: 'error', needsYou: 'bell-dot', running: 'sync~spin', paused: 'debug-pause', ready: j.schedule ? 'clock' : 'play' }[state]);
    const tip = [`${j.name} (${j.id})`, j.folder, j.account];
    if (j.problems.length) { tip.push('', ...j.problems); }
    if (j.autoApprove && !j.autoConfirmed) { tip.push('', t('jobAutoUnconfirmed')); }
    if (j.last) { const why = reasonWords(j.last.outcome, j.last.reason, t); tip.push('', `${t(`jobOutcome.${j.last.outcome}`)}${why ? `: ${why}` : ''}`); }
    item.tooltip = tip.join('\n');
    item.contextValue = ['job', j.paused || !j.enabled ? 'paused' : 'active', j.autoApprove && !j.autoConfirmed ? 'unconfirmed' : ''].filter(Boolean).join(' ');
    return item;
  }
}

let tree = null;
let refreshTimer = null;
/** Who else shows the jobs (the shell's İşler): told when they changed, with the Jobs view. */
const changeListeners = [];
const refreshSoon = () => {
  clearTimeout(refreshTimer);
  refreshTimer = setTimeout(() => { if (tree) { tree.refresh(); } for (const fn of changeListeners) { try { fn(); } catch { /* a listener's own problem */ } } }, 400);
};
/** Calls `fn` (a moment later, once for a burst) whenever the jobs or their runs changed. */
function onChange(fn) { changeListeners.push(fn); }

/** What the hub sends this window about jobs (remote/client.js passes them on). */
function message(m) {
  switch (m.t) {
    case 'jobsReply': { const done = replies.get(m.id); if (done) { replies.delete(m.id); done(m); } break; }
    case 'jobsChanged': refreshSoon(); break;
    case 'jobsNotice': ownersNotice(m); break;
    case 'jobEvent': notice(m); break;
    case 'watched': case 'watchGone': case 'runPostReply': viewerMessage(m); break;
    default:
  }
}

/** What the last notice about an unreadable jobs/owners.json said, so that it is shown once. */
let ownersSaid = '';
/** jobs/owners.json cannot be read: the hub runs no job until it can, and says so (once; again if the reason changes). */
function ownersNotice(m) {
  if (m.what !== 'ownersUnreadable') { return; }
  const why = String(m.why || '');
  if (why === ownersSaid) { return; }
  ownersSaid = why;
  if (why) { vscode.window.showWarningMessage(t('jobsOwnersUnreadable', why.slice(0, 120))); }
}

/** A run needs the user, failed, ended or was skipped: said in this window, never with the prompt or the reply. */
async function notice(m) {
  refreshSoon();
  const open = t('jobsOpenRun');
  const node = { run: { run: m.run, outcome: m.kind === 'needsYou' ? 'needsYou' : m.kind } };
  if (m.kind === 'needsYou') {
    if (await vscode.window.showWarningMessage(t('jobNeedsYouMsg', m.name), open) === open) { openRun(node); }
  } else if (m.kind === 'failed' && /^balance:/.test(String(m.reason || ''))) {
    // Out of balance: said in plain words, with the two ways on instead of the raw error.
    const why = String(m.reason).replace(/^balance:\s*/, '');
    const free = t('jobRunFree');
    const other = t('jobRunOther');
    const pick = await vscode.window.showErrorMessage(t('jobBalanceMsg', m.name, why), free, other, open);
    if (pick === open) { openRun(node); } else if (pick === free || pick === other) { await runAgain({ job: m.job, name: m.name }, pick === free); }
  } else if (m.kind === 'failed') {
    if (await vscode.window.showErrorMessage(t('jobFailedMsg', m.name, m.reason || ''), open) === open) { openRun(node); }
  } else if (m.kind === 'done') {
    if (await vscode.window.showInformationMessage(t('jobDoneMsg', m.name), open) === open) { openRun(node); }
  } else if (m.kind === 'skipped') {
    vscode.window.setStatusBarMessage(t('jobSkippedMsg', m.name, skipReason(m.reason, t)), 8000);
  }
}

// ---------------------------------------------------------------- a run in a tab

/** chat key → { panel, ready, pending: messages before the page was ready, run } */
const viewers = new Map();
const posts = new Map();
/** What a viewer tab may do to a run: what a job's chat lets through (jobs/runner.js). */
const POSTED = new Set(['send', 'cancel', 'decide', 'unqueue', 'steerQueued']);

/**
 * Opens a run: one still going in a tab that follows it (the chat screen, fed by the hub), one
 * that ended as its transcript.
 */
async function openRun(node) {
  const runId = node && node.run && node.run.run;
  if (!runId) { return; }
  const r = await request('runs.get', { run: runId, transcript: true, limit: 200 });
  if (!r.ok) { vscode.window.showWarningMessage(r.error); return; }
  const rec = r.data;
  const chatKey = await liveChat(rec);
  if (chatKey) { viewRun(chatKey, rec); return; }
  showTranscript(rec);
}

/** The `<window>:<chat>` key of a run still going, from the chats the hub lists. */
async function liveChat(rec) {
  if (rec.outcome !== 'running') { return null; }
  const list = await request('jobs.list', {});
  const job = list.ok && list.data.find((j) => j.id === rec.job);
  const run = job && job.running.find((x) => x.run === rec.run);
  return run && run.chat && !/:$/.test(run.chat) ? run.chat : null;
}

function viewRun(chatKey, rec) {
  const there = viewers.get(chatKey);
  if (there) { there.panel.reveal(); return; }
  // A hidden tab keeps no page: what the run sent is kept here (a ChatMirror) and drawn again,
  // where it was, when the tab shows (chatview.js).
  const panel = vscode.window.createWebviewPanel('faustianRun', `⏱ ${rec.name}`, vscode.ViewColumn.Active, { enableScripts: true });
  const v = { panel, ready: false, pending: [], rec, mirror: new ChatMirror(), view: null, watching: false };
  panel.onDidChangeViewState(() => { if (!panel.visible) { v.ready = false; } });
  viewers.set(chatKey, v);
  panel.webview.html = deps.chatHtml(panel.webview);
  panel.onDidDispose(() => { viewers.delete(chatKey); deps.remote.toHub({ t: 'runWatch', chat: chatKey, on: false }); });
  panel.webview.onDidReceiveMessage(async (m) => {
    if (m.type === 'ready') {
      v.ready = true;
      v.pending = [];
      if (v.mirror.meta) { panel.webview.postMessage(v.mirror.full(v.view)); }
      if (!v.watching) { v.watching = true; deps.remote.toHub({ t: 'runWatch', chat: chatKey, on: true }); }
      return;
    }
    if (m.type === 'view') { v.view = cleanView(m); return; }
    if (m.type === 'rendered') { return; }
    if (m.type === 'copy' && typeof m.text === 'string') { await vscode.env.clipboard.writeText(m.text); return; }
    if (m.type === 'openLink' && /^https?:\/\//.test(String(m.url || ''))) { vscode.env.openExternal(vscode.Uri.parse(m.url)); return; }
    if (m.type === 'openFile' && typeof m.path === 'string') { vscode.commands.executeCommand('vscode.open', vscode.Uri.file(m.path)); return; }
    if (!POSTED.has(m.type)) { vscode.window.setStatusBarMessage(t('jobFixed'), 5000); return; }
    const answer = await postRun(chatKey, m);
    if (!answer.ok) { vscode.window.showWarningMessage(answer.error || t('jobsNoAnswer')); }
  });
}

function postRun(chatKey, msg) {
  return new Promise((resolve) => {
    const id = `p${nextId++}`;
    const timer = setTimeout(() => { posts.delete(id); resolve({ ok: false, error: t('jobsNoAnswer') }); }, 30000);
    posts.set(id, (m) => { clearTimeout(timer); resolve(m); });
    if (!deps.remote.toHub({ t: 'runPost', id, chat: chatKey, msg })) { clearTimeout(timer); posts.delete(id); resolve({ ok: false, error: t('remoteHubFailed') }); }
  });
}

function viewerMessage(m) {
  if (m.t === 'runPostReply') { const done = posts.get(m.id); if (done) { posts.delete(m.id); done(m); } return; }
  const v = viewers.get(m.chat);
  if (!v) { return; }
  if (m.t === 'watched') {
    // Kept whole here, so a page made again (the tab shown again) draws the run as it is now.
    v.mirror.apply(m.msg);
    if (v.ready) { v.panel.webview.postMessage(m.msg); }
    return;
  }
  // The run ended (or its runner went away): the tab keeps what it shows and says so.
  v.panel.title = `⏱ ${v.rec.name} · ${t('jobRunEnded')}`;
  refreshSoon();
}

/**
 * Answers a running job's permission question as its viewer tab would (the runner lets only
 * "allow once" and "reject" through): for İşler's inline card.
 */
async function answerRun(runId, item, option) {
  const r = await request('runs.get', { run: runId });
  if (!r.ok) { return r; }
  const chatKey = await liveChat(r.data);
  if (!chatKey) { return { ok: false, error: t('jobRunEnded') }; }
  const answer = await postRun(chatKey, { type: 'decide', item, option });
  refreshSoon();
  return answer;
}

/** A tab that followed a run joins the hub again after a reload of the hub or of this window. */
function rewatch() { for (const key of viewers.keys()) { deps.remote.toHub({ t: 'runWatch', chat: key, on: true }); } }

/** Ended runs open in a tab each: run id → panel. */
const records = new Map();

/** An ended run: its record and transcript on a read-only page (jobs/runview.js), not a document. */
function showTranscript(rec) {
  const there = records.get(rec.run);
  const panel = there || vscode.window.createWebviewPanel('faustianRunRecord', `⏱ ${rec.name}`, vscode.ViewColumn.Active, { enableScripts: false, enableFindWidget: true });
  if (!there) { records.set(rec.run, panel); panel.onDidDispose(() => records.delete(rec.run)); }
  panel.webview.html = runHtml(rec, { t, when, accounts: deps.accounts(), toolName: deps.toolName, cspSource: panel.webview.cspSource });
  panel.reveal();
}

// ---------------------------------------------------------------- the commands

/** The job a command is for: the panel's node, or one picked from the list. */
async function pickJob(node, placeHolder) {
  if (node && node.job) { return node.job; }
  const r = await request('jobs.list', {});
  if (!r.ok) { vscode.window.showWarningMessage(r.error); return null; }
  if (!r.data.length) { vscode.window.showInformationMessage(t('jobsNone')); return null; }
  const pick = await vscode.window.showQuickPick(r.data.map((j) => ({ label: j.name, description: j.schedule || t('jobLaunched'), detail: j.folder, job: j })), { placeHolder });
  return pick ? pick.job : null;
}

async function show(r, okText) {
  if (!r.ok) { vscode.window.showWarningMessage(r.error); return false; }
  if (okText) { vscode.window.setStatusBarMessage(okText, 4000); }
  refreshSoon();
  return true;
}

async function runJob(node) {
  const job = await pickJob(node, t('jobsPickRun'));
  if (!job) { return; }
  const r = await request('jobs.run', { job: job.id });
  if (!r.ok) { vscode.window.showWarningMessage(r.error); return; }
  if (r.data.status === 'skipped') { vscode.window.showWarningMessage(t('jobSkippedMsg', job.name, skipReason(r.data.reason, t))); return; }
  vscode.window.setStatusBarMessage(t(r.data.status === 'queued' ? 'jobQueued' : 'jobStarted', job.name), 5000);
  refreshSoon();
}

/**
 * Runs a job once more after it failed for want of balance: on a free model (`free`), or with
 * another account picked here (those with credit first). Nothing of the job itself changes.
 */
async function runAgain(job, free) {
  if (!job || !job.job) { return; }
  let args = { job: job.job, freeModel: true };
  if (!free) {
    const balance = require('../balance');
    const accounts = balance.creditFirst(deps.accounts(), (a) => balance.isEmpty(deps.statusOf ? deps.statusOf(a.id) : null));
    const pick = await vscode.window.showQuickPick(accounts.map((a) => ({ label: `${deps.toolName(a.tool)} · ${a.label}`, description: balance.line(deps.statusOf ? deps.statusOf(a.id) : null, { tool: a.tool }), id: a.id })), { placeHolder: t('jobRunOtherPick') });
    if (!pick) { return; }
    args = { job: job.job, account: pick.id };
  }
  const r = await request('jobs.run', args);
  if (!r.ok) { vscode.window.showWarningMessage(r.error); return; }
  if (r.data.status === 'skipped') { vscode.window.showWarningMessage(t('jobSkippedMsg', job.name || job.job, r.data.reason)); return; }
  vscode.window.setStatusBarMessage(t(r.data.status === 'queued' ? 'jobQueued' : 'jobStarted', job.name || job.job), 5000);
  refreshSoon();
}

/** The schedule for a new job, from a few common ones or typed as cron. */
async function pickSchedule() {
  const items = [
    { label: t('jobScheduleNone'), value: null },
    { label: t('jobScheduleWeekdays'), value: '0 9 * * 1-5' },
    { label: t('jobScheduleDaily'), value: '0 9 * * *' },
    { label: t('jobScheduleHourly'), value: '0 * * * *' },
    { label: t('jobScheduleWeekly'), value: '0 9 * * 1' },
    { label: t('jobScheduleCron'), value: 'custom' },
  ];
  const pick = await vscode.window.showQuickPick(items.map((i) => ({ ...i, description: i.value && i.value !== 'custom' ? i.value : '' })), { placeHolder: t('jobSchedulePick') });
  if (!pick) { return undefined; }
  if (pick.value !== 'custom') { return pick.value; }
  const cron = require('./cron');
  const text = await vscode.window.showInputBox({ prompt: t('jobScheduleCronPrompt'), value: '0 9 * * 1-5', validateInput: (v) => { try { cron.parse({ cron: v }); return null; } catch (err) { return err.message; } } });
  return text === undefined ? undefined : text.trim();
}

/**
 * What `faustian.jobs.new` may be given to start from (the shell's "İş olarak kaydet": the new agent
 * dialog's task, account and folder, or a past chat's): only strings of a sane size; else nothing,
 * as from the Jobs view's button.
 */
function jobDraft(from) {
  if (!from || typeof from !== 'object' || Array.isArray(from)) { return null; }
  const s = (v, max) => (typeof v === 'string' ? v.slice(0, max) : '');
  const draft = { nickname: s(from.nickname, 80), accountId: s(from.accountId, 200), cwd: s(from.cwd, 4096), prompt: s(from.prompt, 20000) };
  return draft.accountId || draft.cwd || draft.prompt || draft.nickname ? draft : null;
}

/** Makes a job: from a chat (its account, folder and last message) or from nothing. */
async function newJob(from) {
  const accounts = deps.accounts();
  if (!accounts.length) { vscode.window.showWarningMessage(t('jobsNoAccounts')); return; }
  const name = await vscode.window.showInputBox({ prompt: t('jobNamePrompt'), value: from ? from.nickname : '' });
  if (!name) { return; }
  let account = from && accounts.find((a) => a.id === from.accountId);
  if (!account) {
    const pick = await vscode.window.showQuickPick(accounts.map((a) => ({ label: `${deps.toolName(a.tool)} · ${a.label}`, account: a })), { placeHolder: t('jobAccountPick') });
    if (!pick) { return; }
    account = pick.account;
  }
  let folder = (from && from.cwd) || deps.folder();
  if (!folder) {
    const chosen = await vscode.window.showOpenDialog({ canSelectFolders: true, canSelectFiles: false, openLabel: t('jobFolderPick') });
    if (!chosen || !chosen.length) { return; }
    folder = chosen[0].fsPath;
  }
  const prompt = await vscode.window.showInputBox({ prompt: t('jobPromptPrompt'), value: from ? from.prompt : '' });
  if (!prompt) { return; }
  const schedule = await pickSchedule();
  if (schedule === undefined) { return; }
  const job = { name, account: account.id, folder, prompt, permissions: { allow: ['read'], otherwise: 'ask' }, ...(schedule ? { schedule: { cron: schedule } } : {}) };
  const r = await request('jobs.create', { job });
  if (!(await show(r, t('jobMade', name)))) { return; }
  const made = await request('jobs.get', { job: r.data.job });
  if (made.ok) {
    vscode.commands.executeCommand('vscode.open', vscode.Uri.file(made.data.file));
    wakeHint(made.data);
  }
}

/** For a scheduled job: how to wake the computer for it, which Faustian never sets itself. */
async function wakeHint(job) {
  const w = job.wake;
  if (!w) { return; }
  if (w.note === 'windowsWake') { vscode.window.showInformationMessage(t('jobWakeWindows')); return; }
  if (!w.command) { return; }
  const copy = t('jobWakeCopy');
  if (await vscode.window.showInformationMessage(t('jobWakeHint', w.command), copy) === copy) { await vscode.env.clipboard.writeText(w.command); }
}

async function confirmAuto(node) {
  const job = await pickJob(node, t('jobsPickConfirm'));
  if (!job) { return; }
  const yes = t('jobConfirmAutoYes');
  const pick = await vscode.window.showWarningMessage(t('jobConfirmAuto', job.name), { modal: true, detail: t('jobConfirmAutoDetail', job.folder, job.account) }, yes);
  if (pick !== yes) { return; }
  show(await request('jobs.confirmAuto', { job: job.id }), t('jobConfirmed', job.name));
}

async function deleteJob(node) {
  const job = await pickJob(node, t('jobsPickDelete'));
  if (!job) { return; }
  const yes = t('jobDeleteYes');
  if (await vscode.window.showWarningMessage(t('jobDeleteAsk', job.name), { modal: true, detail: t('jobDeleteDetail') }, yes) !== yes) { return; }
  show(await request('jobs.delete', { job: job.id }), t('jobDeleted', job.name));
}

async function editJob(node) {
  const job = await pickJob(node, t('jobsPickEdit'));
  if (!job) { return; }
  const r = await request('jobs.get', { job: job.id });
  if (r.ok) { vscode.commands.executeCommand('vscode.open', vscode.Uri.file(r.data.file)); } else { vscode.window.showWarningMessage(r.error); }
}

async function history(node) {
  const job = node && node.job ? node.job : null;
  const r = await request('jobs.history', { ...(job ? { job: job.id } : {}), limit: 50 });
  if (!r.ok) { vscode.window.showWarningMessage(r.error); return; }
  if (!r.data.length) { vscode.window.showInformationMessage(t('jobsNoRuns')); return; }
  const pick = await vscode.window.showQuickPick(r.data.map((x) => ({ label: `${x.name || x.job} · ${t(`jobOutcome.${x.outcome}`)}`, description: when(x.start || x.queued || x.end), detail: x.reason || '', run: x })), { placeHolder: t('jobsHistoryPick'), matchOnDetail: true });
  if (pick) { openRun({ run: pick.run }); }
}

async function cancelRun(node) {
  const runId = node && node.run && node.run.run;
  if (!runId) { return; }
  show(await request('runs.cancel', { run: runId }), t('jobCancelled'));
}

/** Goes on with an ended run's conversation in an ordinary chat tab of the same account and folder. */
async function continueRun(node) {
  const runId = node && node.run && node.run.run;
  if (!runId) { return; }
  const r = await request('runs.get', { run: runId });
  if (!r.ok) { vscode.window.showWarningMessage(r.error); return; }
  if (!r.data.sessionId || r.data.outcome === 'running') { vscode.window.showWarningMessage(t('jobCannotContinue')); return; }
  deps.resumeChat(r.data.account, r.data.sessionId, r.data.folder);
}

/** Save As Job: the chat in front becomes a launched job with its account, folder and last message. */
function saveAsJob() {
  const from = deps.frontChat();
  if (!from) { vscode.window.showInformationMessage(t('jobNoChat')); return; }
  newJob(from);
}

function activate(context, d) {
  deps = d;
  t = d.t;
  tree = new JobsTree();
  const pauseAll = async (on) => show(await request('jobs.pauseAll', { on }), t(on ? 'jobsAllPaused' : 'jobsAllResumed'));
  const setPaused = (paused) => async (node) => {
    const job = await pickJob(node, t(paused ? 'jobsPickPause' : 'jobsPickResume'));
    if (job) { show(await request(paused ? 'jobs.pause' : 'jobs.resume', { job: job.id }), t(paused ? 'jobPaused' : 'jobResumed', job.name)); }
  };
  context.subscriptions.push(
    vscode.window.registerTreeDataProvider('faustian.jobs', tree),
    vscode.commands.registerCommand('faustian.jobs.refresh', () => tree.refresh()),
    vscode.commands.registerCommand('faustian.jobs.new', (from) => newJob(jobDraft(from))),
    vscode.commands.registerCommand('faustian.jobs.run', runJob),
    vscode.commands.registerCommand('faustian.jobs.pause', setPaused(true)),
    vscode.commands.registerCommand('faustian.jobs.resume', setPaused(false)),
    vscode.commands.registerCommand('faustian.jobs.pauseAll', () => pauseAll(true)),
    vscode.commands.registerCommand('faustian.jobs.resumeAll', () => pauseAll(false)),
    vscode.commands.registerCommand('faustian.jobs.delete', deleteJob),
    vscode.commands.registerCommand('faustian.jobs.edit', editJob),
    vscode.commands.registerCommand('faustian.jobs.history', history),
    vscode.commands.registerCommand('faustian.jobs.confirmAuto', confirmAuto),
    vscode.commands.registerCommand('faustian.jobs.saveAsJob', saveAsJob),
    vscode.commands.registerCommand('faustian.jobs.openRun', openRun),
    vscode.commands.registerCommand('faustian.jobs.cancelRun', cancelRun),
    vscode.commands.registerCommand('faustian.jobs.continueRun', continueRun),
    vscode.workspace.onDidChangeConfiguration((e) => { if (e.affectsConfiguration('faustian.jobs')) { sendConfig(); refreshSoon(); } }),
  );
  d.remote.useJobs({ connected: () => { sendConfig(); rewatch(); refreshSoon(); }, message });
}

module.exports = { activate, request, settings, quota, message, JobsTree, openRun, onChange, answerRun, jobDraft, runAgain };
