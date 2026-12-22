// Updating on macOS (macupdate.js): the new app is unpacked beside the installed one, checked, and
// swapped in by a script after quit. Tried here with stand-in apps (folders named .app) and the
// signature check replaced, since nothing here is signed: the swap, the wait for a running app,
// giving up, a download that fails its check, a folder that may not be written.
// Run: node test/mac-update.test.js
const fs = require('fs');
const os = require('os');
const path = require('path');
const { spawn, spawnSync, execFileSync } = require('child_process');

let failed = 0;
const check = (name, ok, extra) => { if (!ok) { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : (extra || '')); };
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

if (process.platform !== 'darwin') {
  console.log('PASS skipped: macOS only');
  process.exit(0);
}

const mac = require('../macupdate');
const root = fs.realpathSync.native(fs.mkdtempSync(path.join(os.tmpdir(), 'faustian-macupdate-')));
const write = (file, text, mode) => { fs.mkdirSync(path.dirname(file), { recursive: true }); fs.writeFileSync(file, text, mode ? { mode } : undefined); };

/** A stand-in app: its version in a file, and a program in Contents/MacOS that can be left running. */
function makeApp(dir, version) {
  const app = path.join(dir, "Faustian's.app");
  write(path.join(app, 'Contents', 'version'), version);
  write(path.join(app, 'Contents', 'MacOS', 'Faustian'), 'program\n', 0o755);
  return app;
}
const versionOf = (app) => { try { return fs.readFileSync(path.join(app, 'Contents', 'version'), 'utf8'); } catch { return null; } };
function makeZip(dir, version) {
  const src = path.join(dir, 'src');
  makeApp(src, version);
  const zip = path.join(dir, 'new.zip');
  execFileSync('/usr/bin/ditto', ['-c', '-k', '--keepParent', path.join(src, "Faustian's.app"), zip]);
  return zip;
}
const hidden = (dir) => fs.readdirSync(dir).filter((f) => f.startsWith('.'));
const ok = async () => {};

