// Where jobs live on disk, all under ~/.faustian/jobs (owner-only):
//   <id>.json                    one job, hand-editable; written with an atomic rename
//   state.json                   per job: paused, the last occurrence started, confirmations (the hub writes it)
//   settings.json                the faustian.jobs.* settings, as the windows last sent them
//   quota.json                   the accounts' last usage readings, as the windows last sent them
//   runs.jsonl                   one line per finished or skipped run (append-only)
//   runs/<job>/<run>.json        a run's record; transcript-<run>.jsonl beside it
//   owners.json, owners.lock     who runs a moved job (owners.js); not jobs
//   <id>.v3.json                 Faustian 3's extra fields for a job; never read as a job
// Paths are read from the home folder at each call, so tests can run in a scratch home.
const fs = require('fs');
const os = require('os');
const path = require('path');
const crypto = require('crypto');
const { validate } = require('./validate');

/** File names in the jobs folder that are not jobs. */
const RESERVED = new Set(['state', 'settings', 'quota', 'runs', 'alarm', 'owners']);
/** A file of Faustian 3 beside a job's own (`<id>.v3.json`): the job's file is `<id>.json`, and this is never one. */
const isSidecar = (name) => /\.v3\.json$/.test(name);

const DEFAULT_SETTINGS = {
  enabled: true, whenClosedDefault: true, maxConcurrent: 2, perAccount: 1, maxTimeoutMinutes: 240,
  dailyTokens: 20000000, dailyCost: null, minQuotaLeft: 25, maxChain: 5, agentsMayRun: false,
  keepAwake: true, quietHours: '', keepTranscriptsDays: 90, lang: 'en',
};

const DEFAULT_LIMITS = { timeoutMinutes: 30, maxTurns: 3, maxTokens: 3000000, maxCost: null, runsPerDay: 4, minQuotaLeft: null, stopAtQuota: 95 };
const DEFAULT_PERMISSIONS = { allow: [], deny: [], otherwise: 'ask', askMinutes: 60, afterAsk: 'reject' };

const dir = () => path.join(os.homedir(), '.faustian', 'jobs');
const file = (name) => path.join(dir(), name);

function ensureDir(d = dir()) { fs.mkdirSync(d, { recursive: true, mode: 0o700 }); }

function readJson(full, fallback) { try { return JSON.parse(fs.readFileSync(full, 'utf8')); } catch { return fallback; } }

/** Writes JSON owner-only, through a temporary file and a rename, so a reader never sees half of it. */
function writeJson(full, value) {
  ensureDir(path.dirname(full));
  const tmp = `${full}.${process.pid}.${crypto.randomBytes(3).toString('hex')}.tmp`;
  fs.writeFileSync(tmp, JSON.stringify(value, null, 2) + '\n', { mode: 0o600 });
  fs.renameSync(tmp, full);
}

// ---------------------------------------------------------------- jobs

/** A file name for a job's name: "Daily Commit Review" → "daily-commit-review", unique among `taken`. */
function slugOf(name, taken = new Set()) {
  const map = { ç: 'c', ğ: 'g', ı: 'i', ö: 'o', ş: 's', ü: 'u', İ: 'i', â: 'a', î: 'i', û: 'u' };
  let base = String(name || '').replace(/[çğıöşüİâîû]/g, (c) => map[c]).toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, '').slice(0, 56) || 'job';
  if (RESERVED.has(base)) { base = `${base}-job`; }
  let id = base;
  for (let n = 2; taken.has(id); n++) { id = `${base}-${n}`; }
  return id;
}

/**
 * Every job file: `{id, file, job, problems}`. A file that cannot be read or fails the schema is
 * listed with its problems and never runs.
 */
function listJobs(opts = {}) {
  let names = [];
  try { names = fs.readdirSync(dir()).filter((n) => n.endsWith('.json') && !isSidecar(n) && !RESERVED.has(n.slice(0, -5))).sort(); } catch { return []; }
  return names.map((name) => {
    const full = file(name);
    const id = name.slice(0, -5);
    let job = null;
    try { job = JSON.parse(fs.readFileSync(full, 'utf8')); } catch (err) { return { id, file: full, job: null, problems: [`the file is not valid JSON: ${err.message}`] }; }
    const problems = validate(job, opts);
    if (job && job.id !== id && !problems.length) { problems.push(`id: ${job.id} does not match the file name ${name}`); }
    return { id, file: full, job, problems };
  });
}

function readJob(id) { return readJson(file(`${id}.json`), null); }
function writeJob(job) { writeJson(file(`${job.id}.json`), job); }
function deleteJob(id) { try { fs.unlinkSync(file(`${id}.json`)); return true; } catch { return false; } }

/** A job with every default filled in: what a run uses. */
function normalize(job, settings = DEFAULT_SETTINGS) {
  const limits = { ...DEFAULT_LIMITS, ...(job.limits || {}) };
  if (limits.minQuotaLeft === null || limits.minQuotaLeft === undefined) { limits.minQuotaLeft = settings.minQuotaLeft; }
  limits.timeoutMinutes = Math.min(limits.timeoutMinutes, settings.maxTimeoutMinutes || 240);
  return {
    enabled: true, kind: 'agent', mode: null, model: null, effort: null, schedule: null,
    whenClosed: job.schedule ? settings.whenClosedDefault !== false : false,
    missed: 'once', missedWithinHours: 12, autoApprove: false, overlap: 'skip', fallbackAccounts: [], show: 'background', notify: ['needsYou', 'failed'],
    ...job,
    permissions: { ...DEFAULT_PERMISSIONS, ...(job.permissions || {}) },
    limits,
  };
}

