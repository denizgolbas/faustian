// Test helpers for the Faustian MCP server: a real hub in a scratch home, windows made of the real
// window code (remote/client.js and mcp-server/window.js) over a stand-in for the editor's API,
// stub agent chats, and an MCP client that runs mcp-server/server.js as a client would.
// Set process.env.HOME to a scratch folder before requiring this file.
const fs = require('fs');
const net = require('net');
const path = require('path');
const crypto = require('crypto');
const Module = require('module');
const { spawn } = require('child_process');

const HOME = process.env.HOME;
const SOCK = require('../platform').hubSocket(HOME);
const SERVER = path.join(__dirname, '..', 'mcp-server', 'server.js');
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

let passed = 0;
let failed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : (extra === undefined ? '' : typeof extra === 'string' ? extra : JSON.stringify(extra))); };
const counts = () => ({ passed, failed });

// ------------------------------------------------------------ the editor's API, stood in for

// Each window gets its own stand-in, so a question shown in one window is told apart from another.
const VSCODE = path.join(__dirname, '__vscode__.js');
const resolve = Module._resolveFilename;
Module._resolveFilename = function (request, ...rest) { return request === 'vscode' ? VSCODE : resolve.call(this, request, ...rest); };

/** An editor address, as much of vscode.Uri as the screens use. */
const fakeUri = (parts) => ({ scheme: parts.scheme || 'file', path: parts.path || '', query: parts.query || '', toString() { return `${this.scheme}:${this.path}`; } });

/**
 * A webview panel or view: what is posted to its page is kept in `posted`, and `fromPage(msg)`
 * plays a message from the page (test/machines-ui.test.js).
 */
function fakePanel(win, viewType, title) {
  const listeners = { message: [], dispose: [], state: [] };
  const panel = {
    viewType, title, visible: true, active: true, iconPath: null, disposed: false, posted: [],
    webview: {
      html: '', options: {}, cspSource: 'fake:',
      postMessage: (m) => { panel.posted.push(JSON.parse(JSON.stringify(m))); return Promise.resolve(true); },
      onDidReceiveMessage: (fn) => { listeners.message.push(fn); return { dispose() {} }; },
      asWebviewUri: (u) => u,
    },
    reveal() { panel.revealed = (panel.revealed || 0) + 1; },
    onDidDispose: (fn) => { listeners.dispose.push(fn); return { dispose() {} }; },
    onDidChangeViewState: (fn) => { listeners.state.push(fn); return { dispose() {} }; },
    dispose() { if (panel.disposed) { return; } panel.disposed = true; for (const fn of listeners.dispose) { fn(); } },
    fromPage: async (m) => { for (const fn of listeners.message) { await fn(m); } },
  };
  win.panels.push(panel);
  return panel;
}

