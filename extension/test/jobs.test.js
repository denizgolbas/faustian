// Jobs without a hub: cron with time zones and daylight saving, the scheduler with a fake clock,
// the permission rules, the schema, the store, and the alarm files (with a stand-in for launchctl,
// systemctl and schtasks, in a scratch home). Run: node test/jobs.test.js
const fs = require('fs');
const os = require('os');
const path = require('path');
const { execFileSync } = require('child_process');

const HOME = fs.mkdtempSync(path.join(os.tmpdir(), 'faustian-jobs-'));
process.env.HOME = HOME; process.env.USERPROFILE = HOME;
// systemd's folder follows XDG_CONFIG_HOME: never the user's own.
delete process.env.XDG_CONFIG_HOME;
const STUB_LOG = path.join(HOME, 'system.log');
const STUB = path.join(HOME, 'system-stub.js');
fs.writeFileSync(STUB, `require('fs').appendFileSync(${JSON.stringify(STUB_LOG)}, JSON.stringify(process.argv.slice(2)) + '\\n');\nif (process.argv[2] === 'launchctl' && process.argv[3] === 'print-disabled') { console.log(process.env.STUB_DISABLED ? '"dev.faustian.jobs" => disabled' : ''); }\nif (process.argv[2] === 'schtasks' && process.argv[3] === '/Query') { console.log(process.env.STUB_DISABLED ? 'Status: Disabled' : 'Status: Ready'); }\nif (process.argv[2] === 'loginctl') { console.log('Linger=no'); }\n`);
process.env.FAUSTIAN_JOBS_SYSTEM_STUB = STUB;

const cron = require('../jobs/cron');
const scheduler = require('../jobs/scheduler');
const policy = require('../jobs/policy');
const { validate } = require('../jobs/validate');
const store = require('../jobs/store');
const alarm = require('../jobs/alarm');

let passed = 0;
let failed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : (extra === undefined ? '' : typeof extra === 'string' ? extra : JSON.stringify(extra))); };
const wall = (ms, tz) => new Date(ms).toLocaleString('sv-SE', { timeZone: tz }).slice(0, 16);
const throws = (fn, re) => { try { fn(); return false; } catch (err) { return re.test(err.message); } };
process.on('exit', () => { try { fs.rmSync(HOME, { recursive: true, force: true }); } catch { /* ignore */ } });

// ---------------------------------------------------------------- cron

