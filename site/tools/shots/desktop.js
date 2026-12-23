// The window screens for the website, from a built Faustian with demo data only.
//
//   node site/tools/shots/desktop.js [--app path/to/Faustian.app] [--port 9381] [scene …]
//
// - Faustian runs from a build (a release, or .work/<target> after build/build.sh; this script
//   never builds), with HOME, --user-data-dir and --extensions-dir in a scratch folder under the
//   system's temp folder, so no path shows the real user.
// - Its extension is a copy of extension/ whose entry point is desktop/shotmain.js: the real panels,
//   with demo accounts, chats and figures (desktop/demo.js). No agent or provider is ever asked.
// - Each screen is leak-checked (check.js) before it is saved, as WebP at 2× and 1× in site/images.
//   Scenes: overview (also chat, accounts, preview), editor, stats, mcp, projects, docker, jobs,
//   computers.
// - jobs and computers use real hubs: the window's own, and a second scratch computer, "Studio",
//   with only a hub, paired with this one through the `faustian` command (demo/hubs.js). Both reach
//   each other on 127.0.0.1 only; jobs run the scripted agent desktop/agent.js; the jobs' alarm
//   clock runs a stand-in, never launchd.
// macOS only for now; needs Chrome (for the WebP encoder) and playwright-core, as phone.js does.
const fs = require('fs');
const os = require('os');
const path = require('path');
const { spawn, execFileSync } = require('child_process');
const { playwright, chrome, saveWebp, IMAGES } = require('./capture');
const { assertClean, pageTexts } = require('./check');
const demo = require('./desktop/demo');

const REPO = path.resolve(__dirname, '..', '..', '..');
const args = process.argv.slice(2);
const opt = (name, fallback) => { const i = args.indexOf(name); return i >= 0 ? args.splice(i, 2)[1] : fallback; };
const APP = opt('--app', process.env.FAUSTIAN_APP || path.join(REPO, '.work', 'darwin-arm64', 'Faustian.app'));
const PORT = +opt('--port', process.env.FAUSTIAN_SHOTS_PORT || 9381);
const SCENES = args.length ? args : ['overview', 'stats', 'editor', 'mcp', 'projects', 'docker', 'jobs', 'computers'];
const hubs = require('./demo/hubs');
// The real path (macOS's temp folder is behind a link), so the window shortens it to ~ under HOME;
// short, because the hub's socket (HOME/.faustian/remote/hub.sock) must fit in 103 characters.
const S = path.join(fs.realpathSync(os.tmpdir()), 'fdesk');
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

/** The scratch folder: a copy of the extension that starts with shotmain.js, and the demo HOME. */
function prepare() {
  fs.rmSync(S, { recursive: true, force: true });
  const ext = path.join(S, 'shotext');
  fs.cpSync(path.join(REPO, 'extension'), ext, { recursive: true, filter: (src) => !src.includes(`${path.sep}test${path.sep}`) });
  fs.copyFileSync(path.join(__dirname, 'desktop', 'shotmain.js'), path.join(ext, 'shotmain.js'));
  fs.copyFileSync(path.join(__dirname, 'desktop', 'demo.js'), path.join(ext, 'shotdemo.js'));
  const pkg = JSON.parse(fs.readFileSync(path.join(ext, 'package.json'), 'utf8'));
  pkg.main = './shotmain.js';
  fs.writeFileSync(path.join(ext, 'package.json'), JSON.stringify(pkg, null, 2));

  const home = path.join(S, 'home');
  const { shop } = demo.seed(home);
  const git = (...a) => execFileSync('git', ['-c', 'user.name=Demo', '-c', 'user.email=demo@example.com', ...a], { cwd: shop, stdio: 'ignore' });
  git('init', '-q', '-b', 'main');
  git('add', '.');
  git('commit', '-q', '-m', 'Shop: pricing and checkout');
  const user = path.join(S, 'ud', 'User');
  fs.mkdirSync(user, { recursive: true });
  fs.writeFileSync(path.join(user, 'settings.json'), JSON.stringify({
    'window.dialogStyle': 'custom', 'security.workspace.trust.enabled': false, 'workbench.startupEditor': 'none',
    'window.restoreWindows': 'none', 'workbench.tips.enabled': false, 'faustian.checkForUpdates': false,
    'extensions.ignoreRecommendations': true, 'faustian.docker.enabled': false, 'git.openRepositoryInParentFolders': 'never', 'editor.minimap.enabled': false,
    // The demo computer's name, and connections of its own: never the real computer's name or ports.
    'faustian.machines.name': 'MacBook Pro', 'faustian.remote.methods': ['lan'], 'faustian.remote.lanPort': 47411, 'faustian.machines.discovery': false,
  }, null, 2));
  return { ext, home, shop };
}

