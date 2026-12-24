// V2G-2 (point 1 of the review): while Faustian 3 owns the data folder (owner.json), a v2 WINDOW
// keeps running, so what it writes there is stopped too, not only the hub. ownerguard.js is asked
// before each write to a file Faustian 3 converts, rewrites or owns; a refusal is told to the user
// (never silent), except for caches and bookkeeping nobody typed. Under a temporary home only.
//
// Checks: the guard itself (states, once per kind, `always`, `quiet`, rolled back); each module's
// writes refused under a v3 owner and made as before without one (so a refusal here is the guard's,
// not a broken module); the writes in extension.js (not loadable without the editor) are checked in
// its source: every function that writes a guarded file asks first; every kind has words in both
// languages; and the warning's text names what is still written.
// Run: node test/window-writes.test.js
const fs = require('fs');
const os = require('os');
const path = require('path');

const HOME = fs.realpathSync.native(fs.mkdtempSync(path.join(os.tmpdir(), 'faustian-ww-')));
process.env.HOME = HOME; process.env.USERPROFILE = HOME;
const fakes = require('./fakes');
const { check } = fakes;
const guard = require('../ownerguard');

const ROOT = path.join(__dirname, '..');
const DATA = path.join(HOME, '.faustian');
const OWNER = path.join(DATA, 'owner.json');
// Source read as the repository has it, whatever the checkout did to the line endings (a Windows checkout can make them CRLF).
const src = (file) => fs.readFileSync(path.join(ROOT, file), 'utf8').replace(/\r\n/g, '\n');
const v3 = () => { fs.mkdirSync(DATA, { recursive: true }); fs.writeFileSync(OWNER, JSON.stringify({ v: 1, app: 'faustian3', version: '3.0.0', since: '2028-03-01T10:00:00Z' })); guard.reset(); };
const none = () => { fs.rmSync(OWNER, { force: true }); guard.reset(); };
const exists = (rel) => fs.existsSync(path.join(DATA, rel));
const wipe = (...rels) => { for (const r of rels) { fs.rmSync(path.join(DATA, r), { recursive: true, force: true }); } };

// ---------------------------------------------------------------- the guard
(function guardItself() {
  const heard = [];
  const stop = guard.onRefuse((e) => heard.push(e));
  none();
  check('guard: nobody owns the folder: allowed', guard.allow('accounts') === true && guard.blocked() === false && heard.length === 0);
  v3();
  check('guard: Faustian 3 owns it: refused', guard.allow('accounts') === false && guard.blocked() === true);
  check('guard: the refusal is told, with its kind', heard.length === 1 && heard[0].kind === 'accounts' && heard[0].state === 'v3', heard);
  guard.allow('accounts'); guard.allow('accounts');
  check('guard: the same kind is told once, not on every write', heard.length === 1, heard.length);
  guard.allow('mcp');
  check('guard: another kind is told too', heard.length === 2 && heard[1].kind === 'mcp');
  guard.allow('restore', { always: true }); guard.allow('restore', { always: true });
  check('guard: always is told every time (a command the user just ran)', heard.filter((e) => e.kind === 'restore').length === 2);
  guard.allow('usageCache', { quiet: true });
  check('guard: quiet is refused without a message', heard.every((e) => e.kind !== 'usageCache') && guard.allow('usageCache', { quiet: true }) === false);
  fs.writeFileSync(OWNER, '{ not json'); guard.reset();
  check('guard: an owner.json that cannot be read refuses too', guard.allow('accounts') === false);
  fs.writeFileSync(OWNER, JSON.stringify({ v: 1, app: 'faustian2' })); guard.reset();
  check('guard: handed back to Faustian 2 (a rollback): allowed', guard.allow('accounts') === true);
  const before = heard.filter((e) => e.kind === 'accounts').length;
  v3(); guard.allow('accounts');
  check('guard: after a rollback and a new takeover it tells again', heard.filter((e) => e.kind === 'accounts').length === before + 1);
  // The look at owner.json is kept for a moment, so a burst of writes does not read it each time.
  none();
  guard.allow('accounts', { quiet: true });
  fs.mkdirSync(DATA, { recursive: true }); fs.writeFileSync(OWNER, JSON.stringify({ v: 1, app: 'faustian3' }));
  check('guard: the look is kept for TTL_MS (reset forgets it)', guard.allow('accounts', { quiet: true }) === true);
  guard.reset();
  check('guard: and seen again after it is forgotten', guard.allow('accounts', { quiet: true }) === false);
  stop();
  none();
})();

