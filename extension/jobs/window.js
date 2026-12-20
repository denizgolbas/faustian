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

module.exports = { request, settings, sendConfig, quota, message, JobsTree, _setDeps: (d) => { deps = d; t = d.t; }, _replies: replies };
