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

module.exports = { request, settings, sendConfig, quota, _setDeps: (d) => { deps = d; t = d.t; }, _replies: replies };