function vscodeFor(win) {
  return {
    StatusBarAlignment: { Left: 1, Right: 2 },
    ViewColumn: { Active: -1, Beside: -2 },
    ProgressLocation: { Notification: 15, Window: 10 },
    QuickPickItemKind: { Separator: -1 },
    ThemeIcon: class { constructor(id, color) { this.id = id; this.color = color; } },
    ThemeColor: class { constructor(id) { this.id = id; } },
    TreeItem: class { constructor(label, collapsibleState) { this.label = label; this.collapsibleState = collapsibleState; } },
    TreeItemCollapsibleState: { None: 0, Collapsed: 1, Expanded: 2 },
    EventEmitter: class { constructor() { this.fns = []; this.event = (fn) => { this.fns.push(fn); return { dispose() {} }; }; } fire(x) { for (const fn of this.fns) { fn(x); } } },
    Uri: { from: fakeUri, file: (p) => fakeUri({ path: p }), parse: (s) => fakeUri({ scheme: s.split(':')[0], path: s.slice(s.indexOf(':') + 1) }), joinPath: (u, ...more) => fakeUri({ scheme: u.scheme, path: [u.path, ...more].join('/') }) },
    commands: {
      registerCommand: (id, fn) => { win.commands.set(id, fn); return { dispose() {} }; },
      executeCommand: (id, ...args) => { win.executed.push([id, ...args]); return win.commands.has(id) ? win.commands.get(id)(...args) : Promise.resolve(); },
    },
    env: {
      clipboard: { writeText: (text) => { win.clipboard = text; return Promise.resolve(); }, readText: () => Promise.resolve(win.clipboard || '') },
      openExternal: (uri) => { win.executed.push(['openExternal', String(uri)]); return Promise.resolve(true); },
    },
    window: {
      createStatusBarItem: () => ({ show() {}, hide() {}, dispose() {} }),
      createWebviewPanel: (viewType, title) => fakePanel(win, viewType, title),
      // A tree view: its provider is kept in `trees`, and how often it was told to redraw.
      createTreeView: (id, options) => { const p = options.treeDataProvider; win.trees.set(id, p); win.redrawn.set(id, 0); if (p.onDidChangeTreeData) { p.onDidChangeTreeData(() => win.redrawn.set(id, win.redrawn.get(id) + 1)); } return { dispose() {} }; },
      // A pick from a list: what the test says (`win.pick(items, options)`), else nothing.
      showQuickPick: async (items, options) => { const list = await items; win.picks.push({ items: list, options }); return win.pick(list, options); },
      showInputBox: async (options) => { win.inputs.push(options); return win.input(options); },
      withProgress: (options, fn) => fn({ report() {} }),
      showTextDocument: (doc) => { win.shown.push(doc); return Promise.resolve({}); },
      // "X wants to message Y. Allow?": answered by what the test says this window answers.
      showInformationMessage: (text, ...buttons) => { win.questions.push(text); return Promise.resolve(buttons.length ? win.answer(text, buttons) : undefined); },
      // A modal question ("act without asking?") is answered as the test says, like the others.
      showWarningMessage: (text, ...rest) => { win.warnings.push(text); const buttons = rest.filter((x) => typeof x === 'string'); return Promise.resolve(buttons.length ? win.answer(text, buttons) : undefined); },
      showErrorMessage: (text) => { win.errors.push(text); return Promise.resolve(undefined); },
    },
    workspace: {
      name: win.label,
      workspaceFolders: [],
      registerTextDocumentContentProvider: (scheme, provider) => { win.providers.set(scheme, provider); return { dispose() {} }; },
      onDidChangeConfiguration: () => ({ dispose() {} }),
      openTextDocument: async (uri) => ({ uri, text: win.providers.has(uri.scheme) ? win.providers.get(uri.scheme).provideTextDocumentContent(uri) : '' }),
      getConfiguration: (section) => ({ get: (k, d) => (win.settings[`${section}.${k}`] !== undefined ? win.settings[`${section}.${k}`] : d) }),
    },
  };
}

/** Loads a module again, so two windows in one process do not share its state. */
function fresh(rel) { const p = require.resolve(rel); delete require.cache[p]; return require(p); }

// ------------------------------------------------------------ the hub

async function startHub(extraEnv = {}) {
  const hub = spawn(process.env.HUB_NODE || process.execPath, [path.join(__dirname, '..', 'remote', 'hub.js')], { env: { ...process.env, HOME, USERPROFILE: HOME, ELECTRON_RUN_AS_NODE: '1', FAUSTIAN_HUB_IDLE_MS: '1500', ...extraEnv }, stdio: 'inherit' });
  for (let i = 0; i < 50 && !require('../platform').hubUp(SOCK); i++) { await sleep(100); }
  return hub;
}

// ------------------------------------------------------------ stub agents

/**
 * A chat as the window code sees it (the parts of AgentSession it uses). `brain(text, session)`
 * is the stub agent: it gets each prompt and returns the reply, and may call the faustian tools
 * meanwhile through `session.mcp()`.
 */
class FakeSession {
  constructor(win, { account, nickname, cwd, brain }) {
    this.win = win;
    this.id = crypto.randomUUID();
    this.account = account;
    this.nickname = nickname;
    this.cwd = cwd;
    this.state = 'idle';
    this.items = [];
    this.options = [];
    this.queued = [];
    this.autoRelays = 0;
    this.autoApprove = false;
    this.turn = 0;
    this.connection = { spec: { env: {} } };
    this.brain = brain || (async (text) => `got: ${text.slice(-40)}`);
    this.waiters = new Map();
    this.client = null;
    // Whether the agent takes the user's messages into a running turn (Claude Code does).
    this.canSteer = false;
    this.steered = [];
  }

  steer(text) { this.steered.push(text); this.append({ kind: 'user', text, label: null }); }
  async setOption(id, value) { const o = this.options.find((x) => x.id === id); if (o) { o.current = value; this.changed(); } }
  /** As AgentSession: the start options are set (against the agent's own choices) before the first message. */
  startWith(wanted) { this.startOptions = wanted; return require('../link/modes').applyChoices(wanted, { options: () => this.options, set: (id, value) => this.setOption(id, value), automatic: false }); }
  setAutoApprove(on) { this.autoApprove = !!on; this.changed(); }

