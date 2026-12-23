// The shell and the parts of the editor its drawn areas cover (shell/window.js watchReveals): a command
// that brings up a view, the bottom panel or the terminal, and a terminal's show(), take the window to
// Kod first, where they are seen, instead of opening hidden under Pano, Ajanlar, Projeler or İşler.
// Run: node test/shell-reveals.test.js
const fs = require('fs');
const path = require('path');
const Module = require('module');

let passed = 0;
let failed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : (extra === undefined ? '' : JSON.stringify(extra))); };
const ROOT = path.join(__dirname, '..');
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

// ------------------------------------------------------------ the editor's API, stood in for
class TabInputWebview { constructor(viewType) { this.viewType = viewType; } }
class TabInputText { constructor(uri) { this.uri = uri; } }

function fakeEditor() {
  const ed = { ran: [], panels: [], tabListeners: [], terminals: [], settings: { 'faustian.shell.enabled': true } };
  const group = { tabs: [], activeTab: null, isActive: true, viewColumn: 1 };
  ed.group = group;
  ed.addTab = (label, viewType) => {
    const tab = { label, input: viewType ? new TabInputWebview(`mainThreadWebview-${viewType}`) : new TabInputText({ path: `/${label}` }), group, get isActive() { return group.activeTab === tab; } };
    group.tabs.push(tab);
    group.activeTab = tab;
    for (const fn of ed.tabListeners) { fn(); }
    return tab;
  };
  ed.vscode = {
    ViewColumn: { One: 1, Active: -1, Beside: -2 },
    TabInputWebview, TabInputText,
    Uri: { joinPath: (base, ...parts) => ({ fsPath: path.join(base.fsPath || '', ...parts), path: [base.path || '', ...parts].join('/') }), file: (p) => ({ fsPath: p, path: p }) },
    env: { language: 'tr' },
    commands: { registerCommand: () => ({ dispose() {} }), executeCommand: async (id, ...args) => { ed.ran.push(args.length ? `${id} ${args.join(' ')}` : id); } },
    workspace: { workspaceFolders: [], getConfiguration: (section) => ({ get: (key) => ed.settings[`${section}.${key}`], update: async () => {} }) },
    window: {
      registerWebviewPanelSerializer: () => ({ dispose() {} }),
      showTextDocument: async (uri) => { ed.ran.push(`show ${uri.path}`); },
      createTerminal: (opts) => {
        const term = { name: opts && opts.name, show: (keep) => { ed.ran.push(`terminal show ${term.name}${keep ? ' keep' : ''}`); } };
        ed.terminals.push(term);
        return term;
      },
      tabGroups: {
        get all() { return [group]; },
        get activeTabGroup() { return group; },
        onDidChangeTabs: (fn) => { ed.tabListeners.push(fn); return { dispose() {} }; },
        close: async () => {},
      },
      createWebviewPanel: (viewType, title) => {
        const panel = {
          viewType, title, active: true, visible: true, viewColumn: 1, posted: [],
          webview: { html: '', options: {}, cspSource: 'fake:', asWebviewUri: (u) => u.path, postMessage: (m) => { panel.posted.push(m); return Promise.resolve(true); }, onDidReceiveMessage: () => ({ dispose() {} }) },
          reveal: () => {},
          onDidChangeViewState: () => ({ dispose() {} }),
          onDidDispose: () => ({ dispose() {} }),
          dispose: () => {},
        };
        ed.addTab(title, viewType).panel = panel;
        ed.panels.push(panel);
        return panel;
      },
    },
  };
  return ed;
}

let current = fakeEditor();
const resolve = Module._resolveFilename;
const FAKE = path.join(__dirname, '__vscode_shell_reveals__.js');
Module._resolveFilename = function (request, ...rest) { return request === 'vscode' ? FAKE : resolve.call(this, request, ...rest); };
require.cache[FAKE] = { id: FAKE, filename: FAKE, loaded: true, exports: new Proxy({}, { get: (_, k) => current.vscode[k] }) };