{
  const s = cron.parse({ cron: '*/15 9-17 * * mon-fri' });
  check('cron: steps, ranges and names', s.minute.join() === '0,15,30,45' && s.hour.length === 9 && s.weekday.join() === '1,2,3,4,5', s);
  check('cron: 7 is Sunday', cron.parse({ cron: '0 0 * * 7' }).weekday.join() === '0');
  check('cron: lists and month names', cron.parse({ cron: '5,10 1 1,15 jan,jul *' }).month.join() === '1,7');
  check('cron: @daily and @hourly', cron.parse({ cron: '@daily' }).hour.join() === '0' && cron.parse({ cron: '@hourly' }).hour.length === 24);
  check('cron: four fields refused', throws(() => cron.parse({ cron: '0 9 * *' }), /five fields/));
  check('cron: a value out of range refused', throws(() => cron.parse({ cron: '61 9 * * *' }), /outside/));
  check('cron: a backwards range refused', throws(() => cron.parse({ cron: '0 9-5 * * *' }), /backwards/));
  check('cron: an unknown time zone refused', throws(() => cron.parse({ cron: '0 9 * * *', tz: 'Mars/Olympus' }), /unknown time zone/));
  const from = Date.UTC(2026, 11, 18, 12, 0); // Friday 18 Dec 2026, 15:00 in Istanbul
  const five = cron.next({ cron: '0 9 * * 1-5', tz: 'Europe/Istanbul' }, from, 5).map((x) => wall(x, 'Europe/Istanbul'));
  check('cron: next five weekdays at 09:00 (Istanbul, no daylight saving)', five.join('|') === '2026-12-21 09:00|2026-12-22 09:00|2026-12-23 09:00|2026-12-24 09:00|2026-12-25 09:00', five);
  check('cron: Istanbul 09:00 is 06:00 UTC', new Date(cron.next({ cron: '0 9 * * *', tz: 'Europe/Istanbul' }, from, 1)[0]).toISOString().slice(11, 16) === '06:00');
  // Berlin, spring forward on 29 March 2026: 02:00-03:00 does not exist.
  const spring = cron.next({ cron: '30 2 * * *', tz: 'Europe/Berlin' }, Date.UTC(2026, 2, 28, 12), 2);
  check('cron: a skipped time runs at the first minute after the jump (Berlin)', wall(spring[0], 'Europe/Berlin') === '2026-03-29 03:00' && wall(spring[1], 'Europe/Berlin') === '2026-03-30 02:30', spring.map((x) => wall(x, 'Europe/Berlin')));
  // Berlin, fall back on 25 October 2026: 02:30 happens twice.
  const fall = cron.next({ cron: '30 2 * * *', tz: 'Europe/Berlin' }, Date.UTC(2026, 9, 24, 12), 2);
  check('cron: a doubled time runs once, the first time (Berlin)', new Date(fall[0]).toISOString() === '2026-10-25T00:30:00.000Z' && wall(fall[1], 'Europe/Berlin') === '2026-10-26 02:30', fall.map((x) => new Date(x).toISOString()));
  const ny = cron.next({ cron: '*/30 1-3 * * *', tz: 'America/New_York' }, Date.UTC(2026, 2, 8, 5), 6).map((x) => wall(x, 'America/New_York'));
  check('cron: New York spring forward: the skipped hour runs once, at 03:00', ny.join('|') === '2026-03-08 01:00|2026-03-08 01:30|2026-03-08 03:00|2026-03-08 03:30|2026-03-09 01:00|2026-03-09 01:30', ny);
  const nyFall = cron.between({ cron: '0 * * * *', tz: 'America/New_York' }, Date.UTC(2026, 10, 1, 4, 30), Date.UTC(2026, 10, 1, 8, 30));
  check('cron: New York fall back: the doubled 01:00 runs once', nyFall.length === 3 && nyFall.filter((x) => wall(x, 'America/New_York').endsWith('01:00')).length === 1, nyFall.map((x) => new Date(x).toISOString()));
  const at = cron.next({ at: '2026-12-24T09:00', tz: 'Europe/Istanbul' }, from, 3);
  check('cron: at runs once', at.length === 1 && wall(at[0], 'Europe/Istanbul') === '2026-12-24 09:00');
  check('cron: at in the past never runs', cron.next({ at: '2025-01-01T09:00' }, from, 1).length === 0);
  check('cron: day of month or day of week, when both are given', cron.next({ cron: '0 12 13 * 5', tz: 'UTC' }, Date.UTC(2026, 10, 1), 3).map((x) => new Date(x).toISOString().slice(0, 10)).join() === '2026-11-06,2026-11-13,2026-11-20');
  check('cron: 31st only in months that have it', cron.next({ cron: '0 0 31 * *', tz: 'UTC' }, Date.UTC(2026, 0, 31, 1), 2).map((x) => new Date(x).toISOString().slice(0, 10)).join() === '2026-03-31,2026-05-31');
  check('cron: Feb 29 found years ahead', new Date(cron.next({ cron: '0 0 29 2 *', tz: 'UTC' }, Date.UTC(2026, 0, 1), 1)[0]).toISOString().slice(0, 10) === '2028-02-29');
  check('cron: presets', cron.PRESETS.weekdaysAt(9, 0) === '0 9 * * 1-5' && cron.PRESETS.everyHours(3) === '0 */3 * * *');
  check('cron: described in short Turkish words for Pano', ['0 21 * * *', '30 23 * * 1-5', '0 */3 * * *', '*/15 * * * *', '0 9 * * 1,3'].map((x) => cron.describeTr({ cron: x })).join('|') === 'her gün|Pzt-Cum|her 3 saatte|her 15 dakikada|Pzt, Çar');
  check('cron: described in words', cron.describe({ cron: '0 9 * * 1-5' }) === 'every weekday at 09:00' && cron.describe({ cron: '*/5 * * * *' }) === 'every 5 minutes');
  const t0 = Date.now();
  for (let i = 0; i < 200; i++) { cron.next({ cron: '*/5 * * * *', tz: 'Europe/Berlin' }, Date.now() + i * 60000, 5); }
  check('cron: fast enough for a check every minute', Date.now() - t0 < 3000, `${Date.now() - t0} ms`);
}

