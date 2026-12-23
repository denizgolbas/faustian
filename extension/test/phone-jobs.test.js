// Jobs and spending on the phone (the app's İşler, job and Geçmiş screens): a real hub in a
// scratch home with a job, past runs and a token log, a fake window, and a phone that speaks the
// page's protocol with the page's own crypto. The phone lists, reads, pauses, resumes and runs a
// job (with the stub agent, test/stub-agent.js) but cannot create, change or delete one; its
// history is sums per account and day, without anything else of the log.
// Run: node test/phone-jobs.test.js
const fs = require('fs');
const os = require('os');
const net = require('net');
const path = require('path');
const { spawn } = require('child_process');

const HOME = fs.mkdtempSync(path.join(os.tmpdir(), 'faustian-phonejobs-'));
process.env.HOME = HOME; process.env.USERPROFILE = HOME;
for (const k of ['FAUSTIAN_CHAT', 'FAUSTIAN_CHAT_TOKEN', 'FAUSTIAN_JOB', 'FAUSTIAN_RUN', 'FAUSTIAN_LAUNCH', 'XDG_CONFIG_HOME']) { delete process.env[k]; }
process.env.FAUSTIAN_TEST_AGENT = path.join(__dirname, 'stub-agent.js');
process.env.STUB_AGENT_LOG = path.join(HOME, 'agent.log');
process.env.FAUSTIAN_JOBS_SYSTEM_STUB = path.join(HOME, 'system-stub.js');
const platform = require('../platform');
const C = require('../media/remote/crypto.js');
const SOCK = platform.hubSocket(HOME);
const PORT = 45000 + (process.pid % 900);
let base = '';

let failed = 0;
let passed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : (extra || '')); };
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

/** A window on the hub's socket, which keeps the answers the hub passes on. */
function fakeWindow() {
  return new Promise((resolve) => {
    const s = net.connect(SOCK);
    const w = { s, status: null, link: null, id: '', answers: [] };
    let buf = '';
    s.on('data', (d) => {
      buf += d;
      let at;
      while ((at = buf.indexOf('\n')) >= 0) {
        const m = JSON.parse(buf.slice(0, at)); buf = buf.slice(at + 1);
        if (m.t === 'welcome') { w.id = m.window; resolve(w); }
        if (m.t === 'status') { w.status = m; }
        if (m.t === 'pairing') { w.link = m.link; }
        if (m.t === 'approve') { w.send({ t: 'approveAnswer', id: m.id, ok: true }); }
        if (m.t === 'askAnswer') { w.answers.push(m); }
      }
    });
    w.send = (m) => s.write(JSON.stringify(m) + '\n');
    s.on('connect', () => w.send({ t: 'hello', role: 'window', label: 'Test' }));
  });
}

/** A phone's socket whose frames are kept as they come, so none is missed between two reads. */
function open() {
  return new Promise((resolve, reject) => {
    const ws = new WebSocket(base.replace(/^http/, 'ws') + '/ws');
    const got = [];
    const waiting = [];
    ws.addEventListener('message', (e) => { const f = JSON.parse(e.data); f.bytes = e.data.length; if (waiting.length) { waiting.shift()(f); } else { got.push(f); } });
    ws.next = (timeout = 8000) => new Promise((done) => {
      if (got.length) { done(got.shift()); return; }
      const timer = setTimeout(() => { waiting.splice(waiting.indexOf(take), 1); done(null); }, timeout);
      const take = (f) => { clearTimeout(timer); done(f); };
      waiting.push(take);
    });
    ws.addEventListener('open', () => resolve(ws), { once: true });
    ws.addEventListener('error', () => reject(new Error('the hub did not take the connection')), { once: true });
  });
}

