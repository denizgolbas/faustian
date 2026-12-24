// Who started a chat and where it stands in the lists (chattree.js), the kept starts (chats.js
// parents), and what list_chats and the phones get of it (remote/hub.js).
// Run: node test/chat-tree.test.js
const fs = require('fs');
const os = require('os');
const path = require('path');

// A scratch home: chats.js keeps its file under ~/.faustian.
const HOME = fs.mkdtempSync(path.join(os.tmpdir(), 'faustian-tree-'));
process.env.HOME = HOME;
process.env.USERPROFILE = HOME;

const tree = require('../chattree');
const chats = require('../chats');

let failed = 0;
let passed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : JSON.stringify(extra)); };

const row = (id, more = {}) => ({ id, name: id, parent: '', agent: false, state: 'idle', ...more });
const by = (rows) => new Map(rows.map((r) => [r.id, r]));

// ---- placing rows
{
  const rows = [
    row('mine'),
    row('kid1', { agent: true, parent: 'mine', state: 'running' }),
    row('kid2', { agent: true, parent: 'mine', state: 'permission', ask: { item: 'p' } }),
    row('grandkid', { agent: true, parent: 'kid1' }),
    row('lost', { agent: true, parent: '' }),
    row('lostkid', { agent: true, parent: 'lost', state: 'failed' }),
    row('other'),
  ];
  const out = by(tree.place(rows));
  check('the owner\'s chats stand on their own', !out.get('mine').under && !out.get('mine').orphan && !out.get('other').under && !out.get('other').orphan);
  check('an agent\'s chat folds under the chat that started it', out.get('kid1').under === 'mine' && out.get('kid2').under === 'mine');
  check('a chain of starts goes back to the owner\'s chat', out.get('grandkid').under === 'mine', out.get('grandkid'));
  check('the owner\'s chat counts them, those waiting and those at work', out.get('mine').kids === 3 && out.get('mine').kidsWaiting === 1 && out.get('mine').kidsRunning === 1, out.get('mine'));
  check('a chat whose starter is gone goes with the agents\' chats, and so do the ones it started', out.get('lost').orphan && out.get('lostkid').orphan && !out.get('lost').under);
  check('each child knows its starter\'s name', out.get('kid1').starter === 'mine' && out.get('grandkid').starter === 'kid1' && !out.get('lost').starter);
  check('a chat with no agents\' chats has no count', !out.get('other').kids);
  check('the rows are new: the given ones are left as they were', rows[0].kids === undefined && rows[1].under === undefined);
  check('a chat waiting for the owner still stands in the list; a folded one does not', tree.listed(out.get('kid2')) && !tree.listed(out.get('kid1')) && tree.listed(out.get('lostkid')) && !tree.listed(out.get('lost')) && tree.listed(out.get('mine')));
  check('waiting means a permission, a question or a failure', tree.needsOwner({ state: 'permission' }) && tree.needsOwner({ asking: true }) && tree.needsOwner({ state: 'failed' }) && !tree.needsOwner({ state: 'running' }) && !tree.needsOwner(null));

  const flat = by(tree.place(rows, { flat: true }));
  check('flat (faustian.chats.flatList): every chat is a row of its own', [...flat.values()].every((r) => !r.under && !r.orphan && !r.kids));
  check('...and still says who started it', flat.get('kid1').starter === 'mine');
}

// ---- odd input
{
  const loop = by(tree.place([row('a', { agent: true, parent: 'b' }), row('b', { agent: true, parent: 'a' })]));
  check('a loop of starts does not hang: both go with the agents\' chats', loop.get('a').orphan && loop.get('b').orphan);
  const self = by(tree.place([row('s', { agent: true, parent: 's' })]));
  check('a chat named as its own starter goes with the agents\' chats', self.get('s').orphan);
  check('nothing gives nothing', tree.place(undefined).length === 0 && tree.place([]).length === 0);
}