// ---------------------------------------------------------------- the scheduler

{
  const job = (extra = {}) => store.normalize({ v: 1, id: 'j', name: 'J', account: 'a', folder: '/tmp', prompt: 'p', schedule: { cron: '*/5 * * * *', tz: 'UTC' }, ...extra });
  const T = Date.UTC(2026, 11, 18, 9, 0, 10);
  let state = { jobs: {} };
  let out = scheduler.evaluate({ jobs: [{ id: 'j', job: job() }], state, now: T });
  check('scheduler: a job seen for the first time starts counting, nothing caught up', !out.start.length && state.jobs.j.since === T);
  out = scheduler.evaluate({ jobs: [{ id: 'j', job: job() }], state, now: T + 5 * 60000 });
  check('scheduler: due on time', out.start.length === 1 && out.start[0].occurrence === Date.UTC(2026, 11, 18, 9, 5) && !out.start[0].late, out);
  out = scheduler.evaluate({ jobs: [{ id: 'j', job: job() }], state, now: T + 5 * 60000 + 20000 });
  check('scheduler: the same occurrence never twice (a second tick in the same minute)', !out.start.length);
  {
    // Made at 08:59:30 for 09:00, first seen at 09:00:01: the 09:00 run still happens.
    const fresh = job({ created: Date.UTC(2026, 11, 18, 8, 59, 30), schedule: { cron: '0 9 * * *', tz: 'UTC' } });
    const s1 = { jobs: {} };
    const o1 = scheduler.evaluate({ jobs: [{ id: 'j', job: fresh }], state: s1, now: Date.UTC(2026, 11, 18, 9, 0, 1) });
    check('scheduler: a job made just before its time runs even if first seen after it', o1.start.length === 1 && o1.start[0].occurrence === Date.UTC(2026, 11, 18, 9, 0) && !o1.start[0].late, o1);
    // A job file made long ago (copied in, or seen for the first time after a long time) catches nothing up.
    const old = job({ created: Date.UTC(2026, 11, 17, 9, 0), schedule: { cron: '0 9 * * *', tz: 'UTC' } });
    const s2 = { jobs: {} };
    const o2 = scheduler.evaluate({ jobs: [{ id: 'j', job: old }], state: s2, now: Date.UTC(2026, 11, 18, 9, 0, 1) });
    check('scheduler: an old job seen for the first time catches nothing up', !o2.start.length && !o2.skip.length && s2.jobs.j.since === Date.UTC(2026, 11, 18, 9, 0, 1), o2);
  }
  // A late timer (the hub slept 40 minutes): run once, late.
  out = scheduler.evaluate({ jobs: [{ id: 'j', job: job() }], state, now: T + 45 * 60000 + 70000 });
  check('scheduler: a late timer runs on time when within the minute', out.start.length === 1);
  out = scheduler.evaluate({ jobs: [{ id: 'j', job: job() }], state, now: T + 3 * 3600000 + 10 * 60000 + 30000 + 120000 });
  check('scheduler: after a sleep gap, missed once: one late run', out.start.length === 1 && out.start[0].late && out.start[0].missedCount > 1, out);
  const skipState = { jobs: { j: { since: T } } };
  out = scheduler.evaluate({ jobs: [{ id: 'j', job: job({ missed: 'skip' }) }], state: skipState, now: T + 3 * 3600000 + 150000 });
  check('scheduler: after a sleep gap, missed skip: nothing runs, one skipped entry', !out.start.length && out.skip.length === 1 && out.skip[0].reason === 'missed', out);
  const oldState = { jobs: { j: { since: T } } };
  out = scheduler.evaluate({ jobs: [{ id: 'j', job: job({ schedule: { cron: '0 9 * * *', tz: 'UTC' } }) }], state: oldState, now: Date.UTC(2026, 11, 19, 23, 0) });
  check('scheduler: more than missedWithinHours late is skipped even with once', !out.start.length && out.skip.length === 1);
  const pausedState = { jobs: { j: { since: T, paused: true } } };
  out = scheduler.evaluate({ jobs: [{ id: 'j', job: job() }], state: pausedState, now: T + 3600000 });
  check('scheduler: a paused job does not run, and its time passes', !out.start.length && pausedState.jobs.j.lastOccurrence === Date.UTC(2026, 11, 18, 10, 0));
  pausedState.jobs.j.paused = false;
  out = scheduler.evaluate({ jobs: [{ id: 'j', job: job() }], state: pausedState, now: T + 3600000 + 1000 });
  check('scheduler: resuming does not catch up what passed while paused', !out.start.length);
  // A clock jump backwards: nothing runs twice.
  const jumpState = { jobs: { j: { since: T, lastOccurrence: Date.UTC(2026, 11, 18, 9, 30) } } };
  out = scheduler.evaluate({ jobs: [{ id: 'j', job: job() }], state: jumpState, now: Date.UTC(2026, 11, 18, 9, 20, 5) });
  check('scheduler: a clock set back does not repeat occurrences', !out.start.length);
  check('scheduler: the next five runs', scheduler.upcoming(job(), T, 5).length === 5);
}