/** Starts the app and waits for the shot extension; returns the child process. */
async function launch({ ext, home, shop }, extra = {}) {
  const env = { ...process.env };
  // Nothing of the Faustian this runs in (its chat token above all) reaches the demo's.
  for (const k of Object.keys(env)) { if (/^(VSCODE_|ELECTRON_|FAUSTIAN_)/.test(k)) { delete env[k]; } }
  const s = hubs.scratch(S, ext);
  Object.assign(env, hubs.envFor(s, home), { FAUSTIAN_SHOTS_DIR: ext }, extra);
  delete env.NODE_OPTIONS; // the window's own name is set in its settings; preload.js is for plain Node
  if (!fs.existsSync(path.join(APP, 'Contents', 'MacOS', 'Faustian'))) { throw new Error(`no Faustian at ${APP}: pass --app, or build one with build/build.sh`); }
  // A copy (a clone on APFS: instant, no space) inside the scratch folder, so the paths the window
  // shows (the built-in faustian command, for one) hold no real folder or user name.
  fs.mkdirSync(path.join(home, 'Applications'), { recursive: true });
  const app = path.join(home, 'Applications', 'Faustian.app');
  execFileSync('cp', ['-cR', APP, app]);
  const bin = path.join(app, 'Contents', 'MacOS', 'Faustian');
  const child = spawn(bin, ['--use-mock-keychain', '--password-store=basic', `--user-data-dir=${path.join(S, 'ud')}`, `--extensions-dir=${path.join(S, 'ext')}`,
    `--extensionDevelopmentPath=${ext}`, `--remote-debugging-port=${PORT}`, '--disable-workspace-trust', shop], { env, stdio: ['ignore', fs.openSync(path.join(S, 'app.log'), 'w'), fs.openSync(path.join(S, 'app.err'), 'w')] });
  for (let i = 0; i < 240 && !fs.existsSync(path.join(ext, 'ready.json')); i++) { await sleep(250); }
  if (!fs.existsSync(path.join(ext, 'ready.json'))) { child.kill(); throw new Error(`the shot extension never started; see ${S}/app.log`); }
  return child;
}

/** Asks the shot extension to set up a scene and waits until it has. */
async function scene(ext, name) {
  const id = `${name}-${Date.now()}`;
  fs.rmSync(path.join(ext, 'done.json'), { force: true });
  fs.writeFileSync(path.join(ext, 'next.json'), JSON.stringify({ scene: name, id }));
  for (let i = 0; i < 120; i++) {
    await sleep(250);
    const file = path.join(ext, 'done.json');
    if (!fs.existsSync(file)) { continue; }
    const done = JSON.parse(fs.readFileSync(file, 'utf8'));
    if (done.id !== id) { continue; }
    if (!done.ok) { throw new Error(`scene ${name}: ${done.error}`); }
    return;
  }
  throw new Error(`scene ${name} never finished`);
}

/** The demo project, made through Faustian Link like any client would: items and their statuses. */
async function makeProject(home, shop, status = demo.project.status) {
  const { connect } = require(path.join(REPO, 'extension', 'link', 'client.js'));
  const link = connect({ socket: path.join(home, '.faustian', 'remote', 'hub.sock'), name: 'shots', reconnect: false });
  await link.open();
  const p = demo.project;
  const made = await link.call('project.create', { folder: shop, title: p.title, goal: p.goal });
  const project = made.project || made.id || (made.data && made.data.id);
  await link.call('items.create', { project, items: p.items });
  for (const [title, state] of Object.entries(status)) {
    const status = state;
    for (const step of status === 'accepted' ? ['running', 'done', 'toReview', 'accepted'] : status === 'toReview' ? ['running', 'done', 'toReview'] : [status]) {
      await link.call('item.setStatus', { project, item: title, status: step, ...(step === 'done' ? { summary: 'Done, with tests.' } : {}) }).catch((e) => console.log(`  ${title}: ${step}: ${e.message}`));
    }
  }
  link.close && link.close();
  return project;
}

