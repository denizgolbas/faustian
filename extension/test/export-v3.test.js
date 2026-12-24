// V2G-1: the export for Faustian 3 (exporter.js, the faustian.exportForV3 command's engine, and the
// v2.export Link operation that reaches it through the hub and a window). Tried in a scratch home
// shaped like Faustian 2's: the files that go into ~/.faustian/export/<time>/ and the ones that do
// not (agent sign-ins, hub keys, caches), byte-identical copies with hashes in export.json, the
// open chats written first, the tunnel token and mcp.json (it can carry keys) only after consent (asked only when there is one), mcp.json named in leftOut when not,
// owner-only modes, a folder that is whole or not there, links not followed, nothing of Faustian 2's
// own changed, and the operation through a real hub, a window and the user's terminal.
// Run: node test/export-v3.test.js
const fs = require('fs');
const os = require('os');
const path = require('path');
const crypto = require('crypto');

// A short name: a socket's path may be at most 103 characters on macOS.
const HOME = fs.mkdtempSync(path.join(os.tmpdir(), 'fx3-'));
process.env.HOME = HOME; process.env.USERPROFILE = HOME;
const fakes = require('./fakes');
const { check, sleep } = fakes;
const exporter = require('../exporter');
const DATA = path.join(HOME, '.faustian');
const win32 = process.platform === 'win32';

const put = (rel, text, mode) => { const f = path.join(DATA, rel); fs.mkdirSync(path.dirname(f), { recursive: true }); fs.writeFileSync(f, text, mode ? { mode } : undefined); return f; };
const sha = (f) => crypto.createHash('sha256').update(fs.readFileSync(f)).digest('hex');
/** Every file under a folder, relative, with its hash: to see that nothing of the source changed. */
const treeHash = (root) => {
  const out = {};
  const walk = (rel) => {
    for (const n of fs.readdirSync(path.join(root, rel))) {
      const r = rel ? `${rel}/${n}` : n;
      const st = fs.lstatSync(path.join(root, r));
      if (st.isDirectory()) { if (r !== 'export') { walk(r); } } else if (st.isFile()) { out[r] = sha(path.join(root, r)); } else { out[r] = 'link'; }
    }
  };
  walk('');
  return out;
};

// ------------------------------------------------------------ a v2-shaped home
put('accounts.json', JSON.stringify([{ id: 'claude-work', tool: 'claude', label: 'Work', directory: path.join(DATA, 'accounts', 'claude-work') }]), 0o600);
put('hidden.json', '["codex"]');
put('defaults.json', '{}');
put('projects.json', '[{"path":"/x","lastUsed":1}]');
put('mcp.json', '{"servers":{"a":{"command":"x","env":{"KEY":"secret-value"}}}}', 0o600);
put('chatflags.json', '{"chats":{"s1":{"starred":true,"at":1}}}', 0o600);
put('mcp-always.json', '{"folders":["/x"]}', 0o600);
put('open-chats.json', '[{"stale":"before the flush"}]');
put('logos/claude.svg', '<svg/>');
put('usage/2026-12.jsonl', '{"at":1,"chat":"c","account":"a"}\n{"at":2,"chat":"c","account":"a"}\n');
put('usage/chats.jsonl', '{"chat":"c","at":1}\n');
put('usage/usage.db', 'sqlite derived'); put('usage/usage.db-wal', 'wal'); put('usage/usage.db-shm', 'shm');
put('usage-cache.json', '{}'); put('chats.json', '[]');
put('jobs/morning.json', '{"v":1,"id":"morning"}'); put('jobs/state.json', '{"jobs":{}}'); put('jobs/settings.json', '{}'); put('jobs/runs.jsonl', '{"run":"r1"}\n');
put('jobs/quota.json', '{}'); put('jobs/tick.log', 'ticks'); put('jobs/alarm-task.xml', '<x/>'); put('jobs/runs/morning/20261201-090000-ab12cd.json', '{}'); put('jobs/runs/morning/transcript-x.jsonl', 'big transcript'); put('jobs/owners.json', '{"v":1,"jobs":{}}'); put('jobs/morning.json.1.2.tmp', 'half');
put('projects/p1/project.json', '{"v":1}'); put('projects/p1/items/a1.md', '---\nid: a1\n---\n'); put('projects/p1/runtime.json', '{}');
put('docker/state.json', '{}'); put('devices/state.json', '{"made":[]}'); put('devices/shims/adb', '#!/bin/sh'); put('devices/derived/x/y', 'cache');
// what must never be copied
put('accounts/claude-work/.credentials.json', 'OAUTH-REFRESH-TOKEN');
put('remote/key.json', '{"priv":"PRIVATE-KEY"}', 0o600); put('remote/devices.json', '[]'); put('remote/clients.json', '[]'); put('remote/machines.json', '[]'); put('remote/hub.log', 'log');
put('bin/faustian-mcp', '#!/bin/sh'); put('adapters/node_modules/x/index.js', 'x'); put('browser/c/Default/Cookies', 'cookies'); put('backups/old.zip', 'zip'); put('faustian.log', 'log'); put('worktrees/w/file', 'wt');
if (!win32) { fs.symlinkSync(path.join(DATA, 'accounts'), path.join(DATA, 'logos', 'to-accounts')); fs.symlinkSync(path.join(DATA, 'accounts.json'), path.join(DATA, 'usage', 'link.jsonl')); }
const before = treeHash(DATA);