  /** The chat's state for a viewer, as AgentSession gives it (a tab, a phone, another computer). */
  snapshot() { return { meta: { nickname: this.nickname, state: this.state, account: { id: this.account.id, tool: this.account.tool, label: this.account.label }, cwd: this.cwd, options: this.options, queued: [], peers: [], commands: [] }, order: this.items.map((i) => i.id), items: this.items }; }

  append(item) { item.id = item.id || `i${crypto.randomBytes(4).toString('hex')}`; this.items.push(item); this.changed(); return item; }
  // As a chat's tab does: one round of changes to whoever follows it (phones, other computers), and the list.
  changed() { this.win.remote.chatUpdated(this, { type: 'update', full: true, ...this.snapshot() }); }
  setState(state) { this.state = state; this.changed(); }

  send(text, opts = {}) {
    // As AgentSession when its agent cannot be started again: the sender learns it (`refuse`: why).
    if (this.refuse) { if (opts.onFail) { opts.onFail(this.refuse); } return false; }
    if (this.state !== 'idle') {
      // As AgentSession: the user's own message joins a running turn when the agent takes it.
      if (['running', 'permission'].includes(this.state) && this.canSteer && !opts.label && !opts.onDone) { this.steer(text); return; }
      if (['running', 'permission', 'starting'].includes(this.state)) { this.queued.push({ text, ...opts }); this.changed(); }
      return;
    }
    this.append({ kind: 'user', text, label: opts.label || null });
    this.setState('running');
    const turn = ++this.turn;
    this.current = opts;
    Promise.resolve().then(() => this.brain(text, this, opts)).catch((err) => `brain failed: ${err.message}`).then((reply) => {
      if (turn !== this.turn) { return; }
      this.current = null;
      if (reply) { this.append({ kind: 'agent', text: reply }); }
      this.setState('idle');
      if (opts.onDone) { opts.onDone(reply || ''); }
      this.sendNextQueued();
    });
  }

  sendNextQueued() {
    if (this.state !== 'idle' || !this.queued.length) { return; }
    const { text, ...opts } = this.queued.shift();
    this.send(text, opts);
  }

  cancel() {
    if (!['running', 'permission'].includes(this.state)) { return; }
    const opts = this.current;
    this.turn += 1;
    this.current = null;
    for (const resolve of this.waiters.values()) { resolve(null); }
    this.waiters.clear();
    this.append({ kind: 'notice', text: 'stopped' });
    this.setState('idle');
    if (opts && opts.onDone) { opts.onDone(''); }
    this.sendNextQueued();
  }

  /** The stub agent asks the user something; resolves with the option chosen. */
  askPermission(title, options) {
    const item = this.append({ kind: 'permission', title, detail: '', options, decision: null });
    this.setState('permission');
    return new Promise((resolve) => this.waiters.set(item.id, resolve));
  }

  decide(itemId, optionId) {
    const item = this.items.find((i) => i.id === itemId);
    if (!item) { return; }
    const option = item.options.find((o) => o.id === optionId);
    item.decision = option ? option.label : optionId;
    const resolve = this.waiters.get(itemId);
    this.waiters.delete(itemId);
    if (resolve) { resolve(optionId); }
    if (!this.waiters.size && this.state === 'permission') { this.setState('running'); }
  }

  /** This chat's own MCP client, as its agent would run the `faustian` server. */
  mcp() {
    if (!this.client) { this.client = mcpClient({ FAUSTIAN_CHAT_TOKEN: this.chatToken }, this.win.home || HOME); }
    return this.client;
  }
}

// ------------------------------------------------------------ windows

/**
 * A window: the real remote/client.js and mcp-server/window.js, joined to the hub, with stub chats.
 * `answer(text, buttons)` decides what the user answers to a question shown in it.
 */