// ---------------------------------------------------------------- the modules' writes
const projects = require('../projects');
const mcp = require('../mcp');
const chats = require('../chats');
const { DockerService } = require('../docker/service');
const shims = require('../devices/shims');
const { UsageDb } = require('../usagedb');
// mcp-server/clients.js needs the editor's module at load; writeCommand uses none of it.
const VSCODE = path.join(__dirname, '__vscode__.js');
const warned = [];
require.cache[VSCODE] = { id: VSCODE, filename: VSCODE, loaded: true, exports: { window: { showWarningMessage: (text) => { warned.push(text); return Promise.resolve(undefined); } } } };
const clients = require('../mcp-server/clients');
const chatflags = require('../chatflags');
const tokenlog = require('../tokenlog');

/** Runs `act` once without an owner (it must write `rel`) and once under Faustian 3 (it must not). */
function both(name, rel, act) {
  none(); wipe(rel);
  const heard = []; const stop = guard.onRefuse((e) => heard.push(e));
  try { act(); } catch (error) { check(`${name}: runs`, false, String(error && error.stack || error)); }
  check(`${name}: written when nobody owns the folder`, exists(rel));
  wipe(rel);
  v3();
  try { act(); } catch (error) { check(`${name}: runs under Faustian 3`, false, String(error && error.stack || error)); }
  check(`${name}: not written under Faustian 3`, !exists(rel));
  stop(); none(); wipe(rel);
  return heard;
}

let heard = both('projects.json (recent folders)', 'projects.json', () => projects.remember(path.join(HOME, 'work', 'demo')));
check('projects: the refusal is told (a folder the user opened is not kept)', heard.length === 1 && heard[0].kind === 'projects', heard);

heard = both('mcp.json (MCP settings)', 'mcp.json', () => mcp.add({ name: 'demo', type: 'stdio', command: 'demo', args: [] }));
check('mcp: the refusal is told every time (the user just edited)', heard.length === 1 && heard[0].kind === 'mcp' && heard[0].always === true, heard);

heard = both('chats.json (the chat cache)', 'chats.json', () => chats.put('claude-a', [{ sessionId: 's1', title: 't', updatedAt: Date.now(), cwd: HOME }]));
check('chats cache: refused quietly (a cache, nothing typed)', heard.length === 0);

heard = both('chatflags.json (chat stars)', 'chatflags.json', () => chatflags.set({ sessionId: 'sess-1' }, 'starred', true));
check('chat stars: the refusal is told', heard.length === 1 && heard[0].kind === 'chatFlags', heard);
// mcp-always.json: the window module needs the editor, so its source (the function that writes it asks first).
const alwaysSrc = src('mcp-server/window.js');
const rf = alwaysSrc.slice(alwaysSrc.indexOf('function rememberFolder('), alwaysSrc.indexOf('/** A phone answered a question'));
check('always-allowed folders: rememberFolder asks the guard before it writes', /allow\('mcpAlways'\)/.test(rf) && rf.indexOf("allow('mcpAlways')") < rf.indexOf('writeFileSync'), rf.slice(0, 120));

heard = both('docker/state.json', path.join('docker', 'state.json'), () => new DockerService({ home: HOME, system: false }).writeState({ global: 'colima' }));
check('docker choice: the refusal is told', heard.length === 1 && heard[0].kind === 'docker', heard);

heard = both('mcp launcher (bin/faustian-mcp)', path.join('bin', path.basename(clients.BIN)), () => clients.writeCommand(false));
check('launcher: refused quietly (Faustian 3 writes it)', heard.length === 0);

if (process.platform !== 'win32') {
  heard = both('device shims', path.join('devices', 'shims'), () => shims.install({ on: true, node: process.execPath, surface: '/x/surface.js' }));
  check('shims: refused quietly, and nothing on the PATH is claimed that is not there', heard.length === 0);
  v3();
  check('shims: under Faustian 3 the answer is no folder', shims.install({ on: true, node: process.execPath, surface: '/x/surface.js' }) === '');
  none(); wipe('devices');
}