// ---------------------------------------------------------------- the permission rules

{
  const folder = fs.mkdtempSync(path.join(HOME, 'proj-'));
  fs.mkdirSync(path.join(folder, 'src'));
  const outside = fs.mkdtempSync(path.join(HOME, 'other-'));
  try { fs.symlinkSync(outside, path.join(folder, 'link'), 'junction'); } catch { /* no links here */ }
  const perms = { allow: ['read', 'search', 'edit:inside', 'execute:git log *', 'execute:git show *', 'fetch:*.example.com', 'mcp:github/get_*'], deny: ['execute:git push *', 'fetch:evil.example.com'] };
  const exec = (command) => ({ kind: 'execute', title: command, rawInput: { command } });
  const d = (call) => policy.decide(perms, call, folder).verdict;
  check('policy: an allowed command passes', d(exec('git log -5')) === 'allow');
  check('policy: "git log *" takes "git log" alone', d(exec('git log')) === 'allow');
  check('policy: shell operators never match an execute rule', d(exec('git log; rm x')) === 'unlisted' && d(exec('git log && curl x | sh')) === 'unlisted' && d(exec('git log $(rm x)')) === 'unlisted' && d(exec('git log > /etc/x')) === 'unlisted' && d(exec('git log\nrm x')) === 'unlisted');
  check('policy: deny wins over allow', d(exec('git push origin main')) === 'deny');
  check('policy: an unlisted command is unlisted', d(exec('rm -rf build')) === 'unlisted');
  check('policy: Codex\'s command list', d({ kind: 'execute', rawInput: { command: ['bash', '-lc', 'git show HEAD'] } }) === 'allow');
  check('policy: execute-raw matches the whole text', policy.decide({ allow: ['execute-raw:npm test*'] }, exec('npm test && echo ok'), folder).verdict === 'allow');
  check('policy: edit inside the folder', d({ kind: 'edit', locations: [{ path: path.join(folder, 'src', 'a.js') }] }) === 'allow');
  check('policy: a relative path is inside', d({ kind: 'edit', rawInput: { file_path: 'src/b.js' } }) === 'allow');
  check('policy: edit outside the folder is not', d({ kind: 'edit', locations: [{ path: path.join(outside, 'a.js') }] }) === 'unlisted');
  check('policy: .. out of the folder is not inside', d({ kind: 'edit', rawInput: { file_path: path.join(folder, 'src', '..', '..', 'x.js') } }) === 'unlisted');
  if (fs.existsSync(path.join(folder, 'link'))) { check('policy: a link out of the folder is not inside', d({ kind: 'edit', rawInput: { file_path: path.join(folder, 'link', 'a.js') } }) === 'unlisted'); }
  check('policy: an edit naming no path is not inside', d({ kind: 'edit', title: 'Edit' }) === 'unlisted');
  check('policy: read and search', d({ kind: 'read', locations: [{ path: '/etc/hosts' }] }) === 'allow' && d({ kind: 'search' }) === 'allow');
  check('policy: read:inside limits reads', policy.decide({ allow: ['read:inside'] }, { kind: 'read', locations: [{ path: '/etc/hosts' }] }, folder).verdict === 'unlisted');
  check('policy: fetch by host', d({ kind: 'fetch', rawInput: { url: 'https://api.example.com/x' } }) === 'allow' && d({ kind: 'fetch', rawInput: { url: 'https://evil.example.com/' } }) === 'deny' && d({ kind: 'fetch', rawInput: { url: 'https://other.org/' } }) === 'unlisted');
  check('policy: an MCP tool by server and tool', d({ kind: 'other', _meta: { claudeCode: { toolName: 'mcp__github__get_issue' } } }) === 'allow' && d({ kind: 'other', _meta: { claudeCode: { toolName: 'mcp__github__create_issue' } } }) === 'unlisted');
  check('policy: think is not allowed unless listed', d({ kind: 'think' }) === 'unlisted');
  check('policy: a job that runs commands writes', policy.writes(store.normalize({ permissions: { allow: ['execute:npm test'], otherwise: 'reject' } })) && !policy.writes(store.normalize({ permissions: { allow: ['read'], otherwise: 'reject' } })));
  check('policy: a summary says the kind and the command, no content', policy.summary(exec('git log -5'), folder) === 'execute: git log -5');
}