// ---- who started an open chat
{
  const parent = { id: 'p1', sessionId: 'sp', nickname: 'Temel' };
  const kid = { id: 'k1', sessionId: 'sk', startedBy: { chat: 'p1', name: 'Temel' } };
  const outside = { id: 'o1', sessionId: 'so', startedBy: { chat: '', name: 'Some tool (MCP)' } };
  const mine = { id: 'm1', sessionId: 'sm' };
  const sessions = [parent, kid, outside, mine];
  const none = () => null;
  check('an agent\'s start in this window names its open chat', JSON.stringify(tree.starterOf(kid, sessions, none)) === JSON.stringify({ agent: true, parent: 'p1', name: 'Temel' }));
  check('an outside agent\'s start has no open starter', JSON.stringify(tree.starterOf(outside, sessions, none)) === JSON.stringify({ agent: true, parent: '', name: 'Some tool (MCP)' }));
  check('the owner\'s chat was started by nobody', !tree.starterOf(mine, sessions, none).agent);
  const closed = { id: 'k2', sessionId: 'sk2', startedBy: { chat: 'gone', name: 'Dursun' } };
  check('a starter closed since: an agent\'s chat with no open starter', JSON.stringify(tree.starterOf(closed, sessions, none)) === JSON.stringify({ agent: true, parent: '', name: 'Dursun' }));

  // After a restart the session knows nothing; the kept starts say it, by session ids.
  const back = [{ id: 'p9', sessionId: 'sp', nickname: 'Temel' }, { id: 'k9', reopening: 'sk' }, { id: 'o9', sessionId: 'so' }];
  const kept = (sid) => ({ sk: { parent: 'sp', name: 'Temel' }, so: { parent: '', name: 'Some tool (MCP)' } }[sid] || null);
  check('after a restart: the kept start finds the starter brought back too', JSON.stringify(tree.starterOf(back[1], back, kept)) === JSON.stringify({ agent: true, parent: 'p9', name: 'Temel' }));
  check('after a restart: an outside agent\'s chat is still an agent\'s', tree.starterOf(back[2], back, kept).agent && !tree.starterOf(back[2], back, kept).parent);
  check('after a restart: the starter not brought back', JSON.stringify(tree.starterOf(back[1], [back[1]], kept)) === JSON.stringify({ agent: true, parent: '', name: 'Temel' }));
}

// ---- the kept starts (chats.js)
{
  chats.noteParent('child-1', 'parent-1', 'Temel');
  chats.noteParent('child-2', '', 'Some tool (MCP)');
  chats.noteParent('same', 'same', 'x');
  check('a start is kept by session ids', JSON.stringify(chats.parentOf('child-1')) === JSON.stringify({ parent: 'parent-1', name: 'Temel' }));
  check('an outside agent\'s start is kept with no starter', JSON.stringify(chats.parentOf('child-2')) === JSON.stringify({ parent: '', name: 'Some tool (MCP)' }));
  check('a chat is never its own starter; an unknown one has none', chats.parentOf('same') === null && chats.parentOf('nope') === null && chats.parentOf('') === null);
  const file = JSON.parse(fs.readFileSync(path.join(HOME, '.faustian', 'chats.json'), 'utf8'));
  check('they are written to chats.json', file.parents && file.parents['child-1'].parent === 'parent-1');
  check('the file is the user\'s only', process.platform === 'win32' || (fs.statSync(path.join(HOME, '.faustian', 'chats.json')).mode & 0o077) === 0);
  for (let i = 0; i < 2010; i++) { chats.noteParent(`many-${i}`, 'p', ''); }
  const kept = JSON.parse(fs.readFileSync(path.join(HOME, '.faustian', 'chats.json'), 'utf8')).parents;
  check('at most 2000 are kept, the oldest go first', Object.keys(kept).length === 2000 && !kept['child-1'] && !!kept['many-2009'], Object.keys(kept).length);
}

