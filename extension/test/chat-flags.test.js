// A chat's marks, followed (the star: Takipte at the top of the list) and important (the flag):
// how chatflags.js keeps them (by the agent's session id, after a restart and across windows; in
// memory until a chat has its id), how Ajanlar's list orders them (media/shell/chat-order.js, also
// with agents' chats folded under their starter), and the ways to set them end to end: a real hub
// and windows made of the real window code, list_chats' starred and important, an agent's
// set_chat_flag with the same reach as stop, and the terminal's faustian chat star|unstar|flag|unflag.
// Run: node test/chat-flags.test.js
const fs = require('fs');
const os = require('os');
const path = require('path');
const { spawn } = require('child_process');

const HOME = fs.mkdtempSync(path.join(os.tmpdir(), 'faustian-chatflags-'));
process.env.HOME = HOME; process.env.USERPROFILE = HOME;
const { check, counts, sleep, settle, startHub, fakeWindow } = require('./fakes');

const CLI = path.join(__dirname, '..', 'cli', 'faustian.js');
const SCHEMA = require('../cli/schema.json');
const fresh = (rel) => { delete require.cache[require.resolve(rel)]; return require(rel); };
const until = async (fn, ms = 5000) => { for (let i = 0; i < ms / 50; i++) { if (await fn()) { return true; } await sleep(50); } return !!(await fn()); };

/** Runs the faustian command as the user's terminal. */
function cli(args) {
  return new Promise((resolve) => {
    const env = { ...process.env, HOME, USERPROFILE: HOME, NO_COLOR: '1', FAUSTIAN_LAUNCH: '' };
    delete env.FAUSTIAN_CHAT;
    delete env.FAUSTIAN_CHAT_TOKEN;
    const child = spawn(process.execPath, [CLI, ...args], { env, stdio: ['pipe', 'pipe', 'pipe'] });
    let out = '';
    let err = '';
    child.stdout.on('data', (d) => { out += d; });
    child.stderr.on('data', (d) => { err += d; });
    child.on('close', (code) => resolve({ code, out, err }));
    child.stdin.end();
  });
}

