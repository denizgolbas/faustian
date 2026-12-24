// Ajanlar drawn by the shell (shell/areas/ajanlar.js) over a stand-in for the editor's API: which chats
// the shell holds and when they take the window, what a chat's frame and the page may send, what the
// columns show (changes, review, history) and how the new agent dialog's fields are checked.
// Run: node test/shell-ajanlar.test.js
const fs = require('fs');
const os = require('os');
const path = require('path');
const Module = require('module');

let passed = 0;
let failed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : (extra === undefined ? '' : JSON.stringify(extra))); };
const ROOT = path.join(__dirname, '..');
const HOME = os.homedir();
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

// ------------------------------------------------------------ the editor's API, stood in for

class TabInputWebview { constructor(viewType) { this.viewType = viewType; } }
class TabInputText { constructor(uri) { this.uri = uri; } }

function fakeEditor() {
  const ed = { ran: [], panels: [], tabListeners: [], settings: { 'faustian.shell.enabled': true }, dialogs: [], copied: [] };
  const group = { tabs: [], activeTab: null, isActive: true, viewColumn: 1 };
  ed.group = group;
  ed.addTab = (label, viewType, active = true) => {
    const tab = { label, input: viewType ? new TabInputWebview(`mainThreadWebview-${viewType}`) : new TabInputText({ path: `/${label}` }), group };
    group.tabs.push(tab);
    if (active) { ed.activate(tab); }
    return tab;
  };
  ed.activate = (tab) => { group.activeTab = tab; for (const fn of ed.tabListeners) { fn(); } };
  ed.vscode = {
    ViewColumn: { One: 1, Active: -1, Beside: -2 },
    TabInputWebview, TabInputText,
    env: { clipboard: { writeText: async (t) => { ed.copied.push(t); } } },
    Uri: { joinPath: (base, ...parts) => ({ fsPath: path.join(base.fsPath || '', ...parts), path: [base.path || '', ...parts].join('/') }), file: (p) => ({ fsPath: p, path: p }) },
    commands: { registerCommand: () => ({ dispose() {} }), executeCommand: async (id, ...args) => { ed.ran.push(args.length ? `${id} ${args.join(' ')}` : id); } },
    workspace: { getConfiguration: (section) => ({ get: (key) => ed.settings[`${section}.${key}`] }) },
    window: {
      registerWebviewPanelSerializer: () => ({ dispose() {} }),
      showQuickPick: async () => undefined,
      showOpenDialog: async (o) => { ed.dialogs.push(o); return ed.nextDialog || undefined; },
      showTextDocument: async (uri) => { ed.ran.push(`show ${uri.path}`); },
      setStatusBarMessage: (text) => { ed.status = (ed.status || []).concat(text); return { dispose() {} }; },
      showWarningMessage: async (text, ...rest) => { ed.warned = (ed.warned || []).concat(text); return typeof ed.nextWarning === 'function' ? ed.nextWarning(text, rest) : ed.nextWarning; },
      tabGroups: {
        get all() { return [group]; },
        get activeTabGroup() { return group; },
        onDidChangeTabs: (fn) => { ed.tabListeners.push(fn); return { dispose() {} }; },
        close: async () => {},
      },
      createWebviewPanel: (viewType, title) => {
        const listeners = { message: [], dispose: [], state: [] };
        const panel = {
          viewType, title, active: true, visible: true, viewColumn: 1, posted: [],
          webview: { html: '', options: {}, cspSource: 'fake:', asWebviewUri: (u) => u.path, postMessage: (m) => { panel.posted.push(m); return Promise.resolve(true); }, onDidReceiveMessage: (fn) => { listeners.message.push(fn); return { dispose() {} }; } },
          reveal: () => { const t = group.tabs.find((x) => x.panel === panel); if (t) { ed.activate(t); } },
          onDidChangeViewState: (fn) => { listeners.state.push(fn); return { dispose() {} }; },
          onDidDispose: (fn) => { listeners.dispose.push(fn); return { dispose() {} }; },
          dispose: () => { for (const fn of listeners.dispose) { fn(); } },
          fromPage: (m) => { for (const fn of listeners.message) { fn(m); } },
        };
        const tab = ed.addTab(title, viewType);
        tab.panel = panel;
        ed.panels.push(panel);
        return panel;
      },
    },
  };
  return ed;
}

let current = null;
const resolve = Module._resolveFilename;
const FAKE = path.join(__dirname, '__vscode_ajanlar__.js');
Module._resolveFilename = function (request, ...rest) { return request === 'vscode' ? FAKE : resolve.call(this, request, ...rest); };
require.cache[FAKE] = { id: FAKE, filename: FAKE, loaded: true, exports: new Proxy({}, { get: (_, k) => current.vscode[k] }) };

const { Shell } = require('../shell/window');
const ajanlar = require('../shell/areas/ajanlar');
const { validChatMsg, validSkinMsg, modelOfTool, bestAccount, lineCounts, diffLines, branchOf } = ajanlar;

// ------------------------------------------------------------ the extension's side, stood in for

const ACCOUNTS = [{ id: 'a1', tool: 'claude', label: 'İş' }, { id: 'a2', tool: 'codex', label: 'Kişisel' }, { id: 'a3', tool: 'nosuchtool', label: 'Ekip' }];

/** A chat session as AgentSession has it, enough for Ajanlar. */
function fakeSession(id, opts = {}) {
  const ss = {
    id, sessionId: opts.sessionId || `s-${id}`, nickname: opts.nickname || `Ajan ${id}`, cwd: opts.cwd || HOME, state: opts.state || 'idle',
    account: opts.account || ACCOUNTS[0], items: opts.items || [], sent: [], options: opts.options || [], setTo: [],
    topic: () => opts.topic || '', modelName: () => opts.model || '',
    send(text) { this.sent.push(text); }, start: async () => {}, setOption(idv, v) { this.setTo.push([idv, v]); }, setAutoApprove(v) { this.auto = v; },
  };
  return ss;
}

