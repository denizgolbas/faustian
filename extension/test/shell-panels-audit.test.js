// The top bar's panels after the beta.20 audit (shell/panels/*.js): what was dead, stale or hidden
// in the new window and is not any more. Over a stand-in for the editor's API, like shell-panels.test.js.
// Run: node test/shell-panels-audit.test.js
const fs = require('fs');
const os = require('os');
const path = require('path');
const vm = require('vm');
const Module = require('module');

let passed = 0;
let failed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : (extra === undefined ? '' : JSON.stringify(extra))); };
const ROOT = path.join(__dirname, '..');
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

// ------------------------------------------------------------ the editor's API, stood in for
const ed = { ran: [], settings: {}, answers: {}, shown: [] };
const vscodeFake = {
  ConfigurationTarget: { Global: 1 },
  env: { language: 'tr' },
  Uri: { file: (p) => ({ fsPath: p, path: p }) },
  commands: { registerCommand: () => ({ dispose() {} }), executeCommand: async (id, ...args) => { ed.ran.push(id); return ed.answers[id] ? ed.answers[id](...args) : undefined; } },
  workspace: {
    workspaceFolders: [],
    getConfiguration: (section) => ({
      get: (key) => ed.settings[`${section}.${key}`],
      update: async (key, value) => { ed.settings[`${section}.${key}`] = value; },
    }),
  },
  window: {
    showInformationMessage: async (text) => { ed.shown.push(text); },
    showWarningMessage: async (text) => { ed.shown.push(text); },
    showErrorMessage: async (text) => { ed.shown.push(text); },
    showTextDocument: async () => {},
  },
};
const FAKE = path.join(__dirname, '__vscode_shell_panels_audit__.js');
const resolve = Module._resolveFilename;
Module._resolveFilename = function (request, ...rest) { return request === 'vscode' ? FAKE : resolve.call(this, request, ...rest); };
require.cache[FAKE] = { id: FAKE, filename: FAKE, loaded: true, exports: vscodeFake };

require('../i18n').setLanguage('tr');
const accounts = require('../shell/panels/accounts');
const command = require('../shell/panels/command');
const settings = require('../shell/panels/settings');
const bell = require('../shell/panels/bell');
const usage = require('../usage');

/**
 * A command-line tool made of a Node script, installed the way npm installs one: an executable file
 * on macOS and Linux, a `.cmd` shim beside the script on Windows (what spawnSpec reads there).
 */
function fakeTool(dir, name, body) {
  const js = path.join(dir, `${name}.js`);
  fs.writeFileSync(js, `#!/usr/bin/env node\n${body}\n`, { mode: 0o755 });
  if (process.platform !== 'win32') { return js; }
  const cmd = path.join(dir, `${name}.cmd`);
  fs.writeFileSync(cmd, `@ECHO off\r\nnode "%~dp0\\${name}.js" %*\r\n`);
  return cmd;
}
/** A memento like the editor's globalState. */
function memento() { const m = new Map(); return { get: (k, d) => (m.has(k) ? m.get(k) : d), update: async (k, v) => { m.set(k, v); } }; }
/** A stand-in for the shell: what the panels asked of it, in order. */
function fakeShell() {
  const sh = { did: [], provider: null, areas: new Map() };
  Object.assign(sh, {
    registerPanel: (n, pr) => { sh.provider = pr; },
    refresh: () => sh.did.push('refresh'),
    closeLayer: () => sh.did.push('close'),
    openLayer: async (n) => { sh.did.push(`layer ${n}`); },
    setArea: async (a) => { sh.did.push(`area ${a}`); },
    postPanel: () => true,
    quietly: (fn) => fn(),
  });
  return sh;
}
const STORED = [
  { id: 'codex-is', tool: 'codex', label: 'İş', status: { auth: 'ok', windows: [{ name: 'winWeek', percent: 10, resetsAt: Date.now() + 86400e3 }] } },
  { id: 'grok-ev', tool: 'grok', label: 'Ev', status: {} },
];
const deps = (extra = {}) => ({ log: () => {}, accounts: () => STORED, loadAccounts: () => STORED, toolName: (t) => ({ codex: 'Codex', grok: 'Grok' }[t] || t), sessions: () => [], ...extra });