const MUST = ['accounts.json', 'hidden.json', 'defaults.json', 'projects.json', 'chatflags.json', 'mcp-always.json', 'open-chats.json', 'logos/claude.svg', 'usage/2026-12.jsonl', 'usage/chats.jsonl', 'jobs/morning.json', 'jobs/state.json', 'jobs/settings.json', 'jobs/runs.jsonl', 'projects/p1/project.json', 'projects/p1/items/a1.md', 'projects/p1/runtime.json', 'docker/state.json', 'devices/state.json'];
const NEVER = ['accounts/claude-work/.credentials.json', 'remote/key.json', 'remote/devices.json', 'remote/clients.json', 'remote/machines.json', 'remote/hub.log', 'mcp.json', 'usage/usage.db', 'usage/usage.db-wal', 'usage/usage.db-shm', 'usage-cache.json', 'chats.json', 'jobs/quota.json', 'jobs/tick.log', 'jobs/alarm-task.xml', 'jobs/runs/morning/20261201-090000-ab12cd.json', 'jobs/runs/morning/transcript-x.jsonl', 'jobs/owners.json', 'jobs/morning.json.1.2.tmp', 'devices/shims/adb', 'devices/derived/x/y', 'bin/faustian-mcp', 'adapters/node_modules/x/index.js', 'browser/c/Default/Cookies', 'backups/old.zip', 'faustian.log', 'worktrees/w/file'];
const modeOf = (f) => (fs.statSync(f).mode & 0o777).toString(8);

