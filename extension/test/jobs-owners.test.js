// V2G-4: job ownership between Faustian 2 and the Faustian Preview (jobs/owners.js, jobs/store.js,
// jobs/service.js). Tried: owners.json read (no file, a job moved, files that cannot be understood
// fail safe), the lock (O_EXCL, busy while fresh, taken over after 30 s, one winner), `*.v3.json`
// and owners.json never read as jobs, and the run-once test: v2's real scheduler (the hub's jobs
// service with the runner stood in for) and a fake second scheduler (the Preview's) tick every
// simulated minute for 7 days over the same scratch folder, with a job moved to the Preview in the
// middle and moved back later, and the lock held at the worst minute: every occurrence runs exactly
// once, in the app that owns the job. Nothing real starts: no agent, no alarm, no hub.
// Run: node test/jobs-owners.test.js
const fs = require('fs');
const os = require('os');
const path = require('path');
const cp = require('child_process');

const HOME = fs.realpathSync.native(fs.mkdtempSync(path.join(os.tmpdir(), 'faustian-jobsowners-')));
process.env.HOME = HOME; process.env.USERPROFILE = HOME;
for (const k of ['FAUSTIAN_CHAT', 'FAUSTIAN_CHAT_TOKEN', 'FAUSTIAN_JOB', 'FAUSTIAN_RUN', 'XDG_CONFIG_HOME']) { delete process.env[k]; }
// Never the real alarm (launchd, systemd, Task Scheduler): a stand-in program.
const SYSTEM_STUB = path.join(HOME, 'system-stub.js');
fs.writeFileSync(SYSTEM_STUB, '// stands in for launchctl, systemctl and schtasks\n');
process.env.FAUSTIAN_JOBS_SYSTEM_STUB = SYSTEM_STUB;

// The runner is stood in for: a started run is only counted.
const started = [];
const realSpawn = cp.spawn;
cp.spawn = (cmd, args, opts) => {
  if (Array.isArray(args) && /jobs[\\/]runner\.js$/.test(String(args[0]))) {
    const record = JSON.parse(fs.readFileSync(args[1], 'utf8'));
    started.push({ app: 'v2', job: record.job, occurrence: record.occurrence, trigger: record.trigger, late: record.late, at: record.start });
    return { pid: 4242, unref() {}, on() {} };
  }
  return realSpawn(cmd, args, opts);
};

const owners = require('../jobs/owners');
const store = require('../jobs/store');
const scheduler = require('../jobs/scheduler');
const service = require('../jobs/service');

let failed = 0;
const check = (name, ok, extra) => { if (!ok) { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : (extra === undefined ? '' : JSON.stringify(extra).slice(0, 800))); };

const DATA = path.join(HOME, '.faustian');
const JOBS = path.join(DATA, 'jobs');
fs.mkdirSync(JOBS, { recursive: true });
const OWNERS = path.join(JOBS, 'owners.json');
const LOCK = path.join(JOBS, 'owners.lock');
const writeOwners = (jobs) => { const tmp = `${OWNERS}.tmp`; fs.writeFileSync(tmp, JSON.stringify({ v: 1, jobs })); fs.renameSync(tmp, OWNERS); };
const PREVIEW = 'faustian-preview';