async function fakeWindow(label, settings = {}, opts = {}) {
  // `opts.home`: the window of another computer's hub, in its own scratch home (test/machines-*.test.js);
  // `opts.machines`: with the window's part of Faustian across computers (remote/machines-window.js).
  const savedHome = [process.env.HOME, process.env.USERPROFILE];
  if (opts.home) { process.env.HOME = opts.home; process.env.USERPROFILE = opts.home; }
  const win = { label, home: opts.home || null, settings: { 'faustian.mcp.agentReach': 'all', ...settings }, questions: [], warnings: [], errors: [], logs: [], open: new Map(), links: new Map(), answer: opts.answer || (() => undefined),
    // The screens (`opts.ui`): panels opened, commands, picks and inputs, files shown.
    panels: [], trees: new Map(), redrawn: new Map(), commands: new Map(), executed: [], picks: [], inputs: [], shown: [], providers: new Map(), pick: () => undefined, input: () => undefined, clipboard: '' };
  require.cache[VSCODE] = { id: VSCODE, filename: VSCODE, loaded: true, exports: vscodeFor(win) };
  const i18n = require('../i18n');
  i18n.setLanguage('en');
  win.remote = fresh('../remote/client');
  win.agentLink = fresh('../mcp-server/window');
  if (opts.home) { process.env.HOME = savedHome[0]; process.env.USERPROFILE = savedHome[1]; }
  const log = (...parts) => win.logs.push(parts.map((p) => (typeof p === 'string' ? p : JSON.stringify(p))).join(' '));
  const sessions = () => [...win.open.values()];
  const chatAction = async (session, m) => {
    if (m.type === 'send' && typeof m.text === 'string') { session.autoRelays = 0; win.agentLink.userWrote(session); session.send(m.text); }
    if (m.type === 'cancel') { session.cancel(); }
    if (m.type === 'decide') { session.decide(m.item, m.option); }
  };
  win.accounts = [{ id: 'acc-claude', tool: 'claude', label: 'Work' }, { id: 'acc-codex', tool: 'codex', label: 'Home' }];
  win.projects = [];
  win.openChat = (nickname, opts = {}) => {
    const session = new FakeSession(win, { account: opts.account || win.accounts[0], nickname, cwd: opts.cwd || path.join(HOME, 'proj'), brain: opts.brain });
    win.open.set(session.id, session);
    win.agentLink.attach(session);
    win.remote.chatsChanged();
    return session;
  };
  win.closeChat = (session) => { session.state = 'ended'; win.agentLink.detach(session); win.open.delete(session.id); win.remote.chatsChanged(); if (session.client) { session.client.close(); } };
  const toolName = (tool) => ({ claude: 'Claude Code', codex: 'Codex' }[tool] || tool);
  win.agentLink.init({
    t: i18n.t,
    log,
    sessionOf: (id) => win.open.get(id) || null,
    sessions,
    links: win.links,
    link: (a, b) => { const set = win.links.get(a) || new Set(); set.add(b); win.links.set(a, set); win.remote.chatsChanged(); },
    limit: 8,
    toHub: (msg) => win.remote.toHub(msg),
    chatAction,
    accounts: () => win.accounts,
    toolName,
    projects: () => win.projects,
    // `win.startedOptions`: the options the started agent offers (its model, effort, mode), as the tool reports them.
    startChat: (account, cwd, resumeId) => { const s = win.openChat(`Started ${win.open.size + 1}`, { account, cwd, brain: win.startedBrain }); s.resumedFrom = resumeId || null; if (win.startedOptions) { s.options = JSON.parse(JSON.stringify(win.startedOptions)); } return s; },
    // An agent's web pages (agentbrowser.js): `win.browse(session, op, args)` answers in the tests that set it.
    browse: async (session, op, args) => (win.browse ? win.browse(session, op, args) : { ok: false, error: 'no browser in this test window' }),
    // faustian reveal and faustian close (test/cli-audit.test.js): the tab brought forward, or closed.
    revealChat: (session) => { win.revealed = [...(win.revealed || []), session.id]; },
    closeChat: (session) => win.closeChat(session),
  });
  if (opts.ui) {
    // The screens of Faustian across computers, which make the window's part themselves.
    for (const dep of ['../remote/machines-window', '../sidebar']) { delete require.cache[require.resolve(dep)]; }
    win.ui = fresh('../machinesui');
    win.chatsRefreshed = 0;
    win.machines = win.ui.init({ extensionUri: fakeUri({ path: '/ext' }), subscriptions: [] }, {
      t: i18n.t, log, remote: () => win.remote, accounts: () => win.accounts, toolName,
      statusOf: () => ({ auth: 'ok', plan: 'Max', windows: [{ name: 'win5h', percent: 30, resetsAt: 0 }] }),
      sessionOf: (id) => win.open.get(id) || null,
      chatHtml: () => '<html>chat page</html>',
      chatsChanged: () => { win.chatsRefreshed++; },
      frontChat: () => (win.front ? { key: win.front.id, nickname: win.front.nickname } : null),
    });
  } else if (opts.machines) {
    win.machines = fresh('../remote/machines-window').create({
      t: i18n.t, log, toHub: (msg) => win.remote.toHub(msg), accounts: () => win.accounts, toolName,
      statusOf: () => ({ auth: 'ok', plan: 'Max', windows: [{ name: 'win5h', percent: 30, resetsAt: 0 }] }),
      sessionOf: (id) => win.open.get(id) || null,
      settings: () => ({ name: label, agentReach: win.settings['faustian.machines.agentReach'] || 'ask', outboxHours: win.settings['faustian.machines.outboxHours'] || 1, denyFiles: win.settings['faustian.machines.denyFiles'] || [] }),
    });
  }
  win.remote.init({
    machines: win.machines,
    agentLink: win.agentLink,
    context: win.context = { subscriptions: [], secrets: { get: async () => '' } },
    t: i18n.t,
    log,
    strings: () => ({}),
    sessionOf: (id) => win.open.get(id) || null,
    sessions,
    chatAction,
    saveDropped: () => null,
    accounts: () => win.accounts,
    // What the accounts panel read for each account (usage.js readStatus); `win.statuses` by account id.
    statusOf: (id) => (win.statuses || {})[id] || null,
    toolName,
    titleOf: (s) => s.nickname,
    projects: () => win.projects,
    startChat: () => null,
    // Faustian 3's export (v2.export), when a test gives one.
    ...(opts.exportForV3 ? { exportForV3: opts.exportForV3 } : {}),
  });
  for (let i = 0; i < 50 && !win.remote.toHub({ t: 'status' }); i++) { await sleep(50); }
  await sleep(150);
  return win;
}