/** Runs a page file (media/shell/panels/<name>.js) in a small stand-in for the page's document. */
function pageOf(name) {
  const text = (n) => (n.nodeType === 3 ? n.data : n.childNodes.map(text).join(''));
  class Node {
    constructor(tag) { this.tagName = tag; this.childNodes = []; this.className = ''; this.attrs = {}; this.style = { setProperty() {} }; this.listeners = {}; this.dataset = {}; }
    get classList() { const n = this; return { add: (c) => { n.className = `${n.className} ${c}`.trim(); }, remove() {}, toggle() {}, contains: (c) => n.className.split(/\s+/).includes(c) }; }
    set textContent(s) { this.childNodes = [{ nodeType: 3, data: String(s), childNodes: [] }]; }
    get textContent() { return text(this); }
    append(...kids) { for (const k of kids) { this.childNodes.push(typeof k === 'string' ? { nodeType: 3, data: k, childNodes: [] } : k); } }
    addEventListener(type, fn) { this.listeners[type] = fn; }
    setAttribute(k, v) { this.attrs[k] = v; }
    get children() { return this.childNodes.filter((k) => k.tagName); }
    remove() { this.removed = true; }
    replaceWith() {}
    focus() {}
    querySelector() { return null; }
    querySelectorAll() { return []; }
  }
  const all = (n, test, out = []) => { if (n && n.tagName && test(n)) { out.push(n); } (n && n.childNodes || []).forEach((k) => all(k, test, out)); return out; };
  const posted = [];
  let provider = null;
  const el = (tag, cls, t) => { const e = new Node(tag); if (cls) { e.className = cls; } if (t != null) { e.textContent = String(t); } return e; };
  const S = { el, svg: (tag) => new Node(tag), logo: () => new Node('img'), av: () => new Node('div'), initials: (s) => String(s).slice(0, 2), hhmm: () => '10:00', since: () => '', postPanel: (n, m) => posted.push(m), redraw() {}, closePanel() {}, registerPanel: (n, p) => { provider = p; } };
  const document = { createTextNode: (s) => ({ nodeType: 3, data: String(s), childNodes: [] }), activeElement: null };
  vm.runInNewContext(fs.readFileSync(path.join(ROOT, 'media', 'shell', 'panels', `${name}.js`), 'utf8'), { window: { FaustianShell: S }, document, navigator: { platform: 'MacIntel' }, requestAnimationFrame: () => {}, setTimeout, clearTimeout });
  return { provider, posted, all, text, click: (n) => n.listeners.click && n.listeners.click({ stopPropagation() {}, preventDefault() {} }) };
}