function fakeDeps(over = {}) {
  const deps = {
    logged: [], entries: () => deps.open, open: [], opened: [], started: [], remembered: [], acts: [], shown: [],
    log: (what, data) => deps.logged.push([what, data]), strings: () => ({ lang: 'tr' }), topicOf: (ss) => ss.topic() || '',
    toolColor: () => '#ff6a3d', accountName: (a) => `${({ claude: 'Claude Code', codex: 'Codex' }[a.tool]) || a.tool} · ${a.label}`, loadAccounts: () => ACCOUNTS,
    usageOf: () => ({ plan: '', h5: null, week: null, opens: null, signedIn: true }), lastModel: () => '',
    turns: () => [], chatNotes: () => new Map(), pastChats: () => [], firstMessage: () => '',
    resumeChat: async (...a) => { deps.started.push(['resume', ...a]); return fakeSession('r'); }, resumeWithOther: (...a) => deps.started.push(['other', ...a]),
    places: () => [], remember: (d) => deps.remembered.push(d), nextNickname: () => 'Yeni Ad',
    newSession: (account, nickname, cwd) => { const ss = fakeSession('n', { account, nickname, cwd, options: [{ id: 'mode', category: 'mode', current: 'default', choices: [{ value: 'default' }, { value: 'acceptEdits' }, { value: 'plan' }] }] }); deps.made = ss; return ss; },
    openPanel: (ss) => deps.opened.push(ss), machines: () => null, startThere: (id) => deps.started.push(['there', id]),
    workitems: () => new Map(), itemAct: (name, node) => deps.acts.push([name, node]), pickHandOver: () => {}, showFile: (f) => deps.shown.push(f),
    ...over,
  };
  return deps;
}

/** A shell in a fake editor with Ajanlar registered, started. */
async function started(over) {
  current = fakeEditor();
  const context = { subscriptions: [], extensionUri: { fsPath: ROOT, path: ROOT } };
  const shell = new Shell(context, { summary: () => ({ chats: [], badges: {} }), log: () => {}, newChat: () => {}, decide: () => {}, openChat: () => {}, strings: () => ({}) });
  const deps = fakeDeps(over);
  const area = ajanlar.register(shell, deps);
  shell.activate();
  await sleep(250);
  const posted = () => current.panels[0].posted.filter((m) => m.type === 'areaMsg').map((m) => m.msg);
  return { ed: current, shell, area, deps, posted };
}

/** Holds a session in the shell as attachPanel would: the host, then the entry. */
function hold(area, deps, ss) {
  const host = area.host(ss.id);
  const entry = { session: ss, panel: host, files: [], select: null };
  deps.open.push(entry);
  host.webview.html = '<page>';
  return { host, entry };
}

