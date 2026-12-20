// Scheduled jobs with Faustian closed (phase 2 of docs/plans/jobs.md): the alarm clock's tick
// (jobs/tick.js) starts a hub with no window, which catches up what is due, runs it once, writes
// the alarm for this system (through a stand-in for launchctl, systemctl and schtasks: nothing of
// the real system is touched) and exits when idle. A scratch home and a stub ACP agent.
// Run: node test/jobs-schedule.test.js
const fs = require('fs');
const os = require('os');
const path = require('path');
const { spawn } = require('child_process');

const HOME = fs.mkdtempSync(path.join(os.tmpdir(), 'faustian-jobssched-'));
process.env.HOME = HOME; process.env.USERPROFILE = HOME;
// Never the user's own: the chat this may run in, and systemd's folder.
for (const k of ['FAUSTIAN_CHAT', 'FAUSTIAN_CHAT_TOKEN', 'FAUSTIAN_JOB', 'FAUSTIAN_RUN', 'XDG_CONFIG_HOME']) { delete process.env[k]; }
const AGENT_LOG = path.join(HOME, 'agent.log');
const SYSTEM_LOG = path.join(HOME, 'system.log');
const SYSTEM_STUB = path.join(HOME, 'system-stub.js');
fs.writeFileSync(SYSTEM_STUB, `require('fs').appendFileSync(${JSON.stringify(SYSTEM_LOG)}, JSON.stringify(process.argv.slice(2)) + '\\n');\n`);
Object.assign(process.env, {
  FAUSTIAN_TEST_AGENT: path.join(__dirname, 'stub-agent.js'),
  STUB_AGENT_LOG: AGENT_LOG,
  FAUSTIAN_JOBS_SYSTEM_STUB: SYSTEM_STUB,
  FAUSTIAN_HUB_IDLE_MS: '2000',
});
const platform = require('../platform');
const alarm = require('../jobs/alarm');
const SOCK = platform.hubSocket(HOME);

let passed = 0;
let failed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : (extra === undefined ? '' : typeof extra === 'string' ? extra : JSON.stringify(extra).slice(0, 600))); };
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const until = async (fn, ms = 20000) => { const end = Date.now() + ms; for (;;) { const v = await fn(); if (v || Date.now() > end) { return v; } await sleep(250); } };
const lines = (file) => { try { return fs.readFileSync(file, 'utf8').split('\n').filter(Boolean); } catch { return []; } };
const runs = () => lines(path.join(HOME, '.faustian', 'jobs', 'runs.jsonl')).map((l) => JSON.parse(l));
const system = () => lines(SYSTEM_LOG).map((l) => JSON.parse(l));
const hubStops = () => lines(path.join(HOME, '.faustian', 'remote', 'hub.log')).filter((l) => / hub stopped /.test(l)).length;
const hubStarts = () => lines(path.join(HOME, '.faustian', 'remote', 'hub.log')).filter((l) => / hub started /.test(l)).length;
// Whether a hub answers on the socket (a hub that ended leaves its socket file; the next one clears it).
const hubUp = () => new Promise((resolve) => {
  const c = require('net').connect(SOCK);
  const timer = setTimeout(() => { c.destroy(); resolve(false); }, 2000);
  c.once('connect', () => { clearTimeout(timer); c.end(); resolve(true); });
  c.once('error', () => { clearTimeout(timer); resolve(false); });
});

// ------------------------------------------------------------ the scratch home

const dataDir = path.join(HOME, '.faustian');
const jobsDir = path.join(dataDir, 'jobs');
fs.mkdirSync(jobsDir, { recursive: true });
const folder = (name) => { const d = path.join(HOME, 'projects', name); fs.mkdirSync(d, { recursive: true }); return d; };
fs.writeFileSync(path.join(dataDir, 'accounts.json'), JSON.stringify([{ id: 'claude-work', tool: 'claude', label: 'Work', directory: path.join(dataDir, 'accounts', 'claude-work') }]));
fs.writeFileSync(path.join(jobsDir, 'settings.json'), JSON.stringify({ enabled: true, keepAwake: false, maxConcurrent: 2, perAccount: 2, minQuotaLeft: 25, lang: 'en' }));

// A daily time ten minutes ago (missed while the computer was off) and one ten minutes ahead.
const at = (ms) => { const d = new Date(ms); return `${d.getMinutes()} ${d.getHours()} * * *`; };
const past = at(Date.now() - 10 * 60000);
const ahead = at(Date.now() + 10 * 60000);
const writeJob = (id, extra) => fs.writeFileSync(path.join(jobsDir, `${id}.json`), JSON.stringify({ v: 1, id, name: id, account: 'claude-work', folder: folder(id), prompt: `REPLY: ${id} ran`, permissions: { allow: ['read'], otherwise: 'reject' }, ...extra }, null, 2));
writeJob('catch-up', { schedule: { cron: past }, missed: 'once' });
writeJob('skipper', { schedule: { cron: past }, missed: 'skip' });
writeJob('later', { schedule: { cron: ahead } });
writeJob('launched', {});
// The hub has known these jobs for an hour: the time ten minutes ago is a missed occurrence.
const hourAgo = Date.now() - 3600000;
fs.writeFileSync(path.join(jobsDir, 'state.json'), JSON.stringify({ jobs: { 'catch-up': { since: hourAgo }, skipper: { since: hourAgo }, later: { since: hourAgo } }, confirmed: {}, pausedAll: false }));