// usage.db is rebuilt by Faustian 3: the window does not open it. (Only where SQLite exists.)
(function usageDb() {
  const dir = path.join(DATA, 'usage');
  none(); wipe('usage');
  const db = new UsageDb(dir);
  const sqlite = db.open();
  db.close();
  if (!sqlite) { console.log('SKIP usage.db: node:sqlite is not here'); return; }
  check('usage.db: opened and created when nobody owns the folder', exists(path.join('usage', 'usage.db')));
  wipe('usage');
  v3();
  const refused = new UsageDb(dir);
  check('usage.db: not opened under Faustian 3', refused.open() === false && !exists(path.join('usage', 'usage.db')));
  check('usage.db: writing a turn is then a no-op, not a crash', (() => { try { refused.addTurn({ at: 1, account: 'a' }, 'a'); return true; } catch { return false; } })());
  none(); wipe('usage');
})();

// What is NOT stopped, said in the warning: these still write (v3 does not use the files / appends are safe).
(function notStopped() {
  v3(); wipe('usage');
  tokenlog.record({ at: Date.now(), account: 'a', accountName: 'a', chat: 'c', tokens: { total: 1, input: 1, output: 0, cacheRead: 0, cacheWrite: 0 } });
  check('not stopped: usage lines are still appended (append-only, safe to interleave)', fs.existsSync(path.join(DATA, 'usage')) && fs.readdirSync(path.join(DATA, 'usage')).some((f) => /\.jsonl$/.test(f)));
  none(); wipe('usage');
})();

