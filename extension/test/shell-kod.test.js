// Kod's parts around the editor (shell/kod.js) over a stand-in for the editor's API: what the agents
// changed and what this branch changed, the agent dock's messages, the ask box, the files' switch,
// and that every part needs the shell on. Run: node test/shell-kod.test.js
const fs = require('fs');
const os = require('os');
const path = require('path');
const Module = require('module');

let passed = 0;
let failed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : (extra === undefined ? '' : JSON.stringify(extra))); };
const ROOT = path.join(__dirname, '..');
const REPO = path.join(ROOT, '..');

// ------------------------------------------------------------ the editor's API, stood in for

class EventEmitter { constructor() { this.fns = []; this.event = (fn) => { this.fns.push(fn); return { dispose() {} }; }; } fire(x) { for (const fn of this.fns) { fn(x); } } dispose() {} }
class Position { constructor(line, character) { this.line = line; this.character = character; } }
class Range {
  constructor(a, b, c, d) { if (a instanceof Position) { this.start = a; this.end = b; } else { this.start = new Position(a, b); this.end = new Position(c, d); } }
  get isEmpty() { return this.start.line === this.end.line && this.start.character === this.end.character; }
}
class CodeAction { constructor(title, kind) { this.title = title; this.kind = kind; } }
const kind = (v) => ({ value: v, append: (x) => kind(`${v}.${x}`) });
class TreeItem { constructor(labelOrUri, state) { if (typeof labelOrUri === 'string') { this.label = labelOrUri; } else { this.resourceUri = labelOrUri; } this.collapsibleState = state; } }
class ThemeIcon { constructor(id) { this.id = id; } }
class TabInputText { constructor(uri) { this.uri = uri; } }
class TabInputTextDiff { constructor(original, modified) { this.original = original; this.modified = modified; } }
const uri = (p) => ({ fsPath: p, path: p, scheme: 'file', toString: () => `file://${p}` });

function fakeEditor(folder) {
  const ed = { ran: [], contexts: {}, views: {}, trees: {}, providers: {}, threads: [], state: new Map(), docs: [] };
  ed.vscode = {
    EventEmitter, Position, Range, CodeAction, TreeItem, ThemeIcon, TabInputText, TabInputTextDiff,
    CodeActionKind: { Refactor: kind('refactor') },
    TreeItemCollapsibleState: { None: 0, Collapsed: 1, Expanded: 2 },
    CommentThreadCollapsibleState: { Collapsed: 0, Expanded: 1 },
    Uri: { joinPath: (base, ...parts) => uri(path.join(base.fsPath, ...parts)), file: uri },
    commands: {
      registerCommand: (id, fn) => { ed.providers[`cmd:${id}`] = fn; return { dispose() {} }; },
      executeCommand: async (id, ...args) => { if (id === 'setContext') { ed.contexts[args[0]] = args[1]; return; } ed.ran.push(id); },
    },
    workspace: {
      workspaceFolders: [{ uri: uri(folder) }],
      textDocuments: ed.docs,
      getConfiguration: () => ({ get: () => ({}) }),
      createFileSystemWatcher: () => ({ onDidCreate: () => ({ dispose() {} }), onDidDelete: () => ({ dispose() {} }), dispose() {} }),
      onDidChangeWorkspaceFolders: () => ({ dispose() {} }),
    },
    languages: { registerCodeActionsProvider: (sel, p) => { ed.providers.codeActions = p; return { dispose() {} }; } },
    comments: {
      createCommentController: (id) => ({ id, dispose() {}, createCommentThread: (u, range, comments) => { const t = { uri: u, range, comments, disposed: false, dispose() { this.disposed = true; } }; ed.threads.push(t); return t; } }),
    },
    extensions: { getExtension: () => null },
    window: {
      activeTextEditor: null,
      tabGroups: { activeTabGroup: { activeTab: null } },
      createTreeView: (id, o) => { const v = { id, provider: o.treeDataProvider, visible: false, reveal: async () => {}, dispose() {} }; ed.trees[id] = v; return v; },
      registerWebviewViewProvider: (id, p) => { ed.providers[id] = p; return { dispose() {} }; },
      onDidChangeActiveTextEditor: () => ({ dispose() {} }),
      showInformationMessage: () => {},
    },
  };
  return ed;
}

