// Docker against the real engine on this computer, with a throwaway compose project of its own (two
// alpine services under a unique project name, image already present, never pulled). It touches no
// other container: every action names this project's containers, and the project is taken down at
// the end. Needs a running engine; skips (exit 0) when there is none.
// Run: node test/docker-live.test.js   (DOCKER_LIVE_DIR picks the folder; a temporary one otherwise)
const fs = require('fs');
const os = require('os');
const path = require('path');
const { DockerService } = require('../docker/service');

let passed = 0;
let failed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : (extra === undefined ? '' : JSON.stringify(extra).slice(0, 600))); };
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const NAME = `faustian-live-${Math.random().toString(36).slice(2, 8)}`;
const DIR = path.join(process.env.DOCKER_LIVE_DIR || fs.mkdtempSync(path.join(os.tmpdir(), 'faustian-live-')), NAME);
const SECRET = 'livesecret123456';
const SEARCH = ['/usr/local/bin', '/opt/homebrew/bin', '/usr/bin', '/bin', path.join(os.homedir(), '.orbstack', 'bin'), '/Applications/Docker.app/Contents/Resources/bin'];

fs.mkdirSync(DIR, { recursive: true });
fs.writeFileSync(path.join(DIR, 'compose.yaml'), `name: ${NAME}
services:
  app:
    image: alpine:latest
    pull_policy: never
    command: ["sh", "-c", "echo token=$$SECRET_TOKEN; i=0; while true; do echo line $$i; i=$$((i+1)); sleep 0.1; done"]
    environment:
      SECRET_TOKEN: ${SECRET}
      MODE: test
    healthcheck:
      test: ["CMD", "true"]
      interval: 1s
      timeout: 1s
      retries: 3
    stop_grace_period: 1s
  worker:
    image: alpine:latest
    pull_policy: never
    command: ["sh", "-c", "while true; do echo work >&2; sleep 0.3; done"]
    stop_grace_period: 1s
`);

/** Only this test's own containers. */
const mine = (svc) => svc.containers().filter((c) => c.project === NAME);
const waitFor = async (fn, ms = 20000) => { const end = Date.now() + ms; while (Date.now() < end) { if (fn()) { return true; } await sleep(50); } return false; };
const runChild = (child) => new Promise((resolve) => { let out = ''; child.stdout.on('data', (d) => { out += d; }); child.stderr.on('data', (d) => { out += d; }); child.on('close', (code) => resolve({ code, out })); });