function keeping() {
  const flags = fresh('../chatflags');
  const file = flags.file();
  check('the marks are kept in ~/.faustian/chatflags.json', file === path.join(HOME, '.faustian', 'chatflags.json'));

  const a = { sessionId: 'sess-a' };
  check('a chat has no marks at first', JSON.stringify(flags.of(a)) === JSON.stringify({ starred: false, important: false }));
  check('set gives the marks after it', JSON.stringify(flags.set(a, 'starred', true)) === JSON.stringify({ starred: true, important: false }));
  flags.set(a, 'important', true);
  const kept = JSON.parse(fs.readFileSync(file, 'utf8'));
  check('...kept by the session id, owner-only', kept.chats['sess-a'].starred === true && kept.chats['sess-a'].important === true && (process.platform === 'win32' || (fs.statSync(file).mode & 0o777) === 0o600), kept);

  // A restart: the module is loaded again and reads the file.
  const again = fresh('../chatflags');
  check('the marks hold after a restart', JSON.stringify(again.of({ sessionId: 'sess-a' })) === JSON.stringify({ starred: true, important: true }));
  check('a chat being reopened has them by the id it reopens', again.of({ reopening: 'sess-a' }).starred === true);

  // Another window wrote the file: this one reads it again.
  const other = fresh('../chatflags');
  other.set({ sessionId: 'sess-b' }, 'starred', true);
  check('a mark set in another window is seen here', again.of({ sessionId: 'sess-b' }).starred === true);

  // Cleared marks are forgotten.
  again.set(a, 'starred', false);
  again.set(a, 'important', false);
  check('a chat with no marks left is forgotten', !('sess-a' in JSON.parse(fs.readFileSync(file, 'utf8')).chats));

  // A chat with no id yet keeps them in memory, and under its id once it has one.
  const starting = {};
  flags.set(starting, 'starred', true);
  check('a chat with no id yet keeps its mark in memory', flags.of(starting).starred === true && !JSON.stringify(JSON.parse(fs.readFileSync(file, 'utf8'))).includes('sess-c'));
  starting.sessionId = 'sess-c';
  check('...and it is kept under its id once it has one', flags.of(starting).starred === true && JSON.parse(fs.readFileSync(file, 'utf8')).chats['sess-c'].starred === true && !starting.flagsPending);

  let threw = '';
  try { flags.set(a, 'pinned', true); } catch (err) { threw = err.message; }
  check('only starred and important are marks', /no such mark/.test(threw));
  check('callers\' words for the marks', flags.flagNamed('star') === 'starred' && flags.flagNamed('follow') === 'starred' && flags.flagNamed('flag') === 'important' && flags.flagNamed('nope') === '');

  // Written beside the file and moved over it: no half-written file, nothing left behind.
  const dir = path.dirname(file);
  check('the file is written whole, by a move: no temp file left', !fs.readdirSync(dir).some((f) => /chatflags\.json\..*tmp$/.test(f)) && JSON.parse(fs.readFileSync(file, 'utf8')).chats['sess-c'].starred === true);

  // A handover's new chat, and a chat that could not be reopened and went on as a new one, keep the marks.
  const old = { sessionId: 'hand-old' };
  flags.set(old, 'starred', true);
  flags.set(old, 'important', true);
  const next = {};
  check('a handover gives the marks to the new chat, before it has an id', flags.carry(old, next) === true && flags.of(next).starred === true && flags.of(next).important === true);
  next.sessionId = 'hand-new';
  check('...kept under its id once it has one; the old chat keeps its own', flags.of(next).important === true && JSON.parse(fs.readFileSync(file, 'utf8')).chats['hand-new'].important === true && flags.of(old).starred === true);
  check('a chat with no marks gives none', flags.carry({ sessionId: 'nothing' }, {}) === false);
  flags.carry('hand-old', { sessionId: 'reopened-new' }, { move: true });
  const moved = JSON.parse(fs.readFileSync(file, 'utf8')).chats;
  check('moved to a new id: the new id has them, the old id is forgotten', moved['reopened-new'].starred === true && !('hand-old' in moved), moved);

  // A file that cannot be read is left as it is: nothing is written over it.
  fs.writeFileSync(file, '{broken');
  const warned = [];
  const warn = console.warn;
  console.warn = (m) => warned.push(String(m));
  const broken = fresh('../chatflags');
  check('a broken file is no marks, not an error', broken.of({ sessionId: 'sess-b' }).starred === false);
  broken.set({ sessionId: 'sess-z' }, 'starred', true);
  console.warn = warn;
  check('...and it is not written over by a new mark', fs.readFileSync(file, 'utf8') === '{broken');
  check('...said in the log', warned.some((m) => /chat marks/.test(m) && /cannot be read/.test(m)), warned);
  fs.rmSync(file);
  check('once it is gone, marks are kept again', broken.set({ sessionId: 'sess-z' }, 'starred', true).starred === true && JSON.parse(fs.readFileSync(file, 'utf8')).chats['sess-z'].starred === true);
  fs.rmSync(file);
}

