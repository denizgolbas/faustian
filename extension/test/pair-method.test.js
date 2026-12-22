// The pairing code for one way of connecting (the pairing page's buttons): a real hub (scratch
// home) with Same Wi-Fi up, and a fake window that asks for codes. A code asked for one way
// carries only that way's addresses, so a tunnel that reaches nothing cannot stand in the way of
// the local network.
// Run: node test/pair-method.test.js
const fs = require('fs');
const os = require('os');
const net = require('net');
const path = require('path');
const { spawn } = require('child_process');

const HOME = fs.mkdtempSync(path.join(os.tmpdir(), 'faustian-pairmethod-'));
process.env.HOME = HOME; process.env.USERPROFILE = HOME;
const platform = require('../platform');
const SOCK = platform.hubSocket(HOME);
const PORT = 45000 + (process.pid % 900);

let failed = 0;
let passed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : (extra || '')); };
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

function fakeWindow() {
  return new Promise((resolve) => {
    const s = net.connect(SOCK);
    const w = { s, status: null, pairings: [] };
    let buf = '';
    s.on('data', (d) => {
      buf += d;
      let at;
      while ((at = buf.indexOf('\n')) >= 0) {
        const m = JSON.parse(buf.slice(0, at)); buf = buf.slice(at + 1);
        if (m.t === 'welcome') { resolve(w); }
        if (m.t === 'status') { w.status = m; }
        if (m.t === 'pairing') { w.pairings.push(m); }
      }
    });
    w.send = (m) => s.write(JSON.stringify(m) + '\n');
    /** Asks for a code and gives the hub's answer. */
    w.pair = async (m) => { const n = w.pairings.length; w.send({ t: 'pairStart', ...m }); for (let i = 0; i < 50 && w.pairings.length === n; i++) { await sleep(100); } return w.pairings[n] || null; };
    s.on('connect', () => w.send({ t: 'hello', role: 'window', label: 'Test' }));
  });
}

/** The addresses and the code in a pairing link. */
const read = (link) => { const q = new URLSearchParams(String(link).split('#')[1] || ''); return { addresses: (q.get('a') || '').split(',').filter(Boolean).map(decodeURIComponent), code: q.get('c') || '', page: String(link).split('#')[0] }; };

async function main() {
  const hub = spawn(process.env.HUB_NODE || process.execPath, [path.join(__dirname, '..', 'remote', 'hub.js')], { env: { ...process.env, HOME, USERPROFILE: HOME, ELECTRON_RUN_AS_NODE: '1', FAUSTIAN_HUB_IDLE_MS: '60000' }, stdio: 'ignore' });
  process.on('exit', () => { try { hub.kill(); } catch { /* gone */ } try { fs.rmSync(HOME, { recursive: true, force: true }); } catch { /* the hub was still writing its log */ } });
  for (let i = 0; i < 50 && !platform.hubUp(SOCK); i++) { await sleep(100); }

  const w = await fakeWindow();
  w.send({ t: 'config', config: { methods: ['lan'], lanPort: PORT, pageUrl: 'https://page.example/remote/', expiresAt: Date.now() + 3600e3 } });
  for (let i = 0; i < 100 && !(w.status && w.status.addresses && w.status.addresses.length); i++) { await sleep(100); }
  const lan = (w.status && w.status.addresses) || [];
  check('Same Wi-Fi is up', lan.length > 0 && lan.every((a) => a.startsWith('http://')), JSON.stringify(w.status));

  const any = await w.pair({});
  check('a code for any way carries the addresses that are up, and says no way was chosen', !!any && read(any.link).addresses.join() === lan.join() && any.method === '', JSON.stringify(any));

  const one = await w.pair({ method: 'lan' });
  check('a code for Same Wi-Fi carries its addresses and names the way', !!one && read(one.link).addresses.join() === lan.join() && one.method === 'lan', JSON.stringify(one));
  check('...and opens the computer\'s own page, not the web page', !!one && read(one.link).page.startsWith(lan[0]), one && one.link.split('#')[0]);
  check('each code is new', !!one && !!any && read(one.link).code !== read(any.link).code && read(one.link).code.length > 10);

  const down = await w.pair({ method: 'cloudflareQuick' });
  check('a code for a way that is not up carries no address', !!down && read(down.link).addresses.length === 0 && down.method === 'cloudflareQuick', JSON.stringify(down));

  const odd = await w.pair({ method: 'somethingElse' });
  check('a way the hub does not know counts as any way', !!odd && read(odd.link).addresses.join() === lan.join() && odd.method === '', JSON.stringify(odd));

  const log = fs.readFileSync(path.join(HOME, '.faustian', 'remote', 'hub.log'), 'utf8');
  check('the log says which way a code was for', /pairing started \{[^}]*"method":"lan"/.test(log), log.split('\n').filter((l) => /pairing started/.test(l)).join(' | '));

  console.log(`\npair method: ${passed} passed, ${failed} failed`);
  process.exit(failed ? 1 : 0);
}

main().catch((err) => { console.error('FAIL', err); process.exit(1); });