(async () => {
  const svc = new DockerService({ searchPath: SEARCH, folders: () => [DIR], log: () => {} });
  const t0 = Date.now();
  await svc.refreshEngines();
  if (!svc.engine || svc.engine.state !== 'running') { console.log('SKIP no running engine'); process.exit(0); }
  const tFound = Date.now() - t0;
  check(`engine found and named: ${svc.engineList().find((e) => e.using).label}`, !!svc.engine.about.product);
  check(`containers listed ${tFound} ms after starting (login shell read included)`, svc.watch.ready, tFound);
  svc.scanFolders();
  let project = svc.grouped().projects.find((p) => p.name === NAME);
  check('the folder\'s compose project shows before it runs', project && project.notStarted && project.filesExist && project.folder === DIR, project);
  try {
    const upAt = Date.now();
    const up = await runChild(svc.composeRun(project, 'up'));
    check(`compose up --wait ended well in ${Date.now() - upAt} ms`, up.code === 0, up.out.slice(-400));
    check('the event stream shows both services running', await waitFor(() => mine(svc).filter((c) => c.state === 'running').length === 2, 5000), mine(svc).map((c) => c.state));
    check('the health check turns healthy', await waitFor(() => (mine(svc).find((c) => c.service === 'app') || {}).health === 'healthy', 15000));
    project = svc.grouped().projects.find((p) => p.name === NAME);
    check('grouped as a project of the open folder: 2/2', project.folder === DIR && project.running === 2 && project.total === 2 && project.health === 'healthy' && svc.grouped().projects[0].name === NAME, project && { r: project.running, t: project.total, h: project.health });
    const app = mine(svc).find((c) => c.service === 'app');
    const worker = mine(svc).find((c) => c.service === 'worker');

    // Logs of the whole project, merged by time, stderr marked.
    const got = [];
    const f = svc.logs.follow([{ id: app.id, label: 'app' }, { id: worker.id, label: 'worker' }], (lines) => got.push(...lines));
    await sleep(1500);
    const snap = f.snapshot();
    check('project logs: both services, in time order', snap.some((l) => l.src === 'app') && snap.some((l) => l.src === 'worker') && snap.every((l, i) => !i || snap[i - 1].t <= l.t), snap.length);
    check('project logs: the worker\'s stderr lines are marked', snap.filter((l) => l.src === 'worker').every((l) => l.s === 'err'));
    check('project logs: new lines keep arriving in batches', got.length > 5, got.length);
    f.close();

    // What leaves through Link: secret values masked, no environment values.
    const viaLink = await svc.call('docker.logs', { target: `${NAME}/app`, tail: 2000, grep: 'token=' }, { kind: 'link', grants: new Set(['read']) });
    check('Link logs: the secret value is masked', viaLink.ok && viaLink.data.lines.length === 1 && viaLink.data.lines[0].includes('token=•••') && !JSON.stringify(viaLink).includes(SECRET), viaLink);
    const ins = await svc.inspect(app.id);
    check('inspect: environment values hidden until shown', !JSON.stringify(ins.data).includes(SECRET) && ins.data.Config.Env.some((e) => e === 'SECRET_TOKEN=•••') && ins.hidden >= 2);
    const shown = await svc.inspect(app.id, { reveal: true });
    check('inspect: Show Values gives them, for that view only', JSON.stringify(shown.data).includes(SECRET));
    const linkIns = await svc.call('docker.inspect', { target: `${NAME}/app` }, { kind: 'link', grants: new Set(['read']) });
    check('Link inspect: names only', linkIns.ok && linkIns.data.environment.includes('SECRET_TOKEN') && !JSON.stringify(linkIns).includes(SECRET));

    // Stats, only while wanted.
    svc.want('test', [app.id]);
    await sleep(3500);
    const st = svc.statsOf(app.id);
    check('stats: CPU and memory of a shown container', st && st.mem > 0 && st.cpu !== null && st.limit > 0, st);
    svc.want('test', []);

    // Stop, start and restart through the tier rules; the view learns from events.
    const stopAt = Date.now();
    const stop = await svc.call('docker.stop', { target: 'app' }, { kind: 'user', project: NAME });
    const exited = await waitFor(() => (mine(svc).find((c) => c.id === app.id) || {}).state === 'exited', 3000);
    check(`stop: shown as exited ${Date.now() - stopAt} ms after asking (stop itself included)`, stop.ok && exited);
    const start = await svc.call('docker.start', { target: `${NAME}/app` }, { kind: 'user' });
    // Stopped from a terminal: the view learns it from the event stream, without polling.
    await waitFor(() => (mine(svc).find((c) => c.id === worker.id) || {}).state === 'running', 3000);
    await new Promise((r) => require('child_process').execFile(svc.cli().bin, ['stop', worker.id], { env: svc.childEnv() }, r));
    const cliAt = Date.now();
    const seen = await waitFor(() => (mine(svc).find((c) => c.id === worker.id) || {}).state === 'exited', 3000);
    check(`stopped from a terminal: shown as exited ${Date.now() - cliAt} ms after the command ended`, seen && Date.now() - cliAt < 1000);
    check('start', start.ok && await waitFor(() => (mine(svc).find((c) => c.id === app.id) || {}).state === 'running', 3000));
    const restart = await svc.call('docker.restart', { target: `${NAME}/worker` }, { kind: 'user' });
    check('restart', restart.ok && await waitFor(() => (mine(svc).find((c) => c.id === worker.id) || {}).state === 'running', 5000));
    const term = svc.terminalCommand(app.id);
    check('terminal: docker exec -it with bash when there is one, else sh', term.shellArgs.slice(0, 3).join(' ') === `exec -it ${app.id}` && term.shellArgs.join(' ').includes('exec bash || exec sh'));

    // Down is destroy tier: refused without a yes, done with one.
    const refused = await svc.call('docker.composeDown', { project: NAME }, { kind: 'user', confirm: async () => false });
    check('compose down refused without the user\'s yes; nothing removed', !refused.ok && mine(svc).length === 2);
    const down = await svc.call('docker.composeDown', { project: NAME }, { kind: 'user', confirm: async () => true });
    check('compose down with the user\'s yes removes this project\'s containers', down.ok && down.data.exitCode === 0 && await waitFor(() => mine(svc).length === 0, 10000), down);
    check('the project shows as not started again', (svc.grouped().projects.find((p) => p.name === NAME) || {}).notStarted === true);
  } catch (err) {
    check('no error', false, err.stack);
  } finally {
    // Whatever happened, this test's project is taken down (its own containers and network only).
    if (mine(svc).length) {
      const p = svc.grouped().projects.find((x) => x.name === NAME);
      if (p) { await runChild(svc.composeRun(p, 'down')); }
    }
    svc.dispose();
    fs.rmSync(DIR, { recursive: true, force: true });
  }
  console.log(`\ndocker live: ${passed} passed, ${failed} failed`);
  process.exit(failed ? 1 : 0);
})();
