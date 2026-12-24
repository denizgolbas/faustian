// The hub's side of jobs (see docs/plans/jobs.md): the one place that decides what runs. It reads
// the job files, keeps the scheduler's timer, checks a run before it starts (paused, overlap, runs
// per day, daily caps, the account's quota with fallbacks, concurrency), starts a runner process
// per run (jobs/runner.js), follows the runs to their end, notifies, keeps the computer awake
// while runs are active, and keeps the alarm clock (jobs/alarm.js) in step with the jobs.
// Link operations (jobs.*, runs.*), the windows' Jobs panel and the phone all come through here.
const fs = require('fs');
const path = require('path');
const { spawn } = require('child_process');
const platform = require('../platform');
const store = require('./store');
const scheduler = require('./scheduler');
const alarm = require('./alarm');
const policy = require('./policy');
const owners = require('./owners');
const { readAccounts } = require('../core/agents');

const RUNNER = path.join(__dirname, 'runner.js');
/** How long a run waits for a free slot before it is skipped as busy. */
const WAIT_FOR_SLOT = Number(process.env.FAUSTIAN_JOBS_WAIT_MS) || 30 * 60000;
const OPS = new Set(['jobs.list', 'jobs.get', 'jobs.create', 'jobs.update', 'jobs.delete', 'jobs.run', 'jobs.pause', 'jobs.resume', 'jobs.history', 'runs.get', 'runs.cancel', 'runs.wait']);
const AUTOMATIC_MODE = /bypass|yolo|full|dont.?ask|never|danger/i;

/**
 * @param {{windows: () => Map, toWindow: Function, toWindows: Function, ask: Function, log: Function}} hub
 */