/** Where a chat goes on as another one: Devret (extension.js handedOver) and a reopen that fell back to a new chat (session.js). */
async function goingOn() {
  const ext = fs.readFileSync(path.join(__dirname, '..', 'extension.js'), 'utf8');
  const handed = ext.slice(ext.indexOf('function handedOver('), ext.indexOf('function handedOver(') + 400);
  check('Devret: the new chat gets the old one\'s marks', /chatflags\.carry\(old, next\)/.test(handed), handed);

  // A real session with the stand-in agent, whose session/load fails: it goes on as a new chat.
  const flags = fresh('../chatflags');
  const { AgentSession } = fresh('../session');
  const failFile = path.join(HOME, 'cannot-load');
  fs.writeFileSync(failFile, '');
  flags.set({ sessionId: 'gone-chat' }, 'starred', true);
  flags.set({ sessionId: 'gone-chat' }, 'important', true);
  const s = new AgentSession({
    account: { id: 'a1', tool: 'claude', label: 'Test' },
    nickname: 'Deli Recep',
    cwd: HOME,
    command: { executable: process.execPath, args: [path.join(__dirname, 'stub-agent.js')], env: { ELECTRON_RUN_AS_NODE: '1', STUB_AGENT_RESUME: 'load', STUB_AGENT_FAIL_FILE: failFile } },
  });
  s.reopening = 'gone-chat';
  await s.start(undefined, 'gone-chat');
  await until(() => s.sessionId && s.sessionId !== 'gone-chat' && s.state === 'idle', 10000);
  const kept = flags.of(s);
  check('a chat that could not be reopened goes on as a new one with its marks', s.sessionId !== 'gone-chat' && kept.starred && kept.important, [s.sessionId, kept]);
  check('...moved: the gone id keeps none', !(('gone-chat') in JSON.parse(fs.readFileSync(flags.file(), 'utf8')).chats));
  s.close();
  fs.rmSync(flags.file(), { force: true });
}

function ordering() {
  const order = require('../media/shell/chat-order.js');
  const c = (id, extra = {}) => ({ id, name: id, title: '', project: '', last: 0, ...extra });
  // Ajanlar's groups as it makes them, each already the latest first.
  const groups = [
    ['Seni bekliyor', 'wait', [c('ask', { ask: {}, last: 9 })]],
    ['Çalışıyor', '', [c('run1', { last: 8 }), c('run2', { last: 7, important: true }), c('run3', { last: 6, starred: true })]],
    ['Bugün', '', [c('a', { last: 5 }), c('b', { last: 4, important: true }), c('c', { last: 3 }), c('d', { last: 2, starred: true, important: true })]],
    ['Daha önce', '', []],
  ];
  const all = groups.flatMap((g) => g[2]);
  const starred = order.followed(all);
  check('followed: the starred chats, the latest first', starred.map((x) => x.id).join() === 'run3,d');
  const shown = order.pinned(groups, starred, 'Takipte');
  check('Takipte comes first, with its own tone', shown[0][0] === 'Takipte' && shown[0][1] === 'star');
  check('...important first inside it', shown[0][2].map((x) => x.id).join() === 'd,run3', shown[0][2].map((x) => x.id));
  check('a followed chat leaves the group it would be in', !shown.slice(2).some((g) => g[2].some((x) => x.starred)));
  // One waiting for the owner (a permission, a question) stays in Seni bekliyor too, counted there.
  const asking = c('perm', { asking: {}, state: 'permission', starred: true, last: 10 });
  const withAsk = order.pinned([['Seni bekliyor', 'wait', [asking, c('ask', { ask: {}, last: 9 })]], ...groups.slice(1)], order.followed([asking, ...all]), 'Takipte');
  check('a followed chat waiting for a permission stays in Seni bekliyor as well as Takipte, and counts there', withAsk[0][2].some((x) => x.id === 'perm') && withAsk[1][0] === 'Seni bekliyor' && withAsk[1][2].map((x) => x.id).join() === 'perm,ask', withAsk.map((g) => g[2].map((x) => x.id)));
  check('important first in every group, the rest in their order', shown[2][2].map((x) => x.id).join() === 'run2,run1' && shown[3][2].map((x) => x.id).join() === 'b,a,c', shown.map((g) => g[2].map((x) => x.id)));
  check('the other groups keep their titles and order', shown.slice(1).map((g) => g[0]).join() === 'Seni bekliyor,Çalışıyor,Bugün,Daha önce');
  check('no followed chat: no Takipte group', order.pinned(groups, [], 'Takipte')[0][0] === 'Seni bekliyor');
  // A followed chat an agent started (folded under its starter, chattree.js `under`) is in Takipte as well.
  const kids = [c('top', { last: 5 }), c('kid', { last: 9, under: 'top', starred: true }), c('lost', { last: 1, orphan: true, starred: true })];
  check('a followed agent\'s chat, folded under its starter or its starter gone, is in Takipte too', order.followed(kids).map((x) => x.id).join() === 'kid,lost');
  check('a search keeps only the followed chats it finds', order.followed(all, (x) => x.id === 'd').map((x) => x.id).join() === 'd');
  // An owner's chat's fold leaves out its followed agents' chats: they are in Takipte (not twice).
  const top = c('top', { kids: 3, kidsWaiting: 1, kidsRunning: 1 });
  const under = [top, c('k1', { under: 'top', starred: true, state: 'running' }), c('k2', { under: 'top', ask: {} }), c('k3', { under: 'top' })];
  const f = order.foldOf(top, under);
  check('the fold counts leave out a followed agent\'s chat ("N alt ajan", working, waiting)', f.kids === 2 && f.kidsRunning === 0 && f.kidsWaiting === 1 && f.id === 'top', f);
  check('...and the chat itself is untouched when none is followed', order.foldOf(top, [top, c('k3', { under: 'top' })]) === top && top.kids === 3);
  const page = fs.readFileSync(path.join(__dirname, '..', 'media', 'shell', 'areas', 'ajanlar.js'), 'utf8');
  check('Ajanlar: a followed agent\'s chat is out of its starter\'s fold and of "Diğer"', /order\.foldOf\(c, all\)/.test(page) && /k\.under === c\.id && !inTakipte\(k\)/.test(page) && /c\.orphan && !inTakipte\(c\)/.test(page));
  check('important first keeps the order otherwise', order.importantFirst([c('x'), c('y', { important: true }), c('z'), c('w', { important: true })]).map((x) => x.id).join() === 'y,w,x,z');
}