(async () => {
  check('the app folder is found from the app root', mac.bundleOf('/Applications/Faustian.app/Contents/Resources/app') === '/Applications/Faustian.app');
  check('no app folder, no update', mac.bundleOf('/opt/faustian/resources/app') === null);
  const release = { assets: [{ name: 'Faustian-2.0.0-darwin-arm64.zip' }, { name: 'Faustian-2.0.0-darwin-x64.zip' }, { name: 'Faustian-2.0.0-win32-x64.zip' }] };
  check('the file for this Mac is chosen', mac.assetFor(release, 'arm64').name.endsWith('darwin-arm64.zip') && mac.assetFor(release, 'x64').name.endsWith('darwin-x64.zip'));
  check('a release without a Mac build has none', mac.assetFor({ assets: [{ name: 'x-linux-x64.tar.gz' }] }, 'arm64') === null);

  // ---- The swap, with nothing running
  {
    const dir = path.join(root, 'a'); const work = path.join(dir, 'work'); fs.mkdirSync(work, { recursive: true });
    const app = makeApp(path.join(dir, 'Apps'), 'old');
    const staged = await mac.stage({ zip: makeZip(dir, 'new'), app, work, check: ok, opener: '/usr/bin/true', logFile: path.join(root, 'update.log') });
    check('the new app waits beside the old one', versionOf(staged.staged) === 'new' && path.dirname(staged.staged) === path.dirname(app) && versionOf(app) === 'old');
    const done = spawnSync('/bin/sh', [staged.script], { encoding: 'utf8', timeout: 30000 });
    check('the script ends well', done.status === 0, done.stderr);
    check('the new app is in place', versionOf(app) === 'new');
    check('nothing is left beside it', hidden(path.dirname(app)).length === 0, hidden(path.dirname(app)).join());
    check('a name with a quote in it is handled', fs.existsSync(path.join(app, 'Contents', 'MacOS', 'Faustian')));
  }

  // ---- A Faustian that still runs is waited for
  {
    const dir = path.join(root, 'b'); const work = path.join(dir, 'work'); fs.mkdirSync(work, { recursive: true });
    const app = makeApp(path.join(dir, 'Apps'), 'old');
    const staged = await mac.stage({ zip: makeZip(dir, 'new'), app, work, check: ok, opener: '/usr/bin/true', logFile: path.join(root, 'update.log') });
    // A real program under the app's own path, as Faustian's is (a script would run under the
    // shell's name, and a copy of a system program is not allowed to run): node itself.
    const program = path.join(app, 'Contents', 'MacOS', 'Faustian');
    fs.rmSync(program);
    try { fs.linkSync(process.execPath, program); } catch { fs.copyFileSync(process.execPath, program); fs.chmodSync(program, 0o755); }
    const running = spawn(program, ['-e', 'setTimeout(() => {}, 30000)'], { stdio: 'ignore' });
    await sleep(1000);
    const script = spawn('/bin/sh', [staged.script], { stdio: 'ignore' });
    let ended = false; script.on('exit', () => { ended = true; });
    await sleep(2500);
    check('while Faustian runs, nothing is replaced', versionOf(app) === 'old' && !ended);
    running.kill('SIGKILL');
    for (let i = 0; i < 100 && !ended; i++) { await sleep(100); }
    check('once it has quit, the new app is in place', ended && versionOf(app) === 'new');
  }

  // ---- A download that fails its check changes nothing
  {
    const dir = path.join(root, 'c'); const work = path.join(dir, 'work'); fs.mkdirSync(work, { recursive: true });
    const app = makeApp(path.join(dir, 'Apps'), 'old');
    let error = null;
    try { await mac.stage({ zip: makeZip(dir, 'new'), app, work, check: async () => { throw new Error('signed by another developer'); }, opener: '/usr/bin/true', logFile: path.join(root, 'update.log') }); } catch (e) { error = e; }
    check('a download that fails its check is refused', !!error && /another developer/.test(error.message));
    check('and nothing is left beside the app', versionOf(app) === 'old' && hidden(path.dirname(app)).length === 0);
  }

  // ---- The real check refuses an app that is not signed (these stand-ins are not)
  {
    const dir = path.join(root, 'd'); const work = path.join(dir, 'work'); fs.mkdirSync(work, { recursive: true });
    const app = makeApp(path.join(dir, 'Apps'), 'old');
    let error = null;
    try { await mac.stage({ zip: makeZip(dir, 'new'), app, work, opener: '/usr/bin/true', logFile: path.join(root, 'update.log') }); } catch (e) { error = e; }
    check('an unsigned Faustian is not updated this way', !!error && /not signed/.test(error.message), error && error.message);
    check('and stays as it was', versionOf(app) === 'old' && hidden(path.dirname(app)).length === 0);
  }

  // ---- A folder that may not be written
  {
    const dir = path.join(root, 'e'); const work = path.join(dir, 'work'); fs.mkdirSync(work, { recursive: true });
    const app = makeApp(path.join(dir, 'Apps'), 'old');
    fs.chmodSync(path.dirname(app), 0o555);
    let error = null;
    try { await mac.stage({ zip: makeZip(dir, 'new'), app, work, check: ok, opener: '/usr/bin/true', logFile: path.join(root, 'update.log') }); } catch (e) { error = e; }
    fs.chmodSync(path.dirname(app), 0o755);
    check('without permission to replace the app it says so', !!error && /no permission/.test(error.message), error && error.message);
  }

  // ---- The new app gone before the swap: the old one stays
  {
    const dir = path.join(root, 'f'); const work = path.join(dir, 'work'); fs.mkdirSync(work, { recursive: true });
    const app = makeApp(path.join(dir, 'Apps'), 'old');
    const staged = await mac.stage({ zip: makeZip(dir, 'new'), app, work, check: ok, opener: '/usr/bin/true', logFile: path.join(root, 'update.log') });
    fs.renameSync(staged.staged, path.join(dir, 'taken-away'));
    const done = spawnSync('/bin/sh', [staged.script], { encoding: 'utf8', timeout: 30000 });
    check('with the new app gone, the old one stays', done.status === 1 && versionOf(app) === 'old');
  }

  console.log(failed ? `${failed} failed` : 'all passed');
  process.exit(failed ? 1 : 0);
})();