/** A fingerprint of what automatic approval was confirmed for: changing any of these needs a new confirmation. */
function autoHash(job) {
  return crypto.createHash('sha256').update(JSON.stringify([job.id, job.account, job.folder, job.prompt || '', job.promptFile || '', job.mode || ''])).digest('hex').slice(0, 24);
}

// ---------------------------------------------------------------- state, settings, readings

function readState() {
  const s = readJson(file('state.json'), {});
  return { jobs: s.jobs && typeof s.jobs === 'object' ? s.jobs : {}, confirmed: s.confirmed && typeof s.confirmed === 'object' ? s.confirmed : {}, pausedAll: !!s.pausedAll };
}
function writeState(state) { writeJson(file('state.json'), state); }

function readSettings() { return { ...DEFAULT_SETTINGS, ...readJson(file('settings.json'), {}) }; }
function writeSettings(settings) { writeJson(file('settings.json'), settings); }

/** The accounts' last usage readings: `{ [account id]: {at, auth, windows: [{name, percent, resetsAt}]} }`. */
function readQuota() { return readJson(file('quota.json'), {}); }
function writeQuota(q) { writeJson(file('quota.json'), q); }

// ---------------------------------------------------------------- runs

/** A run id that sorts by time: 20261219-091500-ab12cd. */
function newRunId(now = new Date()) {
  const p = (n) => String(n).padStart(2, '0');
  return `${now.getFullYear()}${p(now.getMonth() + 1)}${p(now.getDate())}-${p(now.getHours())}${p(now.getMinutes())}${p(now.getSeconds())}-${crypto.randomBytes(3).toString('hex')}`;
}

const runDir = (jobId) => path.join(dir(), 'runs', jobId);
const recordFile = (jobId, runId) => path.join(runDir(jobId), `${runId}.json`);
const transcriptFile = (jobId, runId) => path.join(runDir(jobId), `transcript-${runId}.jsonl`);

function writeRecord(record) { writeJson(recordFile(record.job, record.run), record); }
function readRecord(jobId, runId) { return readJson(recordFile(jobId, runId), null); }

/** The record of a run by its id alone (the id does not say its job). */
function findRecord(runId) {
  if (!/^[\w-]+$/.test(String(runId))) { return null; }
  let jobs = [];
  try { jobs = fs.readdirSync(path.join(dir(), 'runs')); } catch { return null; }
  for (const jobId of jobs) { const r = readRecord(jobId, runId); if (r) { return r; } }
  return null;
}

/** One line in runs.jsonl: what the history lists. Small writes in append mode do not interleave. */
function appendRun(line) {
  ensureDir();
  fs.appendFileSync(file('runs.jsonl'), JSON.stringify(line) + '\n', { mode: 0o600 });
}

/** The history lines, oldest first; a half-written line is skipped. */
function readRuns() {
  let text = '';
  try { text = fs.readFileSync(file('runs.jsonl'), 'utf8'); } catch { return []; }
  const out = [];
  for (const line of text.split('\n')) { if (line.trim()) { try { out.push(JSON.parse(line)); } catch { /* half written */ } } }
  return out;
}

/** The short form of a record that goes into runs.jsonl. */
function lineOf(r) {
  return {
    run: r.run, job: r.job, name: r.name, trigger: r.trigger, account: r.account || null, by: r.by || null,
    queued: r.queued || null, start: r.start || null, end: r.end || null, outcome: r.outcome, reason: r.reason || '',
    turns: r.turns || 0, tokens: r.tokens || 0, cost: r.cost || null, occurrence: r.occurrence || null, attended: !!r.attended,
  };
}

/** Transcripts older than `days` days are removed; the records stay. */
function pruneTranscripts(days, now = Date.now()) {
  let removed = 0;
  let jobs = [];
  try { jobs = fs.readdirSync(path.join(dir(), 'runs')); } catch { return 0; }
  for (const jobId of jobs) {
    let names = [];
    try { names = fs.readdirSync(runDir(jobId)); } catch { continue; }
    for (const name of names.filter((n) => n.startsWith('transcript-'))) {
      const full = path.join(runDir(jobId), name);
      try { if (now - fs.statSync(full).mtimeMs > days * 86400000) { fs.unlinkSync(full); removed++; } } catch { /* gone */ }
    }
  }
  return removed;
}

module.exports = {
  dir, file, ensureDir, readJson, writeJson, slugOf, listJobs, readJob, writeJob, deleteJob, normalize, autoHash, RESERVED,
  isSidecar, readState, writeState, readSettings, writeSettings, readQuota, writeQuota, DEFAULT_SETTINGS, DEFAULT_LIMITS, DEFAULT_PERMISSIONS,
  newRunId, runDir, recordFile, transcriptFile, writeRecord, readRecord, findRecord, appendRun, readRuns, lineOf, pruneTranscripts,
};