async function endToEnd() {
  fs.mkdirSync(path.join(HOME, 'proj'), { recursive: true });
  fs.mkdirSync(path.join(HOME, 'other'), { recursive: true });
  const hub = await startHub();
  process.on('exit', () => { try { hub.kill(); } catch { /* gone */ } try { fs.rmSync(HOME, { recursive: true, force: true }); } catch { /* the hub was still writing */ } });
  const w1 = await fakeWindow('One');
  // Agents reach only chats linked to theirs in the second window, and the same work is not free there.
  const w2 = await fakeWindow('Two', { 'faustian.mcp.agentReach': 'linked', 'faustian.mcp.sameWorkFree': false });
  const recep = w1.openChat('Deli Recep');
  const temel = w1.openChat('Varyemez Temel');
  const hasan = w2.openChat('Uzun Hasan', { cwd: path.join(HOME, 'other') });
  temel.sessionId = 'sess-temel';
  await settle();
  const a = recep.mcp();
  const listed = async () => { const r = await a.call('list_chats', {}); return r.ok ? r.data.chats || r.data : []; };
  const row = async (name) => (await listed()).find((x) => x.nickname === name) || {};

  const first = await row('Varyemez Temel');
  check('list_chats gives starred and important, false at first', first.starred === false && first.important === false, first);

  // ---- an agent: set_chat_flag, as far as stop reaches
  const starred = await a.call('set_chat_flag', { chat: 'Temel', flag: 'starred', on: true });
  check('an agent stars a chat it can reach', starred.ok && starred.data.starred === true && starred.data.important === false && starred.data.chat.endsWith(`:${temel.id}`), starred);
  check('...it is kept by the chat\'s id', JSON.parse(fs.readFileSync(path.join(HOME, '.faustian', 'chatflags.json'), 'utf8')).chats['sess-temel'].starred === true);
  check('...and list_chats has it', await until(async () => (await row('Varyemez Temel')).starred === true));
  check('...and the window logs who marked it', w1.logs.some((l) => /chat marked/.test(l) && /Varyemez Temel/.test(l) && /Deli Recep/.test(l)));
  const flagged = await a.call('set_chat_flag', { chat: 'Temel', flag: 'important', on: true });
  check('an agent flags a chat important', flagged.ok && flagged.data.important === true && flagged.data.starred === true, flagged);
  check('...list_chats has both', await until(async () => { const r = await row('Varyemez Temel'); return r.starred && r.important; }));
  const self = await a.call('set_chat_flag', { chat: 'Deli Recep', flag: 'starred', on: true });
  check('an agent may mark its own chat', self.ok && self.data.starred === true, self);
  const refused = await a.call('set_chat_flag', { chat: 'Uzun Hasan', flag: 'starred', on: true });
  check('a chat it may not reach (as for stop) is refused, and stays unmarked', !refused.ok && /not linked to your chat/.test(refused.text) && hasan.flagsPending === undefined, refused);
  const wrong = await a.call('set_chat_flag', { chat: 'Temel', flag: 'pinned', on: true });
  check('a mark that is not one is refused by the hub', !wrong.ok && /must be one of starred, important/.test(wrong.text), wrong);
  const tool = (await a.request('tools/list', {})).result.tools.find((x) => x.name === 'set_chat_flag');
  check('set_chat_flag says its marks in its schema', tool && tool.inputSchema.properties.flag.enum.join() === 'starred,important' && tool.inputSchema.required.join() === 'chat,flag,on', tool);
  const cleared = await a.call('set_chat_flag', { chat: 'Deli Recep', flag: 'starred', on: false });
  check('an agent clears a mark', cleared.ok && cleared.data.starred === false);

  // ---- the user's terminal: faustian chat star|unstar|flag|unflag
  const star = await cli(['chat', 'star', 'Uzun Hasan']);
  check('faustian chat star: the user stars any chat', star.code === 0 && /Following Uzun Hasan/.test(star.out) && await until(async () => (await row('Uzun Hasan')).starred === true), star);
  const flag = await cli(['chat', 'flag', 'Uzun Hasan', '--json']);
  const doc = JSON.parse(flag.out);
  const shape = SCHEMA['chat.mark'].fields;
  check('faustian chat flag --json, as the schema says', flag.code === 0 && Object.entries(shape).every(([k, type]) => (type === 'array' ? Array.isArray(doc[k]) : typeof doc[k] === type)) && doc.flag === 'important' && doc.on === true && doc.result.important === true, flag);
  await until(async () => (await row('Uzun Hasan')).important === true);
  const chats = await cli(['chats']);
  check('faustian chats shows the marks', chats.code === 0 && /Uzun Hasan ★ !/.test(chats.out), chats.out);
  const unstar = await cli(['chat', 'unstar', 'Uzun Hasan']);
  const unflag = await cli(['chat', 'unflag', 'Uzun Hasan']);
  check('faustian chat unstar and unflag clear them', unstar.code === 0 && unflag.code === 0 && /No longer flagged important: Uzun Hasan/.test(unflag.out) && await until(async () => { const r = await row('Uzun Hasan'); return !r.starred && !r.important; }), [unstar, unflag]);
  const bad = await cli(['chat', 'pin', 'Uzun Hasan']);
  check('faustian chat with another word: exit 2 with the words it takes', bad.code === 2 && /chat takes star, unstar, flag, unflag/.test(bad.err), bad);
  const none = await cli(['chat', 'star', 'Nobody']);
  check('faustian chat star on a chat that is not open: not found', none.code !== 0 && /no chat/i.test(none.err), none);
  check('the user\'s marks are logged by the window too', w2.logs.some((l) => /chat marked/.test(l) && /terminal/.test(l)));
}

async function main() {
  keeping();
  ordering();
  await goingOn();
  await endToEnd();
  const { passed, failed } = counts();
  console.log(`\nchat marks: ${passed} passed, ${failed} failed`);
  process.exit(failed ? 1 : 0);
}

main().catch((err) => { console.error('FAIL', err); process.exit(1); });
