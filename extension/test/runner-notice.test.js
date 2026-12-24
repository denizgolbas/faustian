// Review of V2G-2/V2G-4: a job's runner is a process of its own. When Faustian 3 owns the data folder and
// a run that was still going ends, the runner records nothing in the folder (ownerguard.js) and has no
// window to say so, so it leaves a line in ~/.faustian/v2-notices.jsonl (notices.js) that a window takes
// at its next start or focus, shows once, and clears. Tried with the real runner process (a run that ends
// at once because its account is not there) in a temporary home, with and without a Faustian 3 owner.
// Run: node test/runner-notice.test.js
const fs = require('fs');
const os = require('os');
const path = require('path');
const { spawnSync } = require('child_process');

const HOME = fs.realpathSync.native(fs.mkdtempSync(path.join(os.tmpdir(), 'fx-rn-')));
process.env.HOME = HOME; process.env.USERPROFILE = HOME;
const DATA = path.join(HOME, '.faustian');
const OWNER = path.join(DATA, 'owner.json');
const notices = require('../notices');

let failed = 0; let passed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : JSON.stringify(extra)); };
const exists = (rel) => fs.existsSync(path.join(DATA, rel));

// ---------------------------------------------------------------- the notices file
fs.mkdirSync(DATA, { recursive: true });
check('nothing there: nothing taken', notices.take(DATA).length === 0);
check('add writes a line', notices.add({ kind: 'jobRunNotRecorded', job: 'j1', name: 'Nightly' }, DATA) === true && exists('v2-notices.jsonl'));
check('...owner-only', process.platform === 'win32' || (fs.statSync(notices.file(DATA)).mode & 0o777) === 0o600);
fs.appendFileSync(notices.file(DATA), '{ half a line\n');
notices.add({ kind: 'jobRunNotRecorded', job: 'j2', name: 'Weekly' }, DATA);
const got = notices.take(DATA);
check('take gives the lines in order, drops the broken one, adds a time', got.length === 2 && got[0].job === 'j1' && got[1].job === 'j2' && typeof got[0].at === 'string', got);
check('...and the file is gone: shown once', !exists('v2-notices.jsonl') && notices.take(DATA).length === 0 && fs.readdirSync(DATA).every((n) => !n.includes('taken')));
for (let i = 0; i < 60; i++) { notices.add({ kind: 'k', n: i }, DATA); }
const many = notices.take(DATA);
check('at most the last 50 are given', many.length === notices.MAX && many[0].n === 10 && many[49].n === 59, many.length);
// Two windows asking at once: one gets them.
notices.add({ kind: 'k', n: 1 }, DATA);
const a = notices.take(DATA); const b = notices.take(DATA);
check('of two takes, one gets the lines and the other none', a.length + b.length === 1, [a.length, b.length]);
check('a folder that cannot be written is not an error', notices.add({ kind: 'k' }, path.join(HOME, 'nope', '\0bad')) === false);

// ---------------------------------------------------------------- the runner process
const RUNNER = path.join(__dirname, '..', 'jobs', 'runner.js');
function runOnce(run) {
  const recordFile = path.join(HOME, `${run}.record.json`);
  fs.writeFileSync(recordFile, JSON.stringify({ run, job: 'j1', account: 'nobody', folder: HOME, lang: 'en', start: Date.now(), definition: { id: 'j1', name: 'Nightly', permissions: {} } }));
  const r = spawnSync(process.execPath, [RUNNER, recordFile], { env: { ...process.env, HOME, USERPROFILE: HOME, ELECTRON_RUN_AS_NODE: '1' }, timeout: 20000, encoding: 'utf8' });
  return r;
}
const recordOf = (run) => path.join(DATA, 'jobs', 'runs', 'j1', `${run}.json`);

fs.rmSync(OWNER, { force: true });
let r = runOnce('r-control');
check('control: without an owner the runner ends and records the run', r.status === 0 && fs.existsSync(recordOf('r-control')) && exists('jobs/runs.jsonl'), { status: r.status, err: String(r.stderr).slice(0, 300) });
check('control: ...and leaves no notice', !exists('v2-notices.jsonl'));

fs.rmSync(path.join(DATA, 'jobs'), { recursive: true, force: true });
fs.writeFileSync(OWNER, JSON.stringify({ v: 1, app: 'faustian3', version: '3.0.0' }));
r = runOnce('r-managed');
check('Faustian 3 owns the folder: the runner still ends', r.status === 0, { status: r.status, err: String(r.stderr).slice(0, 300) });
check('...and records nothing in the jobs folder', !fs.existsSync(recordOf('r-managed')) && !exists('jobs/runs.jsonl'), fs.existsSync(path.join(DATA, 'jobs')) ? fs.readdirSync(path.join(DATA, 'jobs')) : 'no jobs folder');
const left = notices.take(DATA);
check('...but leaves one notice: what was not recorded (job, run, outcome, why)', left.length === 1 && left[0].kind === 'jobRunNotRecorded' && left[0].job === 'j1' && left[0].name === 'Nightly' && left[0].run === 'r-managed' && left[0].outcome === 'failed' && /account/.test(left[0].reason), left);
check('...taken once: a second look finds none', notices.take(DATA).length === 0);

// ---------------------------------------------------------------- the window's side (extension.js is not loadable here: its source)
// Source as the repository has it, whatever the checkout did to the line endings (CRLF on a Windows checkout).
const ext = fs.readFileSync(path.join(__dirname, '..', 'extension.js'), 'utf8').replace(/\r\n/g, '\n');
check('the window takes the notices at start and when it gets focus', /showNotices\(\);\n[^\n]*onDidChangeWindowState\(\(e\) => \{ if \(e\.focused\) \{ showNotices\(\); \} \}\)/.test(ext));
check('...and shows them as a warning with the count and the names', /function showNotices\(\) \{[\s\S]*notices\.take\(DATA_DIR\)[\s\S]*showWarningMessage\(t\('noticeRunsNotRecorded', runs\.length, names\)\)/.test(ext));
const i18n = fs.readFileSync(path.join(__dirname, '..', 'i18n.js'), 'utf8').replace(/\r\n/g, '\n');
check('...in both languages', (i18n.match(/noticeRunsNotRecorded:/g) || []).length === 2);
const exporter = require('../exporter');
check('the export names the notices file as left out, never copies it', exporter.LEFT_OUT.some((l) => l.path === 'v2-notices.jsonl') && !exporter.INCLUDE.some((x) => x.file === 'v2-notices.jsonl'));

fs.rmSync(HOME, { recursive: true, force: true });
console.log(`${failed ? 'FAIL' : 'ok'} runner-notice.test.js: ${passed} passed, ${failed} failed`);
process.exit(failed ? 1 : 0);