/** A webview view as the editor gives one to a provider. */
function fakeView() {
  const fns = { msg: [], vis: [], gone: [] };
  const v = {
    visible: true, posted: [],
    webview: { options: {}, html: '', cspSource: 'fake:', asWebviewUri: (u) => u.path, postMessage: (m) => { v.posted.push(m); return Promise.resolve(true); }, onDidReceiveMessage: (fn) => { fns.msg.push(fn); return { dispose() {} }; } },
    onDidChangeVisibility: (fn) => { fns.vis.push(fn); return { dispose() {} }; },
    onDidDispose: (fn) => { fns.gone.push(fn); return { dispose() {} }; },
    fromPage: (m) => { for (const fn of fns.msg) { fn(m); } },
  };
  return v;
}

let current = null;
const resolve = Module._resolveFilename;
const FAKE = path.join(__dirname, '__vscode_kod__.js');
Module._resolveFilename = function (request, ...rest) { return request === 'vscode' ? FAKE : resolve.call(this, request, ...rest); };
require.cache[FAKE] = { id: FAKE, filename: FAKE, loaded: true, exports: new Proxy({}, { get: (_, k) => current.vscode[k] }) };

const kodMod = require('../shell/kod');
const { agentChanges, treeOf, parseNumstat, branchRows, askPrompt, validDockMsg, validHeadMsg, initialsOf } = kodMod;

// ------------------------------------------------------------ a project with two agents

const DIR = fs.mkdtempSync(path.join(os.tmpdir(), 'kod-test-'));
const SHOP = path.join(DIR, 'shop');
const session = (id, nickname, items, extra = {}) => ({ id, nickname, cwd: SHOP, items, state: 'running', account: { id: `acc-${id}`, tool: 'claude', color: '#a78bfa' }, topic: () => `${nickname} işi`, sent: [], send(text) { this.sent.push(text); }, ...extra });
const edit = (time, rel, oldText, newText) => ({ kind: 'tool', time, diffs: [{ path: path.join(SHOP, rel), oldText, newText }] });
const S1 = session('s1', 'Hamsici İdris', [
  edit(1000, 'src/pricing/lineTotal.js', 'a\nb\nc\n', 'a\nB\nB2\nc\n'),
  edit(2000, 'src/pricing/discount.js', 'x\n', 'y\n'),
  edit(3000, 'CHANGES.md', '', '# x\n- y\n'),
  { kind: 'tool', time: 4000, diffs: [{ path: '/elsewhere/file.js', oldText: '', newText: 'z\n' }] },
  { kind: 'agent', text: 'bitti' },
]);
const S2 = session('s2', 'Tombul Cemil', [edit(5000, 'tests/pricing.test.js', '', 'one\ntwo\nthree\n'), edit(6000, 'src/pricing/discount.js', 'y\n', 'y\nz\n')], { account: { id: 'acc-s2', tool: 'codex', color: '#2dd4bf' } });
const colorOf = (ss) => ss.account.color;