function create(hub) {
  let entries = []; // store.listJobs(): {id, file, job, problems}
  let settings = store.readSettings();
  let state = store.readState();
  /** Runs started and not ended: run id → {run, jobId, name, account, folder, writing, pid, start, needsYou, win, child}. */
  const active = new Map();
  /** Runs waiting for a slot, in order. */
  let queue = [];
  /** Who waits for a run's end: run id → [resolve]. */
  const waiters = new Map();
  let minuteTimer = null;
  let watchTimer = null;
  let awake = null;
  let alarmStatus = { installed: false, active: false, note: '' };
  // Asking the system about the alarm runs a command and waits for it: asked at most once a minute.
  let alarmStatusAt = 0;
  const alarmNow = () => {
    if (Date.now() - alarmStatusAt > 60000) { alarmStatus = alarm.status(); alarmStatusAt = Date.now(); }
    return alarmStatus;
  };
  let stopped = false;

  const log = (what, data) => hub.log(`jobs: ${what}`, data);
  const realWindows = () => [...hub.windows().values()].filter((w) => !w.runner);
  const changed = () => { for (const w of realWindows()) { hub.toWindow(w, { t: 'jobsChanged' }); } };

  // ------------------------------------------------------------ the jobs

  function load() {
    const accounts = readAccounts();
    entries = store.listJobs({ accounts: accounts.length ? accounts : undefined });
    return entries;
  }
  const valid = () => entries.filter((e) => !e.problems.length).map((e) => ({ id: e.id, job: store.normalize(e.job, settings) }));
  /**
   * Whose jobs these are (jobs/owners.js): read at each use. Jobs moved to the Faustian Preview, or
   * whose owner cannot be told, are not run here; `valid` stays every valid job, for the lists.
   */
  let ownersSaid = '';
  const sayOwners = (w) => hub.toWindow(w, { t: 'jobsNotice', what: 'ownersUnreadable', why: ownersSaid });
  const ownership = () => {
    const found = owners.read(store.dir());
    const said = found.state === 'unreadable' ? found.why : '';
    if (said !== ownersSaid) {
      ownersSaid = said;
      if (said) { log('owners.json is not understood: no job runs here until it is', { why: said }); }
      // Never silent: the windows are told once (and again, with nothing, when it is readable). A window
      // that joins later is told when it says hello (jobsConfig).
      for (const w of realWindows()) { sayOwners(w); }
    }
    return found;
  };
  const validOwned = (found = ownership()) => valid().filter((v) => owners.mine(found, v.id));
  const stateOf = (id) => state.jobs[id] || (state.jobs[id] = {});
  function saveState() { try { store.writeState(state); } catch (err) { log('state not written', { error: err.message }); } }

  /** A job by id, by name (any case), or by a unique prefix of either; two matches is an error naming both. */
  function find(handle) {
    const h = String(handle || '').trim().toLowerCase();
    if (!h) { return { error: 'a job is needed' }; }
    let hits = entries.filter((e) => e.id === h);
    if (!hits.length) { hits = entries.filter((e) => e.job && String(e.job.name || '').toLowerCase() === h); }
    if (!hits.length) { hits = entries.filter((e) => e.id.startsWith(h) || (e.job && String(e.job.name || '').toLowerCase().startsWith(h))); }
    if (!hits.length) { return { error: `no job named ${handle}` }; }
    if (hits.length > 1) { return { error: `${handle} names ${hits.length} jobs: ${hits.map((e) => `${(e.job && e.job.name) || e.id} (${e.id})`).join(', ')}` }; }
    return { entry: hits[0] };
  }

  /** Whether automatic approval, or an automatic mode, was confirmed in the editor for the job as it is now. */
  const automaticWanted = (job) => !!job.autoApprove || (job.mode ? AUTOMATIC_MODE.test(job.mode) : false);
  const confirmed = (job) => state.confirmed[job.id] === store.autoHash(job);

  function summary(e) {
    const st = state.jobs[e.id] || {};
    const job = e.job && !e.problems.length ? store.normalize(e.job, settings) : e.job || {};
    const runs = store.readRuns().filter((r) => r.job === e.id);
    const last = runs[runs.length - 1] || null;
    const mine = [...active.values()].filter((r) => r.jobId === e.id);
    let schedule = '';
    let scheduleTr = '';
    try { schedule = job.schedule ? require('./cron').describe(job.schedule) : ''; scheduleTr = job.schedule ? require('./cron').describeTr(job.schedule) : ''; } catch { schedule = ''; }
    return {
      id: e.id,
      name: job.name || e.id,
      scheduleTr,
      problems: e.problems,
      enabled: job.enabled !== false,
      paused: !!st.paused || state.pausedAll,
      account: job.account || '',
      folder: job.folder || '',
      schedule,
      owner: owners.ownerOf(ownership(), e.id) || '',
      next: e.problems.length || st.paused || state.pausedAll || job.enabled === false || !owners.mine(ownership(), e.id) ? null : (scheduler.upcoming(job, Date.now(), 1)[0] || null),
      whenClosed: !!job.whenClosed,
      autoApprove: automaticWanted(job),
      autoConfirmed: automaticWanted(job) ? confirmed(job) : true,
      last: last ? { run: last.run, outcome: last.outcome, reason: last.reason, end: last.end || last.queued } : null,
      running: mine.map((r) => ({ run: r.run, needsYou: !!r.needsYou, chat: r.win ? `${r.win.id}:${r.chatId || ''}` : null })),
      queued: queue.filter((q) => q.jobId === e.id).map((q) => q.run),
      needsYou: mine.some((r) => r.needsYou),
    };
  }

  // ------------------------------------------------------------ checks and starting

  const today = (ms) => { const d = new Date(ms); return `${d.getFullYear()}-${d.getMonth()}-${d.getDate()}`; };

  /** The usage percent an account is at, from its last reading, or null. Readings past their reset do not count. */
  function quotaOf(accountId) {
    const r = store.readQuota()[accountId];
    if (!r) { return { percent: null, auth: '', noCredit: false }; }
    const now = Date.now();
    const live = (r.windows || []).filter((w) => typeof w.percent === 'number' && (!w.resetsAt || w.resetsAt > now));
    return { percent: live.length ? Math.max(...live.map((w) => w.percent)) : null, auth: r.auth || '', noCredit: r.balanceEmpty === true };
  }

  /**
   * The account a run uses: the job's, or the first fallback with quota left. An account with a zero
   * balance is never skipped for it (it runs on free models): it is used when no account of the job's
   * with credit is ready, and `tried` says the balance was 0.
   */
  function pickAccount(job) {
    const tried = [];
    let broke = null;
    for (const id of [job.account, ...(job.fallbackAccounts || [])]) {
      const q = quotaOf(id);
      if (q.auth === 'missing' || q.auth === 'expired') { tried.push(`${id}: not signed in`); continue; }
      if (q.percent !== null && q.percent > 100 - job.limits.minQuotaLeft) { tried.push(`${id}: ${Math.round(q.percent)}% used`); continue; }
      if (q.noCredit) { if (!broke) { broke = id; } tried.push(`${id}: balance 0, free models only`); continue; }
      return { account: id, fallback: id !== job.account, tried };
    }
    if (broke) { return { account: broke, fallback: broke !== job.account, tried, noCredit: true }; }
    return { account: null, tried };
  }

  /** Writes a run that did not start: its line in the history, with the reason. */
  function skipped(jobId, name, opts, reason, extra = {}) {
    const run = opts.run || store.newRunId();
    const line = { run, job: jobId, name, trigger: opts.trigger, account: null, by: opts.by || null, queued: Date.now(), start: null, end: Date.now(), outcome: 'skipped', reason, turns: 0, tokens: 0, cost: null, occurrence: opts.occurrence || null, attended: false, ...extra };
    try { store.appendRun(line); } catch { /* ignore */ }
    log('run skipped', { job: jobId, run, reason, trigger: opts.trigger });
    if (opts.trigger !== 'schedule' || reason !== 'missed') { notify('skipped', name, run, reason); }
    return { run, status: 'skipped', outcome: 'skipped', reason };
  }

  /**
   * Asks for a run: the checks before starting, then the queue. Returns at once with the run id and
   * whether it was skipped, queued or started.
   * @param {{trigger: string, input?: string, inputFrom?: string, inputTrusted?: boolean, by?: string, occurrence?: number, late?: boolean, missedCount?: number}} opts
   */
  function request(entry, opts) {
    const name = (entry.job && entry.job.name) || entry.id;
    // After a balance failure the user may run it once on a free model, or with another account (window only).
    const chosen = opts.account && readAccounts().some((a) => a.id === opts.account) ? opts.account : null;
    if (entry.problems.length) { return skipped(entry.id, name, opts, `invalid: ${entry.problems[0]}`); }
    // A job moved to the Faustian Preview runs there only, whoever asks (a click, a chain, the clock).
    const whose = owners.ownerOf(ownership(), entry.id);
    if (whose !== owners.V2) { return skipped(entry.id, name, opts, whose ? `owned by ${whose}: it runs there` : 'its owner cannot be told (jobs/owners.json)'); }
    const job = store.normalize(entry.job, settings);
    const st = state.jobs[entry.id] || {};
    if (!settings.enabled) { return skipped(entry.id, name, opts, 'jobs are turned off'); }
    if (job.enabled === false || st.paused || state.pausedAll) { return skipped(entry.id, name, opts, 'paused'); }
    if (automaticWanted(job) && !confirmed(job)) { return skipped(entry.id, name, opts, 'automatic approval is not confirmed in the editor'); }
    const busy = [...active.values()].some((r) => r.jobId === entry.id) || queue.some((q) => q.jobId === entry.id);
    if (busy && job.overlap !== 'queue') { return skipped(entry.id, name, opts, 'overlap: a run of this job is active'); }
    const now = Date.now();
    const lines = store.readRuns().filter((r) => r.start && today(r.start) === today(now));
    const started = lines.filter((r) => r.job === entry.id).length + [...active.values()].filter((r) => r.jobId === entry.id).length + queue.filter((q) => q.jobId === entry.id).length;
    if (started >= job.limits.runsPerDay) { return skipped(entry.id, name, opts, `runsPerDay: ${started} today`); }
    const tokensToday = lines.reduce((n, r) => n + (r.tokens || 0), 0);
    if (settings.dailyTokens && tokensToday >= settings.dailyTokens) { return skipped(entry.id, name, opts, `dailyTokens: ${tokensToday} today`); }
    if (settings.dailyCost) {
      const costToday = lines.reduce((n, r) => n + ((r.cost && r.cost.amount) || 0), 0);
      if (costToday >= settings.dailyCost) { return skipped(entry.id, name, opts, `dailyCost: ${costToday.toFixed(2)} today`); }
    }
    const pick = chosen ? { account: chosen, fallback: chosen !== job.account, tried: [`${chosen}: chosen for this run`] } : pickAccount(job);
    if (!pick.account) { return skipped(entry.id, name, opts, `quota: ${pick.tried.join('; ')}`); }
    const run = store.newRunId();
    const lastDone = [...store.readRuns()].reverse().find((r) => r.job === entry.id && r.outcome === 'done');
    queue.push({
      run, jobId: entry.id, name, job, account: pick.account, fallback: pick.fallback, tried: pick.tried, queuedAt: now,
      writing: policy.writes(job), folder: platform.expandHome(job.folder), opts, lastRun: lastDone ? lastDone.end : null,
    });
    log('run queued', { job: entry.id, run, trigger: opts.trigger, account: pick.account });
    pump();
    return { run, status: active.has(run) ? 'started' : 'queued', account: pick.account, ...(pick.fallback ? { fallback: true, note: `ran with ${pick.account}: ${pick.tried.join('; ')}` } : {}) };
  }

  /** Starts queued runs while there are slots: overall, per account, and one writing run per folder. */
  function pump() {
    const now = Date.now();
    const next = [];
    for (const q of queue) {
      if (now - q.queuedAt > WAIT_FOR_SLOT) { skipped(q.jobId, q.name, { ...q.opts, run: q.run }, 'busy: no free slot in time'); resolveWaiters(q.run); continue; }
      const runs = [...active.values()];
      const free = runs.length < (settings.maxConcurrent || 2)
        && runs.filter((r) => r.account === q.account).length < (settings.perAccount || 1)
        && !(q.writing && runs.some((r) => r.writing && platform.samePath(r.folder, q.folder)));
      if (free) { start(q); } else { next.push(q); }
    }
    queue = next;
    awakeSync();
  }

  function start(q) {
    const record = {
      v: 1, run: q.run, job: q.jobId, name: q.name, definition: q.job, trigger: q.opts.trigger, by: q.opts.by || null,
      input: q.opts.input ? String(q.opts.input).slice(0, 2000) : '', inputFrom: q.opts.inputFrom || '', inputTrusted: !!q.opts.inputTrusted,
      account: q.account, fallback: !!q.fallback, tried: q.tried, folder: q.folder, queued: q.queuedAt, start: Date.now(), outcome: 'running', reason: '',
      ...(q.opts.freeModel ? { freeModel: true } : {}),
      occurrence: q.opts.occurrence || null, late: !!q.opts.late, missedCount: q.opts.missedCount || 0, lastRun: q.lastRun, lang: settings.lang || 'en',
      autoApprove: !!q.job.autoApprove && confirmed(q.job),
    };
    try { store.writeRecord(record); } catch (err) { skipped(q.jobId, q.name, { ...q.opts, run: q.run }, `the record could not be written: ${err.message}`); return; }
    let child;
    try {
      child = spawn(process.execPath, [RUNNER, store.recordFile(q.jobId, q.run)], { env: { ...process.env, ELECTRON_RUN_AS_NODE: '1' }, detached: true, stdio: 'ignore', windowsHide: true });
      child.unref();
    } catch (err) { skipped(q.jobId, q.name, { ...q.opts, run: q.run }, `the runner could not start: ${err.message}`); return; }
    try { store.writeRecord({ ...record, pid: child.pid }); } catch { /* the runner has its copy */ }
    const r = { run: q.run, jobId: q.jobId, name: q.name, account: q.account, folder: q.folder, writing: q.writing, pid: child.pid, start: record.start, needsYou: false, win: null, chatId: null, timeoutMinutes: q.job.limits.timeoutMinutes, notify: q.job.notify };
    active.set(q.run, r);
    child.on('exit', () => setTimeout(() => lost(q.run), 1500));
    log('run started', { job: q.jobId, run: q.run, account: q.account, trigger: q.opts.trigger, pid: child.pid });
    changed();
  }

  /** A runner that ended without telling: its record says how it went, or it failed. */
  function lost(runId) {
    const r = active.get(runId);
    if (!r) { return; }
    const record = store.readRecord(r.jobId, runId);
    if (record && record.outcome !== 'running') { ended(runId, store.lineOf(record)); return; }
    const failed = { ...(record || { run: runId, job: r.jobId, name: r.name, start: r.start, trigger: 'launch' }), outcome: r.cancelledBy ? 'cancelled' : 'failed', reason: r.cancelledBy ? `by ${r.cancelledBy}` : 'the runner ended unexpectedly', end: Date.now() };
    try { store.writeRecord(failed); store.appendRun(store.lineOf(failed)); } catch { /* ignore */ }
    ended(runId, store.lineOf(failed));
  }

  function ended(runId, line) {
    const r = active.get(runId);
    if (!r) { return; }
    active.delete(runId);
    log('run ended', { job: r.jobId, run: runId, outcome: line.outcome });
    if (line.outcome === 'failed' || (line.outcome === 'done' && (r.notify || []).includes('done'))) { notify(line.outcome, r.name, runId, line.reason); }
    resolveWaiters(runId, line);
    pump();
    changed();
  }

  function resolveWaiters(runId, line) {
    const list = waiters.get(runId) || [];
    waiters.delete(runId);
    for (const w of list) { w(line || null); }
  }

  /** The outcome of a run once it ends, or `pending` after `seconds`. */
  function waitFor(runId, seconds) {
    const done = () => {
      const rec = store.findRecord(runId);
      if (rec && rec.outcome !== 'running') { return summaryOf(rec); }
      const line = store.readRuns().reverse().find((x) => x.run === runId);
      return line && line.outcome !== 'running' ? summaryOf(line) : null;
    };
    if (!active.has(runId) && !queue.some((q) => q.run === runId)) {
      const d = done();
      return Promise.resolve(d || { run: runId, status: 'unknown' });
    }
    return new Promise((resolve) => {
      const timer = setTimeout(() => {
        const list = waiters.get(runId) || [];
        waiters.set(runId, list.filter((x) => x !== finish));
        resolve({ run: runId, status: 'pending', needsYou: !!(active.get(runId) || {}).needsYou });
      }, Math.max(1, seconds) * 1000);
      const finish = () => { clearTimeout(timer); resolve(done() || { run: runId, status: 'ended' }); };
      waiters.set(runId, [...(waiters.get(runId) || []), finish]);
    });
  }

  function summaryOf(r) {
    return { run: r.run, job: r.job, name: r.name, status: 'ended', outcome: r.outcome, reason: r.reason || '', account: r.account || null, start: r.start || null, end: r.end || null, turns: r.turns || 0, tokens: r.tokens || 0, cost: r.cost || null, ...(typeof r.reply === 'string' ? { reply: r.reply } : {}) };
  }

  // ------------------------------------------------------------ notifications and staying awake

  function quiet() {
    const m = /^(\d{1,2}):(\d{2})-(\d{1,2}):(\d{2})$/.exec(String(settings.quietHours || ''));
    if (!m) { return false; }
    const d = new Date();
    const now = d.getHours() * 60 + d.getMinutes();
    const from = Number(m[1]) * 60 + Number(m[2]);
    const to = Number(m[3]) * 60 + Number(m[4]);
    return from <= to ? now >= from && now < to : now >= from || now < to;
  }

  /** The job a run belongs to, from the active runs, the queue or the history; '' when unknown. */
  function jobOfRun(runId) {
    const a = active.get(runId) || queue.find((q) => q.run === runId);
    if (a) { return a.jobId; }
    const line = store.readRuns().reverse().find((r) => r.run === runId);
    return line ? line.job : '';
  }

  /** Tells the user: in the windows when one is open, else through the system. Never the prompt or the reply. */
  function notify(kind, name, run, reason) {
    const wins = realWindows();
    if (wins.length) { for (const w of wins) { hub.toWindow(w, { t: 'jobEvent', kind, name, run, job: jobOfRun(run), reason: String(reason || '').slice(0, 200) }); } return; }
    if (kind === 'skipped' || quiet()) { return; }
    const broke = kind === 'failed' && /^balance:/.test(String(reason || ''));
    const texts = settings.lang === 'tr'
      ? { needsYou: `${name} seni bekliyor: Faustian'ı ya da telefonunu aç`, failed: broke ? `${name}: bakiye yetmedi. Ücretsiz modelle ya da başka hesapla yeniden çalıştır` : `${name} başarısız oldu`, done: `${name} bitti` }
      : { needsYou: `${name} needs you: open Faustian or your phone`, failed: broke ? `${name}: out of balance. Run it again on a free model or with another account` : `${name} failed`, done: `${name} is done` };
    if (texts[kind]) { alarm.notify('Faustian', texts[kind]); log('system notification', { kind, run }); }
  }

  /** The computer stays awake while runs are active (faustian.jobs.keepAwake). A closed lid still sleeps. */
  function awakeSync() {
    const want = settings.keepAwake !== false && (active.size > 0 || queue.length > 0);
    if (want && !awake) {
      awake = platform.keepAwake(process.pid);
      if (awake) { awake.on('error', () => { awake = null; }); awake.on('exit', () => { awake = null; }); log('keeping awake'); }
    }
    if (!want && awake) { awake.kill(); awake = null; }
  }

  // ------------------------------------------------------------ the scheduler and the alarm

  function evaluate() {
    if (stopped) { return; }
    load();
    // Deciding what is due is done under the ownership lock, so that a job being moved to the Faustian
    // Preview is not decided here and there at once. A lock that is held, or a folder where it cannot
    // be made: nothing is decided this minute (the next look is a minute later, still on time).
    const lock = owners.acquire(store.dir());
    // (A folder where the lock cannot be made and no owners.json exists means nobody has moved a job: as before.)
    if (!lock.ok && (lock.reason === 'busy' || owners.read(store.dir()).state !== 'none')) { log('the jobs check waits: the ownership lock is not free', { reason: lock.reason }); return; }
    let out;
    try {
      const found = ownership();
      // Once the Preview has a say, its moves change the state file (a job handed back): read it again.
      if (found.state !== 'none') { state = store.readState(); }
      out = scheduler.evaluate({ jobs: validOwned(found), state, now: Date.now(), enabled: settings.enabled !== false });
      // The occurrences are saved before anything starts: a second look at the same minute finds them taken.
      if (out.changed) { saveState(); }
    } finally { if (lock.release) { lock.release(); } }
    for (const s of out.skip) {
      const e = entries.find((x) => x.id === s.jobId);
      skipped(s.jobId, (e && e.job && e.job.name) || s.jobId, { trigger: 'schedule', occurrence: s.occurrence }, 'missed', { count: s.count });
    }
    for (const s of out.start) {
      const e = entries.find((x) => x.id === s.jobId);
      if (e) { request(e, { trigger: 'schedule', occurrence: s.occurrence, late: s.late, missedCount: s.missedCount, by: 'schedule', inputTrusted: true }); }
    }
    pump();
  }

  function scheduleMinute() {
    clearTimeout(minuteTimer);
    if (stopped) { return; }
    // A minute's check runs just after it begins; a timer that fires late (sleep) is caught up by the clock.
    const wait = 60000 - (Date.now() % 60000) + 1000;
    minuteTimer = setTimeout(() => { try { evaluate(); } catch (err) { log('scheduler failed', { error: err.message }); } scheduleMinute(); }, wait);
    if (minuteTimer.unref) { minuteTimer.unref(); }
  }

  function syncAlarm() {
    try {
      const did = alarm.sync(validOwned(), state, { enabled: settings.enabled !== false });
      if (did.action !== 'none' && did.action !== 'unchanged') { log('alarm', did); alarmStatusAt = 0; }
    } catch (err) { log('alarm failed', { error: err.message }); }
  }

  /** The jobs folder changed (a file edited by hand, or by an operation): read again. */
  function watch() {
    try {
      store.ensureDir();
      // Only the job files and the settings: the state, the history and the readings are this
      // service's own writing, and reading them again would only cost.
      const w = fs.watch(store.dir(), (event, name) => {
        if (name && !(/\.json$/.test(String(name)) && !/^(state|quota|alarm)\.json$/.test(String(name)))) { return; }
        clearTimeout(watchTimer);
        watchTimer = setTimeout(() => { load(); syncAlarm(); changed(); }, 300);
      });
      w.on('error', () => {});
    } catch { /* no watching: operations still read again */ }
  }

  function startService() {
    store.ensureDir();
    load();
    // Runs a previous hub started and that ended while no hub was there.
    for (const e of entries) {
      let names = [];
      try { names = fs.readdirSync(store.runDir(e.id)).filter((n) => /^\d{8}-\d{6}-[0-9a-f]+\.json$/.test(n)); } catch { continue; }
      for (const n of names.slice(-20)) {
        const rec = store.readRecord(e.id, n.slice(0, -5));
        if (rec && rec.outcome === 'running' && rec.pid && !alive(rec.pid)) {
          const failed = { ...rec, outcome: 'failed', reason: 'the runner ended while no hub was running', end: Date.now() };
          try { store.writeRecord(failed); store.appendRun(store.lineOf(failed)); } catch { /* ignore */ }
        }
      }
    }
    try { store.pruneTranscripts(settings.keepTranscriptsDays || 90); } catch { /* ignore */ }
    try { alarm.writeScript(); } catch { /* written when the alarm is */ }
    syncAlarm();
    watch();
    evaluate();
    scheduleMinute();
  }

  const alive = (pid) => { try { process.kill(pid, 0); return true; } catch (err) { return err.code === 'EPERM'; } };

  // ------------------------------------------------------------ runners

  /** A runner joined (it may have been started by an earlier hub): its run counts as active. */
  function runnerJoined(win, info) {
    const runId = String((info && info.run) || '');
    win.runner = runId || true;
    if (!runId) { return; }
    let r = active.get(runId);
    if (!r) {
      const rec = store.readRecord(String(info.job || ''), runId);
      if (!rec) { return; }
      r = { run: runId, jobId: rec.job, name: rec.name, account: rec.account, folder: rec.folder, writing: policy.writes(rec.definition), pid: info.pid, start: rec.start, needsYou: false, win: null, chatId: null, notify: rec.definition.notify };
      active.set(runId, r);
      log('run adopted', { run: runId, job: rec.job });
    }
    r.win = win;
    changed();
  }

  /** Messages from a runner: its end, and when it needs you. */
  function fromRunner(win, m) {
    const r = active.get(m.run);
    if (m.t === 'runEnd') { ended(m.run, m.line || { outcome: 'failed', reason: '' }); return; }
    if (m.t === 'runState' && r) {
      r.needsYou = !!m.needsYou;
      if (r.needsYou) { notify('needsYou', r.name, r.run, ''); }
      changed();
    }
  }

  /** A runner's connection closed: when its process is gone too, the run ended. */
  function runnerGone(win) {
    for (const r of active.values()) {
      if (r.win !== win) { continue; }
      r.win = null;
      setTimeout(() => { if (active.has(r.run) && !r.win && (!r.pid || !alive(r.pid))) { lost(r.run); } }, 2000);
    }
    changed();
  }

  function chatsOf(win) { const r = [...active.values()].find((x) => x.win === win); if (r && win.chats && win.chats[0]) { r.chatId = win.chats[0].id; } }

  // ------------------------------------------------------------ operations

  /**
   * Runs a job operation for a caller: `{kind: 'terminal'|'window'|'chat'|'client', label, win?}`.
   * The grants were checked by the hub; this applies the rules that depend on the job.
   */
  async function call(caller, name, args = {}) {
    load();
    settings = store.readSettings();
    state = store.readState();
    switch (name) {
      case 'jobs.list': {
        let list = entries.map(summary);
        if (args.state === 'paused') { list = list.filter((j) => j.paused || !j.enabled); }
        if (args.state === 'enabled') { list = list.filter((j) => !j.paused && j.enabled); }
        if (args.state === 'needsYou') { list = list.filter((j) => j.needsYou); }
        if (args.folder) { list = list.filter((j) => platform.samePath(platform.expandHome(j.folder), platform.expandHome(args.folder))); }
        return { ok: true, data: list };
      }
      case 'jobs.get': {
        const f = find(args.job);
        if (f.error) { return { ok: false, error: f.error }; }
        const e = f.entry;
        const job = e.job && !e.problems.length ? store.normalize(e.job, settings) : null;
        return { ok: true, data: { ...summary(e), definition: e.job, file: e.file, nextRuns: job ? scheduler.upcoming(job, Date.now(), 5) : [], wake: job && job.schedule ? alarm.wakeHint(job) : null } };
      }
      case 'jobs.create': return save(caller, null, args.job);
      case 'jobs.update': {
        const f = find(args.job);
        if (f.error) { return { ok: false, error: f.error }; }
        return save(caller, f.entry, args.changes);
      }
      case 'jobs.delete': {
        const f = find(args.job);
        if (f.error) { return { ok: false, error: f.error }; }
        store.deleteJob(f.entry.id);
        delete state.jobs[f.entry.id];
        delete state.confirmed[f.entry.id];
        saveState();
        log('job deleted', { job: f.entry.id, by: caller.label });
        load(); syncAlarm(); changed();
        return { ok: true, data: { job: f.entry.id } };
      }
      case 'jobs.pause': case 'jobs.resume': {
        const f = find(args.job);
        if (f.error) { return { ok: false, error: f.error }; }
        stateOf(f.entry.id).paused = name === 'jobs.pause';
        saveState();
        log(name === 'jobs.pause' ? 'job paused' : 'job resumed', { job: f.entry.id, by: caller.label });
        syncAlarm(); changed();
        return { ok: true, data: { job: f.entry.id, paused: name === 'jobs.pause' } };
      }
      case 'jobs.run': {
        if (caller.kind === 'chat') {
          if (caller.win && caller.win.runner) { return { ok: false, error: 'jobs.run: an agent running in a job cannot run jobs; a chain is written in the job' }; }
          if (!settings.agentsMayRun) { return { ok: false, error: 'jobs.run: agents may not run jobs (faustian.jobs.agentsMayRun is off)' }; }
        }
        const f = find(args.job);
        if (f.error) { return { ok: false, error: f.error }; }
        const trusted = caller.kind === 'terminal' || caller.kind === 'window';
        const from = caller.kind === 'chat' ? `the agent ${caller.label}` : caller.kind === 'client' ? `the MCP client ${caller.label}` : caller.kind === 'phone' ? 'a phone' : 'the user';
        // Only the user's own window may run it once on a free model or with another account (after a balance failure).
        const once = caller.kind === 'window' ? { ...(args.freeModel === true ? { freeModel: true } : {}), ...(typeof args.account === 'string' ? { account: args.account } : {}) } : {};
        const result = request(f.entry, { trigger: 'launch', input: args.input, inputFrom: from, inputTrusted: trusted, by: caller.label, ...once });
        log('run asked', { job: f.entry.id, by: caller.label, status: result.status });
        if (!args.wait || result.status === 'skipped') { return { ok: true, data: result }; }
        return { ok: true, data: { ...result, ...(await waitFor(result.run, args.timeoutSeconds || 45)) } };
      }
      case 'jobs.history': {
        let lines = store.readRuns().reverse();
        const live = [...active.values()].map((r) => ({ run: r.run, job: r.jobId, name: r.name, account: r.account, start: r.start, outcome: r.needsYou ? 'needsYou' : 'running' }))
          .concat(queue.map((q) => ({ run: q.run, job: q.jobId, name: q.name, account: q.account, queued: q.queuedAt, outcome: 'queued' })));
        lines = [...live, ...lines.filter((l) => !active.has(l.run))];
        if (args.job) { const f = find(args.job); if (f.error) { return { ok: false, error: f.error }; } lines = lines.filter((l) => l.job === f.entry.id); }
        if (args.outcome) { lines = lines.filter((l) => l.outcome === args.outcome); }
        if (args.before) { const at = lines.findIndex((l) => l.run === args.before); if (at >= 0) { lines = lines.slice(at + 1); } }
        return { ok: true, data: lines.slice(0, args.limit || 20) };
      }
      case 'runs.get': {
        const runId = String(args.run || '');
        const rec = store.findRecord(runId);
        if (!rec) {
          const q = queue.find((x) => x.run === runId);
          return q ? { ok: true, data: { run: runId, job: q.jobId, name: q.name, outcome: 'queued', queued: q.queuedAt } } : { ok: false, error: `no such run: ${runId}` };
        }
        const { definition, ...rest } = rec;
        const data = { ...rest, needsYou: !!(active.get(runId) || {}).needsYou, prompt: definition ? definition.prompt || definition.promptFile || '' : '' };
        if (args.transcript) {
          const r = active.get(runId);
          if (r && r.win && r.chatId) {
            const page = await hub.ask(r.win, { kind: 'transcript', chat: r.chatId, limit: args.limit || 40 });
            if (page.ok) { data.transcript = page.data; }
          } else {
            const lines = (() => { try { return fs.readFileSync(store.transcriptFile(rec.job, runId), 'utf8').split('\n').filter(Boolean).map((l) => JSON.parse(l)); } catch { return []; } })();
            data.transcript = { items: lines.slice(-(args.limit || 40)), total: lines.length };
          }
        }
        return { ok: true, data };
      }
      case 'runs.cancel': {
        const runId = String(args.run || '');
        if (caller.kind === 'chat') {
          if (caller.win && caller.win.runner) { return { ok: false, error: 'runs.cancel: an agent running in a job cannot cancel runs' }; }
          if (!settings.agentsMayRun) { return { ok: false, error: 'runs.cancel: agents may not run jobs (faustian.jobs.agentsMayRun is off)' }; }
        }
        const q = queue.find((x) => x.run === runId);
        if (q) {
          queue = queue.filter((x) => x !== q);
          const line = { run: runId, job: q.jobId, name: q.name, trigger: q.opts.trigger, account: q.account, by: caller.label, queued: q.queuedAt, start: null, end: Date.now(), outcome: 'cancelled', reason: `by ${caller.label} before it started`, turns: 0, tokens: 0, cost: null };
          store.appendRun(line);
          resolveWaiters(runId, line);
          changed();
          return { ok: true, data: { run: runId, outcome: 'cancelled' } };
        }
        const r = active.get(runId);
        if (!r) { return { ok: false, error: `no such active run: ${runId}` }; }
        log('run cancel asked', { run: runId, by: caller.label });
        // A runner not joined yet is ended by its process id; lost() then records the cancel.
        if (r.win) { hub.ask(r.win, { kind: 'cancelRun', chat: r.chatId, by: caller.label }, 10000).catch(() => {}); } else if (r.pid) { r.cancelledBy = caller.label; platform.killPid(r.pid); }
        return { ok: true, data: await waitFor(runId, 45) };
      }
      case 'runs.wait': return { ok: true, data: await waitFor(String(args.run || ''), args.timeoutSeconds || 45) };
      default: return { ok: false, error: `unknown operation: ${name}` };
    }
  }

  /**
   * Creates a job or changes one. Outside MCP clients may (with jobsAdmin), but what they create or
   * widen starts disabled until it is turned on in the editor; automatic approval is never theirs.
   */
  function save(caller, entry, input) {
    if (!input || typeof input !== 'object' || Array.isArray(input)) { return { ok: false, error: 'a job definition (an object) is needed' }; }
    const before = entry ? entry.job || {} : null;
    let job;
    if (entry) {
      job = { ...before, ...input };
      for (const k of ['permissions', 'limits']) { if (input[k] && typeof input[k] === 'object') { job[k] = { ...(before[k] || {}), ...input[k] }; } }
      job.id = entry.id;
    } else {
      const taken = new Set(entries.map((e) => e.id));
      const id = input.id && !taken.has(input.id) ? String(input.id) : store.slugOf(input.name, taken);
      job = { v: 1, id, enabled: true, ...input, id, created: Date.now() };
      if (input.id && taken.has(input.id)) { return { ok: false, error: `a job ${input.id} already exists` }; }
    }
    job.v = 1;
    if (caller.kind === 'client') {
      if (job.autoApprove || (job.mode && AUTOMATIC_MODE.test(job.mode))) { return { ok: false, error: 'automatic approval and automatic modes are set in the editor only' }; }
      const widened = !entry || JSON.stringify(before.permissions || {}) !== JSON.stringify(job.permissions || {}) || before.folder !== job.folder || before.account !== job.account || before.prompt !== job.prompt;
      if (widened) { job.enabled = false; }
    }
    const accounts = readAccounts();
    const problems = require('./validate').validate(job, { accounts: accounts.length ? accounts : undefined, checkFolder: true });
    if (problems.length) { return { ok: false, error: `the job is not valid: ${problems.join('; ')}` }; }
    store.writeJob(job);
    log(entry ? 'job changed' : 'job created', { job: job.id, by: caller.label });
    load(); syncAlarm(); changed();
    return { ok: true, data: { job: job.id, name: job.name, enabled: job.enabled !== false, ...(automaticWanted(job) && !confirmed(job) ? { note: 'automatic approval needs a confirmation in the editor before the job runs' } : {}), ...(caller.kind === 'client' && job.enabled === false ? { note: 'the job starts disabled; turn it on in the editor' } : {}) } };
  }

  // ------------------------------------------------------------ windows

  /** What a window sends about jobs: operations as the user, the settings, the usage readings. */
  async function fromWindow(win, m) {
    switch (m.t) {
      case 'jobsConfig': {
        ownership();
        if (ownersSaid && !win.runner) { sayOwners(win); }
        const next = { ...store.DEFAULT_SETTINGS, ...(m.settings || {}), ...(m.lang ? { lang: m.lang } : {}) };
        if (JSON.stringify(next) !== JSON.stringify(store.readSettings())) { store.writeSettings(next); settings = next; syncAlarm(); awakeSync(); }
        return null;
      }
      case 'jobsQuota': {
        if (m.accounts && typeof m.accounts === 'object') { store.writeQuota({ ...store.readQuota(), ...m.accounts }); }
        return null;
      }
      case 'jobs': {
        const caller = { kind: 'window', label: 'editor' };
        let result;
        try {
          if (m.op === 'jobs.overview') {
            load();
            result = { ok: true, data: { jobs: entries.map(summary), alarm: alarmNow(), settings: store.readSettings(), dir: store.dir(), pausedAll: state.pausedAll } };
          } else if (m.op === 'jobs.confirmAuto') {
            const f = find(m.args && m.args.job);
            if (f.error || !f.entry.job) { result = { ok: false, error: f.error || 'no such job' }; } else {
              state.confirmed[f.entry.id] = store.autoHash(f.entry.job);
              saveState();
              log('automatic approval confirmed', { job: f.entry.id });
              result = { ok: true };
              changed();
            }
          } else if (m.op === 'jobs.pauseAll') {
            state.pausedAll = !!(m.args && m.args.on);
            saveState(); syncAlarm(); changed();
            result = { ok: true, data: { pausedAll: state.pausedAll } };
          } else if (OPS.has(m.op)) {
            result = await call(caller, m.op, m.args || {});
          } else { result = { ok: false, error: `unknown operation: ${m.op}` }; }
        } catch (err) { result = { ok: false, error: err.message }; }
        hub.toWindow(win, { t: 'jobsReply', id: m.id, ...result });
        return null;
      }
      default: return null;
    }
  }

  const handles = (name) => OPS.has(name);
  /** Whether the hub must stay: runs active or waiting. */
  const busy = () => active.size > 0 || queue.length > 0;
  const mayRun = () => !!store.readSettings().agentsMayRun;

  function stop() {
    stopped = true;
    clearTimeout(minuteTimer);
    if (awake) { awake.kill(); awake = null; }
  }

  return { start: startService, stop, handles, call, fromWindow, fromRunner, runnerJoined, runnerGone, chatsOf, busy, mayRun, evaluate, active, status: () => ({ active: active.size, queued: queue.length }) };
}

module.exports = { create };
