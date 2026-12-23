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
    check('the choice keeps only known accounts and values', d.choice.level === 'start' && JSON.stringify(d.choice.accounts) === '["codex-is"]' && d.choice.agents === true && d.choice.phones === true, d.choice);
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

  check('the frame script is in the repo', fs.existsSync(path.join(REPO, 'build', 'frame', 'faustian-frame.js')));

  console.log(`\nshell panels: ${passed} passed, ${failed} failed`);
  process.exit(failed ? 1 : 0);
}

main().catch((err) => { console.error(err); process.exit(1); });
