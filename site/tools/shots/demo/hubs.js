// Scratch computers for the captures of jobs and of Faustian across computers: a scratch HOME with
// the demo accounts and folders, a copy of the extension inside the scratch folder (so every process
// it starts can be found, and stopped, by that path), and the `faustian` command run in it.
//
// - The command runs with a clean environment (PATH and HOME, nothing of the user's own), so no
//   chat token or setting of the real Faustian is ever used.
// - Hubs reach each other on 127.0.0.1 only (FAUSTIAN_MACHINES_LOOPBACK): no LAN, no tunnel, no
//   port of the real Faustian.
// - Jobs run the scripted agent (desktop/agent.js), and the jobs' alarm clock runs a stand-in that
//   only logs what it would do: launchd, systemd and Task Scheduler are never touched.
// - preload.js is loaded into every Node process (NODE_OPTIONS): the computer is "MacBook Pro" and
//   the user "demo", whatever this computer is called.
const fs = require('fs');
const path = require('path');
const { spawn, execFileSync } = require('child_process');

const REPO = path.resolve(__dirname, '..', '..', '..', '..');
const PRELOAD = path.join(__dirname, '..', 'preload.js');
const AGENT = path.join(__dirname, '..', 'desktop', 'agent.js');

const ACCOUNTS = [
  { id: 'claude-work', tool: 'claude', label: 'Work', color: '#d97757' },
  { id: 'claude-personal', tool: 'claude', label: 'Personal', color: '#c084fc' },
  { id: 'codex-personal', tool: 'codex', label: 'Personal', color: '#7ea7ff' },
];

/** The scratch folder: the extension's copy (or `ext`, one already there) and the stand-ins. */
function scratch(root, ext = path.join(root, 'ext')) {
  fs.mkdirSync(root, { recursive: true });
  if (!fs.existsSync(ext)) { fs.cpSync(path.join(REPO, 'extension'), ext, { recursive: true, filter: (src) => !src.includes(`${path.sep}test${path.sep}`) }); }
  const stub = path.join(root, 'system-stub.js');
  fs.writeFileSync(stub, `require('fs').appendFileSync(${JSON.stringify(path.join(root, 'system.log'))}, JSON.stringify(process.argv.slice(2)) + '\\n');\n`);
  const agent = path.join(root, 'agent.js');
  fs.copyFileSync(AGENT, agent);
  return { root, ext, stub, agent };
}

/** A scratch computer's HOME: accounts and the demo folders (shop, api), nothing else. */
function home(s, name, folders = ['shop']) {
  const h = path.join(s.root, name);
  fs.rmSync(h, { recursive: true, force: true });
  const data = path.join(h, '.faustian');
  fs.mkdirSync(path.join(data, 'jobs'), { recursive: true });
  fs.writeFileSync(path.join(data, 'accounts.json'), JSON.stringify(ACCOUNTS.map((a) => ({ ...a, directory: path.join(data, 'accounts', a.id) })), null, 2));
  for (const a of ACCOUNTS) { fs.mkdirSync(path.join(data, 'accounts', a.id), { recursive: true }); }
  fs.writeFileSync(path.join(data, 'jobs', 'settings.json'), JSON.stringify({ enabled: true, keepAwake: false, lang: 'en' }));
  for (const f of folders) { fs.mkdirSync(path.join(h, 'Projects', f), { recursive: true }); }
  return h;
}

/** The environment of everything run for a scratch computer: nothing of the user's own. */
function envFor(s, h, extra = {}) {
  return {
    PATH: process.env.PATH, HOME: h, NO_COLOR: '1', COLUMNS: '100', LANG: 'en_US.UTF-8',
    NODE_OPTIONS: `--require ${PRELOAD}`,
    FAUSTIAN_MACHINES_LOOPBACK: '1', FAUSTIAN_MACHINES_PING_MS: '1000', FAUSTIAN_HUB_IDLE_MS: '600000',
    FAUSTIAN_TEST_AGENT: s.agent, FAUSTIAN_JOBS_SYSTEM_STUB: s.stub,
    ...extra,
  };
}

/**
 * Runs `faustian …` for a scratch computer. Resolves with its output when it ends; `until` (a
 * test on the output so far) resolves early and leaves it running (the child is in `.child`).
 */