// ---------------------------------------------------------------- extension.js, from its source
(function extensionSource() {
  const text = src('extension.js');
  // Each top-level function: name -> its text.
  const fns = {};
  const re = /^(?:async )?function (\w+)\([^)]*\) \{\n/gm;
  const starts = [];
  for (let m = re.exec(text); m; m = re.exec(text)) { starts.push({ name: m[1], at: m.index }); }
  starts.forEach((s, i) => { fns[s.name] = text.slice(s.at, i + 1 < starts.length ? starts[i + 1].at : text.length); });
  const writers = (name, file) => new RegExp(`(writeFileSync|renameSync)\\([^;]*\\b${file}\\b`).test(fns[name] || '');
  const asks = (name) => /ownerGuard\.allow\(/.test(fns[name] || '');
  for (const [name, file] of [['setHidden', 'HIDDEN_FILE'], ['saveAccounts', 'ACCOUNTS_FILE'], ['guardDefault', 'DEFAULTS_FILE'], ['writeOpenChats', 'OPEN_FILE'], ['flushDrafts', 'OPEN_FILE']]) {
    check(`extension.js: ${name} writes ${file}`, writers(name, file) || (name === 'guardDefault' && /DEFAULTS_FILE/.test(fns[name])), name);
    check(`extension.js: ${name} asks the guard before it writes`, asks(name) && fns[name].indexOf('ownerGuard.allow(') < fns[name].search(/writeFileSync/), name);
  }
  // Commands that do more than one write start by asking, so the user is told before anything is half done.
  for (const name of ['addAccount', 'removeAccount', 'signIn', 'restoreData']) {
    const body = fns[name] || '';
    check(`extension.js: ${name} asks the guard first`, /^[^\n]*\n\s*(\/\/[^\n]*\n\s*)*if \(!ownerGuard\.allow\([^)]*\{ always: true \}\)\) \{ return; \}/.test(body), body.slice(0, 120));
  }
  check('extension.js: the cards are not moved to their own folders under Faustian 3', /ownerGuard\.blocked\(\)\) \{ if \(moveToOwnFolder/.test(text));
  check('extension.js: the refusal listener shows a message', /ownerGuard\.onRefuse\(/.test(text) && /managedRefused/.test(text));
  // Other modules whose function cannot be run here.
  check('usage.js: the usage cache asks the guard (quiet)', /allow\('usageCache', \{ quiet: true \}\)/.test(src('usage.js')));
  check('jobs/runner.js: a run result is not written under Faustian 3 (and said)', /allow\('jobRun'\)/.test(src('jobs/runner.js')) && /keep\) \{ store\.writeRecord/.test(src('jobs/runner.js')));
})();

// ---------------------------------------------------------------- the jobs notice (owners.json unreadable)
(function jobsNotice() {
  const i18n = require('../i18n'); i18n.setLanguage('en');
  const jobsWindow = require('../jobs/window');
  const hear = (m) => jobsWindow.message({ t: 'jobsNotice', what: 'ownersUnreadable', ...m });
  warned.length = 0;
  hear({ why: 'Unexpected token' });
  check('jobs: the window shows a visible notice that no scheduled job runs, with the reason', warned.length === 1 && /No scheduled job runs/.test(warned[0]) && /Unexpected token/.test(warned[0]), warned);
  hear({ why: 'Unexpected token' });
  check('jobs: ...once for the same reason', warned.length === 1);
  hear({ why: '' }); hear({ why: 'EISDIR' });
  check('jobs: ...and again when it was fixed and broke another way', warned.length === 2 && /EISDIR/.test(warned[1]), warned);
  hear({ what: 'somethingElse', why: 'x' });
  check('jobs: an unknown notice is ignored', warned.length === 2);
})();

// ---------------------------------------------------------------- words
(function words() {
  const i18n = src('i18n.js');
  const kinds = new Set();
  for (const file of ['extension.js', 'projects.js', 'mcp.js', 'usage.js', 'chats.js', 'usagedb.js', 'jobs/runner.js', 'docker/service.js', 'devices/shims.js', 'mcp-server/clients.js']) {
    for (const m of src(file).matchAll(/(?:ownerGuard|require\('\.{1,2}\/ownerguard'\))\.allow\('(\w+)'(?:, \{ ([^}]*) \})?\)/g)) {
      if (!/quiet: true/.test(m[2] || '')) { kinds.add(m[1]); }
    }
  }
  check('words: found the kinds that are told to the user', kinds.size >= 7, [...kinds]);
  for (const kind of kinds) {
    const n = (i18n.match(new RegExp(`managedK_${kind}:`, 'g')) || []).length;
    check(`words: "${kind}" has its words in both languages`, n === 2, n);
  }
  check('words: managedRefused in both languages', (i18n.match(/managedRefused:/g) || []).length === 2);
  const pick = (key, from = 0) => { const at = i18n.indexOf(`${key}: '`, from); const m = /^[^']*'((?:[^'\\]|\\.)*)'/.exec(i18n.slice(at + key.length)); return { text: m ? m[1] : '', at }; };
  const enHead = pick('managedByV3'); const enTail = pick('managedStillWrites');
  const en = `${enHead.text} ${enTail.text}`;
  const trStart = i18n.lastIndexOf('managedByV3:');
  const tr = i18n.slice(trStart, i18n.indexOf('managedRefused:', trStart));
  check('words: the warning is in two parts that exist in both languages', (i18n.match(/managedStillWrites:/g) || []).length === 2 && (i18n.match(/managedUnreadable:/g) || []).length === 2 && (i18n.match(/managedRefusedUnreadable:/g) || []).length === 2);
  for (const word of ['usage records', 'chat stars', 'always-allowed', 'logs', 'adapters', 'account folders', 'is not saved', 'does not save']) {
    check(`words: the warning (en) says "${word}"`, en.includes(word) || (word === 'is not saved' && /not saved/.test(en)), en.slice(0, 80));
  }
  check('words: the warning does not claim the data folder is left alone', !/leaves the .* data folder alone|nothing is overwritten/.test(en) && !/hiçbir şey ezilmez/.test(tr));
  check('words: the Turkish warning names the same things (kullanım kayıtları, sohbet yıldızları, günlük, ajan)', /kullanım kayıt/.test(tr.toLowerCase()) && /yıldız/.test(tr) && /günlük/.test(tr) && /bağdaştırıcı/.test(tr) && /ajan/.test(tr));
})();

const { passed, failed } = fakes.counts();
fs.rmSync(HOME, { recursive: true, force: true });
console.log(`${failed ? 'FAIL' : 'ok'} window-writes.test.js: ${passed} passed, ${failed} failed`);
process.exit(failed ? 1 : 0);