/** Waits for the window's hub, which the window starts. */
async function hubUp(home) {
  const sock = path.join(home, '.faustian', 'remote', 'hub.sock');
  for (let i = 0; i < 120 && !fs.existsSync(sock); i++) { await sleep(250); }
  if (!fs.existsSync(sock)) { throw new Error('the window\'s hub never started'); }
}

/** Three jobs in the window's hub, made with the `faustian` command: two run, one waits for you. */
async function makeJobs({ ext, home, shop }) {
  await hubUp(home);
  const s = hubs.scratch(S, ext);
  const run = async (...a) => { const out = await hubs.cli(s, home, a); console.log(`  faustian ${a.slice(0, 3).join(' ')}: ${out.split('\n').pop()}`); return out; };
  await run('job', 'new', '--name', 'Daily commit review', '--account', 'Work', '--folder', shop, '--cron', '0 9 * * 1-5', '--prompt', "Review yesterday's commits on main and write a summary to notes/daily.md.");
  await run('job', 'new', '--name', 'Release notes', '--account', 'Work', '--folder', shop, '--prompt', 'Write the release notes for the changes since the last tag.');
  await run('job', 'new', '--name', 'Update dependencies', '--account', 'codex-personal', '--folder', shop, '--cron', '0 7 * * 1', '--prompt', 'Update the outdated dependencies and run the tests.');
  await run('job', 'run', 'daily-commit-review', '--wait');
  await run('job', 'run', 'release-notes', '--wait');
  await run('job', 'run', 'update-dependencies');
}

/** A second scratch computer, "Studio" (a hub only), paired with this one; a job keeps a chat live there. */
async function makeStudio({ ext, home }) {
  await hubUp(home);
  const s = hubs.scratch(S, ext);
  const studio = hubs.home(s, 'studio', ['api']);
  await hubs.startHub(s, studio);
  const win = await hubs.bareWindow(studio, 'Studio');
  const paired = await hubs.pair(s, studio, home, 'Studio');
  console.log(`  ${paired.addOut.split('\n').pop()}`);
  await hubs.cli(s, studio, ['job', 'new', '--name', 'Integration tests', '--account', 'Work', '--folder', path.join(studio, 'Projects', 'api'), '--prompt', 'Build the API and run the integration tests; report what fails.']);
  console.log(`  ${await hubs.cli(s, studio, ['job', 'run', 'integration-tests'])}`);
  return win;
}

/** Stops what the app left running from the scratch folder (its hub): only processes started from S. */
function stopLeftovers() {
  const mine = [S, fs.realpathSync(S)];
  const out = execFileSync('ps', ['-ax', '-o', 'pid=,command='], { encoding: 'utf8' });
  for (const line of out.split('\n')) {
    const m = line.match(/^\s*(\d+)\s+(.*)$/);
    if (m && mine.some((p) => m[2].includes(p)) && +m[1] !== process.pid) { try { process.kill(+m[1], 'SIGTERM'); } catch { /* gone */ } }
  }
}