/** Waits until the hub's list has caught up with the windows' chats (they are sent a moment after a change). */
const settle = () => sleep(450);

// ------------------------------------------------------------ an MCP client

/** Runs mcp-server/server.js as an MCP client does, with `env` (the tokens). */
function mcpClient(env = {}, home = HOME) {
  const clean = { ...process.env };
  delete clean.FAUSTIAN_CHAT_TOKEN;
  delete clean.FAUSTIAN_MCP_TOKEN;
  const child = spawn(process.execPath, [SERVER], { env: { ...clean, HOME: home, USERPROFILE: home, ...env }, stdio: ['pipe', 'pipe', 'pipe'] });
  const pending = new Map();
  const lines = [];
  let stderr = '';
  let buffer = '';
  let next = 1;
  child.stderr.on('data', (d) => { stderr += d; });
  child.stdout.on('data', (d) => {
    buffer += d;
    let at;
    while ((at = buffer.indexOf('\n')) >= 0) {
      const line = buffer.slice(0, at);
      buffer = buffer.slice(at + 1);
      lines.push(line);
      let m;
      try { m = JSON.parse(line); } catch { continue; }
      const p = pending.get(m.id);
      if (p) { pending.delete(m.id); p(m); } else if (m.id === null && pending.has('null')) { pending.get('null')(m); pending.delete('null'); }
    }
  });
  const request = (method, params) => new Promise((r) => { const id = next++; pending.set(id, r); child.stdin.write(JSON.stringify({ jsonrpc: '2.0', id, method, params }) + '\n'); });
  const raw = (text) => new Promise((r) => { pending.set('null', r); child.stdin.write(text + '\n'); });
  let initialized = null;
  const init = (version = '2025-06-18') => {
    if (!initialized) {
      initialized = request('initialize', { protocolVersion: version, capabilities: {}, clientInfo: { name: 'test-client', version: '1' } }).then((r) => { child.stdin.write(JSON.stringify({ jsonrpc: '2.0', method: 'notifications/initialized' }) + '\n'); return r; });
    }
    return initialized;
  };
  /** Calls a tool: `{ok, data, text}`, data from structuredContent. */
  const call = async (name, args = {}) => {
    await init();
    const r = await request('tools/call', { name, arguments: args });
    if (r.error) { return { ok: false, protocolError: r.error, text: r.error.message }; }
    const text = (r.result.content || []).map((c) => c.text).join('\n');
    return { ok: !r.result.isError, data: r.result.structuredContent, text };
  };
  const tools = async () => { await init(); return (await request('tools/list', {})).result.tools.map((x) => x.name).sort(); };
  return { child, request, raw, init, call, tools, lines, stderr: () => stderr, close: () => { try { child.stdin.end(); } catch { /* gone */ } } };
}

/** A raw Link connection to the hub, for what an agent's shell could send by hand. */
function rawLink(token, opts = {}) {
  const link = fresh('../link/client');
  return link.connect({ name: 'by hand', token, reconnect: false, ...opts });
}

module.exports = { check, counts, sleep, settle, startHub, fakeWindow, mcpClient, rawLink, FakeSession, SOCK, HOME, SERVER, net };