(async () => {
  // ---- the plan
  const planned = exporter.plan(DATA).files;
  check('the plan lists what the importer takes over', MUST.every((f) => planned.includes(f)), MUST.filter((f) => !planned.includes(f)));
  check('...and none of what it must not', NEVER.every((f) => !planned.includes(f)), NEVER.filter((f) => planned.includes(f)));

  // ---- an export with the open chats flushed first, no token
  let flushed = 0;
  const flush = () => { flushed++; put('open-chats.json', '[{"accountId":"claude-work","sessionId":"s1","nickname":"Fresh"}]'); };
  const now = new Date('2026-12-24T17:36:25.123Z');
  const r = await exporter.make({ dataDir: DATA, version: '2.0.0-beta.21', now, flush });
  check('the export is in ~/.faustian/export/<time>/', r.dir === path.join(DATA, 'export', '2026-12-24T17-36-25Z') && fs.existsSync(path.join(r.dir, 'export.json')), r.dir);
  check('open-chats.json was flushed first, and the export holds the flushed list', flushed === 1 && /Fresh/.test(fs.readFileSync(path.join(r.dir, 'open-chats.json'), 'utf8')) && !/before the flush/.test(fs.readFileSync(path.join(r.dir, 'open-chats.json'), 'utf8')));
  check('every planned file is there, byte for byte', exporter.plan(DATA).files.every((f) => fs.existsSync(path.join(r.dir, f)) && sha(path.join(r.dir, f)) === sha(path.join(DATA, f))));
  check('nothing else is in it', NEVER.every((f) => !fs.existsSync(path.join(r.dir, f))) && !fs.existsSync(path.join(r.dir, 'secrets.json')));
  const manifest = JSON.parse(fs.readFileSync(path.join(r.dir, 'export.json'), 'utf8'));
  check('export.json: version, time, every file with its size and hash', manifest.v === 1 && manifest.app === 'faustian2' && manifest.version === '2.0.0-beta.21' && manifest.createdAt === now.toISOString() && manifest.files.length === r.files && manifest.files.every((e) => sha(path.join(r.dir, e.path)) === e.sha256 && fs.statSync(path.join(r.dir, e.path)).size === e.bytes), manifest.files.length);
  // What was left out is named, so that nothing is missing silently; every name is a real thing in this home.
  check('export.json names what was left out, each with why', Array.isArray(manifest.leftOut) && manifest.leftOut.length === exporter.LEFT_OUT.length + 1 && manifest.leftOut.every((l) => l.path && l.why.length > 10 && typeof l.present === 'boolean'), manifest.leftOut);
  const named = (p) => manifest.leftOut.find((l) => l.path === p);
  check('...the hub key, remote/*, accounts/, the caches and the jobs\' runs/ are named', ['remote/key.json', 'remote/devices.json', 'remote/machines.json', 'remote/clients.json', 'accounts/', 'usage/usage.db', 'usage-cache.json', 'chats.json', 'jobs/runs/'].every((p) => named(p)));
  check('...and what this home has is said to be present, and not copied', named('remote/key.json').present && named('accounts/').present && named('jobs/runs/').present && NEVER.every((f) => !manifest.files.some((e) => e.path === f)));
  check('chatflags.json and mcp-always.json (carried rows of the v3 inventory) are copied byte for byte, with size and hash, and are not named as left out', ['chatflags.json', 'mcp-always.json'].every((f) => { const e = manifest.files.find((x) => x.path === f); return e && e.sha256 === sha(path.join(DATA, f)) && e.bytes === fs.statSync(path.join(DATA, f)).size && sha(path.join(r.dir, f)) === sha(path.join(DATA, f)) && !named(f); }));
  check('...the two logs are still named as left out, with why, so nothing is silently absent', ['faustian.log', 'update.log'].every((p) => named(p) && named(p).why.length > 10));
  check('nothing in the files list is also left out', manifest.files.every((e) => !manifest.leftOut.some((l) => e.path === l.path || (l.path.endsWith('/') && e.path.startsWith(l.path)))), manifest.files.filter((e) => manifest.leftOut.some((l) => e.path === l.path || (l.path.endsWith('/') && e.path.startsWith(l.path)))));
  check('export.json says the secrets were not included (mcp.json is there, and nobody was asked)', manifest.secrets === 'declined' && r.secrets === 'declined');
  check('links were not followed, and are listed as skipped', win32 || (manifest.skipped.some((s) => s.path === 'logos/to-accounts') && manifest.skipped.some((s) => s.path === 'usage/link.jsonl') && !fs.existsSync(path.join(r.dir, 'logos', 'to-accounts')) && !fs.existsSync(path.join(r.dir, 'usage', 'link.jsonl'))), manifest.skipped);
  check('the files are owner-only', win32 || (modeOf(r.dir) === '700' && modeOf(path.join(r.dir, 'accounts.json')) === '600' && modeOf(path.join(r.dir, 'usage', '2026-12.jsonl')) === '600' && modeOf(path.join(r.dir, 'export.json')) === '600'));
  const after = treeHash(DATA);
  const changed = Object.keys({ ...before, ...after }).filter((f) => before[f] !== after[f]);
  check('nothing of Faustian 2\'s own changed, except the open chats the flush wrote', JSON.stringify(changed) === '["open-chats.json"]', changed);
  check('no half-made folder is left', fs.readdirSync(path.join(DATA, 'export')).every((n) => !n.endsWith('.part')));

  // ---- the secrets (the tunnel token, mcp.json): asked only when there is one, written only after yes
  const MCP_SECRET = 'secret-value';
  const leftNamed = (m, p) => m.leftOut.find((l) => l.path === p);
  const manifestOf = (e) => JSON.parse(fs.readFileSync(path.join(e.dir, 'export.json'), 'utf8'));
  check('mcp.json is not a copied file: it is a secret (its servers\' env can carry keys)', !manifest.files.some((e) => e.path === 'mcp.json') && !fs.existsSync(path.join(r.dir, 'mcp.json')) && !fs.readFileSync(path.join(r.dir, 'export.json'), 'utf8').includes(MCP_SECRET));
  check('...and export.json names it among what was left out, with why and that this home has it', leftNamed(manifest, 'mcp.json') && leftNamed(manifest, 'mcp.json').present === true && /keys/.test(leftNamed(manifest, 'mcp.json').why) && Array.isArray(manifest.secretsIn) && manifest.secretsIn.length === 0);
  let asked = 0; let askedAbout = null;
  const keep = fs.readFileSync(path.join(DATA, 'mcp.json'));
  fs.rmSync(path.join(DATA, 'mcp.json'));
  const e1 = await exporter.make({ dataDir: DATA, now: new Date('2026-12-24T18:00:00Z'), token: () => '', consent: () => { asked++; return true; } });
  check('no token and no mcp.json: the user is not asked, nothing is written', asked === 0 && e1.secrets === 'none' && !fs.existsSync(path.join(e1.dir, 'secrets.json')));
  check('...mcp.json is then named as left out, not present', leftNamed(manifestOf(e1), 'mcp.json') && leftNamed(manifestOf(e1), 'mcp.json').present === false);
  fs.writeFileSync(path.join(DATA, 'mcp.json'), keep, { mode: 0o600 });
  const eM = await exporter.make({ dataDir: DATA, now: new Date('2026-12-24T18:00:30Z'), token: () => '', consent: (what) => { asked++; askedAbout = what; return false; } });
  check('mcp.json alone is asked about too (no token needed), and the question says what is asked', asked === 1 && askedAbout.mcp === true && askedAbout.token === false, askedAbout);
  check('...the answer no: no secrets.json, declined, and mcp.json is named as left out', eM.secrets === 'declined' && !fs.existsSync(path.join(eM.dir, 'secrets.json')) && !fs.existsSync(path.join(eM.dir, 'mcp.json')) && leftNamed(manifestOf(eM), 'mcp.json') && !fs.readFileSync(path.join(eM.dir, 'export.json'), 'utf8').includes(MCP_SECRET));
  asked = 0;
  const e2 = await exporter.make({ dataDir: DATA, now: new Date('2026-12-24T18:01:00Z'), token: () => 'eyJ-tunnel-token', consent: (what) => { asked++; askedAbout = what; return false; } });
  check('a token, mcp.json and the answer no: asked once about both, nothing written, said so', asked === 1 && askedAbout.token && askedAbout.mcp && e2.secrets === 'declined' && !fs.existsSync(path.join(e2.dir, 'secrets.json')) && !fs.readFileSync(path.join(e2.dir, 'export.json'), 'utf8').includes('eyJ-tunnel-token') && !fs.readFileSync(path.join(e2.dir, 'export.json'), 'utf8').includes(MCP_SECRET));
  const e3 = await exporter.make({ dataDir: DATA, now: new Date('2026-12-24T18:02:00Z'), token: () => 'eyJ-tunnel-token', consent: () => undefined });
  check('an answer that is not a clear yes is no', e3.secrets === 'declined' && !fs.existsSync(path.join(e3.dir, 'secrets.json')) && leftNamed(manifestOf(e3), 'mcp.json'));
  const e4 = await exporter.make({ dataDir: DATA, now: new Date('2026-12-24T18:03:00Z'), token: () => 'eyJ-tunnel-token' });
  check('a token and nobody to ask: not written (nor mcp.json)', e4.secrets === 'declined' && !fs.existsSync(path.join(e4.dir, 'secrets.json')) && !fs.existsSync(path.join(e4.dir, 'mcp.json')));
  const e5 = await exporter.make({ dataDir: DATA, now: new Date('2026-12-24T18:04:00Z'), token: async () => 'eyJ-tunnel-token', consent: async () => true });
  const secrets = JSON.parse(fs.readFileSync(path.join(e5.dir, 'secrets.json'), 'utf8'));
  const m5 = manifestOf(e5);
  check('yes: the token and mcp.json are in secrets.json, owner-only, and only there', e5.secrets === 'included' && secrets['remote.namedTunnelToken'] === 'eyJ-tunnel-token' && secrets['mcp.json'] && secrets['mcp.json'].servers.a.env.KEY === MCP_SECRET && (win32 || modeOf(path.join(e5.dir, 'secrets.json')) === '600') && !fs.readFileSync(path.join(e5.dir, 'export.json'), 'utf8').includes('eyJ-tunnel-token') && !fs.readFileSync(path.join(e5.dir, 'export.json'), 'utf8').includes(MCP_SECRET) && !fs.existsSync(path.join(e5.dir, 'mcp.json')));
  check('...and export.json says it was included, names which (not their values), and does not list mcp.json as left out', m5.secrets === 'included' && JSON.stringify(m5.secretsIn) === JSON.stringify(['remote.namedTunnelToken', 'mcp.json']) && !leftNamed(m5, 'mcp.json'));
  const e6 = await exporter.make({ dataDir: DATA, now: new Date('2026-12-24T18:05:00Z'), token: () => '', consent: () => true });
  check('yes with no token: mcp.json alone is in secrets.json', e6.secrets === 'included' && JSON.stringify(manifestOf(e6).secretsIn) === JSON.stringify(['mcp.json']) && !('remote.namedTunnelToken' in JSON.parse(fs.readFileSync(path.join(e6.dir, 'secrets.json'), 'utf8'))));
  fs.writeFileSync(path.join(DATA, 'mcp.json'), '{ not json', { mode: 0o600 });
  asked = 0;
  const e7 = await exporter.make({ dataDir: DATA, now: new Date('2026-12-24T18:06:00Z'), token: () => '', consent: () => { asked++; return true; } });
  check('an mcp.json that is not JSON is not exported and not asked about; it is named with the reason', asked === 0 && e7.secrets === 'none' && /JSON/.test(leftNamed(manifestOf(e7), 'mcp.json').why) && !fs.existsSync(path.join(e7.dir, 'secrets.json')));
  fs.writeFileSync(path.join(DATA, 'mcp.json'), keep, { mode: 0o600 });

  // ---- folders: two in one second, and a failure leaves nothing
  const same1 = await exporter.make({ dataDir: DATA, now: new Date('2026-12-24T19:00:00Z') });
  const same2 = await exporter.make({ dataDir: DATA, now: new Date('2026-12-24T19:00:00Z') });
  check('two exports in the same second get two folders', same1.dir !== same2.dir && fs.existsSync(path.join(same1.dir, 'export.json')) && fs.existsSync(path.join(same2.dir, 'export.json')));
  // Started in the same second, at the same moment (the command and the Link operation): each gets a folder of its own,
  // both are whole, and neither deletes the other's partial copy.
  const sameNow = new Date('2026-12-24T19:30:00Z');
  const three = await Promise.all([1, 2, 3].map(() => exporter.make({ dataDir: DATA, now: sameNow })));
  const dirs = three.map((e) => e.dir);
  check('three exports started at once get three different folders', new Set(dirs).size === 3, dirs);
  check('...each is whole: every file there, with its hash, and an export.json', three.every((e) => { const m = JSON.parse(fs.readFileSync(path.join(e.dir, 'export.json'), 'utf8')); return m.files.length === e.files && e.files > 0 && m.files.every((f) => sha(path.join(e.dir, f.path)) === f.sha256); }));
  check('...none is left half made', fs.readdirSync(path.join(DATA, 'export')).every((n) => !n.endsWith('.part')));
  // A partial copy left by a crash (its name is taken) is stepped over, never reused: the old code died on COPYFILE_EXCL there.
  fs.mkdirSync(path.join(DATA, 'export', '2026-12-24T19-31-00Z.part'), { recursive: true });
  fs.writeFileSync(path.join(DATA, 'export', '2026-12-24T19-31-00Z.part', 'accounts.json'), 'stale');
  const stepped = await exporter.make({ dataDir: DATA, now: new Date('2026-12-24T19:31:00Z') });
  check('a leftover .part of the same second is stepped over (its name is not reused or touched)', stepped.dir.endsWith('2026-12-24T19-31-00Z-2') && fs.readFileSync(path.join(DATA, 'export', '2026-12-24T19-31-00Z.part', 'accounts.json'), 'utf8') === 'stale' && fs.existsSync(path.join(stepped.dir, 'export.json')), stepped.dir);
  fs.rmSync(path.join(DATA, 'export', '2026-12-24T19-31-00Z.part'), { recursive: true, force: true });
  const names = fs.readdirSync(path.join(DATA, 'export'));
  let failedWith = '';
  try { await exporter.make({ dataDir: DATA, now: new Date('2026-12-24T20:00:00Z'), token: () => { throw new Error('the keychain is locked'); } }); } catch (e) { failedWith = e.message; }
  check('a failure is passed on and leaves no folder behind', failedWith === 'the keychain is locked' && JSON.stringify(fs.readdirSync(path.join(DATA, 'export'))) === JSON.stringify(names), fs.readdirSync(path.join(DATA, 'export')));
  const empty = fs.mkdtempSync(path.join(os.tmpdir(), 'fx3-empty-'));
  const none = await exporter.make({ dataDir: empty, now });
  check('a home with nothing in it exports an empty, valid folder', none.files === 0 && JSON.parse(fs.readFileSync(path.join(none.dir, 'export.json'), 'utf8')).files.length === 0);
  fs.rmSync(empty, { recursive: true, force: true });

  // ---- the operation: a user's terminal asks the hub, the hub asks a window, the window answers
  const ops = require('../link/ops');
  const op = ops.byName['v2.export'];
  check('v2.export is in the table for the user\'s terminal only: control grant, never offered to agents or as a tool', op && op.grant === 'control' && op.agents === false && !op.tool);
  check('another computer cannot ask for it, at any level', ['see', 'steer', 'start'].every((level) => !require('../link/machines').allows({ level }, 'v2.export')));
  const hub = await fakes.startHub();
  const calls = [];
  const win = await fakes.fakeWindow('Export', {}, { exportForV3: async () => { calls.push(Date.now()); return { dir: path.join(DATA, 'export', 'x'), files: 3, bytes: 99, secrets: 'none' }; } });
  const term = fakes.rawLink(undefined, { socket: require('../platform').hubSocket(HOME) });
  const answer = await term.call('v2.export');
  check('the terminal gets the window\'s report', calls.length === 1 && answer && answer.files === 3 && answer.secrets === 'none', answer);
  const stranger = fakes.rawLink('not-a-token', { socket: require('../platform').hubSocket(HOME) });
  let refused = '';
  try { await stranger.call('v2.export'); } catch (e) { refused = String(e.message || e); }
  check('a client with a token the hub does not know is refused, and the window is not asked', refused !== '' && calls.length === 1, refused);
  term.close(); stranger.close();
  hub.kill();

  // ---- a window without the export (an older build of the window code) says so, and failure comes back as words
  const hub2 = await fakes.startHub();
  const bad = await fakes.fakeWindow('Fails', {}, { exportForV3: async () => { throw new Error('disk full\nmore detail'); } });
  const term2 = fakes.rawLink(undefined, { socket: require('../platform').hubSocket(HOME) });
  let why = '';
  try { await term2.call('v2.export'); } catch (e) { why = String(e.message || e); }
  check('a window that fails says why, in one line', /disk full/.test(why) && !/more detail/.test(why), why);
  term2.close(); hub2.kill();
  void win; void bad;

  const c = fakes.counts();
  console.log(c.failed ? `${c.failed} failed` : 'all passed');
  await sleep(100);
  fs.rmSync(HOME, { recursive: true, force: true });
  process.exit(c.failed ? 1 : 0);
})().catch((error) => { console.log('FAIL', error && error.stack); process.exit(1); });