async function main() {
  const dirs = prepare();
  const app = await launch(dirs);
  const pw = playwright();
  const encoder = await pw.chromium.launch({ executablePath: chrome(), headless: true });
  const canvas = await encoder.newPage();
  let browser;
  try {
    browser = await pw.chromium.connectOverCDP(`http://127.0.0.1:${PORT}`);
    const page = browser.contexts().flatMap((c) => c.pages()).find((p) => /workbench/.test(p.url()));
    if (!page) { throw new Error('the workbench page was not found over CDP'); }
    const cdp = await page.context().newCDPSession(page);
    await cdp.send('Emulation.setDeviceMetricsOverride', { width: 1600, height: 900, deviceScaleFactor: 2, mobile: false });
    await sleep(1500);
    const box = async (selector, index = 0) => {
      const r = await page.evaluate(({ s, i }) => { const e = document.querySelectorAll(s)[i]; if (!e) { return null; } const b = e.getBoundingClientRect(); return { x: b.x, y: b.y, width: b.width, height: b.height }; }, { s: selector, i: index });
      if (!r) { throw new Error(`nothing matches ${selector}`); }
      return r;
    };
    const fold = async (titles) => {
      for (const title of titles) {
        await page.evaluate((t) => {
          const h = [...document.querySelectorAll('.part.sidebar .pane-header')].find((e) => e.getAttribute('aria-expanded') === 'true' && (e.querySelector('.title') || e).textContent.trim().toLowerCase() === t.toLowerCase());
          if (h) { h.click(); }
        }, title);
      }
    };
    const save = async (name, clip) => {
      // A development window says so in its title; a user's window does not.
      await page.evaluate(() => {
        const walk = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
        for (let n = walk.nextNode(); n; n = walk.nextNode()) { if (n.nodeValue.includes('[Extension Development Host] ')) { n.nodeValue = n.nodeValue.replace('[Extension Development Host] ', ''); } }
      });
      assertClean(await pageTexts(page), name);
      const area = clip || { x: 0, y: 0, width: 1600, height: 900 };
      const shot = await cdp.send('Page.captureScreenshot', { format: 'png', clip: { ...area, scale: 1 } });
      const png = Buffer.from(shot.data, 'base64');
      const size = await saveWebp(canvas, png, IMAGES, name);
      console.log(`  ${name}: ${size.width}×${size.height}`);
    };
    for (const name of SCENES) {
      if (name === 'projects') { console.log(`project ${await makeProject(dirs.home, dirs.shop)}`); }
      if (name === 'jobs') { await makeJobs(dirs); }
      if (name === 'computers') { await makeStudio(dirs); await sleep(3000); }
      await scene(dirs.ext, name);
      await sleep(name === 'overview' ? 3500 : 2500);
      if (name === 'overview') {
        // Room for the Chats list: fold the other sections of the sidebar.
        await fold(['Notes', 'Previews', 'MCP Servers', 'Docker', 'Resources', 'Devices', 'Simulators']);
        await sleep(1200);
        await save('overview');
        await save('chat', await box('.editor-group-container', 0));
        await save('preview', await box('.editor-group-container', 1));
        await fold(['Chats']);
        await sleep(1200);
        await save('accounts', { ...(await box('.part.sidebar')), height: 640 });
      } else if (name === 'editor') {
        const editor = await box('.part.editor');
        const side = await box('.part.sidebar');
        await save('editor', { x: side.x, y: side.y, width: editor.x + editor.width - side.x, height: 400 });
      } else if (name === 'projects') {
        const side = await box('.part.sidebar');
        await save('projects', { ...side, height: 520 });
      } else if (name === 'jobs') {
        await fold(['Accounts', 'Chats', 'Notes', 'Previews', 'MCP Servers', 'Docker', 'Resources']);
        await sleep(1200);
        // Each job open, with its runs: a click on the twistie opens it without running its command.
        for (let i = 0; i < 6; i++) {
          const twistie = page.locator('.part.sidebar .monaco-list-row[aria-expanded="false"] .monaco-tl-twistie').first();
          if (!(await twistie.count())) { break; }
          await twistie.click({ timeout: 3000 }).catch(() => {});
          await sleep(500);
        }
        await sleep(800);
        // Room for each job's schedule and its runs' outcomes: the sidebar's edge dragged out.
        const before = await box('.part.sidebar');
        const edge = { x: before.x + before.width + 2, y: before.y + before.height / 2 };
        await page.mouse.move(edge.x, edge.y);
        await page.mouse.down();
        await page.mouse.move(edge.x + 140, edge.y, { steps: 8 });
        await page.mouse.up();
        await sleep(800);
        const side = await box('.part.sidebar');
        await save('jobs', { ...side, height: 420 });
      } else if (name === 'computers') {
        // The Studio's chat, opened live in a tab beside the sidebar.
        await page.evaluate(() => {
          const row = [...document.querySelectorAll('.part.sidebar .monaco-list-row')].find((r) => /Integration tests/.test(r.textContent));
          if (row) { row.click(); }
        });
        await sleep(3500);
        const side = await box('.part.sidebar');
        const editor = await box('.part.editor');
        await save('computers', { x: side.x, y: side.y, width: editor.x + editor.width - side.x, height: side.height });
      } else {
        await save(name, await box('.part.editor'));
      }
    }
  } finally {
    if (browser) { await browser.close().catch(() => {}); }
    await encoder.close();
    app.kill('SIGTERM');
    await sleep(2000);
    stopLeftovers();
  }
}

if (require.main === module) {
  main().then(() => process.exit(0), (e) => { console.error(e.message || e); process.exit(1); });
}

// videos.js starts the same window with the same demo data.
module.exports = { S, PORT, REPO, prepare, launch, scene, makeProject, hubUp, stopLeftovers };