const tick = () => new Promise((resolve) => {
  const p = spawn(process.execPath, [path.join(__dirname, '..', 'jobs', 'tick.js')], { env: { ...process.env, ELECTRON_RUN_AS_NODE: '1' }, stdio: 'ignore' });
  p.on('close', resolve);
});

async function main() {
  process.on('exit', () => {
    for (const l of lines(path.join(dataDir, 'remote', 'hub.log'))) { const m = / hub started \{"pid":(\d+)/.exec(l); if (m) { try { process.kill(Number(m[1])); } catch { /* gone */ } } }
    try { fs.rmSync(HOME, { recursive: true, force: true }); } catch { /* still writing */ }
  });

  // ---- two ticks at once: one hub, one run for the occurrence
  const codes = await Promise.all([tick(), tick()]);
  check('two ticks at once both end well', codes.every((c) => c === 0), codes);
  check('a hub answers after the ticks', await hubUp());
  await until(() => runs().some((r) => r.job === 'catch-up' && r.outcome !== 'running'));
  await sleep(1500);
  check('only one hub took the socket', hubStarts() === 1, hubStarts());
  const caught = runs().filter((r) => r.job === 'catch-up');
  check('the missed occurrence ran once, late, by the schedule', caught.length === 1 && caught[0].outcome === 'done' && caught[0].trigger === 'schedule', caught);
  const rec = JSON.parse(fs.readFileSync(path.join(jobsDir, 'runs', 'catch-up', `${caught[0] && caught[0].run}.json`), 'utf8'));
  check('its record says it was late and why', rec.late === true && rec.missedCount === 1 && /catch-up ran/.test(rec.reply), { late: rec.late, missedCount: rec.missedCount });
  const skipped = runs().filter((r) => r.job === 'skipper');
  check('missed: skip writes a skipped line, reason missed, and runs nothing', skipped.length === 1 && skipped[0].outcome === 'skipped' && skipped[0].reason === 'missed', skipped);
  check('nothing ran for a time still ahead, or for a launched job', !runs().some((r) => r.job === 'later' || r.job === 'launched'));
  const state = JSON.parse(fs.readFileSync(path.join(jobsDir, 'state.json'), 'utf8'));
  check('the occurrence is saved in the state, so it is not run again', state.jobs['catch-up'].lastOccurrence > hourAgo, state.jobs['catch-up']);

  // ---- the alarm: written for this system, through the stand-in for its commands
  const p = alarm.paths();
  const sys = system();
  if (process.platform === 'darwin') {
    check('macOS: the launchd agent is written and bootstrapped', fs.existsSync(p.plist) && sys.some((a) => a[0] === 'launchctl' && a[1] === 'bootstrap'), sys);
  } else if (process.platform === 'win32') {
    check('Windows: the task is created from its XML', fs.existsSync(p.taskXml) && sys.some((a) => a[0] === 'schtasks' && a.includes('/Create') && a.includes('/XML')), sys);
  } else {
    check('Linux: the systemd timer is written and enabled', fs.existsSync(p.timer) && sys.some((a) => a[0] === 'systemctl' && a.includes('enable')), sys);
  }
  check('the stable script the alarm starts is there', fs.existsSync(p.bin) || fs.existsSync(p.cmd || ''), p);
  check('the jobs the alarm counts: the scheduled ones only', alarm.alarmJobs([{ id: 'later', job: { schedule: { cron: ahead }, whenClosed: true } }, { id: 'launched', job: { schedule: null } }], { jobs: {} }).length === 1);

  // ---- no window and no run: the hub exits
  // Watched in the hub's log: a probe on the socket would itself keep the hub from being idle.
  const idle1 = await until(() => hubStops() === 1, 20000);
  check('the hub with no window exits when idle', idle1, idle1 ? '' : lines(path.join(dataDir, 'remote', 'hub.log')).slice(-15).join('\n'));

  // ---- a tick later for the same minute: the occurrence is not run again
  await tick();
  check('a later tick starts a hub again', await hubUp());
  await sleep(2500);
  check('the same occurrence does not run twice', runs().filter((r) => r.job === 'catch-up').length === 1, runs().map((r) => r.job));
  check('the hub exits again when idle', await until(() => hubStops() === 2, 20000), lines(path.join(dataDir, 'remote', 'hub.log')).slice(-8).join('\n'));

  // ---- with no scheduled job left, the hub takes the alarm away
  for (const id of ['catch-up', 'skipper', 'later']) { fs.rmSync(path.join(jobsDir, `${id}.json`)); }
  await tick();
  const gone = await until(() => (process.platform === 'darwin' ? !fs.existsSync(p.plist) : process.platform === 'win32' ? !fs.existsSync(p.taskXml) : !fs.existsSync(p.timer)), 15000);
  const sys2 = system();
  check('no scheduled job left: the alarm is removed', gone && (process.platform === 'darwin' ? sys2.some((a) => a[0] === 'launchctl' && a[1] === 'bootout') : process.platform === 'win32' ? sys2.some((a) => a[0] === 'schtasks' && a.includes('/Delete')) : sys2.some((a) => a[0] === 'systemctl' && a.includes('disable'))), sys2.slice(-4));
  check('nothing outside the scratch home was asked of the system (every command went to the stand-in)', system().every((a) => ['launchctl', 'systemctl', 'schtasks', 'loginctl', 'powershell', 'osascript', 'notify-send'].includes(a[0])), system().map((a) => a[0]));
  await until(() => hubStops() === 3, 20000);

  console.log(`\njobs schedule: ${passed} passed, ${failed} failed`);
  process.exit(failed ? 1 : 0);
}

main().catch((err) => { console.error(err); process.exit(1); });