{
  const changes = agentChanges([{ session: S1 }, { session: S2 }], [SHOP], colorOf);
  const rel = changes.map((c) => c.rel);
  check('the files the agents changed in the folder, by path; a file outside it is left out', rel.join() === 'CHANGES.md,src/pricing/discount.js,src/pricing/lineTotal.js,tests/pricing.test.js', rel);
  const line = changes.find((c) => c.rel === 'src/pricing/lineTotal.js');
  check('lines added and removed of an edit', line.add === 2 && line.del === 1 && !line.added, line);
  check('a file written from nothing is new', changes.find((c) => c.rel === 'CHANGES.md').added === true);
  const disc = changes.find((c) => c.rel === 'src/pricing/discount.js');
  check('a file two agents changed lists both, the last first', disc.agents.map((a) => a.name).join() === 'Tombul Cemil,Hamsici İdris' && disc.time === 6000, disc.agents);
  check('the agent keeps its colour', disc.agents[0].color === '#2dd4bf');
  check('no folder open: nothing', agentChanges([{ session: S1 }], [], colorOf).length === 0);

  const tree = treeOf(rel);
  check('the tree puts folders before files', tree.kids.map((k) => k.name).join() === 'src,tests,CHANGES.md', tree.kids.map((k) => k.name));
  check('the tree nests the folders', tree.kids[0].kids[0].name === 'pricing' && tree.kids[0].kids[0].kids.map((k) => k.rel).join() === 'src/pricing/discount.js,src/pricing/lineTotal.js');

  const stat = parseNumstat('2\t1\tsrc/pricing/lineTotal.js\n-\t-\tlogo.png\n3\t0\tsrc/{old => new}/a.js\n5\t3\tREADME.md\n');
  check('numstat: counts, a binary file counts nothing, a rename is its new name', stat.length === 4 && stat[1].add === 0 && stat[2].path === 'src/new/a.js' && stat[0].add === 2 && stat[0].del === 1, stat);
  const b = branchRows([...stat, { path: 'tests/pricing.test.js', add: 48, del: 0 }, { path: 'src/pricing/discount.js', add: 3, del: 2 }], changes);
  check('this branch per agent: each file to the agent that changed it last', b.rows.map((r) => `${r.initials}+${r.add}-${r.del}`).join() === 'TC+51-2,Hİ+2-1', b.rows);
  check('files no agent changed are counted apart', b.others.files.length === 3 && b.others.add === 8 && b.others.del === 3, b.others);
  check('initials are Turkish capitals', initialsOf('hamsici idris') === 'Hİ');
}

{
  const p = askPrompt('duzelt', { rel: 'src/a.js', from: 10, to: 12, lang: 'javascript', code: 'x()', text: '  kuruş farkı birikir mi?  ' });
  check('an ask names what to do, the file and lines, the lines, and what was written', p === 'Düzelt · src/a.js, satır 10–12\n\n```javascript\nx()\n```\n\nkuruş farkı birikir mi?', p);
  const q = askPrompt('acikla', { rel: 'a.md', from: 3, to: 3, lang: 'markdown', code: 'see ```x```', text: '' });
  check('with nothing written it asks what the button says; a single line; fences longer than the code\'s', q.includes('satır 3\n') && q.includes('````markdown') && q.endsWith('Dosyayı değiştirme.'), q);
  check('an unknown action asks nothing', askPrompt('sil', { rel: 'a', from: 1, to: 1, code: '' }) === null);
}

{
  check('the dock may send its own kinds', ['ready', 'newChat'].every((op) => validDockMsg({ op })) && validDockMsg({ op: 'pick', id: 's1' }) && validDockMsg({ op: 'chatMsg', id: 's1', msg: { type: 'send', text: 'hi' } }));
  check('the dock may not send others, or the right kinds with wrong fields', !validDockMsg({ op: 'eval' }) && !validDockMsg({ op: 'pick' }) && !validDockMsg({ op: 'pick', id: 'x'.repeat(200) }) && !validDockMsg({ op: 'chatMsg', id: 's1', msg: { type: 'exec' } }) && !validDockMsg({ op: 'chatMsg', id: 's1', msg: { type: 'send', text: 5 } }) && !validDockMsg(null) && !validDockMsg([]));
  check('the head sends a filter of the two only', validHeadMsg({ op: 'filter', value: 'agents' }) && validHeadMsg({ op: 'filter', value: 'all' }) && !validHeadMsg({ op: 'filter', value: 'rm' }) && !validHeadMsg({ op: 'x' }));
}

// ------------------------------------------------------------ Kod over the stand-in

function started(area = 'kod') {
  const ed = fakeEditor(SHOP);
  current = ed;
  const hosts = new Map();
  const host = (id) => ({ id, got: [], changed: 0, receive(m) { this.got.push(m); }, viewChanged() { this.changed++; } });
  hosts.set('s1', host('s1'));
  hosts.set('s2', host('s2'));
  const entries = { s1: { session: S1 }, s2: { session: S2 } };
  const ajanlar = { hosts, shown: null, shownCalls: [], entry: (id) => entries[id] || null, frameOf: (id) => ({ op: 'chatOpen', id, css: ['a'], js: ['b'] }), show(h, front) { this.shownCalls.push([h.id, front]); } };
  const shell = { panel: {}, area, onKod: null, posted: [], postArea(a, m) { this.posted.push([a, m]); } };
  const deps = { log: () => {}, colorOf, topicOf: (ss) => ss.topic(), started: [], newChats: 0, newChat() { deps.newChats++; }, startChat: (account, cwd, prompt) => { deps.started.push({ account, cwd, prompt }); return {}; } };
  const context = { subscriptions: [], extensionUri: uri(ROOT), globalStorageUri: uri(path.join(DIR, 'storage')), workspaceState: { get: (k, d) => (ed.state.has(k) ? ed.state.get(k) : d), update: (k, v) => { ed.state.set(k, v); } } };
  const kod = kodMod.register(context, shell, ajanlar, deps);
  return { ed, kod, ajanlar, shell, deps };
}