// ---- what the hub gives: the phone's list and list_chats
{
  const src = fs.readFileSync(path.join(__dirname, '..', 'remote', 'hub.js'), 'utf8').replace(/\r\n/g, '\n');
  check('the phones\' list gets the starter\'s key', /parentKey: `\$\{win\.id\}:\$\{chat\.startedBy\}`/.test(src));
  check('list_chats gives startedBy (key and nickname), and leaves no chat out', /startedBy: \{ \.\.\.\(x\.parentKey \? \{ key: x\.parentKey \} : \{\}\), nickname:/.test(src) && /case 'chats\.list': \{\n\s+let list = mcpHub\.decorate\(caller, allChats\(\)\.map\(chatSummary\)\);/.test(src));
  const win = fs.readFileSync(path.join(__dirname, '..', 'mcp-server', 'window.js'), 'utf8').replace(/\r\n/g, '\n');
  check('a start by an agent of this window, or an outside agent, is noted; a person\'s is not', /if \(byAgent\) \{ session\.startedBy = \{ chat: caller\.id, name: caller\.nickname \}; \}/.test(win) && /m\.from\.kind === 'client' && !m\.from\.person/.test(win));
  const peers = fs.readFileSync(path.join(__dirname, '..', 'remote', 'peers.js'), 'utf8').replace(/\r\n/g, '\n');
  check('the owner on another computer starts as a person', /who\.via === 'chat' \|\| who\.via === 'client' \? \{\} : \{ person: true \}/.test(peers));
}

// ---- the lists that draw it
{
  const read = (f) => fs.readFileSync(path.join(__dirname, '..', f), 'utf8').replace(/\r\n/g, '\n');
  const aj = read('media/shell/areas/ajanlar.js');
  check('Ajanlar: an agent\'s chat stands in the list only while it waits, is shown, or a search finds it', /const shownHere = \(c\) => !placed\(c\) \|\| needsOwner\(c\) \|\| c\.id === data\.chat \|\| !!q;/.test(aj));
  check('Ajanlar: the owner\'s chat gets the folded "N alt ajan" row, with how many wait and work', /foldRow\(c\.id, `\$\{c\.kids\} alt ajan`, '', c\.kidsWaiting, c\.kidsRunning\)/.test(aj) && /`\$\{waiting\} seni bekliyor`/.test(aj));
  check('Ajanlar: those whose starter is gone go in one folded row', /foldRow\('\*', 'Ajanların açtığı sohbetler'/.test(aj) && /const unfolded = new Set\(\);/.test(aj));
  check('Ajanlar: a waiting one says who started it', /`↳ \$\{c\.starter\} başlattı`/.test(aj));
  const pano = read('media/shell/shell.js');
  check('Pano: an agent\'s chat folds into its starter\'s card while that one is on the board', /const folded = \(c\) => !!\(c\.under && byId\.has\(c\.under\) && isBusy\(byId\.get\(c\.under\)\)\);/.test(pano) && /`\$\{c\.helpers\} ajan açtı`/.test(pano));
  check('Pano: the idle list has the owner\'s chats only', /!c\.under && !c\.orphan && inProject\(c\)/.test(pano));
  const ext = read('extension.js');
  check('the shell\'s summary places the chats, flat on request', /chattree\.place\(chatsNow, \{ flat: flatChats\(\) \}\)/.test(ext) && /get\('flatList', false\) === true/.test(ext));
  const pkg = JSON.parse(read('package.json'));
  check('faustian.chats.flatList is off by default', pkg.contributes.configuration.properties['faustian.chats.flatList'].default === false);
  check('Ayarlar has the switch', /flatChats: \{ key: 'faustian\.chats\.flatList', kind: 'toggle' \}/.test(read('shell/panels/settings.js')));
  const side = read('media/side.js');
  check('the classic Chats panel folds them too, not while searching nor flat', /const fold = !s\.flat && !q;/.test(side));
  const app = read('media/remote/app.js');
  check('the phone page folds them, keeps the waiting ones, and groups the lost ones', /if \(waits\(c\)\) \{ tops\.push\(c\); \}/.test(app) && /W\.agentsChats/.test(app) && /list\.some\(\(c\) => c\.listFlat\)/.test(app));
}

fs.rmSync(HOME, { recursive: true, force: true });
console.log(`\nchat tree: ${passed} passed, ${failed} failed`);
process.exit(failed ? 1 : 0);