/** Pairs as the page does; gives the paired phone. */
async function pair(link) {
  const hash = new URLSearchParams(link.split('#')[1]);
  base = hash.get('a').split(',')[0].replace(/\/$/, '');
  const k = await (await fetch(base + '/k')).json();
  const hubPub = C.unb64(k.pub);
  const me = C.keyPair();
  const n = C.random(16);
  const shared = C.x25519(me.priv, hubPub);
  const box = C.seal(C.hkdf(shared, n, C.INFO_PAIR, 32), new Uint8Array(12), C.encode(JSON.stringify({ code: hash.get('c'), name: 'Test phone' })));
  const ws = await open();
  ws.send(JSON.stringify({ t: 'pair', v: 1, pub: C.b64(me.pub), n: C.b64(n), box: C.b64(box) }));
  let f = await ws.next();
  if (f && f.t === 'pairWait') { f = await ws.next(); }
  if (!f || f.t !== 'hello') { throw new Error(`pairing failed: ${JSON.stringify(f)}`); }
  ws.close();
  return { device: f.device, priv: me.priv, hubPub };
}

/** Connects as a paired phone; gives its socket with `read()` for the next message and `say(m)`. */
async function connect(phone) {
  const ws = await open();
  const n = C.random(16);
  ws.send(JSON.stringify({ t: 'hello', v: 1, device: phone.device, n: C.b64(n) }));
  const f = await ws.next();
  if (!f || f.t !== 'hello') { throw new Error(`hello failed: ${JSON.stringify(f)}`); }
  const channel = C.channel(C.sessionKeys(C.x25519(phone.priv, phone.hubPub), n, C.unb64(f.n)));
  ws.say = (m) => ws.send(JSON.stringify(channel.wrap(m)));
  ws.read = async (timeout = 3000) => { const frame = await ws.next(timeout); return frame ? channel.unwrap(frame) : null; };
  /** The next message of one of these kinds; others (the chat list, usage) are passed over. */
  ws.until = async (kinds, timeout = 3000) => { const end = Date.now() + timeout; for (;;) { const m = await ws.read(Math.max(1, end - Date.now())); if (!m || kinds.includes(m.t)) { return m; } } };
  ws.say({ t: 'auth' });
  const ready = await ws.until(['ready']);
  return { ws, ready };
}

const { history } = require('../remote/phonehistory');