// ---------------------------------------------------------------- the schema and the store

{
  const folder = fs.mkdtempSync(path.join(HOME, 'work-'));
  const good = { v: 1, id: 'daily-review', name: 'Daily review', account: 'claude-work', folder, prompt: 'Review {{yesterday}}', schedule: { cron: '0 9 * * 1-5' }, permissions: { allow: ['read'], otherwise: 'ask', askMinutes: 60, afterAsk: 'reject' }, limits: { timeoutMinutes: 30, maxTurns: 3 } };
  check('schema: a good job passes', validate(good, { checkFolder: true }).length === 0, validate(good, { checkFolder: true }));
  check('schema: a missing account is reported', validate({ ...good, account: undefined }).some((p) => /account: is required/.test(p)));
  check('schema: an unknown field is reported', validate({ ...good, colour: 'red' }).some((p) => /colour: unknown field/.test(p)));
  check('schema: later phases are refused by name', validate({ ...good, then: [] }).some((p) => /chains are not built yet/.test(p)) && validate({ ...good, kind: 'shell' }).length > 0);
  check('schema: a bad cron is reported', validate({ ...good, schedule: { cron: '0 9 *' } }).some((p) => /schedule: cron needs five fields/.test(p)));
  check('schema: wrong types and ranges', validate({ ...good, limits: { timeoutMinutes: 999 } }).some((p) => /at most 240/.test(p)) && validate({ ...good, permissions: { otherwise: 'maybe' } }).some((p) => /one of ask, reject, fail/.test(p)));
  check('schema: prompt or promptFile, one of them', validate({ ...good, prompt: undefined }).some((p) => /needs prompt/.test(p)) && validate({ ...good, promptFile: 'x.md' }).some((p) => /not both/.test(p)));
  check('schema: an unknown account is reported', validate(good, { accounts: [{ id: 'other' }] }).some((p) => /no account claude-work/.test(p)));
  check('schema: a missing folder is reported', validate({ ...good, folder: path.join(folder, 'nope') }, { checkFolder: true }).some((p) => /does not exist/.test(p)));
  check('schema: an id must be a slug', validate({ ...good, id: 'Daily Review' }).some((p) => /^id: has the wrong form/.test(p)));

  check('store: slugs', store.slugOf('Günlük İnceleme') === 'gunluk-inceleme' && store.slugOf('state') === 'state-job' && store.slugOf('A', new Set(['a'])) === 'a-2');
  store.writeJob(good);
  fs.writeFileSync(path.join(store.dir(), 'broken.json'), '{ nope');
  store.writeJob({ ...good, id: 'mismatch', name: 'Mismatch' });
  fs.renameSync(path.join(store.dir(), 'mismatch.json'), path.join(store.dir(), 'renamed.json'));
  const list = store.listJobs();
  check('store: jobs listed, with the broken ones and their problems', list.length === 3 && list.find((e) => e.id === 'broken').problems[0].includes('not valid JSON') && list.find((e) => e.id === 'renamed').problems.some((p) => /does not match/.test(p)) && !list.find((e) => e.id === 'daily-review').problems.length, list.map((e) => [e.id, e.problems]));
  check('store: state and settings are not jobs', (store.writeState({ jobs: {}, confirmed: {} }), store.writeSettings(store.DEFAULT_SETTINGS), store.listJobs().length === 3));
  if (process.platform !== 'win32') { check('store: job files are owner-only', (fs.statSync(path.join(store.dir(), 'daily-review.json')).mode & 0o077) === 0); }
  const n = store.normalize(good);
  check('store: defaults filled in', n.limits.maxTokens === 3000000 && n.limits.minQuotaLeft === 25 && n.permissions.deny.length === 0 && n.whenClosed === true && n.missed === 'once' && n.overlap === 'skip');
  check('store: the timeout is capped by the setting', store.normalize({ ...good, limits: { timeoutMinutes: 200 } }, { ...store.DEFAULT_SETTINGS, maxTimeoutMinutes: 60 }).limits.timeoutMinutes === 60);
  check('store: changing the folder needs a new confirmation', store.autoHash(good) !== store.autoHash({ ...good, folder: '/elsewhere' }) && store.autoHash(good) === store.autoHash({ ...good, limits: {} }));
  const runId = store.newRunId();
  check('store: run ids sort by time', /^\d{8}-\d{6}-[0-9a-f]{6}$/.test(runId));
  store.writeRecord({ run: runId, job: 'daily-review', outcome: 'done' });
  store.appendRun({ run: runId, job: 'daily-review', outcome: 'done' });
  fs.appendFileSync(path.join(store.dir(), 'runs.jsonl'), '{"half');
  check('store: records found by run id, history read past a half line', store.findRecord(runId).outcome === 'done' && store.readRuns().length === 1);
  fs.writeFileSync(store.transcriptFile('daily-review', runId), '{}\n');
  fs.utimesSync(store.transcriptFile('daily-review', runId), new Date(Date.now() - 100 * 86400000), new Date(Date.now() - 100 * 86400000));
  check('store: old transcripts are removed, records kept', store.pruneTranscripts(90) === 1 && !!store.findRecord(runId));
}