async function main() {
  // ---- Hesaplar: renaming and removing are there, and the page is drawn again when they are done
  {
    const sh = fakeShell();
    const did = [];
    accounts.register(sh, deps({ context: { globalState: memento() }, accountAction: {
      rename: async (a) => { did.push(`rename ${a.id}`); }, remove: async (a) => { did.push(`remove ${a.id}`); }, add: async (t) => { did.push(`add ${t}`); }, signIn: async (a) => { did.push(`signIn ${a.id}`); }, palette: [],
    } }));
    sh.provider.onMessage({ op: 'remove', id: 'grok-ev' });
    sh.provider.onMessage({ op: 'remove', id: 'nobody' });
    await sleep(5);
    check('Hesaplar: Kaldır removes that account (the editor confirms), an unknown one is left', JSON.stringify(did) === '["remove grok-ev"]', did);
    check('Hesaplar: the list is drawn again once it is removed', sh.did.includes('refresh'), sh.did);
    sh.did.length = 0;
    sh.provider.onMessage({ op: 'add', tool: 'codex' });
    sh.provider.onMessage({ op: 'signIn', id: 'grok-ev' });
    sh.provider.onMessage({ op: 'rename', id: 'codex-is' });
    await sleep(5);
    check('Hesaplar: adding, signing in and renaming each draw the list again when done', did.slice(1).join() === 'add codex,signIn grok-ev,rename codex-is' && sh.did.filter((x) => x === 'refresh').length === 3, { did, shell: sh.did });
    const page = pageOf('accounts');
    const root = page.provider.draw({ now: Date.now(), counts: { accounts: 1, groups: 0, running: 0, full: 0 }, groups: [], loose: [{ id: 'grok-ev', tool: 'grok', toolName: 'Grok', label: 'Ev', plan: '', signedIn: false, full: false, isDefault: false, windows: [], agents: [], models: [] }], switchOnFull: true, lines: [], add: [], palette: [], updated: 0 });
    const buttons = page.all(root, (n) => n.tagName === 'button');
    const named = (t) => buttons.find((b) => page.text(b) === t);
    check('Hesaplar: every card has Adını değiştir and Kaldır', !!named('Adını değiştir') && !!named('Kaldır'), buttons.map(page.text));
    page.click(named('Adını değiştir'));
    page.click(named('Kaldır'));
    check('Hesaplar: they ask the extension for that account', JSON.stringify(page.posted) === '[{"op":"rename","id":"grok-ev"},{"op":"remove","id":"grok-ev"}]', page.posted);
    const ext = fs.readFileSync(path.join(ROOT, 'extension.js'), 'utf8');
    check('Hesaplar: the extension hands the panel its remove', /accountAction: \{[^}]*remove: removeAccount/.test(ext));
    // The model an account's new chats start on (accounts.json defaultModel): a button, shown with the model when set.
    page.posted.length = 0;
    page.click(buttons.find((b) => page.text(b) === 'Varsayılan model'));
    const set = page.provider.draw({ now: Date.now(), counts: { accounts: 1, groups: 0, running: 0, full: 0 }, groups: [], loose: [{ id: 'ds', tool: 'deepseek', toolName: 'DeepSeek', label: 'Ev', plan: '', signedIn: true, full: false, isDefault: false, windows: [], agents: [], models: [], defaultModel: 'opencode/deepseek-v4.1-flash-free' }], switchOnFull: true, lines: [], add: [], palette: [], updated: 0 });
    check('Hesaplar: Varsayılan model asks the extension; a set one is shown', JSON.stringify(page.posted) === '[{"op":"defaultModel","id":"grok-ev"}]' && page.all(set, (n) => n.className === 'a-dm').some((b) => page.text(b) === 'Yeni sohbetler: opencode/deepseek-v4.1-flash-free'), page.posted);
    // Every limit: its name, percentage and reset on a line of their own, above a full-width bar, never cut.
    const now = Date.now();
    const lim = page.provider.draw({ now, counts: { accounts: 2, groups: 0, running: 0, full: 0 }, groups: [], switchOnFull: true, lines: [], add: [], palette: [], updated: 0, loose: [
      { id: 'c', tool: 'claude', toolName: 'Claude Code', label: 'İş', plan: 'Max', signedIn: true, full: false, isDefault: false, agents: [], models: [], windows: [{ name: '5 saat', percent: 41, resetsAt: now + 3 * 3600000 }, { name: 'Haftalık', percent: 63, resetsAt: now + 2 * 86400000 }, { name: 'Haftalık · Fable', percent: 9, resetsAt: now + 3 * 86400000 }, { name: 'Weekly · gpt-5-codex-max with a long name', percent: 100, resetsAt: now + 5 * 3600000 }] },
      { id: 'g', tool: 'gemini', toolName: 'Gemini CLI', label: 'Ev', plan: '', signedIn: true, full: false, isDefault: false, agents: [], models: [], windows: [] },
    ] });
    const rows = page.all(lim, (n) => n.className === 'a-win');
    const shape = rows.map((r) => { const [head, bar] = r.children; const [l, v] = head ? head.children : []; return { head: head && head.className, bar: bar && bar.className, label: l && page.text(l), value: v && page.text(v) }; });
    check('Hesaplar: every limit row has its label line above its bar, nothing beside the bar', rows.length === 5 && shape.every((x) => x.head === 'a-wh' && /^bar/.test(x.bar || '')) && rows.every((r) => r.children.length === 2), shape);
    check('Hesaplar: the label line has the whole name, the percentage and the reset', shape[2].label === 'Haftalık · Fable' && /^%9 · yenilenme \S+ \d\d:\d\d$/.test(shape[2].value) && shape[3].label === 'Weekly · gpt-5-codex-max with a long name' && /^%100 · 5 sa 0 dk sonra yenilenir$/.test(shape[3].value) && shape[4].label === 'Kullanım' && shape[4].value === '—', shape);
    const css = fs.readFileSync(path.join(ROOT, 'media', 'shell', 'panels', 'accounts.css'), 'utf8');
    check('Hesaplar: a limit\'s line wraps instead of being cut', /\.a-win \.a-wh \{[^}]*flex-wrap: wrap/.test(css) && /\.a-win \.l \{[^}]*overflow-wrap: anywhere/.test(css) && !/\.a-win \.l \{[^}]*(ellipsis|nowrap)/.test(css) && /\.a-win \.bar \{[^}]*width: 100%/.test(css), css.match(/\.a-win[^\n]*/g));
    did.length = 0;
    const sh2 = fakeShell();
    accounts.register(sh2, deps({ context: { globalState: memento() }, accountAction: { defaultModel: async (a) => { did.push(`model ${a.id}`); }, palette: [] } }));
    sh2.provider.onMessage({ op: 'defaultModel', id: 'grok-ev' });
    await sleep(5);
    check('Hesaplar: the editor asks for the model, and the list is drawn again', did.join() === 'model grok-ev' && sh2.did.includes('refresh'), { did, shell: sh2.did });
    check('Hesaplar: the extension hands the panel its default model', /accountAction: \{[^}]*defaultModel: setAccountDefaultModel/.test(ext));
  }

  // ---- usage: a tool asked for its usage does not hold the extension host
  {
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'faustian-audit-'));
    const answer = { command: { data: { groups: [{ name: 'Gemini models', buckets: [{ window: 'week', remaining_fraction: 0.75, reset_time: new Date(Date.now() + 86400e3).toISOString() }] }] } } };
    const agy = fakeTool(dir, 'agy', `setTimeout(() => console.log(${JSON.stringify(JSON.stringify(answer))}), 300);`);
    let ticks = 0;
    const timer = setInterval(() => { ticks++; }, 20);
    const st = await usage.readStatus({ id: 'antigravity-default', tool: 'antigravity', isDefault: true }, { binary: agy });
    clearInterval(timer);
    check('usage: Antigravity’s answer is read', st.auth === 'ok' && st.windows.length === 1 && st.windows[0].percent === 25, st);
    check('usage: while the tool answers, the extension host goes on (no execFileSync)', ticks >= 5, ticks);
    const failing = fakeTool(dir, 'grok', `process.stderr.write('not authenticated\\n'); process.exit(1);`);
    fs.mkdirSync(path.join(dir, 'home'));
    fs.writeFileSync(path.join(dir, 'home', 'auth.json'), JSON.stringify({ x: { email: 'someone@example.com' } }));
    const g = await usage.readStatus({ id: 'grok-ev', tool: 'grok', isDefault: false, directory: path.join(dir, 'home') }, { binary: failing });
    check('usage: what a failing tool wrote is still read (Grok signed out)', g.note === 'signInMissing' && g.auth !== 'ok', g);
    fs.rmSync(dir, { recursive: true, force: true });
  }

  // ---- ⌘K: commands that only show an editor view open the shell's own place
  {
    const sh = fakeShell();
    let projectsAsked = null;
    sh.areas.set('projeler', { data: () => ({}), onMessage: (m) => { projectsAsked = m; } });
    const reg = command.register(sh, deps({ context: { globalState: memento(), extensionPath: ROOT }, workProjects: () => [{ id: 'p1', name: 'Dükkan', items: [] }] }));
    const open = async (q, title) => {
      const r = reg.search(q);
      const item = r.groups.flatMap((g) => g.items).find((x) => x.title === title);
      if (!item) { return false; }
      sh.did.length = 0; ed.ran.length = 0;
      sh.provider.onMessage({ op: 'open', ref: item.ref });
      await sleep(5);
      return true;
    };
    check('⌘K: Bilgisayarlar is a command there', await open('>bilgisayarlar', 'Bilgisayarlar'));
    check('⌘K: Bilgisayarlar opens the shell’s own Bilgisayarlar, not a hidden view', sh.did.includes('layer computers') && !ed.ran.includes('faustian.machines.show'), { shell: sh.did, ran: ed.ran });
    await open('>inceleme', 'İnceleme Sırası');
    check('⌘K: İnceleme Sırası opens Projeler', sh.did.includes('area projeler') && !ed.ran.includes('faustian.projects.reviewQueue'), sh.did);
    await open('>docker', 'Docker');
    check('⌘K: Docker runs its own command (the shell takes its view to Kod, see shell-reveals.test.js)', ed.ran[0] === 'faustian.docker', { shell: sh.did, ran: ed.ran });
    await open('>sohbet ara', 'Sohbet Ara');
    check('⌘K: a command that asks in its own box runs where the window is', !sh.did.includes('area kod') && ed.ran[0] === 'faustian.searchChats', { shell: sh.did, ran: ed.ran });
    check('⌘K: every listed place is a real command', Object.keys(command.SHELL_PLACE).every((id) => command.commandList(ROOT, 'tr').some((x) => x.id === id)));
    await open('dükkan', 'Dükkan');
    check('⌘K: a project row opens Projeler at that project', projectsAsked && projectsAsked.op === 'ui' && projectsAsked.project === 'p1' && sh.did.includes('area projeler'), { projectsAsked, shell: sh.did });
  }

  // ---- the bell: a question or a review opens Projeler at its item; the phone switch says it is not sent yet
  {
    const sh = fakeShell();
    let asked = null;
    sh.areas.set('projeler', { data: () => ({}), onMessage: (m) => { asked = m; } });
    bell.register(sh, deps({ context: { globalState: memento() }, workProjects: () => [{ id: 'p1', name: 'Dükkan', items: [{ id: 'i1', title: 'Sepet', status: 'toReview', updated: new Date().toISOString() }, { id: 'i2', title: 'Ödeme', runtime: { question: { text: 'Hangi banka?', at: new Date().toISOString() } } }] }] }));
    const d = sh.provider.data();
    const review = d.items.find((x) => x.kind === 'review');
    sh.provider.onMessage({ op: 'act', ref: review.acts[0].ref });
    await sleep(5);
    check('bell: a review row opens Projeler at that item', asked && asked.project === 'p1' && asked.item === 'i1' && sh.did.includes('area projeler'), { asked, shell: sh.did });
    const question = sh.provider.data().items.find((x) => x.kind === 'question');
    sh.provider.onMessage({ op: 'act', ref: question.acts[0].ref });
    await sleep(5);
    check('bell: a question row opens Projeler at the item that asks', asked.item === 'i2');
    const page = pageOf('bell');
    const root = page.provider.draw({ items: [], muted: 0, unread: 0, hidden: 0, rules: [], phone: true });
    check('bell: the phone switch says nothing is sent to the phone yet', /henüz gönderilmiyor/.test(page.text(root)));
  }

  // ---- Ayarlar: back to the classic window; "Şimdi bak" answers on the page
  {
    const sh = fakeShell();
    settings.register(sh, deps({ context: { globalState: memento(), extensionPath: ROOT } }));
    ed.settings['faustian.shell.enabled'] = true;
    check('Ayarlar: the new window is a toggle there', sh.provider.data().controls.shell.value === true && settings.allowed('shell', false) && !settings.allowed('shell', 'off'));
    ed.ran.length = 0;
    sh.provider.onMessage({ op: 'set', name: 'shell', value: false });
    await sleep(5);
    check('Ayarlar: turned off, it is kept and the window opens again as the classic one', ed.settings['faustian.shell.enabled'] === false && ed.ran.includes('workbench.action.reloadWindow'), ed.ran);
    ed.ran.length = 0;
    sh.provider.onMessage({ op: 'set', name: 'updates', value: false });
    await sleep(5);
    check('Ayarlar: another toggle does not reload the window', ed.settings['faustian.checkForUpdates'] === false && !ed.ran.includes('workbench.action.reloadWindow'));
    let how = null;
    ed.answers['faustian.checkForUpdates'] = (h) => { how = h; return { state: 'none', text: 'Faustian 0.1.0 en yeni sürüm.' }; };
    sh.provider.onMessage({ op: 'run', what: 'checkUpdates' });
    await sleep(5);
    const c = sh.provider.data().checked;
    check('Ayarlar: Şimdi bak shows its answer under the version', c && c.text === 'Faustian 0.1.0 en yeni sürüm.' && !c.busy, c);
    check('Ayarlar: and asks quietly, so the answer is not also a toast in the bell', how && how.quiet === true, how);
    const page = pageOf('settings');
    const data = sh.provider.data();
    const root = page.provider.draw({ ...data, checked: { at: Date.now(), text: 'Faustian 0.1.0 en yeni sürüm.' } });
    check('Ayarlar: the page draws the answer and the classic-window toggle', /en yeni sürüm/.test(page.text(root)) && /Yeni Faustian penceresi/.test(page.text(root)));
    const src = fs.readFileSync(path.join(ROOT, 'updates.js'), 'utf8');
    check('updates: the command takes { quiet } and returns what it found', /registerCommand\('faustian\.checkForUpdates', \(how\) => check\(true, !!\(how && how\.quiet\)\)\)/.test(src) && /return \{ state: 'newer'/.test(src));
  }

  console.log(`\nshell panels audit: ${passed} passed, ${failed} failed`);
  process.exit(failed ? 1 : 0);
}

main().catch((err) => { console.error(err); process.exit(1); });
