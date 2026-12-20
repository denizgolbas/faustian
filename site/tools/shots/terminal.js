// The terminal blocks on the website: real output of the `faustian` command, run against the real
// hub in a scratch HOME. Prints a block's HTML; paste it into its <pre class="term"> in
// site/index.html (the part after "---- HTML ----").
//
//   node site/tools/shots/terminal.js            the chats (#terminal), with the demo chats of demo/window.js
//   node site/tools/shots/terminal.js jobs       the jobs (#jobs), with the scripted agent of desktop/agent.js
//   node site/tools/shots/terminal.js computers  two scratch computers paired (#computers)
const fs = require('fs');
const os = require('os');
const path = require('path');
const { spawn } = require('child_process');
const { scratchHome, startDemo, EXT } = require('./demo/window');
const { assertClean } = require('./check');

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const esc = (s) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');

/** Runs `faustian …` in the scratch HOME; `during` may act while it runs; `stopAfter` ends it. */
function faustian(home, args, { during, stopAfter } = {}) {
  return new Promise((resolve) => {
    const child = spawn(process.execPath, ['--require', path.join(__dirname, 'preload.js'), path.join(EXT, 'cli', 'faustian.js'), ...args], {
      env: { ...process.env, HOME: home, NO_COLOR: '1', COLUMNS: '72' },
    });
    let out = '';
    child.stdout.on('data', (d) => { out += d; });
    child.stderr.on('data', (d) => { out += d; });
    child.on('close', () => resolve(out.replace(/\s+$/, '')));
    if (during) { setTimeout(during, 700); }
    if (stopAfter) { setTimeout(() => child.kill('SIGINT'), stopAfter); }
  });
}

async function chats() {
  const home = scratchHome('terminal');
  const demo = await startDemo({ home, lang: 'en' });
  const [recep] = demo.sessions;
  const runs = [];
  try {
    runs.push({ cmd: 'faustian chats', out: await faustian(home, ['chats']) });
    runs.push({
      cmd: 'faustian follow Recep',
      out: await faustian(home, ['follow', 'Recep', '--last', '2'], {
        during: () => demo.append(recep, { kind: 'agent', text: 'All 14 auth tests pass. The link now opens the reset page.' }, 'idle'),
        stopAfter: 2500,
      }),
    });
    runs.push({ cmd: 'faustian allow Temel', steer: true, out: await faustian(home, ['allow', 'Temel']) });
    runs.push({ cmd: 'faustian send Nazlı "add a FAQ to the README" --wait', steer: true, out: await faustian(home, ['send', 'Nazlı', 'add a FAQ to the README', '--wait', '--timeout', '10']) });
  } finally {
    demo.stop();
  }
  const text = runs.map((r) => `$ ${r.cmd}\n${r.out}`).join('\n\n');
  assertClean(text, 'the terminal block');
  console.log(text);
  console.log('\n---- HTML ----\n');
  // The commands that steer a chat show only when the release has them (cli-steer).
  console.log(runs.map((r) => {
    const block = `<span class="p">$</span> ${esc(r.cmd)}\n${esc(r.out)}`;
    return r.steer ? `<span data-feature="cli-steer">\n${block}</span>` : block;
  }).join('\n\n').replace(/\n\n<span data-feature/g, '<span data-feature'));
  await sleep(100);
}

/** A block from runs of { cmd, out, where }: `where` names the computer a command runs on. */
function printBlock(runs, name) {
  const text = runs.map((r) => `$ ${r.cmd}\n${r.out}`).join('\n\n');
  assertClean(text, name);
  console.log(text);
  console.log('\n---- HTML ----\n');
  console.log(runs.map((r) => `<span class="p">$</span> ${esc(r.cmd)}${r.where ? `   <span class="c"># ${esc(r.where)}</span>` : ''}\n${esc(r.out)}`).join('\n\n'));
}

/** A fresh scratch folder for the hubs (short: a hub's socket path must fit in 103 characters). */
function hubScratch() {
  const H = require('./demo/hubs');
  const root = path.join(fs.realpathSync(os.tmpdir()), 'fterm');
  fs.rmSync(root, { recursive: true, force: true });
  return { H, root, s: H.scratch(root) };
}

/** Jobs: one made with a schedule, one run and waited for, the list. */
async function jobs() {
  const { H, root, s } = hubScratch();
  const mac = H.home(s, 'mac', ['shop']);
  const shop = path.join(mac, 'Projects', 'shop');
  const runs = [];
  try {
    await H.startHub(s, mac);
    const win = await H.bareWindow(mac, 'MacBook Pro');
    await H.cli(s, mac, ['job', 'new', '--name', 'Release notes', '--account', 'Work', '--folder', shop, '--prompt', 'Write the release notes for the changes since the last tag.']);
    const prompt = "Review yesterday's commits on main and write a summary to notes/daily.md";
    runs.push({
      cmd: `faustian job new --name "Daily commit review" --account Work --folder ~/Projects/shop --cron "0 9 * * 1-5" --prompt "${prompt}"`,
      out: await H.cli(s, mac, ['job', 'new', '--name', 'Daily commit review', '--account', 'Work', '--folder', shop, '--cron', '0 9 * * 1-5', '--prompt', prompt]),
    });
    runs.push({ cmd: 'faustian job run release-notes --wait', out: await H.cli(s, mac, ['job', 'run', 'release-notes', '--wait']) });
    runs.push({ cmd: 'faustian jobs', out: await H.cli(s, mac, ['jobs']) });
    win.close();
  } finally {
    H.stopAll(root);
  }
  printBlock(runs, 'the jobs block');
}

/** Two computers paired from their terminals, then the list. */
async function computers() {
  const { H, root, s } = hubScratch();
  const mac = H.home(s, 'mac', ['shop']);
  const studio = H.home(s, 'studio', ['api']);
  const runs = [];
  try {
    await H.startHub(s, mac);
    const p = await H.pair(s, studio, mac, 'Studio');
    // The link holds a one-time code and the scratch hub's addresses: shown shortened.
    const short = 'faustian-pair:…';
    runs.push({ cmd: 'faustian machine accept --name Studio', where: 'on the Studio', out: p.acceptOut.replace(/^Started Faustian's hub\.\n/, '').split(p.link).join(short) });
    runs.push({ cmd: `faustian machine add '${short}'`, where: 'on the MacBook Pro', out: p.addOut });
    runs.push({ cmd: 'faustian machines', where: 'on the MacBook Pro', out: await H.cli(s, mac, ['machines']) });
  } finally {
    H.stopAll(root);
  }
  printBlock(runs, 'the computers block');
}

const main = { jobs, computers }[process.argv[2]] || chats;

main().then(() => process.exit(0), (e) => { console.error(e.message || e); process.exit(1); });