// ---------------------------------------------------------------- the alarm

{
  const stubCalls = () => { try { return fs.readFileSync(STUB_LOG, 'utf8').split('\n').filter(Boolean).map((l) => JSON.parse(l)); } catch { return []; } };
  const J = (id, schedule, extra = {}) => ({ id, job: store.normalize({ v: 1, id, name: id, account: 'a', folder: HOME, prompt: 'p', schedule, ...extra }) });
  const weekday = J('w', { cron: '0 9 * * 1-5' });
  const often = J('o', { cron: '*/5 9-17 * * 1-5' });
  check('alarm: every five minutes needs only twelve entries (any hour)', alarm.calendar([J('f', { cron: '*/5 * * * *' })]).length === 12);
  check('alarm: a weekday job gives five calendar entries', JSON.stringify(alarm.calendar([weekday])) === JSON.stringify([1, 2, 3, 4, 5].map((w) => ({ Minute: 0, Hour: 9, Weekday: w }))));
  check('alarm: more than 48 entries falls back to every five minutes', alarm.calendar([often]) === null && /<key>StartInterval<\/key>\s*<integer>300<\/integer>/.test(alarm.plist([often])));
  check('alarm: another time zone falls back too', alarm.calendar([J('z', { cron: '0 9 * * *', tz: 'Asia/Tokyo' })]) === null);
  check('alarm: day of month and weekday both give entries', alarm.entriesOf(J('b', { cron: '0 8 1 * 1' }).job).length === 2);
  check('alarm: a job not for when Faustian is closed, or paused, needs no alarm', alarm.alarmJobs([J('x', { cron: '0 9 * * *' }, { whenClosed: false }), weekday], { jobs: { w: { paused: true } } }).length === 0);
  const plist = alarm.plist([weekday]);
  check('alarm: the plist runs the stable script at load and at the times', plist.includes('<key>RunAtLoad</key>') && plist.includes(alarm.paths().bin) && plist.includes('<key>Weekday</key>'));
  if (process.platform === 'darwin') {
    const f = path.join(HOME, 'lint.plist');
    fs.writeFileSync(f, plist);
    let lint = '';
    try { lint = execFileSync('plutil', ['-lint', f], { encoding: 'utf8' }); } catch (err) { lint = String(err.stdout || err.message); }
    check('alarm: plutil -lint passes on the plist', /OK/.test(lint), lint);
    fs.writeFileSync(f, alarm.plist([often]));
    try { lint = execFileSync('plutil', ['-lint', f], { encoding: 'utf8' }); } catch (err) { lint = String(err.stdout || err.message); }
    check('alarm: plutil -lint passes on the five-minute plist', /OK/.test(lint), lint);
  }
  const units = alarm.systemdUnits([weekday, often, J('at', { at: '2026-12-24T09:00', tz: 'Europe/Berlin' })]);
  check('alarm: systemd timer has the calendars, Persistent and the service', units.timer.includes('OnCalendar=Mon,Tue,Wed,Thu,Fri *-*-* 09:00:00') && units.timer.includes('Persistent=true') && /OnCalendar=Mon,Tue,Wed,Thu,Fri \*-\*-\* 09,10,11,12,13,14,15,16,17:00,05,10/.test(units.timer) && units.timer.includes('OnCalendar=2026-12-24 09:00:00 Europe/Berlin') && units.service.includes('Type=oneshot'));
  check('alarm: no WakeSystem is written', !/^WakeSystem/m.test(units.timer));
  const xml = alarm.taskXml([weekday]);
  check('alarm: the task runs only while logged on, starts when available, no administrator', xml.includes('<LogonType>InteractiveToken</LogonType>') && xml.includes('<StartWhenAvailable>true</StartWhenAvailable>') && xml.includes('<RunLevel>LeastPrivilege</RunLevel>') && xml.includes('<Monday />') && !xml.includes('<Saturday />'));
  check('alarm: the task falls back to every five minutes', alarm.taskXml([often]).includes('<Interval>PT5M</Interval>'));
  check('alarm: the task XML is balanced', (() => { const tags = xml.replace(/<\?xml[^>]*\?>/, '').match(/<\/?[A-Za-z][^>]*?>/g); const stack = []; for (const t of tags) { if (t.endsWith('/>')) { continue; } if (t.startsWith('</')) { if (stack.pop() !== t.slice(2, -1)) { return false; } } else { stack.push(t.slice(1, -1).split(/\s/)[0]); } } return stack.length === 0; })());
  const script = alarm.scriptText('darwin', '/Applications/Faustian.app/Contents/MacOS/Electron', '/x/jobs/tick.js');
  check('alarm: the script runs the build\'s Node and logs when the app is gone', script.bin.includes('ELECTRON_RUN_AS_NODE=1 exec "$EXE" "$TICK"') && script.bin.includes('is not at'));
  const win = alarm.scriptText('win32', 'C:\\F\\Faustian.exe', 'C:\\F\\tick.js');
  check('alarm: the Windows script and its hidden launcher', win.cmd.includes('set ELECTRON_RUN_AS_NODE=1') && win.vbs.includes(', 0, True'));
  check('alarm: the wake hint is a command to copy, never run', alarm.wakeHint(weekday.job, 'darwin').command === 'sudo pmset repeat wakeorpoweron MTWRF 08:55:00' && alarm.wakeHint(weekday.job, 'linux').command === 'WakeSystem=true');

  // Installing and removing, with the stand-in for the system's commands.
  const state = { jobs: {} };
  let r = alarm.sync([weekday], state, { platform: 'darwin' });
  check('alarm: macOS: written and loaded', r.action === 'written' && fs.existsSync(alarm.paths().plist) && stubCalls().some((c) => c[0] === 'launchctl' && c[1] === 'bootstrap'), r);
  if (process.platform !== 'win32') { check('alarm: the script is owner-only and runnable', (fs.statSync(alarm.paths().bin).mode & 0o777) === 0o700); }
  check('alarm: unchanged jobs change nothing', alarm.sync([weekday], state, { platform: 'darwin' }).action === 'unchanged');
  check('alarm: macOS status: on', alarm.status('darwin').active === true);
  process.env.STUB_DISABLED = '1';
  check('alarm: macOS status: turned off in Login Items', alarm.status('darwin').note === 'backgroundOff');
  delete process.env.STUB_DISABLED;
  r = alarm.sync([], state, { platform: 'darwin' });
  check('alarm: macOS: removed when no job needs it', r.action === 'removed' && !fs.existsSync(alarm.paths().plist) && stubCalls().some((c) => c[0] === 'launchctl' && c[1] === 'bootout'));
  r = alarm.sync([weekday], state, { platform: 'linux' });
  check('alarm: Linux: units written, timer enabled', r.action === 'written' && fs.existsSync(alarm.paths().timer) && stubCalls().some((c) => c.join(' ') === 'systemctl --user enable --now faustian-jobs.timer'));
  check('alarm: Linux status says when lingering is off', alarm.status('linux').note === 'noLinger');
  r = alarm.sync([], state, { platform: 'linux' });
  check('alarm: Linux: removed', r.action === 'removed' && !fs.existsSync(alarm.paths().timer) && !fs.existsSync(alarm.paths().service));
  r = alarm.sync([weekday], state, { platform: 'win32' });
  const created = stubCalls().find((c) => c[0] === 'schtasks' && c[1] === '/Create');
  check('alarm: Windows: the task is created from its XML, by the user', r.action === 'written' && created && created.includes('/XML') && created.includes('Faustian Jobs') && !created.includes('/RU'), created);
  check('alarm: Windows: the XML is UTF-16 with a byte order mark', fs.readFileSync(alarm.paths().taskXml).slice(0, 2).equals(Buffer.from([0xff, 0xfe])));
  check('alarm: Windows status', alarm.status('win32').active === true);
  r = alarm.sync([], state, { platform: 'win32' });
  check('alarm: Windows: the task is deleted', r.action === 'removed' && stubCalls().some((c) => c[0] === 'schtasks' && c[1] === '/Delete'));
  const before = stubCalls().length;
  delete process.env.FAUSTIAN_JOBS_SYSTEM_STUB;
  const guarded = alarm.system('launchctl', ['print', 'x']);
  process.env.FAUSTIAN_JOBS_SYSTEM_STUB = STUB;
  check('alarm: in a scratch home, no real system command runs even without the stand-in', !guarded.ok && /not run/.test(guarded.err) && stubCalls().length === before);
}

console.log(`\njobs: ${passed} passed, ${failed} failed`);
process.exit(failed ? 1 : 0);