// ------------------------------------------------------------ the scratch home
const dataDir = path.join(HOME, '.faustian');
const work = path.join(HOME, 'projects', 'shop');
fs.mkdirSync(work, { recursive: true });
fs.mkdirSync(path.join(dataDir, 'jobs'), { recursive: true });
fs.mkdirSync(path.join(dataDir, 'usage'), { recursive: true });
fs.writeFileSync(process.env.FAUSTIAN_JOBS_SYSTEM_STUB, '');
fs.writeFileSync(path.join(dataDir, 'accounts.json'), JSON.stringify([{ id: 'claude-work', tool: 'claude', label: 'Work', group: 'İş', directory: path.join(dataDir, 'accounts', 'claude-work') }]));
fs.writeFileSync(path.join(dataDir, 'jobs', 'settings.json'), JSON.stringify({ enabled: true, keepAwake: false, maxConcurrent: 2, perAccount: 1, minQuotaLeft: 0, agentsMayRun: false, dailyTokens: 20000000, lang: 'en' }));
fs.writeFileSync(path.join(dataDir, 'jobs', 'morning.json'), JSON.stringify({ v: 1, id: 'morning', name: 'Morning summary', account: 'claude-work', folder: work, prompt: 'REPLY: three open pull requests', schedule: { cron: '0 9 * * 1-5' }, permissions: { allow: ['read'], otherwise: 'reject' } }));
const DAY = 86400000;
const now = Date.now();
fs.writeFileSync(path.join(dataDir, 'jobs', 'runs.jsonl'), [
  { run: 'r-old', job: 'morning', name: 'Morning summary', trigger: 'schedule', account: 'claude-work', start: now - 2 * DAY, end: now - 2 * DAY + 60000, outcome: 'done', reason: '', turns: 1, tokens: 1200, cost: { amount: 0.41, currency: 'USD' } },
].map((l) => JSON.stringify(l)).join('\n') + '\n');
const month = (t) => { const d = new Date(t); return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}.jsonl`; };
const turns = [
  { at: new Date(now - 60000).toISOString(), account: 'claude-work', accountName: 'Claude Code · Work', tool: 'claude', email: 'someone@example.com', chat: 'a', cwd: work, nickname: 'Deli Recep', tokens: { total: 1000 }, cost: { amount: 1.25, currency: 'USD' } },
  { at: new Date(now - 120000).toISOString(), account: 'claude-work', accountName: 'Claude Code · Work', tool: 'claude', chat: 'b', tokens: { total: 500 }, cost: { amount: 0.5, currency: 'USD' } },
  { at: new Date(now - 3 * DAY).toISOString(), account: 'codex-home', accountName: 'Codex · Home', tool: 'codex', chat: 'c', tokens: { total: 300 }, cost: { amount: 2, currency: 'EUR' } },
  { at: new Date(now - 40 * DAY).toISOString(), account: 'claude-work', accountName: 'Claude Code · Work', tool: 'claude', chat: 'd', tokens: { total: 9999 }, cost: { amount: 99, currency: 'USD' } },
];
for (const t of turns) { fs.appendFileSync(path.join(dataDir, 'usage', month(Date.parse(t.at))), JSON.stringify(t) + '\n'); }

async function main() {
  // ---- the history sums, on their own
  const h7 = history(path.join(dataDir, 'usage'), 7, now);
  check('history: seven days, today last', h7.days.length === 7 && h7.span === 7, JSON.stringify(h7.days.map((d) => d.day)));
  const today = h7.days[6].accounts.find((a) => a.account === 'claude-work');
  check('history: today\'s turns summed per account', !!today && today.turns === 2 && today.tokens === 1500 && today.cost === 1.75, JSON.stringify(today));
  check('history: a cost in another currency adds tokens, not dollars', h7.total.cost === 1.75 && h7.total.tokens === 1800 && h7.total.turns === 3 && h7.total.chats === 3, JSON.stringify(h7.total));
  check('history: a turn older than the span is left out', !JSON.stringify(h7).includes('9999'));
  check('history: nothing but sums and names leaves the log', !/someone@example|Deli Recep|projects/.test(JSON.stringify(h7)), JSON.stringify(h7));
  check('history: an unknown span is seven days', history(path.join(dataDir, 'usage'), 12, now).days.length === 7 && history(path.join(dataDir, 'usage'), 1, now).days.length === 1);
  check('history: no log is an empty history', history(path.join(HOME, 'nowhere'), 30, now).total.turns === 0);

  const hub = spawn(process.env.HUB_NODE || process.execPath, [path.join(__dirname, '..', 'remote', 'hub.js')], { env: { ...process.env, HOME, USERPROFILE: HOME, ELECTRON_RUN_AS_NODE: '1', FAUSTIAN_HUB_IDLE_MS: '60000' }, stdio: 'inherit' });
  process.on('exit', () => { try { hub.kill(); } catch { /* gone */ } try { fs.rmSync(HOME, { recursive: true, force: true }); } catch { /* the hub was still writing its log */ } });
  for (let i = 0; i < 50 && !platform.hubUp(SOCK); i++) { await sleep(100); }

  const w = await fakeWindow();
  w.send({ t: 'config', config: { methods: ['lan'], lanPort: PORT, pageUrl: '', expiresAt: Date.now() + 3600e3 } });
  for (let i = 0; i < 100 && !(w.status && w.status.addresses && w.status.addresses.length); i++) { await sleep(100); }
  w.send({ t: 'pairStart' });
  for (let i = 0; i < 50 && !w.link; i++) { await sleep(100); }
  const phone = await pair(w.link);
  const a = await connect(phone);
  check('the hub says it knows jobs and history', (a.ready.features || []).includes('jobs') && (a.ready.features || []).includes('history'), JSON.stringify(a.ready.features));

  let n = 0;
  const req = async (m, timeout = 8000) => { const id = `p${++n}`; a.ws.say({ ...m, id }); const end = Date.now() + timeout; for (;;) { const r = await a.ws.read(Math.max(1, end - Date.now())); if (!r) { return null; } if (r.t === 'reply' && r.id === id) { return r; } } };
  const job = (op, args) => req({ t: 'job', op, args });

  const list = await job('jobs.list');
  const morning = list && list.ok && list.data.find((j) => j.id === 'morning');
  check('the phone lists the jobs', !!morning && morning.name === 'Morning summary' && !!morning.next && !!morning.schedule, JSON.stringify(list));
  check('...with the last run', !!morning && morning.last && morning.last.outcome === 'done', JSON.stringify(morning && morning.last));
  const got = await job('jobs.get', { job: 'morning' });
  check('the phone reads a job: its prompt and next runs', got && got.ok && got.data.definition.prompt === 'REPLY: three open pull requests' && got.data.nextRuns.length === 5, JSON.stringify(got));

  const paused = await job('jobs.pause', { job: 'morning' });
  const afterPause = await job('jobs.list');
  check('the phone pauses a job', paused && paused.ok && afterPause.data[0].paused === true && afterPause.data[0].next === null, JSON.stringify(afterPause));
  await job('jobs.resume', { job: 'morning' });
  const afterResume = await job('jobs.list');
  check('...and resumes it', afterResume.data[0].paused === false && !!afterResume.data[0].next, JSON.stringify(afterResume));

  for (const op of ['jobs.create', 'jobs.update', 'jobs.delete']) {
    const no = await job(op, { job: 'morning', changes: { prompt: 'x' } });
    check(`the phone cannot ${op.slice(5)} a job`, no && !no.ok && /not allowed from a phone/.test(no.error), JSON.stringify(no));
  }
  check('the job is still there, unchanged', JSON.parse(fs.readFileSync(path.join(dataDir, 'jobs', 'morning.json'), 'utf8')).prompt === 'REPLY: three open pull requests');

  const started = await job('jobs.run', { job: 'morning', wait: true, timeoutSeconds: 30 });
  check('the phone runs a job now, without waiting for it', started && started.ok && typeof started.data.run === 'string' && !started.data.outcome, JSON.stringify(started));
  let ended = null;
  for (let i = 0; i < 60 && !ended; i++) {
    const runs = await job('jobs.history', { job: 'morning' });
    ended = runs && runs.ok && runs.data.find((r) => r.run === started.data.run && r.outcome === 'done');
    if (!ended) { await sleep(500); }
  }
  check('the run ends and shows in the job\'s history', !!ended, '');
  const rec = await job('runs.get', { run: started.data.run });
  check('the phone reads the run\'s record, which names the phone', rec && rec.ok && rec.data.outcome === 'done' && rec.data.by === 'Test phone', JSON.stringify(rec && rec.data).slice(0, 300));

  const spent = await req({ t: 'history', days: 7 });
  check('the phone reads the spending of seven days', spent && spent.ok && spent.data.days.length === 7 && spent.data.total.cost === 1.75, JSON.stringify(spent && spent.data.total));
  check('...with nothing but sums and names', spent && !/someone@example|Deli Recep/.test(JSON.stringify(spent.data)));

  const logText = fs.readFileSync(path.join(HOME, '.faustian', 'remote', 'hub.log'), 'utf8');
  check('the hub logs the phone\'s job actions', /phone job .*jobs\.run/.test(logText) && /phone job .*jobs\.pause/.test(logText));
  a.ws.close();

  console.log(`\njobs on the phone: ${passed} passed, ${failed} failed`);
  process.exit(failed ? 1 : 0);
}

main().catch((err) => { console.error('FAIL', err); process.exit(1); });
