// The top bar's panels (shell/panels/*.js) over a stand-in for the editor's API: how the shell opens
// and closes them, which page messages reach them, and what each one draws and accepts.
// Run: node test/shell-panels.test.js
const fs = require('fs');
const path = require('path');
const Module = require('module');

let passed = 0;
let failed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : (extra === undefined ? '' : JSON.stringify(extra))); };
const ROOT = path.join(__dirname, '..');
const REPO = path.join(ROOT, '..');
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

// ------------------------------------------------------------ the editor's API, stood in for

class TabInputWebview { constructor(viewType) { this.viewType = viewType; } }
class TabInputText { constructor(uri) { this.uri = uri; } }

function fakeEditor() {
  const ed = { ran: [], panels: [], tabListeners: [], settings: { 'faustian.shell.enabled': true }, updated: [], clipboard: '' };
  const group = { tabs: [], activeTab: null, isActive: true, viewColumn: 1 };
  ed.addTab = (label, viewType) => {
    const tab = { label, input: viewType ? new TabInputWebview(`mainThreadWebview-${viewType}`) : new TabInputText({ path: `/${label}` }), group, get isActive() { return group.activeTab === tab; } };
    group.tabs.push(tab);
    ed.activate(tab);
    return tab;
  };
  ed.activate = (tab) => { group.activeTab = tab; for (const fn of ed.tabListeners) { fn(); } };
  ed.vscode = {
    ViewColumn: { One: 1, Active: -1, Beside: -2 },
    ConfigurationTarget: { Global: 1 },
    TabInputWebview, TabInputText,
    Uri: { joinPath: (base, ...parts) => ({ fsPath: path.join(base.fsPath || '', ...parts), path: [base.path || '', ...parts].join('/') }), file: (p) => ({ fsPath: p, path: p }) },
    env: { language: 'tr', clipboard: { writeText: async (t) => { ed.clipboard = t; } } },
    commands: { registerCommand: () => ({ dispose() {} }), executeCommand: async (id, ...args) => { ed.ran.push(args.length ? `${id} ${args.join(' ')}` : id); } },
    workspace: {
      workspaceFolders: [],
      getConfiguration: (section) => ({
        get: (key) => ed.settings[`${section}.${key}`],
        update: async (key, value) => { ed.updated.push([`${section}.${key}`, value]); ed.settings[`${section}.${key}`] = value; },
      }),
    },
    window: {
      registerWebviewPanelSerializer: () => ({ dispose() {} }),
      showQuickPick: async () => undefined,
      showWarningMessage: async () => undefined,
      showInformationMessage: async () => undefined,
      setStatusBarMessage: () => ({ dispose() {} }),
      showTextDocument: async (uri) => { ed.ran.push(`show ${uri.path}`); },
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
          reveal: () => {},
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

let current = fakeEditor();
const resolve = Module._resolveFilename;
const FAKE = path.join(__dirname, '__vscode_shell_panels__.js');
Module._resolveFilename = function (request, ...rest) { return request === 'vscode' ? FAKE : resolve.call(this, request, ...rest); };
require.cache[FAKE] = { id: FAKE, filename: FAKE, loaded: true, exports: new Proxy({}, { get: (_, k) => current.vscode[k] }) };

const { Shell, PANELS, PART_PANEL } = require('../shell/window');
const frame = require('../../build/frame/faustian-frame.js');
const command = require('../shell/panels/command');
const accounts = require('../shell/panels/accounts');
const settings = require('../shell/panels/settings');
const computers = require('../shell/panels/computers');
const pair = require('../shell/panels/pair');
const common = require('../shell/panels/common');
const bell = require('../shell/panels/bell');

/** A memento like the editor's globalState. */
function memento() { const m = new Map(); return { get: (k, d) => (m.has(k) ? m.get(k) : d), update: async (k, v) => { m.set(k, v); } }; }

async function started() {
  current = fakeEditor();
  const context = { subscriptions: [], extensionUri: { fsPath: ROOT, path: ROOT }, extensionPath: ROOT, globalState: memento() };
  const shell = new Shell(context, { summary: () => ({ chats: [], badges: {} }), log: () => {}, newChat: () => {}, decide: () => {}, openChat: () => {}, strings: () => ({}) });
  shell.activate();
  await sleep(250);
  return { ed: current, shell, context, page: current.panels[0] };
}
const lastState = (page) => page.posted.filter((m) => m.type === 'state').pop();

/** A provider that keeps what reached it. */
function recorder() {
  const r = { got: [], opened: [], closed: 0 };
  r.provider = { data: (arg) => ({ hello: 'yes', arg }), onMessage: (m, arg) => r.got.push(m), opened: (arg) => r.opened.push(arg), closed: () => { r.closed++; }, badge: () => 1234 };
  return r;
}

/** Demo accounts like the ones the isolated app is shown with (no real names). */
const DEMO = [
  { id: 'codex-is', tool: 'codex', label: 'İş', color: '#2dd4bf', status: { auth: 'ok', windows: [{ name: 'win5h', percent: 10, resetsAt: Date.now() + 3600e3 }, { name: 'winWeek', percent: 22, resetsAt: Date.now() + 4 * 86400e3 }] } },
  { id: 'codex-kisisel', tool: 'codex', label: 'Kişisel', color: '#f472b6', status: { auth: 'ok', updatedAt: Date.now() - 60e3, windows: [{ name: 'winWeek', percent: 100, resetsAt: Date.now() + 1.8 * 86400e3 }] } },
  { id: 'mystery-ekip', tool: 'mystery', label: 'Ekip', color: 'red', status: {} },
];
const baseDeps = (extra = {}) => ({
  log: () => {}, accounts: () => DEMO, loadAccounts: () => DEMO, toolName: (t) => ({ codex: 'Codex' }[t] || t), sessions: () => [], ...extra,
});

async function main() {
  // ---- the frame's schema: the open panel and the bell's count
  {
    const st = { faustianShell: 'state', area: 'pano', drawn: ['pano'], badges: {}, accounts: [] };
    check('the frame takes a known panel', frame.valid({ ...st, panel: 'accounts' }));
    check('the frame drops an unknown panel', !frame.valid({ ...st, panel: 'evil' }));
    check('the frame takes the bell count 0..999', frame.valid({ ...st, bell: 3 }) && !frame.valid({ ...st, bell: 1000 }) && !frame.valid({ ...st, bell: -1 }) && !frame.valid({ ...st, bell: '2' }));
    check('hello carries no panel', !frame.valid({ faustianShell: 'hello', panel: 'bell' }));
    check('the frame knows the panels the parts open', ['bell', 'accounts', 'computers', 'phone', 'settings', 'command'].every((p) => frame.PANEL_IDS.includes(p)));
  }

  // ---- the shell: panels open over the area, the parts toggle them, the page reaches only the open one
  {
    const { shell, page } = await started();
    const r = recorder();
    shell.registerPanel('accounts', r.provider);
    shell.registerPanel('evil', recorder().provider);
    check('only known panels are registered', shell.panels.has('accounts') && !shell.panels.has('evil'));
    check('the parts map to panels', PART_PANEL.accounts === 'accounts' && PART_PANEL.phone === 'pair' && PART_PANEL.bell === 'bell' && PANELS.includes('command'));
    page.fromPage({ type: 'openPart', what: 'accounts' });
    await sleep(50);
    let s = lastState(page);
    check('a part opens its panel', shell.layer === 'accounts' && s.panel === 'accounts' && s.panelData && s.panelData.hello === 'yes', s && s.panel);
    check('the provider is told it opened', r.opened.length === 1);
    check('a badge is clamped', s.panelBadges.accounts === 999, s.panelBadges);
    page.fromPage({ type: 'panelMsg', panel: 'accounts', msg: { op: 'x' } });
    page.fromPage({ type: 'panelMsg', panel: 'bell', msg: { op: 'y' } });
    check('the open panel gets its messages, a closed one none', r.got.length === 1 && r.got[0].op === 'x', r.got);
    page.fromPage({ type: 'openPart', what: 'accounts' });
    await sleep(50);
    s = lastState(page);
    check('the same part again closes it', shell.layer === null && s.panel === null && r.closed === 1);
    page.fromPage({ type: 'openPanel', panel: 'accounts', arg: 'x'.repeat(500) });
    await sleep(50);
    check('an argument is cut', shell.layerArg && shell.layerArg.length === 200);
    const other = recorder();
    shell.registerPanel('settings', other.provider);
    page.fromPage({ type: 'openPanel', panel: 'settings' });
    await sleep(50);
    check('opening another panel closes the first', shell.layer === 'settings' && r.closed === 2);
    page.fromPage({ type: 'area', area: 'pano' });
    await sleep(50);
    check('picking an area closes the panel', shell.layer === null && other.closed === 1);
    page.fromPage({ type: 'openPanel', panel: 'nope' });
    check('an unknown panel is not opened', shell.layer === null);
    shell.openLayer('settings');
    await sleep(20);
    page.fromPage({ type: 'closePanel' });
    await sleep(20);
    check('the page closes the panel (Escape)', shell.layer === null);
  }

  // ---- ⌘K: the command bar toggles its panel when one is registered
  {
    const { shell } = await started();
    const r = recorder();
    shell.registerPanel('command', r.provider);
    await shell.commandBar();
    check('⌘K opens the palette', shell.layer === 'command');
    await shell.commandBar();
    check('⌘K again closes it', shell.layer === null);
  }

  // ---- ⌘⇧P and F1: outside Kod the bar opens on its commands; anywhere in Kod VS Code's palette stays
  {
    const pkg = JSON.parse(fs.readFileSync(path.join(ROOT, 'package.json'), 'utf8'));
    const binds = pkg.contributes.keybindings;
    const k = binds.find((b) => b.command === 'faustian.shell.commandBar' && b.key === 'ctrl+k');
    const p = binds.find((b) => b.command === 'faustian.shell.commandBar' && b.key === 'ctrl+shift+p' && b.mac === 'cmd+shift+p');
    const f1 = binds.find((b) => b.command === 'faustian.shell.commandBar' && b.key === 'f1');
    check('⌘⇧P (Ctrl+Shift+P) opens the bar on its commands', !!p && p.args === 'commands', p);
    check('F1 does the same', !!f1 && f1.args === 'commands' && !f1.mac, f1);
    // The when clause as the editor reads it, for the cases that matter.
    const when = (b, ctx) => !!b && new Function(...Object.keys(ctx).map((x) => x.replace(/\./g, '_')), `return ${b.when.replace(/faustian\.(\w+)/g, 'faustian_$1')};`)(...Object.values(ctx));
    const ctx = (area, editor, term) => ({ 'faustian.shellOn': true, 'faustian.area': area, editorTextFocus: editor, terminalFocus: term });
    for (const b of [p, f1]) {
      check(`${b && b.key}: on outside Kod`, b && when(b, ctx('pano', false, false)) && when(b, ctx('ajanlar', false, false)));
      // Anywhere in Kod (its editor, terminal, Explorer, SCM, Search, Settings, a webview) VS Code's own palette stays.
      check(`${b && b.key}: in Kod it falls through to VS Code's palette, whatever has focus`, !when(b, ctx('kod', true, false)) && !when(b, ctx('kod', false, true)) && !when(b, ctx('kod', false, false)));
      check(`${b && b.key}: off with the shell off`, !when(b, { ...ctx('pano', false, false), 'faustian.shellOn': false }));
    }
    const { shell } = await started();
    const r = recorder();
    shell.registerPanel('command', r.provider);
    await shell.commandBar('commands');
    check('the bar opens with the commands mode', shell.layer === 'command' && shell.layerArg === 'commands' && r.opened[0] === 'commands', r.opened);
    await shell.commandBar('commands');
    shell.onMessage({ type: 'commandBar', mode: 'commands' });
    await sleep(20);
    check('the page asks for it too (keys pressed in a chat\'s frame)', shell.layer === 'command' && shell.layerArg === 'commands');
    const page = fs.readFileSync(path.join(ROOT, 'media', 'shell', 'areas', 'ajanlar.js'), 'utf8');
    check('a chat\'s frame passes ⌘⇧P and F1 on as the palette key', /k === 'f1'/.test(page) && /e\.shiftKey && !e\.altKey && k === 'p'/.test(page) && /key === 'palette'\) \{ FS\.commandBar\('commands'\)/.test(page));
    const bar = fs.readFileSync(path.join(ROOT, 'media', 'shell', 'panels', 'command.js'), 'utf8');
    check('the bar starts with > in the commands mode', /d\.mode === 'commands'\) \{ ui\.input\.value = '>'/.test(bar));
  }

  // ---- the command bar's search
  {
    check('a Turkish word is folded', command.fold('İŞLER Çalıştır') === 'isler calistir');
    check('a sentence drops the short words and keeps stems', JSON.stringify(command.stems('topu de yuvarlamasını yap')) === JSON.stringify(['topu', 'yuvarlama', 'yap']), command.stems('topu de yuvarlamasını yap'));
    check('a single short word is kept', JSON.stringify(command.stems('de')) === JSON.stringify(['de']));
    check('a word start counts more', command.score(['pan'], 'Pano alanı') > command.score(['ano'], 'Pano alanı'));
    check('no match is 0', command.score(['zzz'], 'Pano') === 0);
    const list = command.commandList(ROOT, 'tr');
    check('the commands come from package.json, without the bar itself', list.length > 5 && list.every((x) => x.id.startsWith('faustian.') && x.title) && !list.some((x) => x.id === 'faustian.shell.commandBar'));

    const posted = [];
    let started2 = null;
    let closed = 0;
    let provider = null;
    const fake = {
      registerPanel: (n, p) => { provider = p; }, postPanel: (n, m) => { posted.push(m); return true; }, closeLayer: () => { closed++; }, refresh: () => {},
      quietly: (fn) => fn(), setArea: () => {},
    };
    const context = { globalState: memento(), extensionPath: ROOT };
    command.register(fake, baseDeps({
      context, frontFolder: () => '/tmp/demo-project', titleOf: (s) => s.title,
      sessions: () => [{ id: 's1', nickname: 'Ada', title: 'Topu yuvarla', cwd: '/tmp/demo-project', state: 'running', items: [], account: DEMO[0] }],
      startChat: (a, cwd, text) => { started2 = { a: a.id, cwd, text }; },
    }));
    provider.onMessage({ op: 'search', q: 'yuvarla', seq: 1 });
    const res = posted.pop();
    check('the search answers with its seq', res && res.op === 'results' && res.seq === 1);
    const agents = res.groups.find((g) => g.key === 'agents');
    check('an open agent is found by its chat title', agents && agents.items[0].title === 'Ada', res.groups.map((g) => g.key));
    check('the page gets refs, not ids', agents.items.every((x) => x.ref && x.id === undefined));
    check('a group count is the rows found', res.groups.every((g) => g.count >= g.items.length));
    provider.onMessage({ op: 'search', q: 3, seq: 2 });
    check('a search that is not text is dropped', posted.length === 0);
    provider.onMessage({ op: 'give', text: 'Bir şey yap', account: 'codex-kisisel' });
    check('a full account cannot be given a task', started2 === null && closed === 0);
    provider.onMessage({ op: 'give', text: 'Bir şey yap', account: 'mystery-ekip' });
    check('an account not signed in cannot be given a task', started2 === null);
    provider.onMessage({ op: 'give', text: 'Bir şey yap', account: 'codex-is' });
    check('a task goes to a new agent in the folder in front', started2 && started2.a === 'codex-is' && started2.cwd === '/tmp/demo-project' && started2.text === 'Bir şey yap' && closed === 1, started2);
    check('the account is remembered for the folder', context.globalState.get('faustian.shell.giveAccount', {})['/tmp/demo-project'] === 'codex-is');
    provider.onMessage({ op: 'open', ref: 'agents:99' });
    check('a ref that was not offered opens nothing', closed === 1);
  }

  // ---- accounts: every account, the tool name guarded, the weekly forecast
  {
    const rows = common.accountRows(baseDeps());
    check('every account is listed', rows.length === 3);
    check('an account is named "<tool> · <label>"', rows[0].name === 'Codex · İş');
    check('an unknown tool does not break the rows', rows[2].tool === '' && rows[2].name === 'mystery · Ekip' && rows[2].color === '' && rows[2].signedIn === false);
    check('no e-mail goes to the page', rows.every((r) => !('email' in r)));
    const now = Date.now();
    const half = { id: 'a', name: 'A', color: '', windows: [{ weekly: true, percent: 50, resetsAt: now + 3.5 * 86400e3 }] };
    const f = accounts.forecast(half, now);
    check('half a week at half use ends near full', f && f.endPercent === 100 && (f.fillsAt === null || Math.abs(f.fillsAt - (now + 3.5 * 86400e3)) < 60e3), f);
    const fast = accounts.forecast({ ...half, windows: [{ weekly: true, percent: 80, resetsAt: now + 3.5 * 86400e3 }] }, now);
    check('a fast week fills before it resets', fast.fillsAt && fast.fillsAt < now + 3.5 * 86400e3 && fast.endPercent === 100);
    const slow = accounts.forecast({ ...half, windows: [{ weekly: true, percent: 10, resetsAt: now + 3.5 * 86400e3 }] }, now);
    check('a slow week ends where it gets to', slow.fillsAt === null && slow.endPercent === 20, slow);
    check('no weekly window, no line', accounts.forecast({ ...half, windows: [] }, now) === null);
  }

  // ---- the bell: a work item's question and one to review, with the ISO times work items keep
  {
    let provider = null;
    const fake = { registerPanel: (n, p) => { provider = p; }, closeLayer: () => {}, refresh: () => {}, openLayer: () => {}, setArea: () => {} };
    const at = new Date(Date.now() - 60000).toISOString();
    const items = [
      { id: 'i1', title: 'Para birimi filtresi', status: 'toReview', updated: at },
      { id: 'i2', title: 'Eşle işleri', status: 'running', updated: at, runtime: { question: { text: 'Hangi tabloyu kullanayım?', at } } },
    ];
    bell.register(fake, baseDeps({ context: { globalState: memento() }, accounts: () => [], workProjects: () => [{ id: 'p1', title: 'shop', items }] }));
    const d = provider.data();
    const q = d.items.find((x) => x.kind === 'question');
    const r = d.items.find((x) => x.kind === 'review');
    check('a work item’s question waits in the bell', q && q.group === 'wait' && q.what === 'Hangi tabloyu kullanayım?' && q.title === 'Eşle işleri', q);
    check('ISO times become numbers', q && r && typeof r.time === 'number' && Math.abs(r.time - Date.parse(at)) < 5 && q.time === r.time, [q && q.time, r && r.time]);
  }

  // ---- the bell: a click on a row drawn from the list before this one still finds its action
  {
    let provider = null;
    let opened = 0;
    let refreshed = 0;
    const fake = { registerPanel: (n, p) => { provider = p; }, closeLayer: () => {}, refresh: () => { refreshed++; }, openLayer: () => { opened++; }, setArea: () => {} };
    const at = new Date(Date.now() - 60000).toISOString();
    const items = [{ id: 'i1', title: 'Para birimi filtresi', status: 'toReview', updated: at }];
    bell.register(fake, baseDeps({ context: { globalState: memento() }, accounts: () => [], workProjects: () => [{ id: 'p1', title: 'shop', items }] }));
    const first = provider.data().items.find((x) => x.kind === 'review');
    const second = provider.data().items.find((x) => x.kind === 'review');
    check('a row keeps its refs from one list to the next', first && second && first.acts[0].ref === second.acts[0].ref && first.menu === second.menu, [first && first.acts, second && second.acts]);
    const all = provider.data().items.flatMap((x) => [x.menu, ...x.acts.map((a) => a.ref)]);
    check('refs are unique in a list', new Set(all).size === all.length, all);
    check('an action’s ref names the action, not its place in the row', first && first.acts.every((x) => x.ref.endsWith(`:${x.label}`)), first && first.acts);
    refreshed = 0;
    provider.onMessage({ op: 'act', ref: 'a:gone:0' });
    check('an action that is gone answers with a fresh list', refreshed === 1, refreshed);
  }

  // ---- the bell: a chat an agent started (folded in Ajanlar) still asks there, saying who started it
  {
    let provider = null;
    const fake = { registerPanel: (n, p) => { provider = p; }, closeLayer: () => {}, refresh: () => {}, openLayer: () => {}, setArea: () => {} };
    const ask = { kind: 'permission', id: 'p1', title: 'npm test çalıştırmak istiyor', time: Date.now(), options: [{ kind: 'allow_once' }] };
    const kid = { id: 'k1', nickname: 'Deli Dursun', cwd: '/tmp/x', state: 'permission', items: [ask], account: DEMO[0], startedBy: { chat: 's0', name: 'Ada' } };
    const failedKid = { id: 'k2', nickname: 'Uzun Temel', cwd: '/tmp/x', state: 'failed', items: [], account: DEMO[0], startedBy: { chat: 's0', name: 'Ada' } };
    const starterOf = (s) => (s.startedBy ? { agent: true, parent: 's0', name: s.startedBy.name } : { agent: false, parent: '', name: '' });
    bell.register(fake, baseDeps({ context: { globalState: memento() }, accounts: () => [], starterOf, sessions: () => [{ id: 's0', nickname: 'Ada', cwd: '/tmp/x', state: 'idle', items: [], account: DEMO[0] }, kid, failedKid] }));
    const d = provider.data();
    const perm = d.items.find((x) => x.kind === 'perm');
    const err = d.items.find((x) => x.kind === 'error');
    check('a permission of an agent\'s chat is in the bell, with who started it', perm && perm.title === 'Deli Dursun' && /^↳ Ada başlattı · /.test(perm.meta), perm && perm.meta);
    check('an agent\'s chat that failed is in the bell too', err && err.title === 'Uzun Temel' && /↳ Ada başlattı/.test(err.meta), err);
  }

  // ---- the bell: work that did not finish is said as such, never as done (chatoutcome.js)
  {
    let provider = null;
    const fake = { registerPanel: (n, p) => { provider = p; }, closeLayer: () => {}, refresh: () => {}, openLayer: () => {}, setArea: () => {} };
    const at = new Date(); at.setHours(at.getHours() + 2, 0, 0, 0);
    const hm = `${String(at.getHours()).padStart(2, '0')}:00`;
    const cut = { id: 'c1', nickname: 'Ada', cwd: '/tmp/x', state: 'idle', items: [{ kind: 'user', text: 'x', time: Date.now() }], account: DEMO[0] };
    const lim = { id: 'c2', nickname: 'Hasan', cwd: '/tmp/x', state: 'idle', items: [{ kind: 'user', text: 'x', time: Date.now() }], account: DEMO[0] };
    const outcomes = { c1: { key: 'interrupted' }, c2: { key: 'limit', resetsAt: at.getTime() } };
    let continued = null;
    const today = new Date().toISOString();
    bell.register(fake, baseDeps({ context: { globalState: memento() }, accounts: () => [], sessions: () => [cut, lim], outcomeOf: (s) => outcomes[s.id], continueChat: (s) => { continued = s.id; }, pickHandOver: () => {},
      tokens: () => [{ at: today, chat: 'done-1', nickname: 'Bitiren', stop: 'end_turn' }, { at: today, chat: 'cut-1', nickname: 'Kesilen', stop: 'cancelled' }] }));
    const d = provider.data();
    const a = d.items.find((x) => x.id.startsWith('cut:'));
    const b = d.items.find((x) => x.id.startsWith('lim-chat:'));
    check('a chat cut off half way: "X yarım kaldı", with Devam et', a && a.what === 'Ada yarım kaldı' && a.tag === 'YARIM KALDI' && a.acts[0].label === 'Devam et', a);
    check('a chat on the limit: "X\'in limiti doldu, HH:00\'de açılır", with another account', b && b.what === `Hasan'ın limiti doldu, ${hm}'de açılır` && b.acts[0].label === 'Başka hesapla devam et', b && b.what);
    check('today\'s finished turns leave out the cancelled one', d.items.some((x) => x.kind === 'done' && x.title === 'Bitiren') && !d.items.some((x) => x.kind === 'done' && x.title === 'Kesilen'));
    provider.onMessage({ op: 'act', ref: a.acts[0].ref });
    await sleep(10);
    check('Devam et goes on in the chat', continued === 'c1');
  }

  // ---- the bell: actions by one-shot refs, read and mute
  {
    let provider = null;
    let decided = null;
    let refreshed = 0;
    const fake = { registerPanel: (n, p) => { provider = p; }, closeLayer: () => {}, refresh: () => { refreshed++; }, openLayer: () => {}, setArea: () => {} };
    const context = { globalState: memento() };
    const ask = { kind: 'permission', id: 'p1', title: 'npm test çalıştırmak istiyor', time: Date.now(), options: [{ kind: 'allow_once' }, { kind: 'reject_once' }] };
    bell.register(fake, baseDeps({ context, decide: (s, i, k) => { decided = [s, i, k]; }, sessions: () => [{ id: 's1', nickname: 'Ada', cwd: '/tmp/x', state: 'permission', items: [ask], account: DEMO[0] }] }));
    const d = provider.data();
    const perm = d.items.find((x) => x.kind === 'perm');
    check('a permission waiting is in the bell', perm && perm.tag === 'İZİN' && perm.group === 'wait');
    check('only the options the agent offers are buttons', perm.acts.map((a) => a.label).join(',') === 'İzin ver,Reddet,Sohbete git', perm.acts.map((a) => a.label));
    const limit = d.items.find((x) => x.kind === 'limit');
    check('a full account is in the bell', limit && limit.title === 'Codex · Kişisel doldu');
    check('the badge counts what waits', provider.badge() === 2, provider.badge());
    provider.onMessage({ op: 'act', ref: perm.acts[0].ref });
    await sleep(10);
    check('a button runs its action', decided && decided.join() === 's1,p1,allow_once', decided);
    decided = null;
    provider.onMessage({ op: 'act', ref: perm.acts[0].ref });
    await sleep(10);
    check('a ref works once', decided === null);
    provider.onMessage({ op: 'mute', for: 60 });
    await sleep(10);
    check('muted, the badge is 0', provider.badge() === 0);
    provider.onMessage({ op: 'mute', for: 9999 });
    provider.onMessage({ op: 'mute', for: 0 });
    await sleep(10);
    check('unmuted, the badge counts again', provider.badge() === 2);
    provider.onMessage({ op: 'read' });
    await sleep(10);
    check('read, the badge is 0', provider.badge() === 0 && refreshed > 0);
  }

  // ---- settings: only the drawn controls with their own values
  {
    check('a toggle takes only true or false', settings.allowed('updates', true) && !settings.allowed('updates', 'yes'));
    check('a select takes only its options', settings.allowed('zoom', 1) && !settings.allowed('zoom', 7) && settings.allowed('preview', 'media') && !settings.allowed('preview', 'everything'));
    check('an unknown setting is refused', !settings.allowed('faustian.anything', true) && !settings.allowed('__proto__', true) && !settings.allowed('toString', true));
    let provider = null;
    const fake = { registerPanel: (n, p) => { provider = p; }, refresh: () => {}, openLayer: () => {}, closeLayer: () => {} };
    settings.register(fake, baseDeps({ context: { globalState: memento() } }));
    current.updated.length = 0;
    await provider.onMessage({ op: 'set', name: 'updates', value: false });
    await sleep(10);
    const wrote = current.updated.slice();
    await provider.onMessage({ op: 'set', name: 'updates', value: 'no' });
    await provider.onMessage({ op: 'set', name: 'workbench.colorTheme', value: 'x' });
    await sleep(10);
    check('a drawn control is written, nothing else', wrote.length === 1 && current.updated.length === 1, current.updated);
  }

  // ---- computers: the path chip and the messages
  {
    check('a Tailscale address', computers.viaOf('wss://100.101.2.3:4545') === 'tailscale' && computers.viaOf('wss://mac.tail1234.ts.net') === 'tailscale');
    check('the same network', computers.viaOf('ws://192.168.1.20:4545') === 'lan' && computers.viaOf('ws://mac.local:4545') === 'lan' && computers.viaOf('ws://10.0.0.5:1') === 'lan');
    check('a tunnel', computers.viaOf('wss://x.trycloudflare.com') === 'tunnel');
    check('nothing to tell', computers.viaOf('') === '' && computers.viaOf('not a url') === '');
    let provider = null;
    const acted = [];
    const machine = { id: 'm1', name: 'demo-mini', online: true, address: 'ws://192.168.1.9:4545', chats: [{ key: 'k1', nickname: 'Ada' }], outbox: [{ id: 'o1', text: 'merhaba' }] };
    const ui = { state: () => ({ name: 'demo-air', access: { on: true }, list: [machine] }), onAction: async (a) => { acted.push(a); }, phonesNow: () => [{ id: 'ph1', name: 'Telefon', online: false }], machinesPart: () => null };
    const fake = { registerPanel: (n, p) => { provider = p; }, refresh: () => {}, openLayer: (n, a) => acted.push({ open: n, a }), closeLayer: () => {}, layer: 'computers' };
    computers.register(fake, baseDeps({ machinesui: ui, remote: { statusNow: () => ({ on: false, methods: [] }) } }));
    const d = provider.data();
    check('a computer row carries its path', d.machines[0].via === 'lan' && d.machines[0].host === '192.168.1.9:4545');
    check('the phones are listed', d.phones.length === 1 && d.phones[0].name === 'Telefon');
    provider.onMessage({ op: 'machine', type: 'unpair', id: 'm1' });
    provider.onMessage({ op: 'machine', type: 'format-disk', id: 'm1' });
    provider.onMessage({ op: 'machine', type: 'unpair', id: 'nope' });
    provider.onMessage({ op: 'open', key: 'k1' });
    provider.onMessage({ op: 'open', key: 'k-unknown' });
    provider.onMessage({ op: 'withdraw', oid: 'o1' });
    provider.onMessage({ op: 'pair', tab: 'phone' });
    provider.onMessage({ op: 'pair', tab: 'elsewhere' });
    await sleep(20);
    check('only known actions on known computers run', JSON.stringify(acted) === JSON.stringify([{ type: 'unpair', id: 'm1' }, { type: 'open', key: 'k1' }, { type: 'withdraw', oid: 'o1' }, { open: 'pair', a: 'phone' }]), acted);
  }

  // ---- pairing: the QR rows, the digits, the link shown without its secret
  {
    const rows = pair.qrRows('faustian-pair:192.168.1.2:4545#c=abc&h=def');
    check('a QR code is square rows of 0 and 1', rows.length >= 21 && rows.every((r) => r.length === rows.length && /^[01]+$/.test(r)));
    check('six digits are taken from the compare text', pair.digitsOf('482 913') === '482913' && pair.digitsOf('12') === '');
    check('the link is shown without the part after #', !pair.shortLink('faustian-pair:1.2.3.4:5#c=SECRET').includes('SECRET'));
    let provider = null;
    let refreshed = 0;
    const answers = [];
    let hook = null;
    const hooks = { pair: null, paired: null, pairDone: null };
    const part = { hooks, request: async (op, args) => (op === 'accept' ? { ok: true, data: { link: 'faustian-pair:192.168.1.2:4545#c=SECRET&h=x', expires: Date.now() + 300000, name: 'demo-air' } } : op === 'grants' ? { ok: true, args } : { ok: false, error: 'no' }) };
    const ui = { state: () => ({ name: 'demo-air', access: { on: true }, list: [] }), machinesPart: () => part, settings: () => ({ expiryHours: 12 }) };
    const remote = { onPairing: (fn) => { hook = fn; }, stopPairing: () => { hook = null; }, pair: async () => {}, statusNow: () => ({ on: true, methods: [] }) };
    const fake = { layer: 'pair', registerPanel: (n, p) => { provider = p; }, refresh: () => { refreshed++; }, openLayer: () => {}, closeLayer: () => {} };
    pair.register(fake, baseDeps({ machinesui: ui, remote }));
    provider.opened('computer');
    await sleep(20);
    let d = provider.data();
    check('the computer tab shows this computer’s link as a QR code', d.tab === 'computer' && d.link && d.link.qr.length > 20 && !d.link.text.includes('SECRET'));
    check('the page never gets the secret', !JSON.stringify(d).includes('SECRET'));
    check('the dialog listens for the other side', typeof hooks.pair === 'function' && typeof hook === 'function');
    hooks.pair({ name: 'demo-mini', compare: '482913', side: 'target' }, (ok) => answers.push(ok));
    d = provider.data();
    check('the six digits are shown with who asks', d.ask && d.ask.digits === '482913' && d.ask.name === 'demo-mini');
    provider.onMessage({ op: 'choice', choice: { level: 'start', accounts: ['codex-is', 'not-an-account'], agents: true, phones: 'x' } });
    await sleep(10);
    d = provider.data();
    check('the choice keeps only known accounts and values', d.choice.level === 'start' && JSON.stringify(d.choice.accounts) === '["codex-is"]' && d.choice.agents === true && d.choice.phones === 'ask', d.choice);
    provider.onMessage({ op: 'choice', choice: { level: 'root' } });
    await sleep(10);
    check('an unknown level is refused', provider.data().choice.level === 'start');
    provider.onMessage({ op: 'answer', ok: true });
    await sleep(10);
    check('the answer goes to the hub', answers.join() === 'true');
    provider.onMessage({ op: 'copy' });
    await sleep(10);
    check('Kopyala copies the whole link in the extension', current.clipboard.includes('SECRET'));
    provider.closed();
    check('closing stops listening', hook === null && hooks.pair === null);
    provider.opened('phone');
    await sleep(10);
    check('the phone tab listens to the hub', typeof hook === 'function');
    check('a phone link is shown', hook({ link: 'https://example.com/p#k=SECRET', expires: Date.now() + 120000 }) === true && provider.data().link.qr.length > 20);
    hook({ approve: { name: 'Telefon', compare: '111 222' }, answer: (ok) => answers.push(ok) });
    provider.closed();
    check('a question left open is answered no when the dialog closes', answers.join() === 'true,false', answers);
    check('refreshed while open', refreshed > 0);
  }

  // ---- the page files: no hand-written colours, no HTML from data, loaded only when registered
  {
    const dir = path.join(ROOT, 'media', 'shell', 'panels');
    const files = fs.readdirSync(dir).filter((f) => /\.(js|css)$/.test(f));
    const names = ['command', 'bell', 'accounts', 'computers', 'pair', 'settings'];
    check('every panel has its page code and style', names.every((n) => files.includes(`${n}.js`) && files.includes(`${n}.css`)), files);
    const html = files.filter((f) => f.endsWith('.js')).filter((f) => /innerHTML|outerHTML|insertAdjacentHTML|document\.write/.test(fs.readFileSync(path.join(dir, f), 'utf8')));
    check('no page code builds HTML from text', html.length === 0, html);
    const colours = files.flatMap((f) => [...fs.readFileSync(path.join(dir, f), 'utf8').matchAll(/#[0-9a-fA-F]{3,8}\b|rgba?\(/g)].map((m) => `${f}: ${m[0]}`));
    check('no colour is written by hand in the panels', colours.length === 0, colours);
    const { shell, page } = await started();
    check('the page loads no panel file when none is registered', !page.webview.html.includes('panels/bell.js'));
    shell.registerPanel('bell', recorder().provider);
    check('a registered panel’s files are loaded', shell.html(page.webview).includes('panels/bell.js') && shell.html(page.webview).includes('panels/bell.css'));
  }

  // ---- the panels' messages are validated by the frame's patch too (REPO sanity: the frame file exists)
  // ---- toasts over a drawn area go to the bell; in Kod they stay
  {
    const notices = require('../shell/notices');
    const toast = { faustianFrame: 'toast', text: 'Cards no longer use the tools’ shared sign-ins', source: 'Faustian', level: 'info', t: Date.now() };
    check('the frame passes on a toast as plain text with a level', frame.validToast(toast));
    check('the frame drops a toast with more keys', !frame.validToast({ ...toast, html: '<b>x</b>' }));
    check('the frame drops a long, empty or unknown toast', !frame.validToast({ ...toast, text: 'x'.repeat(301) }) && !frame.validToast({ ...toast, text: '  ' }) && !frame.validToast({ ...toast, level: 'fatal' }) && !frame.validToast({ ...toast, source: 'y'.repeat(81) }) && !frame.validToast({ ...toast, t: -1 }));
    check('a toast is read on one line and cut', frame.toastText('  a\n  b\tc ', 300) === 'a b c' && frame.toastText('x'.repeat(400), 300).length === 300);
    check('in a drawn area a message goes to the bell', notices.routeToBell({ open: true, area: 'pano', drawn: ['pano', 'ajanlar'] }) && notices.routeToBell({ open: true, area: 'ajanlar', drawn: ['pano', 'ajanlar'] }));
    check('in Kod it stays a toast', !notices.routeToBell({ open: true, area: 'kod', drawn: ['pano', 'ajanlar', 'kod'] }));
    check('in an area the editor shows, or without the shell, it stays a toast', !notices.routeToBell({ open: true, area: 'projeler', drawn: ['pano'] }) && !notices.routeToBell({ open: false, area: 'pano', drawn: ['pano'] }));
    check('the extension checks the toast again', notices.toastOf({ text: ' a  b ', source: 'Git', level: 'warning' }).text === 'a b' && notices.toastOf({ text: 'a', level: 'debug' }) === null && notices.toastOf({ text: 5, level: 'info' }) === null && notices.toastOf({ text: 'a'.repeat(301), level: 'info' }) === null);

    // Faustian's own messages: wrapped, answered from the bell.
    let route = true;
    const shown = [];
    const win = {
      showInformationMessage: async (...a) => { shown.push(a); return 'toast'; },
      showWarningMessage: async (...a) => { shown.push(a); return 'toast'; },
      showErrorMessage: async (...a) => { shown.push(a); return 'toast'; },
    };
    let changes = 0;
    const store = new notices.Notices(() => { changes++; });
    const unwrap = notices.wrapMessages(win, store, () => route);
    check('the window’s messages are wrapped', typeof unwrap === 'function');
    const later = { title: 'Giriş yap' };
    const asked = win.showWarningMessage('Oturum düştü', { detail: 'Codex · İş' }, later, 'Sonra');
    check('in a drawn area an own message is no toast', shown.length === 0 && store.list.length === 1 && store.list[0].own && store.list[0].level === 'warning' && store.list[0].detail === 'Codex · İş' && changes === 1);
    const modal = await win.showWarningMessage('Silinsin mi?', { modal: true }, 'Sil');
    check('a modal question is never moved', modal === 'toast' && shown.length === 1);
    route = false;
    const inKod = await win.showInformationMessage('Kod’da');
    check('in Kod an own message is a toast', inKod === 'toast' && shown.length === 2);
    route = true;

    let provider = null;
    const fake = { registerPanel: (n, p) => { provider = p; }, closeLayer: () => {}, refresh: () => {}, openLayer: () => {}, setArea: (a) => { fake.area = a; } };
    bell.register(fake, baseDeps({ context: { globalState: memento() }, accounts: () => [], notices: store }));
    store.add({ text: 'Extensions have been modified on disk', source: 'Kaynak: Düzenleyici', level: 'error' });
    store.add({ text: 'Extensions have been modified on disk', source: 'Kaynak: Düzenleyici', level: 'error' });
    let d = provider.data();
    const own = d.items.find((x) => x.kind === 'notice' && x.title === 'Faustian');
    const editor = d.items.filter((x) => x.kind === 'notice' && x.title !== 'Faustian');
    check('the bell lists the own message with its buttons and Kapat', own && own.acts.map((a) => a.label).join(',') === 'Giriş yap,Sonra,Kapat' && own.tag === 'UYARI' && own.group === 'wait', own && own.acts);
    check('the same editor toast is listed once, as a problem when it is an error', editor.length === 1 && editor[0].group === 'problem' && editor[0].tag === 'HATA');
    check('an editor toast offers the notification centre and Kod', editor[0].acts.map((a) => a.label).join(',') === 'Bildirim merkezini aç,Kod’a geç,Kapat');
    check('the badge counts what the bell lists', provider.badge() === d.items.filter((x) => x.group !== 'done').length && provider.badge() === 2, [provider.badge(), d.items.length]);
    provider.onMessage({ op: 'act', ref: own.acts[0].ref });
    check('a button in the bell answers the call with its item', (await asked) === later && !store.list.some((x) => x.own));
    d = provider.data();
    const ed = d.items.find((x) => x.kind === 'notice');
    provider.onMessage({ op: 'act', ref: ed.acts[1].ref });
    await sleep(10);
    check('Kod’a geç switches to Kod and takes the notice off', fake.area === 'kod' && store.list.length === 0 && provider.badge() === 0);
    const closed = win.showErrorMessage('Hata oldu', 'Tekrar dene');
    d = provider.data();
    provider.onMessage({ op: 'act', ref: d.items.find((x) => x.kind === 'notice').acts.find((a) => a.label === 'Kapat').ref });
    check('Kapat answers the call with nothing, as a closed toast', (await closed) === undefined && store.list.length === 0);
    for (let i = 0; i < 40; i++) { store.add({ text: `t${i}`, level: 'info' }); }
    check('the bell keeps the newest thirty', store.list.length === 30 && store.list[0].text === 't10');
    unwrap();
    check('unwrapped, the window’s own functions are back', (await win.showInformationMessage('x')) === 'toast');

    // The shell hands the page's toast to its handler; nothing else does.
    const { shell, page } = await started();
    const got = [];
    shell.onToast = (m) => got.push(m);
    page.fromPage({ type: 'toast', text: 'Merhaba', source: 'Git', level: 'info' });
    check('the page’s toast reaches the handler', got.length === 1 && got[0].text === 'Merhaba');
  }

  // ---- the moved-cards notice speaks Turkish, also without a language pack
  {
    const i18n = require('../i18n');
    i18n.setLanguage('tr');
    const tr = i18n.t('movedCards', 'Codex · İş');
    i18n.setLanguage('en');
    const en = i18n.t('movedCards', 'Codex · İş');
    check('the moved-cards notice has its Turkish text', tr !== en && /Kartlar artık/.test(tr) && tr.includes('Codex · İş'));
    check('Turkish asked for without a language pack is Turkish', i18n.pickLanguage('en', JSON.stringify({ userLocale: 'tr', osLocale: 'tr-tr', resolvedLanguage: 'en' })) === 'tr' && i18n.pickLanguage('en', JSON.stringify({ locale: 'tr' })) === 'tr');
    check('English asked for stays English', i18n.pickLanguage('en', JSON.stringify({ userLocale: 'en', osLocale: 'tr-tr' })) === 'en' && i18n.pickLanguage('en', 'not json') === 'en' && i18n.pickLanguage('tr-TR', '') === 'tr');
    const ext = fs.readFileSync(path.join(ROOT, 'extension.js'), 'utf8');
    check('the language is set before the notice is shown', ext.indexOf('i18n.setLanguage(i18n.pickLanguage(') > 0 && ext.indexOf('i18n.setLanguage(i18n.pickLanguage(') < ext.indexOf("t('movedCards'"));
  }

  // ---- account groups: the rules kept beside the accounts, the order, the proposal
  {
    const rules = require('../shell/groups');
    const store = memento();
    const r0 = rules.read(store);
    check('the group rules start with the switch on and no order', r0.switchOnFull === true && r0.oneGroup === false && Object.keys(r0.order).length === 0);
    const accs = [{ id: 'a', group: 'İş' }, { id: 'b', group: 'iş' }, { id: 'c', group: 'İş' }, { id: 'd', group: 'Kişisel' }, { id: 'e' }];
    const usage = [{ id: 'a', signedIn: true, full: true }, { id: 'b', signedIn: true, full: false }, { id: 'c', signedIn: true, full: false }, { id: 'd', signedIn: true, full: false }];
    check('without an order the next is the next one listed in the group', rules.next(accs[0], accs, usage, r0).id === 'b');
    const kept = { ...r0, order: { iş: ['a', 'c', 'b'] } };
    check('the kept order decides the next', rules.next(accs[0], accs, usage, kept).id === 'c');
    check('the next never leaves the group', rules.next(accs[3], accs, usage.map((u) => (u.id === 'd' ? { ...u, full: true } : u)), r0) === null);
    check('a full or signed-out account is skipped', rules.next(accs[0], accs, [{ id: 'a', full: true, signedIn: true }, { id: 'b', full: true, signedIn: true }, { id: 'c', signedIn: false }], r0) === null);
    check('with the switch off nothing is offered', rules.next(accs[0], accs, usage, { ...r0, switchOnFull: false }) === null);
    const p = rules.propose([{ id: 'x' }, { id: 'y' }, { id: 'z' }, { id: 'w', group: 'Ekip' }], (id) => ({ x: { email: 'someone@example.com' }, y: { email: 'person@gmail.com' }, z: {} }[id] || {}));
    check('a company domain is İş, a mail service Kişisel, no e-mail no proposal', p.groups.x === 'İş' && p.groups.y === 'Kişisel' && !('z' in p.groups) && !('w' in p.groups), p);
    check('the reason says counts, never an address or a domain', /şirket alan adında/.test(p.why) && /kişisel/.test(p.why) && !/example|gmail|@/.test(p.why), p.why);
  }

  // ---- Hesaplar by group: columns, a loose account, drag to a known group only, the order
  {
    let provider = null;
    const fake = { registerPanel: (n, pr) => { provider = pr; }, closeLayer: () => {}, refresh: () => {}, openLayer: () => {} };
    const stored = [
      { id: 'codex-is', tool: 'codex', label: 'İş', group: 'İş', status: DEMO[0].status, color: '#2dd4bf' },
      { id: 'codex-kisisel', tool: 'codex', label: 'Kişisel', group: 'Kişisel', status: DEMO[1].status, color: '#f472b6' },
      { id: 'codex-ekip', tool: 'codex', label: 'Ekip', group: 'iş', status: DEMO[0].status, color: '#a78bfa' },
      { id: 'grok-yeni', tool: 'grok', label: 'Yeni', status: {} },
    ];
    const moved = [];
    const context = { globalState: memento() };
    accounts.register(fake, baseDeps({ context, accounts: () => stored, loadAccounts: () => stored, tokens: () => [{ account: 'codex-is', model: 'GPT-5.5 Codex' }, { account: 'codex-is', model: 'Default (recommended)' }, { account: 'codex-ekip', model: 'GPT-5.5 Codex mini' }], accountAction: { group: (a, g) => moved.push([a.id, g]), palette: [] } }));
    const d = provider.data();
    check('the columns are the account groups, written as first written', d.groups.map((g) => g.name).join(',') === 'İş,Kişisel' && d.counts.groups === 2, d.groups.map((g) => g.name));
    check('a group holds its accounts whatever their case', d.groups[0].accounts.map((a) => a.id).join(',') === 'codex-is,codex-ekip');
    check('an account with no group is loose', d.loose.length === 1 && d.loose[0].id === 'grok-yeni');
    check('a group lists the models its accounts used, not "Default"', d.groups[0].models.join(',') === 'GPT-5.5 Codex,GPT-5.5 Codex mini', d.groups[0].models);
    check('a group with no turns has no models', d.groups[1].models.length === 0);
    provider.onMessage({ op: 'group', id: 'grok-yeni', group: 'kişisel' });
    provider.onMessage({ op: 'group', id: 'grok-yeni', group: 'Yepyeni' });
    provider.onMessage({ op: 'group', id: 'grok-yeni', group: '' });
    provider.onMessage({ op: 'group', id: 'nobody', group: 'İş' });
    check('an account goes only to a group in use (as written there) or to none', JSON.stringify(moved) === JSON.stringify([['grok-yeni', 'Kişisel'], ['grok-yeni', '']]), moved);
    provider.onMessage({ op: 'order', group: 'İş', ids: ['codex-ekip', 'codex-is'] });
    await sleep(5);
    check('the order of a group is kept by its key', JSON.stringify(require('../shell/groups').read(context.globalState).order['iş']) === '["codex-ekip","codex-is"]');
    provider.onMessage({ op: 'order', group: 'İş', ids: ['codex-ekip'] });
    provider.onMessage({ op: 'order', group: 'İş', ids: ['codex-ekip', 'codex-kisisel'] });
    await sleep(5);
    check('an order that is not the group’s accounts is refused', JSON.stringify(require('../shell/groups').read(context.globalState).order['iş']) === '["codex-ekip","codex-is"]');
    check('the order shows in the data', provider.data().groups[0].order.map((a) => a.id).join(',') === 'codex-ekip,codex-is');
    provider.onMessage({ op: 'switch', on: false });
    await sleep(5);
    check('the switch is kept', provider.data().switchOnFull === false);
  }

  // ---- the bell: the next account of the group, going on when it opens, quiet rules, the phone
  {
    let provider = null;
    let refreshed = 0;
    const fake = { registerPanel: (n, pr) => { provider = pr; }, closeLayer: () => {}, refresh: () => { refreshed++; }, openLayer: () => {}, setArea: () => {} };
    const context = { globalState: memento() };
    const stored = [
      { id: 'codex-is', tool: 'codex', label: 'İş', group: 'İş', status: { auth: 'ok', windows: [{ name: 'winWeek', percent: 100, resetsAt: Date.now() + 86400e3 }] } },
      { id: 'codex-ekip', tool: 'codex', label: 'Ekip', group: 'İş', status: { auth: 'ok', windows: [{ name: 'winWeek', percent: 20, resetsAt: Date.now() + 86400e3 }] } },
      { id: 'codex-kisisel', tool: 'codex', label: 'Kişisel', group: 'Kişisel', status: { auth: 'ok', windows: [{ name: 'winWeek', percent: 1, resetsAt: Date.now() + 86400e3 }] } },
    ];
    const sent = [];
    const handed = [];
    const session = { id: 's1', sessionId: 'chat-1', nickname: 'Ada', cwd: '/tmp/shop', state: 'idle', items: [], account: stored[0], send: (t) => sent.push(t) };
    bell.register(fake, baseDeps({ context, accounts: () => stored, loadAccounts: () => stored, sessions: () => [session], handOver: async (sid, aid) => { handed.push([sid, aid]); }, tokens: () => [{ at: new Date().toISOString(), chat: 'chat-2', nickname: 'Can', account: 'codex-ekip', cwd: '/tmp/makierp' }, { at: new Date().toISOString(), chat: 'chat-2', nickname: 'Can', account: 'codex-ekip', cwd: '/tmp/makierp' }] }));
    let d = provider.data();
    const lim = d.items.find((x) => x.kind === 'limit');
    check('a full account offers the next account of its group', lim && lim.acts[0].label === 'Codex · Ekip ile sürdür', lim && lim.acts.map((a) => a.label));
    check('and going on by itself when it opens', lim.acts.some((a) => a.label === 'Açılınca kendisi sürsün'));
    provider.onMessage({ op: 'act', ref: lim.acts[0].ref });
    await sleep(5);
    check('sürdür hands the waiting chat over to that account', JSON.stringify(handed) === '[["s1","codex-ekip"]]', handed);
    d = provider.data();
    provider.onMessage({ op: 'act', ref: d.items.find((x) => x.kind === 'limit').acts.find((a) => a.label === 'Açılınca kendisi sürsün').ref });
    await sleep(5);
    check('the row then says it will go on', provider.data().items.find((x) => x.kind === 'limit').acts.some((a) => a.label === 'Açılınca sürecek · vazgeç'));
    stored[0].status = { auth: 'ok', windows: [{ name: 'winWeek', percent: 3, resetsAt: Date.now() + 7 * 86400e3 }] };
    provider.data();
    check('when the account opens, the waiting chat is told to go on', sent.length === 1 && /devam et/i.test(sent[0]), sent);
    provider.data();
    check('only once', sent.length === 1);
    const done = provider.data().items.find((x) => x.kind === 'done');
    check('finished turns of a chat are one row with their count', done && done.count === 2 && done.project === 'makierp', done);
    check('the chat id stays in the extension', !('chat' in JSON.parse(JSON.stringify(done))));
    provider.onMessage({ op: 'quiet', ref: done.menu, what: 'project' });
    await sleep(5);
    d = provider.data();
    check('a project quieted for an hour hides its rows and says so', !d.items.some((x) => x.project === 'makierp') && d.hidden === 1 && d.rules.some((r) => /makierp/.test(r)), d.rules);
    provider.onMessage({ op: 'quiet', ref: 'nope', what: 'project' });
    provider.onMessage({ op: 'quiet', ref: d.items[0] ? d.items[0].menu : '', what: 'everything' });
    await sleep(5);
    check('an unknown menu or rule changes nothing', provider.data().rules.length === 1);
    provider.onMessage({ op: 'unquiet' });
    await sleep(5);
    check('Geri al shows them again', provider.data().items.some((x) => x.project === 'makierp') && provider.data().rules.length === 0);
    provider.onMessage({ op: 'quiet', ref: provider.data().items.find((x) => x.kind === 'done').menu, what: 'errors' });
    await sleep(5);
    check('only errors hides the rest', provider.data().items.every((x) => x.kind === 'error' || x.level === 'error'));
    provider.onMessage({ op: 'unquiet' });
    await sleep(5);
    const types = require('../shell/panels/notifytypes');
    check('the phone switch starts as the table has it', provider.data().phone === true);
    provider.onMessage({ op: 'phone', on: false });
    check('the phone switch sets permissions and errors together', provider.data().phone === false && types.read(context.globalState).perm.phone === false && types.read(context.globalState).error.phone === false);
    types.set(context.globalState, 'done', 'desktop', false);
    check('a kind turned off for the desktop leaves the bell', !provider.data().items.some((x) => x.kind === 'done'));
    check('the table refuses what it does not know', !types.set(context.globalState, 'evil', 'desktop', true) && !types.set(context.globalState, 'perm', 'email', true) && !types.set(context.globalState, 'perm', 'phone', 'yes'));
  }

  // ---- Ayarlar: no end to access, what ends with it, the channel, the version, the shortcuts
  {
    check('access can be kept on until turned off', settings.allowed('hours', 0) && settings.allowed('hours', 12) && !settings.allowed('hours', 2));
    check('what ends with the time has two values', settings.allowed('whenExpired', 'pairing') && settings.allowed('whenExpired', 'all') && !settings.allowed('whenExpired', 'none'));
    check('the channel is Kararlı or Beta', settings.allowed('channel', 'stable') && settings.allowed('channel', 'beta') && !settings.allowed('channel', 'build'));
    check('the shortcuts are named in sentence case', settings.SHORTCUTS.every(([t]) => !/ [A-ZÇĞİÖŞÜ]/.test(t.replace(/\(.*\)/, '').replace(/Faustian/, ''))) && settings.SHORTCUTS.some(([t]) => t === 'Yeni ajan'));
    let provider = null;
    const fake = { registerPanel: (n, pr) => { provider = pr; }, refresh: () => {}, openLayer: () => {} };
    const context = { globalState: memento(), extensionPath: ROOT };
    settings.register(fake, baseDeps({ context }));
    const d = provider.data();
    check('the version is Faustian’s own', d.version === require('../appversion').appVersion());
    check('a shortcut with no command has no key', d.keys.find((k) => k.title === 'Bekleyen izni ver').key === '' && d.keys.find((k) => k.title === 'Yeni ajan').key !== '');
    check('the notification table is drawn from the kept one', d.notify.length === 8 && d.notify[0].kind === 'perm' && d.notify[0].desktop === true);
    provider.onMessage({ op: 'notify', kind: 'review', way: 'sound', on: true });
    await sleep(5);
    check('a cell of the table is kept', require('../shell/panels/notifytypes').read(context.globalState).review.sound === true);
    check('opened at a section, the page is told so', provider.data('notify').at === 'notify' && provider.data('evil').at === null);
    current.settings['faustian.updateChannel'] = 'build';
    check('with no channel chosen the build’s channel shows', ['stable', 'beta'].includes(provider.data().controls.channel.value));
    current.settings['faustian.machines.expiryHours'] = 0;
    const mui = require('../machinesui');
    check('0 hours stays 0 for the computers part (not 12)', mui.settings && mui.settings().expiryHours === 0, mui.settings && mui.settings());
    delete current.settings['faustian.machines.expiryHours'];
    check('no setting is 12 hours', mui.settings && mui.settings().expiryHours === 12);
    const src = fs.readFileSync(path.join(ROOT, 'machinesui.js'), 'utf8');
    check('machinesui reads the hours with ?? (0 kept)', /expiryHours: c\.get\('expiryHours'\) \?\? 12/.test(src));
  }

  // ---- Bilgisayarlar: errors in Turkish; Eşleştir: the short code, three answers for phones
  {
    check('a timeout is "yanıt vermedi"', computers.errorText('timed out') === 'yanıt vermedi' && computers.errorText('no answer') === 'yanıt vermedi');
    check('known errors are said in Turkish', computers.errorText('connect ECONNREFUSED 10.0.0.2:47321') === 'bağlantıyı kabul etmedi' && computers.errorText('unknown-machine') === 'eşleşme orada kaldırılmış' && computers.errorText('wrong key') === 'kimliği doğrulanamadı');
    check('an unknown error is not shown in English', computers.errorText('Something odd happened') === 'bilinmeyen bir hata' && computers.errorText('') === '');
    const code = pair.shortLink('faustian-pair:1.2.3.4:5#c=SECRET');
    check('the link box shows a short readable code', /^[A-Z2-9]{4}-[A-Z2-9]{4}$/.test(code) && !code.includes('SECRET'), code);
    check('the same link gives the same code, another link another', code === pair.shortLink('faustian-pair:1.2.3.4:5#c=SECRET') && code !== pair.shortLink('faustian-pair:1.2.3.4:5#c=OTHER'));
    const grants = require('../link/machines');
    check('the grants keep "ask" for phones and the important-work question', grants.clean({ phones: 'ask', askImportant: true }).phones === 'ask' && grants.clean({ askImportant: true }).askImportant === true && grants.clean({ phones: 'maybe' }).phones === false);
  }

  // ---- the editor's English warnings in the bell
  {
    const notices = require('../shell/notices');
    const t = notices.toastOf({ text: 'It is not recommended to run Faustian as root user.', source: '', level: 'warning' });
    check('the root warning reaches the bell in Turkish', t && t.text === 'Faustian’ı root kullanıcısıyla çalıştırmak önerilmez.' && t.level === 'warning', t);
    check('an unknown text stays as written', notices.toastOf({ text: 'Git: fetch failed', source: 'Git', level: 'error' }).text === 'Git: fetch failed');
  }

  // ---- Hesaplar's cards, drawn by the page code in a small stand-in for the page's document
  {
    const vm = require('vm');
    const text = (n) => (n.nodeType === 3 ? n.data : n.childNodes.map(text).join(''));
    class Node {
      constructor(tag) { this.tagName = tag; this.childNodes = []; this.className = ''; this.attrs = {}; this.style = { setProperty() {} }; }
      get classList() { const n = this; return { add: (c) => { n.className = `${n.className} ${c}`.trim(); }, remove() {}, contains: (c) => n.className.split(/\s+/).includes(c) }; }
      set textContent(s) { this.childNodes = [{ nodeType: 3, data: String(s), childNodes: [] }]; }
      get textContent() { return text(this); }
      append(...kids) { for (const k of kids) { this.childNodes.push(typeof k === 'string' ? { nodeType: 3, data: k, childNodes: [] } : k); } }
      addEventListener() {}
      setAttribute(k, v) { this.attrs[k] = v; }
    }
    const all = (n, cls, out = []) => { if (n.className && n.className.split(/\s+/).includes(cls)) { out.push(n); } (n.childNodes || []).forEach((k) => all(k, cls, out)); return out; };
    let draw = null;
    const el = (tag, cls, t) => { const e = new Node(tag); if (cls) { e.className = cls; } if (t != null) { e.textContent = String(t); } return e; };
    const S = { el, svg: (tag) => new Node(tag), logo: () => new Node('img'), initials: (s) => String(s).slice(0, 2), hhmm: () => '10:00', postPanel() {}, redraw() {}, registerPanel: (name, p) => { draw = p.draw; } };
    const document = { createTextNode: (s) => ({ nodeType: 3, data: String(s), childNodes: [] }) };
    vm.runInNewContext(fs.readFileSync(path.join(ROOT, 'media', 'shell', 'panels', 'accounts.js'), 'utf8'), { window: { FaustianShell: S }, document });
    const card = (over) => ({ id: 'a', tool: 'opencode', toolName: 'OpenCode', label: 'Ev', plan: '', signedIn: true, full: false, isDefault: false, windows: [], agents: [], models: [], ...over });
    const page = (loose) => draw({ now: Date.now(), counts: { accounts: loose.length, groups: 0, running: 0, full: 0 }, groups: [], loose, switchOnFull: true, lines: [], add: [], palette: [], updated: 0 });
    const lines = (a) => all(page([a]), 'p').map(text);
    check('Hesaplar: a model and unread usage have " · " between them', lines(card({ models: ['Big Pickle'] }))[0] === 'Big Pickle · kullanımı okunamıyor', lines(card({ models: ['Big Pickle'] })));
    check('Hesaplar: a plan, its models and unread usage, each once separated', lines(card({ plan: 'Pro', models: ['Opus 4.5', 'Sonnet 4.5'] }))[0] === 'Pro · Opus 4.5, Sonnet 4.5 · kullanımı okunamıyor', lines(card({ plan: 'Pro', models: ['Opus 4.5', 'Sonnet 4.5'] })));
    check('Hesaplar: unread usage alone has no separator in front', lines(card({}))[0] === 'kullanımı okunamıyor', lines(card({})));
    check('Hesaplar: signed out, the plan then the sign-in hint', lines(card({ plan: 'Max', signedIn: false }))[0] === 'Max · Giriş yapınca kullanımı burada görünür', lines(card({ plan: 'Max', signedIn: false })));
    const unread = page([card({ models: ['Big Pickle'] })]);
    check('Hesaplar: unread usage shows "—" where the percentage goes', all(unread, 'r').map(text).join() === '—', all(unread, 'r').map(text));
    const read = page([card({ tool: 'codex', plan: 'Pro', windows: [{ name: '5 saat', percent: 42, resetsAt: 0 }, { name: 'Haftalık', percent: 100, resetsAt: 0 }] })]);
    check('Hesaplar: read windows show their percentages, no "—"', all(read, 'r').map(text).join() === '%42,%100', all(read, 'r').map(text));
  }

  check('the frame script is in the repo', fs.existsSync(path.join(REPO, 'build', 'frame', 'faustian-frame.js')));

  console.log(`\nshell panels: ${passed} passed, ${failed} failed`);
  process.exit(failed ? 1 : 0);
}

main().catch((err) => { console.error(err); process.exit(1); });