(async () => {
  // ---- owners.json
  fs.rmSync(OWNERS, { force: true });
  check('no owners.json: every job is v2\'s', owners.read(JOBS).state === 'none' && owners.mine(owners.read(JOBS), 'morning'));
  writeOwners({ morning: { owner: PREVIEW, since: '2027-05-01T09:00:00Z', root: '~/.faustian-preview' } });
  let found = owners.read(JOBS);
  check('a moved job is the Preview\'s, the others stay v2\'s', owners.ownerOf(found, 'morning') === PREVIEW && !owners.mine(found, 'morning') && owners.mine(found, 'evening'));
  writeOwners({ a: { owner: 'faustian2' }, b: null, c: { owner: '' }, d: { owner: 7 }, e: 'faustian2', f: [] });
  found = owners.read(JOBS);
  check('an entry that says faustian2 is v2\'s; entries that cannot be understood are nobody\'s here', owners.mine(found, 'a') && ['b', 'c', 'd', 'e', 'f'].every((id) => owners.ownerOf(found, id) === null && !owners.mine(found, id)));
  check('"__proto__" and "constructor" are not owners of anything but v2\'s unlisted jobs', owners.ownerOf(found, '__proto__') === 'faustian2' && owners.ownerOf(found, 'constructor') === 'faustian2');
  for (const [what, text] of [['not JSON', '{ nope'], ['an array', '[]'], ['null', 'null'], ['the wrong version', JSON.stringify({ v: 2, jobs: {} })], ['without jobs', JSON.stringify({ v: 1 })], ['jobs as an array', JSON.stringify({ v: 1, jobs: [] })], ['empty', '']]) {
    fs.writeFileSync(OWNERS, text);
    const f = owners.read(JOBS);
    check(`owners.json ${what}: unreadable, so no job is v2's`, f.state === 'unreadable' && !owners.mine(f, 'morning') && !owners.mine(f, 'anything'), f);
  }
  fs.rmSync(OWNERS); fs.mkdirSync(OWNERS);
  check('owners.json that cannot be read (a folder): unreadable', owners.read(JOBS).state === 'unreadable');
  fs.rmdirSync(OWNERS);

  // ---- the lock
  fs.rmSync(LOCK, { force: true });
  const a = owners.acquire(JOBS);
  check('the lock is made', a.ok && fs.existsSync(LOCK));
  const b = owners.acquire(JOBS);
  check('a second one finds it busy', !b.ok && b.reason === 'busy');
  a.release();
  check('released: gone, and free again', !fs.existsSync(LOCK) && owners.acquire(JOBS).ok);
  fs.rmSync(LOCK, { force: true });
  fs.writeFileSync(LOCK, '{}');
  const old = (Date.now() - 31000) / 1000;
  fs.utimesSync(LOCK, old, old);
  const c = owners.acquire(JOBS);
  check('a lock older than 30 s is taken over', c.ok && fs.existsSync(LOCK) && Date.now() - fs.statSync(LOCK).mtimeMs < 5000, c);
  check('...and no left-over files remain', fs.readdirSync(JOBS).filter((n) => n.startsWith('owners.lock.')).length === 0);
  c.release();
  fs.writeFileSync(LOCK, '{}');
  const near = (Date.now() - 29000) / 1000;
  fs.utimesSync(LOCK, near, near);
  check('a lock 29 s old is still respected', owners.acquire(JOBS).reason === 'busy' && fs.existsSync(LOCK));
  fs.rmSync(LOCK, { force: true });
  const clock = (ms) => () => ms;
  fs.writeFileSync(LOCK, '{}'); fs.utimesSync(LOCK, 1000, 1000);
  check('the age is told by the clock given (30 s is not yet stale, 30.001 s is)', owners.acquire(JOBS, { now: clock(1000 * 1000 + 30000) }).reason === 'busy' && owners.acquire(JOBS, { now: clock(1000 * 1000 + 30001) }).ok);
  fs.rmSync(LOCK, { force: true });
  check('a folder that is not there is an error, not a lock', owners.acquire(path.join(JOBS, 'nowhere')).reason === 'error');
  let winners = 0;
  fs.writeFileSync(LOCK, '{}'); fs.utimesSync(LOCK, old, old);
  const racers = Array.from({ length: 8 }, () => owners.acquire(JOBS));
  winners = racers.filter((r) => r.ok).length;
  check('eight looking at one stale lock: exactly one gets it', winners === 1, winners);
  fs.rmSync(LOCK, { force: true });

  // ---- file names that are not jobs
  const job = (id, extra = {}) => ({ v: 1, id, name: id, account: 'claude-work', folder: path.join(HOME, 'p', id), prompt: `${id} ran`, permissions: { allow: ['read'], otherwise: 'reject' }, ...extra });
  fs.writeFileSync(path.join(DATA, 'accounts.json'), JSON.stringify([{ id: 'claude-work', tool: 'claude', label: 'Work', directory: path.join(DATA, 'accounts', 'claude-work') }]));
  fs.writeFileSync(path.join(JOBS, 'settings.json'), JSON.stringify({ enabled: true, keepAwake: false, maxConcurrent: 2, perAccount: 2, minQuotaLeft: 25, lang: 'en' }));
  const put = (name, value) => fs.writeFileSync(path.join(JOBS, name), typeof value === 'string' ? value : JSON.stringify(value));
  put('plain.json', job('plain'));
  put('plain.v3.json', { v: 1, extra: 'fields only Faustian 3 knows' });
  put('other.v3.json', job('other.v3'));
  put('owners.json', { v: 1, jobs: {} });
  const ids = store.listJobs().map((e) => e.id);
  check('only plain.json is a job (owners.json, *.v3.json and the lock are not)', JSON.stringify(ids) === '["plain"]', ids);
  check('a job made from the name "owners" is not called owners', store.slugOf('owners') !== 'owners' && store.slugOf('Owners') === 'owners-job');
  check('isSidecar names the files', store.isSidecar('x.v3.json') && !store.isSidecar('x.json') && !store.isSidecar('v3.json'));
  for (const n of ['plain.json', 'plain.v3.json', 'other.v3.json', 'owners.json']) { fs.rmSync(path.join(JOBS, n), { force: true }); }

  // ---- seven simulated days, two schedulers
  const T0 = new Date(2027, 4, 1, 0, 0, 0).getTime();
  const MIN = 60000;
  const realNow = Date.now;
  let fake = T0;
  Date.now = () => fake;
  const lines = [];
  const hub = { log: (what, data) => lines.push([what, data]), windows: () => new Map(), toWindow() {}, toWindows() {}, ask: async () => ({}) };
  put('morning.json', job('morning', { schedule: { cron: '0 9 * * *' } }));
  put('noon.json', job('noon', { schedule: { cron: '30 12 * * *' } }));
  const svc = service.create(hub);

  // The Preview: its own state, its own list, the same scheduler code; it honours owners.json and the lock.
  const preview = {
    state: { jobs: {}, confirmed: {}, pausedAll: false },
    tick(now) {
      const lock = owners.acquire(JOBS);
      if (!lock.ok) { return 'busy'; }
      try {
        const found = owners.read(JOBS);
        const mineJobs = ['morning', 'noon'].filter((id) => owners.ownerOf(found, id) === PREVIEW).map((id) => ({ id, job: { schedule: { cron: id === 'morning' ? '0 9 * * *' : '30 12 * * *' }, enabled: true, missed: 'once', missedWithinHours: 12 } }));
        const out = scheduler.evaluate({ jobs: mineJobs, state: this.state, now, enabled: true });
        for (const s of out.start) { started.push({ app: 'preview', job: s.jobId, occurrence: s.occurrence, trigger: 'schedule', late: s.late, at: now }); }
      } finally { lock.release(); }
      return 'ok';
    },
    /** Moves a job to the Preview, as plan 08 §2.6 says: lock, take its state, write owners.json, unlock. */
    move(id) {
      const lock = owners.acquire(JOBS);
      if (!lock.ok) { throw new Error('the lock is busy'); }
      try {
        const theirs = JSON.parse(fs.readFileSync(path.join(JOBS, 'state.json'), 'utf8')).jobs[id] || {};
        this.state.jobs[id] = { since: theirs.since, lastOccurrence: theirs.lastOccurrence };
        const now = owners.read(JOBS);
        writeOwners({ ...(now.state === 'ok' ? now.jobs : {}), [id]: { owner: PREVIEW, since: new Date(fake).toISOString(), root: '~/.faustian-preview' } });
      } finally { lock.release(); }
    },
    back(id) {
      const lock = owners.acquire(JOBS);
      if (!lock.ok) { throw new Error('the lock is busy'); }
      try {
        const file = path.join(JOBS, 'state.json');
        const v2 = JSON.parse(fs.readFileSync(file, 'utf8'));
        v2.jobs[id] = { ...(v2.jobs[id] || {}), lastOccurrence: this.state.jobs[id].lastOccurrence };
        fs.writeFileSync(`${file}.tmp`, JSON.stringify(v2)); fs.renameSync(`${file}.tmp`, file);
        const now = owners.read(JOBS);
        const rest = { ...now.jobs }; delete rest[id];
        writeOwners(rest);
        delete this.state.jobs[id];
      } finally { lock.release(); }
    },
  };

  const at = (day, h, m, s = 0) => new Date(2027, 4, day, h, m, s).getTime();
  const moveToPreview = at(3, 9, 0, 30);   // after v2 ran day 3's morning
  const lockHeldAt = at(4, 9, 0, 0);       // the lock is held through 09:00 of day 4 (the Preview's morning): both wait a minute
  const staleLockAt = at(6, 12, 30, 0);    // a lock left behind 31 s ago: v2 takes it over and runs noon
  const moveBack = at(5, 12, 10, 0);       // after the Preview ran day 5's morning
  const busyMinutes = [];
  const end = at(8, 0, 0);
  fs.rmSync(OWNERS, { force: true });
  for (let t = T0; t < end; t += MIN) {
    fake = t;
    // Within the minute: v2's tick at +1 s, the Preview's at +2 s (both look at the same minute); a move is at its own time after them.
    fake = t + 1000;
    if (t === lockHeldAt) { fs.writeFileSync(LOCK, JSON.stringify({ pid: 1 })); }
    if (t === lockHeldAt + MIN) { fs.rmSync(LOCK, { force: true }); }
    if (t === staleLockAt) { fs.writeFileSync(LOCK, '{}'); fs.utimesSync(LOCK, realNow() / 1000 - 31, realNow() / 1000 - 31); }
    svc.evaluate();
    svc.active.clear();
    fake = t + 2000;
    const p = preview.tick(fake);
    if (p === 'busy') { busyMinutes.push(t); }
    if (t === Math.floor(moveToPreview / MIN) * MIN) { fake = moveToPreview; preview.move('morning'); }
    if (t === Math.floor(moveBack / MIN) * MIN) { fake = moveBack; preview.back('morning'); }
  }
  Date.now = realNow;

  const day = (r) => new Date(r.occurrence).getDate();
  const table = (job) => started.filter((r) => r.job === job).map((r) => `${day(r)}:${r.app}`);
  const expectMorning = ['1:v2', '2:v2', '3:v2', '4:preview', '5:preview', '6:v2', '7:v2'];
  check('morning ran once a day, in the app that owned it that morning', JSON.stringify(table('morning')) === JSON.stringify(expectMorning), table('morning'));
  check('noon (never moved) ran once a day in v2', JSON.stringify(table('noon')) === JSON.stringify(['1:v2', '2:v2', '3:v2', '4:v2', '5:v2', '6:v2', '7:v2']), table('noon'));
  check('no occurrence ran twice, in either app', new Set(started.map((r) => `${r.job}@${r.occurrence}`)).size === started.length);
  check('every run was on time (none a late catch-up), and by the schedule', started.length === 14 && started.every((r) => r.trigger === 'schedule' && r.late === false), started.filter((r) => r.late !== false));
  check('the Preview found the lock held on day 4 at 09:00 and waited', busyMinutes.includes(lockHeldAt), busyMinutes);
  check('v2 logged that it waited for the lock', lines.some(([w]) => /ownership lock is not free/.test(w)));
  check('...and logged the stale lock\'s recovery as no wait: noon on day 6 ran', table('noon').includes('6:v2'));
  check('no lock is left behind', !fs.existsSync(LOCK) && fs.readdirSync(JOBS).filter((n) => n.startsWith('owners.lock')).length === 0);
  const history = store.readRuns().filter((r) => r.outcome === 'skipped');
  check('v2 skipped nothing in its history during the week (a job owned elsewhere is left alone quietly)', history.length === 0, history.slice(0, 3));

  // ---- a request for a job owned by the Preview (a click, a chain, `faustian jobs run`) is refused
  writeOwners({ morning: { owner: PREVIEW } });
  const refused = await svc.call({ kind: 'terminal', label: 'test' }, 'jobs.run', { job: 'morning' });
  check('running a Preview job by hand in v2 is refused and says why', refused.ok === true && refused.data && refused.data.status === 'skipped' && /owned by faustian-preview/.test(refused.data.reason), refused);
  const before = started.length;
  const mineRun = await svc.call({ kind: 'terminal', label: 'test' }, 'jobs.run', { job: 'noon' });
  check('...and a job of v2\'s starts as usual', started.length === before + 1 && mineRun.ok === true, mineRun);
  svc.active.clear();
  const list = await svc.call({ kind: 'terminal', label: 'test' }, 'jobs.list', {});
  const m = list.data.find((j) => j.id === 'morning');
  check('the list says who owns a job and gives it no next time here', m && m.owner === PREVIEW && m.next === null && list.data.find((j) => j.id === 'noon').owner === 'faustian2', list.data.map((j) => [j.id, j.owner, j.next]));
  fs.writeFileSync(OWNERS, '{ broken');
  const unsure = await svc.call({ kind: 'terminal', label: 'test' }, 'jobs.run', { job: 'noon' });
  check('with owners.json broken nothing runs here, not even a job of v2\'s', unsure.ok === true && unsure.data.status === 'skipped' && /owner cannot be told/.test(unsure.data.reason), unsure);
  fs.rmSync(OWNERS, { force: true });
  svc.stop();

  // ---- a holder that was paused past the 30 s and finds its lock taken over must not delete the new holder's lock
  fs.rmSync(LOCK, { force: true });
  const slow = owners.acquire(JOBS);
  check('lock: taken when free', slow.ok === true && fs.existsSync(LOCK));
  const own = JSON.parse(fs.readFileSync(LOCK, 'utf8'));
  check('lock: it says whose it is', typeof own.id === 'string' && own.id.length >= 8 && own.pid === process.pid, own);
  const aged = realNow() / 1000 - 31;
  fs.utimesSync(LOCK, aged, aged);
  const quick = owners.acquire(JOBS);
  check('lock: a lock older than 30 s is taken over by the next', quick.ok === true && JSON.parse(fs.readFileSync(LOCK, 'utf8')).id !== own.id);
  slow.release();
  check('lock: the paused holder\'s release leaves the new holder\'s lock alone', fs.existsSync(LOCK) && owners.acquire(JOBS).ok === false);
  quick.release();
  check('lock: the holder\'s own release removes it', !fs.existsSync(LOCK) && fs.readdirSync(JOBS).filter((n) => n.startsWith('owners.lock')).length === 0, fs.readdirSync(JOBS));
  // An empty, unreadable or id-less lock is not ours: it stays; only a lock with our id is released.
  for (const [what, content] of [['empty', ''], ['not JSON', '{ half'], ['without an id', JSON.stringify({ pid: process.pid })], ['with another id', JSON.stringify({ id: 'someone-else' })], ['a JSON string', '"x"']]) {
    fs.rmSync(LOCK, { force: true });
    const mineNow = owners.acquire(JOBS);
    fs.writeFileSync(LOCK, content);
    mineNow.release();
    check(`lock: a lock that is ${what} is not released as ours`, fs.existsSync(LOCK) && fs.readFileSync(LOCK, 'utf8') === content && fs.readdirSync(JOBS).filter((n) => n.startsWith('owners.lock.')).length === 0, fs.readdirSync(JOBS));
  }
  fs.rmSync(LOCK, { force: true });
  const twice = owners.acquire(JOBS); twice.release(); twice.release();
  check('lock: releasing twice, or after it is gone, is harmless', owners.acquire(JOBS).ok === true);
  fs.rmSync(LOCK, { force: true });
  fs.writeFileSync(LOCK, JSON.stringify({ pid: 1 })); fs.utimesSync(LOCK, aged, aged);
  const legacy = owners.acquire(JOBS);
  check('lock: a stale lock without an id (an older build\'s) is taken over and released as before', legacy.ok === true); legacy.release();
  check('lock: ...and nothing is left behind', fs.readdirSync(JOBS).filter((n) => n.startsWith('owners.lock')).length === 0);

  // ---- an owners.json that cannot be read: v2 runs nothing (above), and says so, once
  const sent = [];
  const windows = new Map([['w1', { id: 'w1' }], ['r1', { id: 'r1', runner: true }]]);
  const said = [];
  const hub2 = { log: (what, data) => said.push([what, data]), windows: () => windows, toWindow: (w, m) => sent.push([w.id, m]), toWindows() {}, ask: async () => ({}) };
  const svc2 = service.create(hub2);
  const notices = () => sent.filter(([, m]) => m.t === 'jobsNotice');
  svc2.evaluate();
  check('a readable (missing) owners.json: no notice', notices().length === 0);
  fs.writeFileSync(OWNERS, '{ broken');
  svc2.evaluate();
  check('unreadable owners.json: the editor window is told, with the reason', notices().length === 1 && notices()[0][0] === 'w1' && notices()[0][1].what === 'ownersUnreadable' && notices()[0][1].why.length > 0, notices());
  check('...a job runner window is not', notices().every(([id]) => id !== 'r1'));
  check('...and it is logged', said.some(([w]) => /owners\.json is not understood/.test(w)));
  svc2.evaluate(); svc2.evaluate();
  check('...once, not at every minute', notices().length === 1, notices().length);
  await svc2.fromWindow({ id: 'w2' }, { t: 'jobsConfig', settings: {} });
  check('a window that joins while it is unreadable is told too', notices().length === 2 && notices()[1][0] === 'w2', notices().map(([id]) => id));
  await svc2.fromWindow({ id: 'r2', runner: true }, { t: 'jobsConfig', settings: {} });
  check('...but not a runner window', notices().length === 2);
  fs.writeFileSync(OWNERS, JSON.stringify({ v: 1, jobs: {} }));
  svc2.evaluate();
  check('readable again: the window is told, with nothing (the notice is cleared)', notices().length === 3 && notices()[2][1].why === '', notices().map(([, m]) => m.why));
  fs.rmSync(OWNERS, { force: true });
  svc2.stop();

  console.log(failed ? `${failed} failed` : 'all passed');
  fs.rmSync(HOME, { recursive: true, force: true });
  process.exit(failed ? 1 : 0);
})().catch((error) => { console.log('FAIL', error && error.stack); process.exit(1); });