async function main() {
  // ---- what a chat's frame may send
  {
    check('a message the chat sends is passed', validChatMsg({ type: 'send', text: 'merhaba' }) && validChatMsg({ type: 'decide', item: 'p1', option: 'allow' }) && validChatMsg({ type: 'ready' }));
    check('an unknown kind is dropped', !validChatMsg({ type: 'eval', code: 'x' }));
    check('a kind from the object prototype is dropped', !validChatMsg({ type: 'constructor' }) && !validChatMsg({ type: '__proto__' }) && !validChatMsg({ type: 'toString' }));
    check('fields of the wrong type are dropped', !validChatMsg({ type: 'send', text: 5 }) && !validChatMsg({ type: 'unqueue', index: -1 }) && !validChatMsg({ type: 'unqueue', index: '1' }) && !validChatMsg({ type: 'openFile', path: '/x', line: 1.5 }));
    check('a text over its limit is dropped', !validChatMsg({ type: 'send', text: 'x'.repeat(200001) }) && !validChatMsg({ type: 'decide', item: 'x'.repeat(401), option: 'a' }));
    check('not an object is dropped', !validChatMsg(null) && !validChatMsg('send') && !validChatMsg([{ type: 'send', text: 'x' }]));
  }

  // ---- lines of an edit
  {
    check('a new file of three lines is +3 −0 (its last line end is no line)', JSON.stringify(lineCounts(null, 'a\nb\nc\n')) === '{"add":3,"del":0}', lineCounts(null, 'a\nb\nc\n'));
    check('one line changed is +1 −1', JSON.stringify(lineCounts('a\nb\nc\n', 'a\nB\nc\n')) === '{"add":1,"del":1}');
    const d = diffLines('a\nb\nc\n', 'a\nB\nc\n');
    check('the diff keeps the order: same, removed, added, same, and no empty last line', d.map((x) => x[0] + x[1]).join('|') === ' a|-b|+B| c', d);
    check('a diff too long to work out is null', diffLines('x\n'.repeat(1000), 'y\n'.repeat(1000)) === null);
  }

  // ---- the branch of a folder, read from .git
  {
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'ajanlar-git-'));
    check('no .git: null', branchOf(dir) === null);
    fs.mkdirSync(path.join(dir, '.git'));
    fs.writeFileSync(path.join(dir, '.git', 'HEAD'), 'ref: refs/heads/fix/rounding\n');
    check('a checkout on a branch: its name', branchOf(dir) === 'fix/rounding', branchOf(dir));
    fs.writeFileSync(path.join(dir, '.git', 'HEAD'), '0123456789abcdef\n');
    check('a detached head: empty', branchOf(dir) === '');
    const wt = fs.mkdtempSync(path.join(os.tmpdir(), 'ajanlar-wt-'));
    fs.mkdirSync(path.join(dir, '.git', 'worktrees', 'w'), { recursive: true });
    fs.writeFileSync(path.join(dir, '.git', 'worktrees', 'w', 'HEAD'), 'ref: refs/heads/feat/x\n');
    fs.writeFileSync(path.join(wt, '.git'), `gitdir: ${path.join(dir, '.git', 'worktrees', 'w')}\n`);
    check('a worktree: the branch its gitdir names', branchOf(wt) === 'feat/x', branchOf(wt));
    fs.rmSync(dir, { recursive: true, force: true });
    fs.rmSync(wt, { recursive: true, force: true });
  }

  // ---- chats held by the shell: when they take the window
  {
    const { ed, shell, area, deps, posted } = await started();
    check('the shell draws Ajanlar once registered', shell.drawn().includes('ajanlar'));
    check('with the shell open, Ajanlar takes the chats', area.takesChat());
    check('before: Pano', shell.area === 'pano');
    // At start, the chats of last time come back without moving the window off Pano.
    let quietHost = null;
    shell.quietly(() => { quietHost = hold(area, deps, fakeSession('c1', { nickname: 'Lucky Jack' })).host; });
    await sleep(400);
    check('a chat brought back at start keeps the window on Pano', shell.area === 'pano' && ed.group.activeTab.panel === ed.panels[0], shell.area);
    check('… and is the chat Ajanlar shows when opened', area.shown === quietHost);
    check('… and is not active while Pano is shown', quietHost.visible === true && quietHost.active === false);
    // A chat the user opens comes to the front in the shell's Ajanlar.
    const { host } = hold(area, deps, fakeSession('c2', { nickname: 'Grumpy Fred', topic: 'Satır toplamlarını roundMoney\'e taşı' }));
    await sleep(50);
    check('a chat opened afterwards shows Ajanlar in the shell', shell.area === 'ajanlar' && ed.group.activeTab.panel === ed.panels[0], shell.area);
    check('… with that chat in front, active', area.shown === host && host.active && !quietHost.visible);
    const st = ed.panels[0].posted.filter((m) => m.type === 'state').pop();
    check('the state carries the chats held and the one shown', st.areaData && st.areaData.chat === 'c2' && st.areaData.held.join() === 'c1,c2', st.areaData);
    // The frame: only for a chat held, with the chat page's own files.
    area.onMessage({ op: 'frame', chat: 'nope' });
    check('no frame for a chat the shell does not hold', !posted().some((m) => m.op === 'chatOpen'));
    area.onMessage({ op: 'frame', chat: 'c2' });
    const open = posted().find((m) => m.op === 'chatOpen');
    check('a held chat\'s frame comes with the chat page\'s css and scripts', open && open.id === 'c2' && open.css.length === 4 && open.js.length === 5 && open.js[2] === fs.readFileSync(path.join(ROOT, 'media', 'chat.js'), 'utf8'));
    check('… the clipboard\'s part last (shell/chat-clip.js)', open.js[4] === fs.readFileSync(path.join(ROOT, 'media', 'shell', 'chat-clip.js'), 'utf8'));
    // Text copied in the review's document frame, which has no way to the editor but the page's.
    area.onMessage({ op: 'copy', text: 'Satır toplamları' });
    area.onMessage({ op: 'copy', text: 42 });
    area.onMessage({ op: 'copy', text: 'x'.repeat(300000) });
    check('the page\'s copy puts text on the clipboard, nothing else', ed.copied.length === 1 && ed.copied[0] === 'Satır toplamları', ed.copied.length);
    check('… and its agent\'s name and tool mark', open.agent.name === 'Grumpy Fred' && /<svg/.test(open.agent.logo));
    // Messages from the frame: checked, then to the chat.
    const got = [];
    host.webview.onDidReceiveMessage((m) => got.push(m));
    area.onMessage({ op: 'chatMsg', id: 'c2', msg: { type: 'send', text: 'devam' } });
    area.onMessage({ op: 'chatMsg', id: 'c2', msg: { type: 'runShell', cmd: 'rm -rf /' } });
    area.onMessage({ op: 'chatMsg', id: 'c9', msg: { type: 'send', text: 'x' } });
    check('a valid message reaches its chat; others are dropped', got.length === 1 && got[0].text === 'devam', got);
    host.webview.postMessage({ type: 'state', x: 1 });
    check('what the chat says goes to its frame through the shell page', posted().some((m) => m.op === 'chatMsg' && m.id === 'c2' && m.msg.x === 1));
    // Switching chats and routes.
    area.onMessage({ op: 'show', chat: 'c1' });
    await sleep(10);
    check('picking a chat in the list shows it', area.shown === quietHost && quietHost.active && !host.visible);
    area.onMessage({ op: 'route', route: 'evil' });
    check('an unknown route is ignored', area.route === 'chat');
    area.onMessage({ op: 'route', route: 'review', chat: 'nope' });
    check('review only for a held chat', area.route === 'chat');
    area.onMessage({ op: 'route', route: 'history' });
    check('history opens', area.route === 'history');
    area.onMessage({ op: 'historyDays', days: 3 });
    check('history periods are 1, 7 and 30 days only', area.history.days === 7);
    area.onMessage({ op: 'historyDays', days: 30 });
    check('… 30 days', area.history.days === 30);
    // The owner's marks (chatflags.js): the row's star, its right-click menu and the head's toggles.
    const marked = [];
    deps.setChatFlag = (ss, flag, on) => marked.push([ss.id, flag, on]);
    area.onMessage({ op: 'flag', chat: 'c2', flag: 'starred', on: true });
    area.onMessage({ op: 'flag', chat: 'c2', flag: 'important', on: false });
    area.onMessage({ op: 'flag', chat: 'c2', flag: 'pinned', on: true });
    area.onMessage({ op: 'flag', chat: 'c2', flag: 'starred', on: 'yes' });
    area.onMessage({ op: 'flag', chat: 'c9', flag: 'starred', on: true });
    check('a mark from the page reaches its held chat; other marks, values and chats are dropped', JSON.stringify(marked) === JSON.stringify([['c2', 'starred', true], ['c2', 'important', false]]), marked);
    deps.strings = () => ({ lang: 'en', flagFollow: 'Follow', flagGroup: 'Following', sSave: 'Save' });
    check('the page gets the marks\' words in the editor\'s language, only those', JSON.stringify(area.data().words) === JSON.stringify({ lang: 'en', flagFollow: 'Follow', flagGroup: 'Following' }), area.data().words);
    // Closing a chat. The extension forgets it in its own listener, after Ajanlar's (attachPanel's):
    // the lists are drawn again only after that, else the closed chat stays in them.
    let forgotten = false;
    const drawnAfter = [];
    quietHost.onDidDispose(() => { forgotten = true; });
    const refresh = shell.refresh.bind(shell);
    shell.refresh = () => { drawnAfter.push(forgotten); refresh(); };
    area.onMessage({ op: 'close', chat: 'c1' });
    check('closing a chat lets it go and the page drops its frame', !area.hosts.has('c1') && posted().some((m) => m.op === 'chatGone' && m.id === 'c1'));
    await sleep(10);
    shell.refresh = refresh;
    check('a closed chat leaves the lists: they are drawn after the extension forgot it', drawnAfter.length > 0 && drawnAfter[drawnAfter.length - 1] === true && !drawnAfter.includes(false), drawnAfter);
    check('the chat shown next is the one left', area.shown === host, area.shown && area.shown.id);
    // The shell's tab hidden: the chat is not visible.
    ed.panels[0].visible = false;
    check('with the shell\'s tab hidden no chat is visible', !host.visible && !host.active);
    ed.panels[0].visible = true;
    // A chat tab coming to the front still means Ajanlar.
    await shell.setArea('pano');
    await sleep(250);
    ed.addTab('Old chat tab', 'faustianChat');
    check('a chat tab coming to the front is Ajanlar', shell.area === 'ajanlar', shell.area);
  }

  // ---- the right column: changes and the preview's choice
  {
    const { area, deps } = await started();
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'ajanlar-proj-'));
    fs.writeFileSync(path.join(dir, 'a.js'), 'one\nTWO\nthree\n');
    fs.writeFileSync(path.join(dir, 'NOTES.md'), '# Notlar\n\n**kalın**\n');
    const items = [
      { kind: 'tool', id: 't1', toolKind: 'edit', time: 1000, diffs: [{ path: path.join(dir, 'a.js'), oldText: 'one\ntwo\nthree\n', newText: 'one\nTWO\nthree\n' }] },
      { kind: 'tool', id: 't2', toolKind: 'edit', time: 2000, diffs: [{ path: path.join(dir, 'NOTES.md'), oldText: null, newText: '# Notlar\n\n**kalın**\n' }] },
      { kind: 'tool', id: 't3', toolKind: 'execute', time: 3000, input: 'npm test -- pricing', status: 'completed' },
    ];
    const { entry } = hold(area, deps, fakeSession('d1', { cwd: dir, items, topic: 'Notlar', state: 'permission' }));
    entry.files = [path.join(dir, 'a.js'), path.join(dir, 'NOTES.md')];
    const d = area.detailOf('d1');
    check('changes: newest first, lines counted', d.changes.map((c) => `${c.name} +${c.add} -${c.del}`).join('|') === 'NOTES.md +3 -0|a.js +1 -1', d.changes);
    check('the preview opens on the newest document, not on code', d.select === path.join(dir, 'NOTES.md'), d.select);
    check('the terminal lists the commands run', d.terminal.length === 1 && d.terminal[0].cmd === 'npm test -- pricing');
    const md = area.previewOf('d1', path.join(dir, 'NOTES.md'));
    check('Markdown is shown as HTML made by the chat\'s renderer', md.kind === 'md' && /<h1>Notlar<\/h1>/.test(md.html) && /<b>kalın<\/b>/.test(md.html), md);
    check('a file the chat never touched is not shown', area.previewOf('d1', '/etc/passwd') === null);
    // The review page.
    const r = area.reviewOf('d1');
    const edit = r.files.find((f) => f.name === 'a.js').edits[0];
    check('review: the diff has the file\'s line numbers', edit.lines.map((l) => `${l.m}${l.n === null ? '' : l.n}`).join(' ') === ' 1 - +2  3', edit.lines);
    check('review: the test commands', r.tests.length === 1 && r.tests[0].cmd === 'npm test -- pricing');
    check('review: totals', r.add === 4 && r.del === 1 && r.count === 2, [r.add, r.del, r.count]);
    check('review queue: the chat with changes', area.reviewQueue().map((q) => q.id).join() === 'd1');
    // Kodda aç: only a file of this chat.
    await area.openFile('d1', '/etc/hosts');
    check('opening a file the chat did not touch is refused', deps.shown.length === 0);
    await area.openFile('d1', path.join(dir, 'a.js'));
    check('opening a file of the chat shows it in Kod', deps.shown[0] === path.join(dir, 'a.js'));
    // A work item's decision from the review page.
    const it = { id: 'i1', title: 'Yuvarlama', status: 'toReview', criteria: [{ text: 'Testler geçer', done: true }], runtime: { chats: [{ sessionId: 's-d1', role: 'worker' }] } };
    deps.workitems = () => new Map([['p1', { id: 'p1', title: 'shop', items: [it] }]]);
    area.onMessage({ op: 'reviewDecide', chat: 'd1', decision: 'merge' });
    area.onMessage({ op: 'reviewDecide', chat: 'd1', decision: 'reopen', text: '  satır 2 yanlış ' });
    check('a decision is accept or reopen only, with the comment written', deps.acts.length === 1 && deps.acts[0][0] === 'reopen' && deps.acts[0][1].comment === 'satır 2 yanlış', deps.acts);
    check('the bound item\'s criteria are on the review page', area.reviewOf('d1').item.criteria[0].done === true && area.reviewOf('d1').item.canDecide);
    fs.rmSync(dir, { recursive: true, force: true });
  }

  // ---- history: the period's spend, its bars from zero, its chats
  {
    const now = Date.now();
    const iso = (msAgo) => new Date(now - msAgo).toISOString();
    const turns = [
      { account: 'a1', chat: 'h1', nickname: 'Lucky Jack', cwd: path.join(HOME, 'shop'), model: 'Opus', ms: 60000, tokens: { total: 1000 }, cost: { amount: 1.5, currency: 'USD' }, at: iso(1000) },
      { account: 'a2', chat: 'h2', nickname: 'Captain Pete', cwd: path.join(HOME, 'shop'), model: 'GPT', ms: 30000, tokens: { total: 500 }, cost: { amount: 0.5, currency: 'USD' }, at: iso(20000) },
      { account: 'a1', chat: 'h3', nickname: 'Clever Clara', cwd: HOME, ms: 1000, tokens: { total: 10 }, at: iso(40 * 86400000) },
    ];
    const { area } = await started({ turns: () => turns, firstMessage: (acc, id) => (id === 'h1' ? 'İlk  mesaj\nburada' : '') });
    const h = area.historyOf();
    check('history: the period\'s spend in money when the turns have a cost', h.money && Math.abs(h.total - 2) < 1e-9, [h.money, h.total]);
    check('history: the chats, newest first, with their account', h.chats.map((c) => c.id).join() === 'h1,h2,h3' && h.chats[0].accountName === 'Claude Code · İş', h.chats.map((c) => c.id));
    check('history: the top account and its share', h.top.name === 'Claude Code · İş' && h.top.share === 75, h.top);
    check('history: the most agents at work at once', h.most === 2, h.most);
    const sums = h.bars.map((b) => Object.values(b.byAccount).reduce((x, y) => x + y, 0));
    check('history: seven daily bars, the last holding today\'s spend, the others zero', h.bars.length === 7 && Math.abs(sums[6] - 2) < 1e-9 && sums.slice(0, 6).every((v) => v === 0), sums);
    check('history: the chosen chat with its first message on one line', h.pick.id === 'h1' && h.pick.first === 'İlk mesaj burada', h.pick);
    check('history: an unknown tool still has a name', area.deps.accountName(ACCOUNTS[2]) === 'nosuchtool · Ekip');
  }

  // ---- the new agent dialog: every field checked against what it offered
  {
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'ajanlar-place-'));
    const { area, deps, posted } = await started({ places: () => [{ path: dir, lastUsed: 1 }] });
    check('the dialog opens in the shell', area.openNew('hazır metin') === true && posted().some((m) => m.op === 'newAgent' && m.text === 'hazır metin'));
    const offered = area.newData;
    check('it offers the accounts and the place with no git', offered.accounts.length === 3 && offered.places[0].path === dir && offered.places[0].branch === null, offered.places);
    check('an account with an unknown tool is offered by its own name', offered.accounts[2].label === 'nosuchtool · Ekip');
    check('no account: refused', (await area.startNew({ account: 'zz', task: 'x' })).error);
    check('a bad branch name: refused', (await area.startNew({ account: 'a1', cwd: dir, branch: '../evil' })).error);
    check('a worktree in a folder with no git: refused', /git yok/.test((await area.startNew({ account: 'a1', cwd: dir, branch: 'feat/x' })).error || ''));
    check('an unknown computer: refused', (await area.startNew({ account: 'a1', where: 'mac-mini' })).error);
    const r = await area.startNew({ account: 'a1', cwd: '/etc', task: '  README\'ye kurulum ekle ', nickname: 'Sahte Ad', mode: 'plan', files: ['/etc/passwd'] });
    await sleep(10);
    check('a folder not offered becomes the home folder', r.ok && deps.made.cwd === HOME, deps.made && deps.made.cwd);
    check('a name not offered is replaced', deps.made.nickname === 'Yeni Ad');
    check('files not picked in the dialog are not attached', deps.made.sent.join() === 'README\'ye kurulum ekle', deps.made.sent);
    check('the mode is set through the agent\'s own option', deps.made.setTo.join() === 'mode,plan', deps.made.setTo);
    check('the chat opens through openPanel', deps.opened.length === 1);
    await area.startNew({ account: 'a1', cwd: dir, task: 'x', nickname: offered.nickname, mode: 'auto' });
    await sleep(10);
    check('the place offered is used and remembered, the offered name kept, auto mode approves', deps.made.cwd === dir && deps.remembered.includes(dir) && deps.made.nickname === offered.nickname && deps.made.auto === true);
    check('resuming a chat not in that folder is refused', (await area.startNew({ account: 'a1', cwd: dir, resume: 'other' })).error);
    fs.rmSync(dir, { recursive: true, force: true });
  }

  // ---- the new agent dialog: a signed-out account starts nothing, its sign-in is offered
  {
    const signedIn = [];
    const usage = { a1: { signedIn: false, read: true }, a2: { signedIn: true, read: true }, a3: { signedIn: false, read: false } };
    const { area, deps } = await started({ usageOf: (a) => usage[a.id], signIn: (a) => signedIn.push(a.id) });
    area.openNew('');
    const r = await area.startNew({ account: 'a1', task: 'x' });
    check('a signed-out account: refused, no chat made', /oturumu kapalı/.test(r.error || '') && !deps.made, r);
    check('an account not read yet is not refused for it', (await area.startNew({ account: 'a3', task: 'x' })).ok);
    check('a signed-in account starts', (await area.startNew({ account: 'a2', task: 'x' })).ok);
    check('another computer asks there: not refused here', (await area.startNew({ account: 'a1', where: 'mac-mini' })).error === 'Bilgisayar bulunamadı.');
    area.onMessage({ op: 'newSignIn', account: 'a1' });
    area.onMessage({ op: 'newSignIn', account: 'zz' });
    area.onMessage({ op: 'newSignIn', account: 5 });
    check('"Giriş yap" in the dialog runs the account\'s sign-in, for a known account only', signedIn.join() === 'a1', signedIn);
    const page = fs.readFileSync(path.join(ROOT, 'media', 'shell', 'areas', 'ajanlar.js'), 'utf8');
    check('page: a signed-out card says "Oturum kapalı"', /a\.expired \? 'Oturum kapalı · süresi doldu' : 'Oturum kapalı'/.test(page));
    check('page: with it picked the start button is "Giriş yap" and ⌘⏎ starts nothing', /out \? btn\('Giriş yap', 'primary', \(\) => post\(\{ op: 'newSignIn', account: account\.id \}\)\)/.test(page) && /nw\.where === 'here' && signedOut\(nw\.data\.accounts\.find[^\n]*return; \}/.test(page));
    const ext = fs.readFileSync(path.join(ROOT, 'extension.js'), 'utf8');
    check('a sign-in that finishes updates an open dialog\'s cards', (ext.match(/if \(ajanlar\) \{ ajanlar\.accountsChanged\(\); \}/g) || []).length >= 3 && /signIn: \(account\) => signIn\(account\)/.test(ext));
  }

  // ---- what the shell's own buttons in a chat may send
  {
    check('skin: undo and open at a line are passed', validSkinMsg({ type: 'revert', item: 't1', index: 0 }) && validSkinMsg({ type: 'openAt', path: 'src/a.js', line: 3 }) && validSkinMsg({ type: 'openAt', path: 'src/a.js', line: null }));
    check('skin: wrong fields are dropped', !validSkinMsg({ type: 'revert', item: 't1', index: -1 }) && !validSkinMsg({ type: 'revert', item: 5, index: 0 }) && !validSkinMsg({ type: 'openAt', path: 'x'.repeat(4097) }) && !validSkinMsg({ type: 'openAt', path: '/a', line: 1.5 }));
    check('skin: a chat message or unknown kind is no skin message', !validSkinMsg({ type: 'send', text: 'x' }) && !validSkinMsg({ type: 'constructor' }) && !validSkinMsg(null) && !validSkinMsg([]));
  }

  // ---- a model name is a tool's own, or not shown on its card
  {
    check('model: Sonnet is not Codex\'s, GPT is', !modelOfTool('codex', 'Sonnet 4.5') && modelOfTool('codex', 'gpt-5-codex') && modelOfTool('codex', 'GPT-5 Codex'));
    check('model: GPT is not Claude\'s, Opus is', !modelOfTool('claude', 'GPT-5') && modelOfTool('claude', 'Opus 4.5') && modelOfTool('claude', 'claude-sonnet-4-5'));
    check('model: Antigravity runs Gemini, Claude and GPT, not Grok', modelOfTool('antigravity', 'Gemini 3 Pro') && modelOfTool('antigravity', 'Claude Sonnet') && !modelOfTool('antigravity', 'grok-4'));
    check('model: a tool of any model takes any name, no name is none', modelOfTool('opencode', 'anything') && !modelOfTool('codex', '') && !modelOfTool('codex', null));
  }

  // ---- the emptiest account ("EN BOŞ")
  {
    const acc = (id, o) => ({ id, signedIn: true, h5: null, week: null, windows: [], ...o });
    const list = [acc('a', { h5: 50, week: 10 }), acc('b', { h5: 10, week: 20 }), acc('c', { h5: 0, full: true }), acc('d', { h5: 0, signedIn: false }), acc('e', {}), acc('f', { h5: 0, opens: 123 })];
    check('the account whose fullest window is lowest, of those signed in, not full, read', bestAccount(list) === 'b', bestAccount(list));
    check('windows of other tools count too', bestAccount([acc('x', { windows: [{ percent: 70 }] }), acc('y', { windows: [{ percent: 30 }, { percent: 5 }] })]) === 'y');
    check('none when only one could be picked', bestAccount([acc('a', { h5: 5 }), acc('c', { h5: 0, full: true }), acc('e', {})]) === null);
  }

  // ---- the dialog's account cards: the Accounts panel's usage, the tool's own model, the group
  {
    const accounts = [{ id: 'k1', tool: 'claude', label: 'İş', group: 'İş' }, { id: 'k2', tool: 'codex', label: 'İş', group: '  İş  ' }, { id: 'k3', tool: 'codex', label: 'Kişisel' }];
    const usage = {
      k1: { plan: 'Max', h5: null, week: null, windows: [], signedIn: false, read: false },
      k2: { plan: 'Plus', h5: 12, week: 30, windows: [], signedIn: true, read: true },
      k3: { plan: 'Plus', h5: 100, week: 40, windows: [], full: true, opens: 1735000000000, signedIn: true, read: true },
    };
    const { area, deps } = await started({
      loadAccounts: () => accounts, usageOf: (a) => usage[a.id], accountName: (a) => `${a.tool} · ${a.label}`,
      lastModel: (id) => ({ k1: 'Opus 4.5', k2: 'Sonnet 4.5', k3: '' }[id]), defaultModel: (a) => (a.tool === 'codex' ? 'gpt-5-codex' : 'Sonnet'),
    });
    const ss = fakeSession('m1', { account: accounts[0], model: 'GPT-5', options: [
      { id: 'model', category: 'model', current: 'opus', choices: [{ value: 'opus', name: 'Opus 4.5' }, { value: 'gpt', name: 'GPT-5' }, { value: 'sonnet', name: 'Sonnet 4.5' }] },
      { id: 'effort', category: 'thought_level', current: 'medium', choices: [{ value: 'low', name: 'Low' }, { value: 'medium', name: 'Medium' }, { value: 'high', name: 'High' }] },
    ] });
    hold(area, deps, ss);
    const d = area.newAgentData();
    const [k1, k2, k3] = d.accounts;
    check('cards: usage as the Accounts panel reads it', k2.h5 === 12 && k2.week === 30 && k2.plan === 'Plus' && k3.full === true && k3.opens === 1735000000000 && k1.signedIn === false && k1.read === false, d.accounts);
    check('cards: one account free of three: no "EN BOŞ", nothing to pick from', d.best === null, d.best);
    check('cards: a model of another family is passed over for the next one said', k1.model === 'Opus 4.5', k1.model);
    check('cards: no model of its own: the tool\'s default', k2.model === 'gpt-5-codex' && k3.model === 'gpt-5-codex' && k2.modelKnown, [k2.model, k3.model]);
    check('cards: the model choices seen are the tool\'s own only', k1.models.map((c) => c.value).join() === 'opus,sonnet', k1.models);
    check('cards: the levels and the level now', k1.levels.length === 3 && k1.level === 'medium');
    check('cards: the account\'s group, trimmed', k1.group === 'İş' && k2.group === 'İş' && k3.group === '');
    const none = await started({ loadAccounts: () => accounts, usageOf: (a) => usage[a.id], lastModel: () => '' });
    check('cards: no model said and no default: none, not made up', none.area.newAgentData().accounts.every((a) => a.model === '' && !a.modelKnown));
    // Starting with a model and a level picked, the team off.
    deps.newSession = (account, nickname, cwd) => {
      const made = fakeSession('n2', { account, nickname, cwd, options: [
        { id: 'model', category: 'model', current: 'opus', choices: [{ value: 'opus', name: 'Opus 4.5' }, { value: 'sonnet', name: 'Sonnet 4.5' }] },
        { id: 'effort', category: 'thought_level', current: 'medium', choices: [{ value: 'low', name: 'Low' }, { value: 'high', name: 'High' }] },
      ] });
      deps.made = made;
      return made;
    };
    area.openNew('');
    const r = await area.startNew({ account: 'k1', task: 'x', model: 'sonnet', level: 'High', team: false });
    await sleep(10);
    check('start: the model and level picked are set by the agent\'s own choices', r.ok && JSON.stringify(deps.made.setTo) === '[["model","sonnet"],["effort","high"]]', deps.made.setTo);
    check('start: with the team off the agent gets no faustian server', deps.made.noTeam === true);
    current.settings['faustian.mcp.agents'] = true;
    const mcpWindow = require('../mcp-server/window');
    check('… and the MCP server is not given to it, while a chat with its team gets it', mcpWindow.server({ chatToken: 't', noTeam: true }) === null && mcpWindow.server({ chatToken: 't' }) !== null);
    await area.startNew({ account: 'k1', task: 'x', model: 'gpt', level: 'ultra' });
    await sleep(10);
    check('start: a model or level not offered on the card is not set, and the team stays on', deps.made.setTo.length === 0 && !deps.made.noTeam, deps.made.setTo);
  }

  // ---- the dialog's cards follow usage read again, only while it is open
  {
    let h5 = 50;
    const { area, posted } = await started({ usageOf: () => ({ plan: '', h5, week: null, signedIn: true, read: true }) });
    area.accountsChanged();
    check('usage read with no dialog open: nothing sent', !posted().some((m) => m.op === 'newAccounts'));
    area.openNew('');
    h5 = 80;
    area.accountsChanged();
    const sent = posted().filter((m) => m.op === 'newAccounts');
    check('usage read with the dialog open: the cards are sent again', sent.length === 1 && sent[0].accounts[0].h5 === 80, sent);
    area.onMessage({ op: 'newClosed' });
    area.accountsChanged();
    check('once it is closed, no more', posted().filter((m) => m.op === 'newAccounts').length === 1);
  }

  // ---- the chat's header and diffs: whom it can message, where its edits stand, undo, open at a line
  {
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'ajanlar-skin-'));
    const file = path.join(dir, 'lineTotal.js');
    fs.writeFileSync(file, 'a\nb\nreturn roundMoney(x);\nc\n');
    const fresh = path.join(dir, 'new.js');
    fs.writeFileSync(fresh, 'yeni\n');
    const items = [
      { kind: 'tool', id: 't1', toolKind: 'edit', diffs: [{ path: 'lineTotal.js', oldText: 'return Math.round(x);', newText: 'return roundMoney(x);' }] },
      { kind: 'tool', id: 't2', toolKind: 'edit', diffs: [{ path: fresh, oldText: null, newText: 'yeni\n' }] },
    ];
    let reach = [{ name: 'Fikracı Dursun', can: true }, { name: 'Sidikli Cumali', can: 'ask' }, { name: 'Varyemez Temel', can: false }];
    const shown = [];
    const { ed, area, deps } = await started({ reach: () => reach, showFile: (f, line) => shown.push([f, line]) });
    const ss = fakeSession('k', { cwd: dir, items });
    const { host } = hold(area, deps, ss);
    let d = area.detailOf('k');
    check('header: the agents it may message, those asked first marked, those it may not left out', d.reach.n === 2 && d.reach.names.map((x) => `${x.name}${x.ask ? '?' : ''}`).join() === 'Fikracı Dursun,Sidikli Cumali?', d.reach);
    reach = null;
    check('header: no faustian server: no count, not zero', area.detailOf('k').reach === null);
    check('diff: an edit\'s first line in the file now', d.lines['t1|0'] === 3 && d.lines['t2|0'] === 1, d.lines);
    // Undo.
    check('undo: a file this chat wrote new is left alone', /yeni yazıldı/.test((await area.revert(host, 't2', 0)).error || '') && fs.existsSync(fresh));
    check('undo: an unknown change is refused', /bulunamadı/.test((await area.revert(host, 'zz', 0)).error || ''));
    ed.nextWarning = undefined;
    check('undo: not confirmed, the file stays', (await area.revert(host, 't1', 0)).cancelled && /roundMoney/.test(fs.readFileSync(file, 'utf8')) && ed.warned.length === 1);
    ed.nextWarning = 'Geri al';
    check('undo: confirmed, the old text is back', (await area.revert(host, 't1', 0)).ok && fs.readFileSync(file, 'utf8') === 'a\nb\nreturn Math.round(x);\nc\n');
    check('undo: the file no longer holds the edit: refused', /değişti/.test((await area.revert(host, 't1', 0)).error || ''));
    d = area.detailOf('k');
    check('diff: an edit no longer in the file has no line', !('t1|0' in d.lines), d.lines);
    // Through the page.
    const got = [];
    host.webview.onDidReceiveMessage((m) => got.push(m));
    area.onMessage({ op: 'chatMsg', id: 'k', msg: { type: 'openAt', path: 'lineTotal.js', line: 3 } });
    await sleep(300);
    check('open at a line: a file of this chat opens in Kod at that line', shown.length === 1 && shown[0][0] === file && shown[0][1] === 3, shown);
    area.onMessage({ op: 'chatMsg', id: 'k', msg: { type: 'openAt', path: '/etc/hosts', line: 1 } });
    area.onMessage({ op: 'chatMsg', id: 'k', msg: { type: 'revert', item: 't1', index: 'x' } });
    await sleep(300);
    check('open at a line: a file the chat did not touch is not opened; a bad undo goes nowhere', shown.length === 1 && got.length === 0, [shown, got]);
    fs.rmSync(dir, { recursive: true, force: true });
  }

  // ---- "İş olarak kaydet": the job starts from what the dialog or the history had, not from nothing
  {
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'ajanlar-job-'));
    const turns = [{ account: 'a2', chat: 'h9', nickname: 'Lucky Jack', cwd: dir, ms: 1000, tokens: { total: 10 }, at: new Date().toISOString() }];
    const { ed, area } = await started({ places: () => [{ path: dir, lastUsed: 1 }], turns: () => turns, firstMessage: (acc, id) => (id === 'h9' ? 'Raporu yaz' : '') });
    const ran = [];
    ed.vscode.commands.executeCommand = async (id, ...args) => { ran.push([id, ...args]); };
    area.openNew('');
    area.onMessage({ op: 'saveJob', task: '  Her sabah testleri çalıştır ', account: 'a1', cwd: dir });
    const fromDialog = ran.find((x) => x[0] === 'faustian.jobs.new');
    check('save as job from the dialog: its task, account and folder go to the job', fromDialog && fromDialog[1] && fromDialog[1].prompt === 'Her sabah testleri çalıştır' && fromDialog[1].accountId === 'a1' && fromDialog[1].cwd === dir, fromDialog);
    ran.length = 0;
    area.onMessage({ op: 'saveJob', task: 'x', account: 'a1', cwd: '/etc' });
    check('save as job: a folder the dialog did not offer is not passed', ran[0] && ran[0][1].cwd === '', ran[0]);
    ran.length = 0;
    area.onMessage({ op: 'saveJob', task: 'x', account: 'a1', cwd: null });
    check('save as job: the home folder picked in the dialog is the home folder', ran[0] && ran[0][1].cwd === HOME, ran[0]);
    ran.length = 0;
    area.historyOf();
    area.onMessage({ op: 'saveJob', id: 'h9' });
    check('save as job from the history: the past chat\'s account, folder and first message', ran[0] && ran[0][1].accountId === 'a2' && ran[0][1].cwd === dir && ran[0][1].prompt === 'Raporu yaz', ran[0]);
    ran.length = 0;
    area.onMessage({ op: 'saveJob' });
    check('save as job with nothing: the job is made from nothing, as from the Jobs view', ran[0] && ran[0][0] === 'faustian.jobs.new' && ran[0][1] === undefined, ran[0]);
    const { jobDraft } = require('../jobs/window');
    check('the jobs command takes only a draft of strings', jobDraft({ accountId: 'a1', prompt: 'p', cwd: 5 }).cwd === '' && jobDraft(null) === null && jobDraft([]) === null && jobDraft({ a: 1 }) === null);
    fs.rmSync(dir, { recursive: true, force: true });
  }

  // ---- the page: keys and the inbox
  {
    const page = fs.readFileSync(path.join(ROOT, 'media', 'shell', 'areas', 'ajanlar.js'), 'utf8');
    // A chat's frame is a page of its own: the editor never sees its keys, so the frame passes the shell's on.
    check('⌘J, ⌘K and ⌘⌥J pressed in a chat reach the shell', /window\.addEventListener\('keydown'[^\n]*faustianChat: true, key:/.test(page) && /typeof d\.key === 'string'\) \{ shortcut\(d\.key\)/.test(page) && /key === 'j'\) \{ post\(\{ op: 'newAgent' \}\)/.test(page) && /key === 'k'\) \{ FS\.commandBar\(\)/.test(page));
    check('Esc leaves the review and the history, not from a box being written in', /e\.key === 'Escape' && \(data\.route === 'review' \|\| data\.route === 'history'\) && !e\.defaultPrevented && !\/\^\(INPUT\|TEXTAREA\|SELECT\)\$\/\.test/.test(page));
    check('a comment box\'s Esc closes the box only', /ev\.key === 'Escape'\) \{ ev\.preventDefault\(\); commentAt = null/.test(page));
    check('the inbox does not call a chat of an earlier day today\'s', /\['Daha önce', '', chats\.filter\([^\n]*!today\(c\)\)\]/.test(page));
    check('save as job sends the dialog\'s task, account and folder', /op: 'saveJob', task: nw\.task, account: nw\.account, cwd: nw\.cwd/.test(page) && /op: 'saveJob', id: c\.id/.test(page));
    const skin = fs.readFileSync(path.join(ROOT, 'media', 'shell', 'chat-skin.js'), 'utf8');
    check('Esc with a chat menu open closes the menu, never rejects the question', /e\.key === 'Escape' && menu && !menu\.hidden\) \{[^}]*menu\.hidden = true; return; \}/.test(skin) && skin.indexOf('menu.hidden = true; return;') < skin.indexOf("e.key === 'Escape' ? 'reject_once'"));
    check('Enter on a button of the chat is the button\'s, not "allow once"', /at\.id !== 'input'\) \{ return; \}/.test(skin));
  }

  // ---- X on a chat whose agent is at work: asked first ("Durdur ve kapat" / "Vazgeç"); an idle one closes at once
  {
    const { area, deps, posted } = await started();
    const busy = hold(area, deps, fakeSession('w1', { nickname: 'Meşgul Mert', state: 'running' }));
    const asking = hold(area, deps, fakeSession('w2', { nickname: 'İzinci İpek', state: 'permission' }));
    const idle = hold(area, deps, fakeSession('w3', { nickname: 'Boşta Bora', state: 'idle' }));
    area.onMessage({ op: 'close', chat: 'w1' });
    check('X on a running chat does not close it', area.hosts.has('w1') && !busy.host.gone);
    check('… the page is told to ask, with the agent\'s name', posted().some((m) => m.op === 'askClose' && m.id === 'w1' && m.name === 'Meşgul Mert'), posted().filter((m) => m.op === 'askClose'));
    area.onMessage({ op: 'close', chat: 'w2' });
    check('a chat waiting on a permission mid-turn is asked about too', area.hosts.has('w2') && posted().some((m) => m.op === 'askClose' && m.id === 'w2'));
    area.onMessage({ op: 'close', chat: 'w1', stop: 'yes' });
    check('only stop: true counts as the user\'s "Durdur ve kapat"', area.hosts.has('w1'));
    area.onMessage({ op: 'close', chat: 'w1', stop: true });
    check('"Durdur ve kapat" closes it (closing stops the agent)', !area.hosts.has('w1') && busy.host.gone && posted().some((m) => m.op === 'chatGone' && m.id === 'w1'));
    check('… and the log says it was stopped', deps.logged.some(([w, d]) => w === 'shell chat stopped and closed' && d.state === 'running'));
    const askedBefore = posted().filter((m) => m.op === 'askClose').length;
    area.onMessage({ op: 'close', chat: 'w3' });
    check('an idle chat closes without asking', !area.hosts.has('w3') && idle.host.gone && posted().filter((m) => m.op === 'askClose').length === askedBefore);
    asking.host.dispose();
    const page = fs.readFileSync(path.join(ROOT, 'media', 'shell', 'areas', 'ajanlar.js'), 'utf8');
    check('the inbox X goes through closeChat, never straight to close', /close\.addEventListener\('click', \(e\) => \{ e\.stopPropagation\(\); closeChat\(c\); \}\)/.test(page) && !/close\.addEventListener[^\n]*post\(\{ op: 'close'/.test(page));
    check('the page asks again when the extension says the chat is at work', /m\.op === 'askClose'[^\n]*closeChat\(/.test(page));
  }

  // ---- the chat's subagents pill (media/chat.js, the same in a shell chat and a classic tab)
  {
    // Read as lines end on any system (a Windows checkout has CRLF).
    const chat = fs.readFileSync(path.join(ROOT, 'media', 'chat.js'), 'utf8').replace(/\r\n/g, '\n');
    const src = /\n {2}function subsPill\(subs\) \{[\s\S]*?\n {2}\}\n/.exec(chat);
    const STR = require('../i18n').tables().tr;
    const T = (key, ...args) => args.reduce((s, a, i) => s.split(`{${i}}`).join(String(a)), STR[key] ?? key);
    // eslint-disable-next-line no-new-func
    const pill = src ? new Function('T', 'esc', `${src[0]}; return subsPill;`)(T, (s) => String(s)) : () => '';
    const text = (h) => h.replace(/<[^>]+>/g, ' ').replace(/\s+/g, ' ').trim();
    check('the pill is found in the chat page', !!src);
    check('no subagents: no pill', pill([]) === '');
    const live = pill([{ state: 'running' }, { state: 'completed' }]);
    check('a subagent running: a live dot and how many run', /class="dot live"/.test(live) && /1 çalışıyor/.test(text(live)), live);
    const done = pill([{ state: 'completed' }]);
    check('every subagent finished: no dot, the pill says so', !/class="dot/.test(done) && text(done) === '1 alt ajan bitti', done);
    check('the composer draws the pill from it', /\$\{subsPill\(subagents\(\)\)\}/.test(chat));
  }

  // ---- the page's files: tokens only, columns that give way
  {
    const css = fs.readFileSync(path.join(ROOT, 'media', 'shell', 'areas', 'ajanlar.css'), 'utf8');
    const media = (w) => { const m = new RegExp(`@media \\(max-width: ${w}px\\) \\{([\\s\\S]*?)\\n\\}`).exec(css); return m ? m[1] : ''; };
    check('Ajanlar: under 1120 px the right column goes under the chat', /\.ajan \{[^}]*grid-template-columns/.test(media(1120)), media(1120));
    check('Ajanlar: under 900 px one column', /\.ajan, [^{]*\{ grid-template-columns: minmax\(0, 1fr\)/.test(media(900)), media(900));
    const page = fs.readFileSync(path.join(ROOT, 'media', 'shell', 'areas', 'ajanlar.js'), 'utf8');
    check('the page never sets innerHTML', !/\.innerHTML\s*=|insertAdjacentHTML|outerHTML\s*=/.test(page));
    const skin = fs.readFileSync(path.join(ROOT, 'media', 'shell', 'chat-skin.js'), 'utf8');
    check('the chat skin never sets innerHTML and takes skin orders only from the shell page', !/\.innerHTML\s*=|insertAdjacentHTML|outerHTML\s*=/.test(skin) && /source !== window\.parent/.test(skin), skin.match(/source[^;]*parent/));
    check('the chat frame is sandboxed without same origin', /setAttribute\('sandbox', 'allow-scripts'\)/.test(page) && !/'[^'\n]*allow-same-origin/.test(page));
  }

  console.log(`\nshell-ajanlar: ${passed} passed, ${failed} failed`);
  process.exit(failed ? 1 : 0);
}

main().catch((err) => { console.error(err); process.exit(1); });