function cli(s, h, args, { until, timeout = 60000, extra } = {}) {
  let child;
  const done = new Promise((resolve) => {
    child = spawn(process.execPath, [path.join(s.ext, 'cli', 'faustian.js'), ...args], { env: envFor(s, h, extra) });
    let out = '';
    let finished = false;
    const end = () => { if (!finished) { finished = true; clearTimeout(timer); resolve(out.replace(/\s+$/, '')); } };
    const timer = setTimeout(end, timeout);
    child.stdout.on('data', (d) => { out += d; if (until && until(out)) { end(); } });
    child.stderr.on('data', (d) => { out += d; if (until && until(out)) { end(); } });
    child.on('close', end);
  });
  done.child = child;
  return done;
}

/** Stops every process started from the scratch folder (its hubs, runners and agents), and only those. */
function stopAll(root) {
  const mine = [root, fs.existsSync(root) ? fs.realpathSync(root) : root];
  const out = execFileSync('ps', ['-ax', '-o', 'pid=,command='], { encoding: 'utf8' });
  for (const line of out.split('\n')) {
    const m = line.match(/^\s*(\d+)\s+(.*)$/);
    if (m && mine.some((p) => m[2].includes(p)) && +m[1] !== process.pid) { try { process.kill(+m[1], 'SIGTERM'); } catch { /* gone */ } }
  }
}

/** Pairs two scratch computers as the user would: accept on `target`, add on `caller`. */
async function pair(s, target, caller, name) {
  // `machine accept` prints the link, waits for the other computer, and ends once they are paired.
  const accepting = cli(s, target, ['machine', 'accept', '--name', name, '--yes'], { timeout: 120000 });
  let shown = '';
  const collect = (d) => { shown += d; };
  accepting.child.stdout.on('data', collect);
  accepting.child.stderr.on('data', collect);
  for (let i = 0; i < 300 && !/faustian-pair:\S+/.test(shown); i++) { await new Promise((r) => setTimeout(r, 100)); }
  const link = (/faustian-pair:\S+/.exec(shown) || [''])[0];
  if (!link) { throw new Error(`no pairing link from ${name}: ${shown}`); }
  const addOut = await cli(s, caller, ['machine', 'add', link, '--yes'], { timeout: 60000 });
  if (!/Paired with/.test(addOut)) { throw new Error(`not paired: ${addOut}`); }
  const acceptOut = await accepting;
  return { link, acceptOut, addOut };
}

/**
 * A window without an editor on a scratch computer's hub, as the terminal block needs one: the
 * hub asks a window for the accounts (`faustian job new --account Work`). It lists no chats.
 */
async function bareWindow(h, label) {
  const net = require('net');
  const sock = path.join(h, '.faustian', 'remote', 'hub.sock');
  let s = null;
  for (let i = 0; i < 80 && !s; i++) {
    s = await new Promise((r) => { const c = net.connect(sock); c.once('connect', () => r(c)); c.once('error', () => r(null)); });
    if (!s) { await new Promise((r) => setTimeout(r, 100)); }
  }
  if (!s) { throw new Error(`no hub for ${label}`); }
  const send = (m) => s.write(`${JSON.stringify(m)}\n`);
  let buf = '';
  s.on('data', (d) => {
    buf += d;
    let at;
    while ((at = buf.indexOf('\n')) >= 0) {
      const m = JSON.parse(buf.slice(0, at));
      buf = buf.slice(at + 1);
      if (m.t !== 'request') { continue; }
      const names = { claude: 'Claude Code', codex: 'Codex' };
      if (m.kind === 'accounts') { send({ t: 'reply', id: m.id, ok: true, data: ACCOUNTS.map((a) => ({ id: a.id, tool: a.tool, toolName: names[a.tool], label: a.label })) }); } else { send({ t: 'reply', id: m.id, ok: false, error: 'not in the demo' }); }
    }
  });
  s.on('error', () => {});
  send({ t: 'hello', role: 'window', label });
  send({ t: 'config', config: { methods: [] } });
  send({ t: 'chats', list: [] });
  return { close: () => s.destroy() };
}

/** Starts a scratch computer's hub (the command starts one when none runs) and waits for it. */
async function startHub(s, h) {
  await cli(s, h, ['jobs'], { timeout: 20000 });
}

module.exports = { scratch, home, envFor, cli, stopAll, pair, bareWindow, startHub, ACCOUNTS };