(async () => {
  {
    const { ed, kod, ajanlar, shell } = started();
    check('Kod takes over the area switch and the chats\' messages', typeof shell.onKod === 'function' && ajanlar.dock === kod);
    check('the files open on the agents\' changes', ed.contexts['faustian.kodFilter'] === 'agents');
    await shell.onKod();
    check('Kod shows its files, the agent dock and the panel, and gives the editor the focus back', ['workbench.view.extension.faustian-kod', 'workbench.view.extension.faustian-kod-agent', 'workbench.action.focusPanel'].every((c) => ed.ran.includes(c)) && ed.ran[ed.ran.length - 1] === 'workbench.action.focusActiveEditorGroup', ed.ran);

    // The dock
    const view = fakeView();
    ed.providers['faustian.kodChat'].resolveWebviewView(view);
    check('the dock\'s page has the shell\'s CSP: scripts by nonce only, nothing remote', /default-src 'none'/.test(view.webview.html) && /script-src 'nonce-/.test(view.webview.html) && !/unsafe-eval|https?:/.test(view.webview.html));
    kod.toChat('s1', { type: 'update' });
    check('nothing reaches the dock before its page is ready', view.posted.length === 0);
    view.fromPage({ op: 'ready' });
    const state = view.posted.find((m) => m.op === 'state');
    check('the dock lists the chats and shows the newest', state && state.chats.map((c) => c.name).join() === 'Hamsici İdris,Tombul Cemil' && state.current === 's2', state);
    check('each chat with its agent\'s colour, tool and task', state.chats[0].color === '#a78bfa' && state.chats[1].tool === 'codex' && state.chats[0].topic === 'Hamsici İdris işi');
    check('the dock shows the chat in front while Kod is shown', kod.showing('s2') && !kod.showing('s1'));
    view.fromPage({ op: 'pick', id: 's1' });
    check('picking a chat shows it, and both chats hear that their place changed', kod.showing('s1') && ajanlar.hosts.get('s1').changed === 1 && ajanlar.hosts.get('s2').changed === 1);
    view.fromPage({ op: 'frame', id: 's1' });
    const frame = view.posted.find((m) => m.op === 'chatOpen');
    check('a chat\'s frame is Ajanlar\'s, with the dock\'s look laid last', frame && frame.id === 's1' && frame.css.length === 2 && /k-docked/.test(frame.css[1]), frame && frame.css.length);
    view.posted.length = 0;
    kod.toChat('s1', { type: 'update', full: true });
    check('what the chat\'s page gets reaches the dock too', view.posted.length === 1 && view.posted[0].op === 'chatMsg' && view.posted[0].id === 's1');
    view.fromPage({ op: 'chatMsg', id: 's1', msg: { type: 'send', text: 'Testleri çalıştır' } });
    view.fromPage({ op: 'chatMsg', id: 's1', msg: { type: 'runCommand', cmd: 'rm -rf /' } });
    view.fromPage({ op: 'chatMsg', id: 'nope', msg: { type: 'send', text: 'x' } });
    check('the chat\'s messages go to its chat; unknown kinds and chats are dropped', ajanlar.hosts.get('s1').got.length === 1 && ajanlar.hosts.get('s1').got[0].text === 'Testleri çalıştır', ajanlar.hosts.get('s1').got);
    view.fromPage({ op: 'chatMsg', id: 's1', msg: { type: 'showSubagent', item: 'i1' } });
    check('a subagent opens in Ajanlar', ajanlar.shownCalls.some(([id, front]) => id === 's1' && front));
    view.fromPage({ op: 'newChat' });
    check('"+" starts a new agent', kod.deps.newChats === 1);
    shell.area = 'pano';
    check('outside Kod the dock shows nothing in front', !kod.showing('s1'));
    check('a chat started outside Kod is not taken by the dock', kod.takes({ id: 's2' }) === false);
    shell.area = 'kod';
    check('a chat started in Kod stays beside the code, in the dock', kod.takes({ id: 's2' }) === true && kod.dockShown() === 's2');

    // The head and the switch
    const head = fakeView();
    ed.providers['faustian.kodHead'].resolveWebviewView(head);
    head.fromPage({ op: 'ready' });
    const hs = head.posted.find((m) => m.op === 'state');
    check('the head names the project and counts the agents\' files', hs && hs.name === 'shop' && hs.count === 4 && hs.filter === 'agents', hs);
    head.fromPage({ op: 'filter', value: 'all' });
    head.fromPage({ op: 'filter', value: '../../etc' });
    check('the switch shows all files, and is remembered for the folder', kod.filter === 'all' && ed.state.get('faustian.kod.filter') === 'all' && ed.contexts['faustian.kodFilter'] === 'all');

    // The tree
    kod.setFilter('agents');
    const files = ed.trees['faustian.kodFiles'].provider;
    const top = files.getChildren();
    check('the agents\' tree: their folders and files only', top.map((n) => n.rel).join() === 'src,tests,CHANGES.md', top.map((n) => n.rel));
    const pricing = files.getChildren(files.getChildren(top[0])[0]);
    const item = files.getTreeItem(pricing[1]);
    check('a file opens on click and says who changed it', item.command.command === 'vscode.open' && /Hamsici İdris değiştirdi · \+2 −1/.test(item.tooltip) && item.resourceUri.fsPath.endsWith('lineTotal.js'), item);
    check('a file\'s folder is its parent', files.getParent(pricing[1]).rel === 'src/pricing');
    fs.mkdirSync(path.join(SHOP, 'docs'), { recursive: true });
    fs.mkdirSync(path.join(SHOP, '.git'), { recursive: true });
    fs.writeFileSync(path.join(SHOP, 'package.json'), '{}');
    kod.setFilter('all');
    const all = files.getChildren().map((n) => n.rel);
    check('all files: from the disk, folders first, .git hidden', all.join() === 'docs,package.json', all);
  }

  // ---- the ask box
  {
    const { ed, kod, deps } = started();
    const file = path.join(SHOP, 'src', 'pricing', 'lineTotal.js');
    const lines = ['a', 'export function linesTotal(lines, vat) {', '  return lines.reduce(sum);', '}'];
    const doc = { uri: uri(file), languageId: 'javascript', lineAt: (i) => ({ text: lines[i] }), getText: (r) => lines.slice(r.start.line, r.end.line + 1).join('\n') };
    ed.docs.push(doc);
    const none = ed.providers.codeActions.provideCodeActions(doc, new Range(1, 0, 1, 0));
    check('no selection: no "ask the agent"', none.length === 0);
    const acts = ed.providers.codeActions.provideCodeActions(doc, new Range(1, 0, 3, 1));
    check('a selection offers "ask the agent" about its lines', acts.length === 1 && acts[0].title === 'Ajana sor: seçili 3 satır' && acts[0].command.command === 'faustian.kod.ask', acts.map((a) => a.title));
    const thread = kod.openAsk(doc.uri, new Range(1, 4, 3, 1));
    check('the box opens under the lines, named for them and the agent in front', thread.label === '✦ Seçili 3 satır için · Tombul Cemil' && thread.canReply && thread.range.start.line === 1 && thread.range.end.line === 3, thread.label);
    ed.providers['cmd:faustian.kod.ask.test']({ thread, text: 'kuruş' });
    check('Test yaz goes to the agent in front, with the file, lines and code', S2.sent.length === 1 && /^Test yaz · src\/pricing\/lineTotal\.js, satır 2–4/.test(S2.sent[0]) && S2.sent[0].includes('return lines.reduce') && S2.sent[0].endsWith('kuruş'), S2.sent);
    check('the box closes once sent', thread.disposed);
    const t2 = kod.openAsk(doc.uri, new Range(1, 0, 1, 5));
    ed.providers['cmd:faustian.kod.ask.new']({ thread: t2, text: '' });
    check('"Yeni ajanla" starts a new agent with the same account in the same folder', deps.started.length === 1 && deps.started[0].account.id === 'acc-s2' && deps.started[0].cwd === SHOP && /^Soru · src\/pricing\/lineTotal\.js, satır 2\n/.test(deps.started[0].prompt), deps.started);
    check('a second box replaces the first', ed.threads.filter((t) => !t.disposed).length === 0);
  }

  // ---- every part needs the shell on
  {
    const pkg = JSON.parse(fs.readFileSync(path.join(ROOT, 'package.json'), 'utf8'));
    const c = pkg.contributes;
    const ids = ['faustian-kod', 'faustian-kod-agent', 'faustian-kod-docker', 'faustian-kod-sim'];
    check('Kod\'s containers: files on the left, the agent on the right, Docker and the simulators below', c.viewsContainers.activitybar.some((x) => x.id === 'faustian-kod') && c.viewsContainers.secondarySidebar.some((x) => x.id === 'faustian-kod-agent') && ['faustian-kod-docker', 'faustian-kod-sim'].every((id) => c.viewsContainers.panel.some((x) => x.id === id)));
    const views = ids.flatMap((id) => c.views[id] || []);
    check('every view of Kod\'s needs the shell on', views.length === 6 && views.every((v) => /\bfaustian\.shellOn\b/.test(v.when)), views.map((v) => [v.id, v.when]));
    const titles = c.menus['editor/title'].filter((m) => /^faustian\.kod\./.test(m.command));
    check('Kod, Fark and Geçmiş only in Kod with the shell on', titles.length === 3 && titles.every((m) => /faustian\.shellOn && faustian\.area == 'kod'/.test(m.when)));
    const asks = c.menus['comments/commentThread/context'];
    check('the ask box\'s actions, in order: Sor, Düzelt, Test yaz, Açıkla, Yeni ajanla', asks.map((m) => m.command.split('.').pop()).join() === 'sor,duzelt,test,acikla,new' && asks.every((m) => m.when === 'commentController == faustian.ask'));
    const nls = JSON.parse(fs.readFileSync(path.join(ROOT, 'package.nls.tr.json'), 'utf8'));
    const en = JSON.parse(fs.readFileSync(path.join(ROOT, 'package.nls.json'), 'utf8'));
    const keys = JSON.stringify(c).match(/%(views\.kod|cmd\.kod)[A-Za-z]*%/g).map((k) => k.slice(1, -1));
    check('every new name has its Turkish and English words', keys.every((k) => nls[k] && en[k]), keys.filter((k) => !nls[k] || !en[k]));
    check('the Turkish words are the drawing\'s', nls['cmd.kodViewCode'] === 'Kod' && nls['cmd.kodViewDiff'] === 'Fark' && nls['cmd.kodViewHistory'] === 'Geçmiş' && nls['views.kodSim'] === 'Simülatör' && nls['cmd.kodAskTest'] === 'Test yaz');
    const css = fs.readFileSync(path.join(REPO, 'build', 'frame', 'faustian-frame.css'), 'utf8');
    const kodCss = css.slice(css.indexOf('/* ---------- Kod'));
    check('in Kod the debug console, output and ports tabs make way (their shortcuts stay)', /\(⇧⌘Y\)/.test(kodCss) && /\(⇧⌘U\)/.test(kodCss) && /Bağlantı Noktaları/.test(kodCss) && /order: -4/.test(kodCss));
  }

  // The head's two buttons stay on one line: "Ajanların değiştirdikleri · 0" wrapped in a narrow side bar.
  {
    const css = fs.readFileSync(path.join(__dirname, '..', 'media', 'shell', 'kod', 'kod.css'), 'utf8');
    const head = fs.readFileSync(path.join(__dirname, '..', 'media', 'shell', 'kod', 'head.js'), 'utf8');
    check('head buttons do not wrap; the long one gives way with …', /\.seg button \{ min-width: 0; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; \}/.test(css) && /\.seg button:last-child \{ flex: 0 0 auto; \}/.test(css));
    check('a cut label is still readable on hover', /a\.title = text;/.test(head));
  }

  fs.rmSync(DIR, { recursive: true, force: true });
  console.log(`\nshell-kod: ${passed} passed, ${failed} failed`);
  process.exit(failed ? 1 : 0);
})().catch((err) => { console.error(err); process.exit(1); });
