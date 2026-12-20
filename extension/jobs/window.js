// The jobs in a window: the Jobs panel, its commands, a tab that follows a run, the notices.
// The hub runs the jobs (jobs/service.js); a window shows them, sends Faustian's jobs settings and
// the accounts' usage readings, and confirms automatic approval, which only the user may do, here.
'use strict';
const vscode = require('vscode');

let deps = null;
let t = (k) => k;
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
    accounts[id] = { at: st.updatedAt || Date.now(), auth: st.auth || '', windows: (st.windows || []).map((w) => ({ name: w.name, percent: w.percent, resetsAt: w.resetsAt || null })) };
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
      item.description = r.reason || '';
      item.tooltip = [r.run, r.account || '', r.reason || ''].filter(Boolean).join('\n');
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
    if (j.last) { tip.push('', `${t(`jobOutcome.${j.last.outcome}`)}${j.last.reason ? `: ${j.last.reason}` : ''}`); }
    item.tooltip = tip.join('\n');
    item.contextValue = ['job', j.paused || !j.enabled ? 'paused' : 'active', j.autoApprove && !j.autoConfirmed ? 'unconfirmed' : ''].filter(Boolean).join(' ');
    return item;
  }
}

let tree = null;
let refreshTimer = null;
const refreshSoon = () => { clearTimeout(refreshTimer); refreshTimer = setTimeout(() => tree && tree.refresh(), 400); };

/** What the hub sends this window about jobs (remote/client.js passes them on). */
function message(m) {
  switch (m.t) {
    case 'jobsReply': { const done = replies.get(m.id); if (done) { replies.delete(m.id); done(m); } break; }
    case 'jobsChanged': refreshSoon(); break;
    case 'jobEvent': notice(m); break;
    case 'watched': case 'watchGone': case 'runPostReply': viewerMessage(m); break;
    default:
  }
}

/** A run needs the user, failed, ended or was skipped: said in this window, never with the prompt or the reply. */
async function notice(m) {
  refreshSoon();
  const open = t('jobsOpenRun');
  const node = { run: { run: m.run, outcome: m.kind === 'needsYou' ? 'needsYou' : m.kind } };
  if (m.kind === 'needsYou') {
    if (await vscode.window.showWarningMessage(t('jobNeedsYouMsg', m.name), open) === open) { openRun(node); }
  } else if (m.kind === 'failed') {
    if (await vscode.window.showErrorMessage(t('jobFailedMsg', m.name, m.reason || ''), open) === open) { openRun(node); }
  } else if (m.kind === 'done') {
    if (await vscode.window.showInformationMessage(t('jobDoneMsg', m.name), open) === open) { openRun(node); }
  } else if (m.kind === 'skipped') {
    vscode.window.setStatusBarMessage(t('jobSkippedMsg', m.name, m.reason || ''), 8000);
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
  const panel = vscode.window.createWebviewPanel('faustianRun', `⏱ ${rec.name}`, vscode.ViewColumn.Active, { enableScripts: true, retainContextWhenHidden: true });
  const v = { panel, ready: false, pending: [], rec };
  viewers.set(chatKey, v);
  panel.webview.html = deps.chatHtml(panel.webview);
  panel.onDidDispose(() => { viewers.delete(chatKey); deps.remote.toHub({ t: 'runWatch', chat: chatKey, on: false }); });
  panel.webview.onDidReceiveMessage(async (m) => {
    if (m.type === 'ready') {
      v.ready = true;
      for (const msg of v.pending.splice(0)) { panel.webview.postMessage(msg); }
      deps.remote.toHub({ t: 'runWatch', chat: chatKey, on: true });
      return;
    }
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
    if (v.ready) { v.panel.webview.postMessage(m.msg); } else { v.pending.push(m.msg); }
    return;
  }
  // The run ended (or its runner went away): the tab keeps what it shows and says so.
  v.panel.title = `⏱ ${v.rec.name} · ${t('jobRunEnded')}`;
  refreshSoon();
}

/** A tab that followed a run joins the hub again after a reload of the hub or of this window. */
function rewatch() { for (const key of viewers.keys()) { deps.remote.toHub({ t: 'runWatch', chat: key, on: true }); } }

/** An ended run: its record and transcript as a Markdown document. */
async function showTranscript(rec) {
  const lines = [`# ⏱ ${rec.name}`, '', `- ${t('jobRunLabel')}: \`${rec.run}\``, `- ${t(`jobOutcome.${rec.outcome}`)}${rec.reason ? `: ${rec.reason}` : ''}`,
    `- ${rec.trigger || ''} · ${rec.account || ''} · ${when(rec.start)} → ${when(rec.end)}`, `- ${rec.turns || 0} turns · ${rec.tokens || 0} tokens`, ''];
  if ((rec.decisions || []).length) {
    lines.push(`## ${t('jobDecisions')}`, '');
    for (const d of rec.decisions) { lines.push(`- ${d.what}: ${d.answer || '—'} (${d.by || ''}${d.rule ? `, ${d.rule}` : ''})`); }
    lines.push('');
  }
  for (const i of ((rec.transcript || {}).items || [])) {
    if (i.kind === 'user') { lines.push(`**› ${i.label || ''}**`, '', String(i.text || ''), ''); }
    if (i.kind === 'assistant' || i.kind === 'text') { lines.push(String(i.text || ''), ''); }
    if (i.kind === 'tool') { lines.push(`- \`${i.title || i.toolKind || 'tool'}\` ${i.status || ''}`); }
    if (i.kind === 'permission') { lines.push(`- ${t('jobPermissionCard')}: ${i.title || ''} → ${i.decision || '—'}`); }
    if (i.kind === 'notice' || i.kind === 'error') { lines.push(`> ${i.text || ''}`, ''); }
  }
  const doc = await vscode.workspace.openTextDocument({ language: 'markdown', content: lines.join('\n') });
  vscode.window.showTextDocument(doc, { preview: true });
}

module.exports = { request, settings, sendConfig, quota, message, JobsTree, openRun, rewatch, _setDeps: (d) => { deps = d; t = d.t; }, _replies: replies };