const { Shell, reveals } = require('../shell/window');
const command = require('../shell/panels/command');

function memento() { const m = new Map(); return { get: (k, d) => (m.has(k) ? m.get(k) : d), update: async (k, v) => { m.set(k, v); } }; }

async function started() {
  current = fakeEditor();
  const context = { subscriptions: [], extensionUri: { fsPath: ROOT, path: ROOT }, extensionPath: ROOT, globalState: memento() };
  const logged = [];
  const shell = new Shell(context, { summary: () => ({ chats: [], badges: {} }), log: (m) => logged.push(m), newChat: () => {}, decide: () => {}, openChat: () => {}, strings: () => ({}) });
  shell.activate();
  await sleep(250);
  current.ran.length = 0;
  return { ed: current, shell, context, logged, vscode: current.vscode };
}
const at = (ran, what) => ran.findIndex((x) => x === what);

async function main() {
  // ---- which commands bring up a covered part
  {
    const yes = ['faustian.docker.focus', 'faustian.resources.focus', 'faustian.computers.focus', 'workbench.view.explorer', 'workbench.view.extension.faustian-kod', 'workbench.panel.output', 'workbench.action.focusPanel', 'workbench.action.togglePanel', 'workbench.action.terminal.focus', 'workbench.action.terminal.new', 'workbench.action.terminal.toggleTerminal', 'workbench.actions.view.problems', 'workbench.action.toggleSidebarVisibility'];
    const no = ['setContext', 'workbench.action.closePanel', 'workbench.action.closeSidebar', 'workbench.action.focusActiveEditorGroup', 'workbench.action.reloadWindow', 'faustian.docker', 'faustian.searchChats', 'vscode.open', 'notifications.toggleList', undefined, 42];
    check('a view’s focus, a view container, the panel and the terminal count as shown parts', yes.every(reveals), yes.filter((x) => !reveals(x)));
    check('closing parts, the editor’s own focus and plain commands do not', !no.some(reveals), no.filter(reveals));
  }

  // ---- a command that shows a view, run while Pano is in front, goes to Kod first
  {
    const { ed, shell, vscode } = await started();
    check('the shell starts on Pano, a drawn area', shell.area === 'pano' && shell.covering());
    await vscode.commands.executeCommand('faustian.docker.focus');
    check('a view’s focus run on Pano: the window goes to Kod', shell.area === 'kod', shell.area);
    check('…and only then is the view shown', at(ed.ran, 'setContext faustian.area kod') >= 0 && at(ed.ran, 'setContext faustian.area kod') < at(ed.ran, 'faustian.docker.focus'), ed.ran);
    check('…once', ed.ran.filter((x) => x === 'faustian.docker.focus').length === 1, ed.ran);
    await sleep(250);
    ed.ran.length = 0;
    await vscode.commands.executeCommand('faustian.resources.focus');
    check('in Kod a view is shown where the window is', shell.area === 'kod' && ed.ran.length === 1 && ed.ran[0] === 'faustian.resources.focus', ed.ran);
  }

  // ---- the panel and the terminal, from any drawn area
  for (const area of ['ajanlar', 'projeler', 'isler']) {
    const { ed, shell, vscode } = await started();
    shell.registerArea(area, { data: () => ({}) });
    await shell.setArea(area);
    await sleep(250);
    ed.ran.length = 0;
    await vscode.commands.executeCommand('workbench.action.terminal.focus');
    check(`the terminal asked for on ${area}: the window goes to Kod first`, shell.area === 'kod' && at(ed.ran, 'setContext faustian.area kod') < at(ed.ran, 'workbench.action.terminal.focus'), { area: shell.area, ran: ed.ran });
  }

  // ---- a terminal of Faustian (an agent's sign-in, Docker's shell) shown while a drawn area is in front
  {
    const { ed, shell, vscode, logged } = await started();
    const term = vscode.window.createTerminal({ name: 'giriş' });
    check('a terminal is still made as asked', ed.terminals.length === 1 && term.name === 'giriş');
    check('making a terminal does not move the window', shell.area === 'pano' && !ed.ran.length, ed.ran);
    term.show();
    await sleep(20);
    check('its show() on Pano: the window goes to Kod, then the terminal shows', shell.area === 'kod' && at(ed.ran, 'setContext faustian.area kod') >= 0 && at(ed.ran, 'setContext faustian.area kod') < at(ed.ran, 'terminal show giriş'), ed.ran);
    check('the log says why the window moved', logged.some((m) => /hidden part/.test(m)), logged);
    await sleep(250);
    ed.ran.length = 0;
    term.show(true);
    check('in Kod it shows at once, with what it was asked', ed.ran.length === 1 && ed.ran[0] === 'terminal show giriş keep', ed.ran);
  }

  // ---- the shell's own switching is left alone
  {
    const { ed, shell } = await started();
    shell.registerArea('ajanlar', { data: () => ({}) });
    await shell.setArea('kod');
    check('going to Kod runs its own parts once, without a second trip', shell.area === 'kod' && ed.ran.filter((x) => x === 'setContext faustian.area kod').length === 1, ed.ran);
    await sleep(250);
    ed.ran.length = 0;
    await shell.setArea('ajanlar');
    await sleep(250);
    check('going back to a drawn area stays there (closing parts is not showing them)', shell.area === 'ajanlar' && !ed.ran.includes('setContext faustian.area kod'), { area: shell.area, ran: ed.ran });
  }
  {
    const { ed, shell, vscode } = await started();
    shell.switching = true;
    await vscode.commands.executeCommand('faustian.chats.focus');
    check('while the shell is switching, a view it shows itself does not send it to Kod', shell.area === 'pano' && ed.ran.length === 1, { area: shell.area, ran: ed.ran });
    shell.switching = false;
    shell.panel = null;
    await vscode.commands.executeCommand('faustian.docker.focus');
    check('without the shell’s tab nothing is covered and nothing moves', shell.area === 'pano' && ed.ran.length === 2, { area: shell.area, ran: ed.ran });
  }

  // ---- the undo puts the editor’s API back
  {
    const { context, vscode } = await started();
    const wrapped = vscode.commands.executeCommand;
    for (const s of context.subscriptions) { try { s.dispose(); } catch { /* not ours */ } }
    check('when the extension stops, executeCommand and createTerminal are the editor’s own again', vscode.commands.executeCommand !== wrapped && !/covering/.test(String(vscode.commands.executeCommand)) && !/covering/.test(String(vscode.window.createTerminal)));
  }

  // ---- an API that cannot be wrapped: the shell starts all the same
  {
    current = fakeEditor();
    delete current.vscode.window.createTerminal;
    const context = { subscriptions: [], extensionUri: { fsPath: ROOT, path: ROOT }, extensionPath: ROOT, globalState: memento() };
    const logged = [];
    const shell = new Shell(context, { summary: () => ({ chats: [], badges: {} }), log: (m) => logged.push(m), newChat: () => {}, decide: () => {}, openChat: () => {}, strings: () => ({}) });
    shell.activate();
    await sleep(250);
    check('without createTerminal the shell still opens, and says it does not watch', !!shell.panel && logged.some((m) => /not watched/.test(m)), logged);
  }

  // ---- the per-command workarounds are gone: one place does it
  {
    const cmd = fs.readFileSync(path.join(ROOT, 'shell', 'panels', 'command.js'), 'utf8');
    const ext = fs.readFileSync(path.join(ROOT, 'extension.js'), 'utf8');
    check('⌘K has no list of commands to run in Kod any more', !/IN_KOD/.test(cmd) && command.IN_KOD === undefined);
    check('the sign-in terminals are shown plainly; the shell takes them to Kod', !/showTerminal/.test(ext) && (ext.match(/terminal\.show\(\);/g) || []).length >= 2);
  }

  console.log(`\n${passed} passed, ${failed} failed`);
  process.exit(failed ? 1 : 0);
}

main().catch((err) => { console.error(err); process.exit(1); });
