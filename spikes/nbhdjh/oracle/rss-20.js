// HUB-02 memory: 20 chats on one `faustian-mcp serve` (through 20 stdio relays, 20 HTTP sessions or
// 20 ACP chats), against v2's one Node server.js per chat. A real hub and a fake window of v2's own
// test kit (test/fakes.js) give the chats their tokens; every chat calls list_chats once, and
// memory is read after that (RSS from ps; phys_footprint from footprint(1) on macOS).
//   node oracle/rss-20.js [--hub=<faustiand>] [--v2=<ext dir>]
const fs = require('fs');
const os = require('os');
const path = require('path');
const { spawn, execFileSync } = require('child_process');

const opt = Object.fromEntries(process.argv.slice(2).map((a) => { const b = a.replace(/^--/, ''); const at = b.indexOf('='); return at < 0 ? [b, 'true'] : [b.slice(0, at), b.slice(at + 1)]; }));
const V2 = path.resolve(opt.v2 || path.join(os.homedir(), 'Projects/faustian/extension'));
const MCP = path.join(__dirname, '..', 'mcp/target/release/faustian-mcp');
const HOME = fs.mkdtempSync(path.join(os.tmpdir(), 'nbhdjh-rss-'));
process.env.HOME = HOME; process.env.USERPROFILE = HOME;
if (opt.hub) { process.env.HUB_NODE = path.resolve(opt.hub); }
const { startHub, fakeWindow, settle, sleep } = require(path.join(V2, 'test/fakes'));
const N = Number(opt.n) || 20;

const rssKb = (pid) => { try { return Number(execFileSync('ps', ['-o', 'rss=', '-p', String(pid)], { encoding: 'utf8' }).trim()) || 0; } catch { return 0; } };
const footKb = (pid) => {
  if (process.platform !== 'darwin') { return null; }
  try { const out = execFileSync('footprint', ['-p', String(pid)], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }); const m = /Footprint:\s*([\d.]+)\s*(KB|MB|GB)/i.exec(out); if (!m) { return null; } return Math.round(Number(m[1]) * { KB: 1, MB: 1024, GB: 1048576 }[m[2].toUpperCase()]); } catch { return null; }
};
const mb = (kb) => (kb === null ? '—' : (kb / 1024).toFixed(1));

/** A stdio MCP client on a spawned server; resolves after initialize + list_chats. */
function client(cmd, args, token) {
  const clean = { ...process.env }; delete clean.FAUSTIAN_CHAT_TOKEN; delete clean.FAUSTIAN_MCP_TOKEN; delete clean.NODE_OPTIONS;
  const child = spawn(cmd, args, { env: { ...clean, HOME, FAUSTIAN_CHAT_TOKEN: token, ELECTRON_RUN_AS_NODE: '1' }, stdio: ['pipe', 'pipe', 'inherit'] });
  let buf = ''; const waiting = new Map(); let next = 1;
  child.stdout.on('data', (d) => { buf += d; let at; while ((at = buf.indexOf('\n')) >= 0) { const l = buf.slice(0, at); buf = buf.slice(at + 1); try { const m = JSON.parse(l); const w = waiting.get(m.id); if (w) { waiting.delete(m.id); w(m); } } catch { /* not json */ } } });
  const req = (method, params) => new Promise((r) => { const id = next++; waiting.set(id, r); child.stdin.write(JSON.stringify({ jsonrpc: '2.0', id, method, params }) + '\n'); });
  return { child, ready: (async () => { await req('initialize', { protocolVersion: '2025-06-18', capabilities: {}, clientInfo: { name: 'rss', version: '1' } }); const r = await req('tools/call', { name: 'list_chats', arguments: {} }); return r.result && !r.result.isError && r.result.structuredContent.chats.length; })() };
}

const servePid = () => { try { return JSON.parse(fs.readFileSync(path.join(HOME, '.faustian/run/mcp.json'), 'utf8')).pid; } catch { return 0; } };

(async () => {
  const hub = await startHub();
  const w = await fakeWindow();
  const chats = Array.from({ length: N }, (_, i) => w.openChat(`Chat ${i + 1}`));
  await settle();
  const rows = [];
  const run = async (label, make) => {
    const clients = chats.map((c) => make(c.chatToken));
    const seen = await Promise.all(clients.map((c) => c.ready));
    await sleep(1500);
    const sp = servePid();
    const relays = clients.map((c) => c.child.pid);
    const relayRss = relays.map(rssKb); const relayFoot = relays.map(footKb);
    const sum = (a) => a.reduce((x, y) => x + (y || 0), 0);
    rows.push({ label, ok: seen.every((n) => n === N), serveRss: sp ? rssKb(sp) : null, serveFoot: sp ? footKb(sp) : null, oneRelayRss: relayRss[0], oneRelayFoot: relayFoot[0], allRss: sum(relayRss) + (sp ? rssKb(sp) : 0), allFoot: relayFoot[0] === null ? null : sum(relayFoot) + (sp ? footKb(sp) || 0 : 0), procs: relays.length + (sp ? 1 : 0) });
    for (const c of clients) { c.child.stdin.end(); }
    await sleep(800);
  };
  await run(`v2: ${N} × node server.js`, (t) => client(process.execPath, [path.join(V2, 'mcp-server/server.js')], t));
  await run(`Rust: serve + ${N} stdio relays (sock)`, (t) => client(MCP, ['stdio'], t));
  // HTTP and ACP: the relay process is test glue there (an HTTP agent or the hub talks to serve
  // itself), so only serve counts.
  await run(`Rust: serve, ${N} HTTP sessions`, (t) => client(MCP, ['stdio', '--via=http'], t));
  await run(`Rust: serve, ${N} ACP chats`, (t) => client(MCP, ['stdio', '--via=acp'], t));
  console.log(`| Düzen | ${N} sohbet de list_chats yanıtladı | serve RSS MB | serve phys_footprint MB | tek röle RSS MB | tek röle phys_footprint MB | toplam RSS MB (süreçler) | toplam phys_footprint MB |`);
  console.log('|---|---|---|---|---|---|---|---|');
  for (const r of rows) {
    const glue = /HTTP|ACP/.test(r.label);
    console.log(`| ${r.label} | ${r.ok ? 'evet' : 'HAYIR'} | ${mb(r.serveRss)} | ${mb(r.serveFoot)} | ${glue ? '(yok: 0 süreç)' : mb(r.oneRelayRss)} | ${glue ? '—' : mb(r.oneRelayFoot)} | ${glue ? `${mb(r.serveRss)} (1)` : `${mb(r.allRss)} (${r.procs})`} | ${glue ? mb(r.serveFoot) : mb(r.allFoot)} |`);
  }
  // the hub itself (B13: idle memory of the whole tree ≤ 150 MB), with N chats known to it
  console.log(`\nhub (${opt.hub ? 'Node SEA faustiand' : 'node remote/hub.js'}), ${N} chats, after the runs: RSS ${mb(rssKb(hub.pid))} MB, phys_footprint ${mb(footKb(hub.pid))} MB`);
  hub.kill(); w.close && w.close();
  setTimeout(() => { fs.rmSync(HOME, { recursive: true, force: true }); process.exit(0); }, 6500);
})().catch((e) => { console.error(e); process.exit(1); });
