// Ajanlar, drawn by the shell (docs/plans/redesign/2-ajan.html, 3-yeni-ajan.html, 9-inceleme.html,
// 12-gecmis.html; shell-architecture.md §7 step 2). The extension's side: the chats held by the shell,
// what Ajanlar's columns show, and what the page may ask. The page is media/shell/areas/ajanlar.js.
//
// A chat in the shell runs its own page (media/chat.js, unchanged) in a sandboxed frame of the shell's
// page (no same origin: no reach into the shell, its storage or acquireVsCodeApi). Its messages come
// through the shell page, which only passes the frame's own ones, and are checked again here.
const vscode = require('vscode');
const fs = require('fs');
const os = require('os');
const path = require('path');
const balance = require('../../balance');

const HOME = os.homedir();
const MAX = { text: 200000, short: 400, data: 40 * 1024 * 1024 };
const str = (v, max = MAX.short) => typeof v === 'string' && v.length <= max;
const int = (v) => Number.isInteger(v) && v >= 0 && v < 1e7;
/** What a chat's frame may send, with the checks of each kind's fields (the chat tab sends the same). */
const CHAT_KINDS = {
  ready: () => true,
  send: (m) => str(m.text, MAX.text),
  cancel: () => true,
  decide: (m) => str(m.item) && str(m.option),
  option: (m) => str(m.id) && str(m.value),
  unqueue: (m) => int(m.index),
  steerQueued: (m) => int(m.index),
  autoApprove: () => true,
  signin: (m) => str(m.item),
  balanceFree: (m) => str(m.item),
  openHandedFrom: () => true,
  continueTurn: () => true,
  balanceOther: (m) => str(m.item) && str(m.account),
  link: (m) => str(m.peer),
  mcpRefresh: () => true,
  handover: (m) => str(m.account),
  openFile: (m) => str(m.path, 4096) && (m.line == null || int(m.line)),
  openDiff: (m) => str(m.item) && int(m.index),
  showSubagent: (m) => str(m.item),
  openLink: (m) => str(m.url, 4096) && (m.how == null || str(m.how)),
  copy: (m) => str(m.text, MAX.text),
  attach: () => true,
  dropFile: (m) => str(m.name) && str(m.mime) && str(m.data, MAX.data),
  dropFailed: (m) => str(m.name) && (m.why == null || str(m.why)),
};
/** A message from a chat's frame, as it may be passed to the chat: a known kind with fields of the right types. */
const validChatMsg = (m) => !!m && typeof m === 'object' && !Array.isArray(m) && Object.prototype.hasOwnProperty.call(CHAT_KINDS, m.type) && CHAT_KINDS[m.type](m);

/** What the shell page itself adds to a chat's frame (shell/chat-skin.js), checked the same way. */
const SKIN_KINDS = {
  revert: (m) => str(m.item) && int(m.index),
  openAt: (m) => str(m.path, 4096) && (m.line == null || int(m.line)),
};
const validSkinMsg = (m) => !!m && typeof m === 'object' && !Array.isArray(m) && Object.prototype.hasOwnProperty.call(SKIN_KINDS, m.type) && SKIN_KINDS[m.type](m);

/**
 * Model families, by the names their tools give them. A model of a family the tool does not run is
 * not that tool's (a stand-in agent's or a mixed-up log line's) and is not shown on its card.
 */
const FAMILIES = { claude: /\b(claude|opus|sonnet|haiku|fable)\b/i, openai: /\b(gpt|codex|o\d)\b|^gpt/i, gemini: /gemini/i, grok: /grok/i };
const TOOL_FAMILIES = { claude: ['claude'], codex: ['openai'], gemini: ['gemini'], grok: ['grok'], antigravity: ['gemini', 'claude', 'openai'] };
/** Whether a model name can be the given tool's: true unless it is plainly another family's. */
function modelOfTool(tool, name) {
  const allowed = TOOL_FAMILIES[tool];
  if (!name || !allowed) { return !!name; }
  return !Object.entries(FAMILIES).some(([family, re]) => !allowed.includes(family) && re.test(name));
}

/** Whether a session option is the model, or the thinking level (effort). */
const isModelOpt = (o) => o.category === 'model' || (!o.category && /model/i.test(o.id));
const isLevelOpt = (o) => o.category === 'thought_level' || /thought|effort|reason/i.test(`${o.category} ${o.id}`);

const ROUTES = ['chat', 'review', 'history'];
/** A chat's states while its agent is at work (closing it stops the work, so it is asked first). */
const AT_WORK = ['running', 'starting', 'permission'];
const MODES = { ask: 'default', edits: 'acceptEdits', plan: 'plan' };
const IMG = { png: 'image/png', jpg: 'image/jpeg', jpeg: 'image/jpeg', gif: 'image/gif', webp: 'image/webp', svg: 'image/svg+xml' };
const TEST_CMD = /\b(test|tests|jest|vitest|pytest|mocha|phpunit|rspec|ctest)\b|go test|cargo test|artisan test|npm t\b/i;
const HEX = /^#[0-9a-f]{6}$/i;

/**
 * A chat shown inside the shell. It offers attachPanel what it uses of a WebviewPanel; its page is
 * made by the shell page from the chat's files, not from `html`.
 */
class ChatHost {
  constructor(area, id) {
    this.area = area;
    this.id = id;
    this.title = '';
    this.iconPath = null;
    this.viewColumn = undefined;
    this.handlers = [];
    this.disposers = [];
    this.viewHandlers = [];
    this.gone = false;
    const host = this;
    this.webview = {
      options: {},
      cspSource: '',
      asWebviewUri: (uri) => uri,
      get html() { return ''; },
      // attachPanel sets the page once: the shell page makes the chat's frame (again) from its files.
      set html(_) { host.area.reload(host); },
      postMessage: (msg) => { host.area.toChat(host, msg); return Promise.resolve(true); },
      onDidReceiveMessage: (cb) => { host.handlers.push(cb); return { dispose() {} }; },
    };
  }

  /** Its page lives on while hidden (attachPanel keeps sending it changes). */
  get keepsPage() { return true; }

  /** Shown in Ajanlar while the shell's tab is shown (its frame lives on while another area is). */
  get visible() { return (this.area.shown === this && this.area.shell.shown()) || this.docked(); }
  get active() { return (this.area.shown === this && this.area.shell.shown() && this.area.shell.area === 'ajanlar') || this.docked(); }
  /** Shown in Kod's agent dock (shell/kod.js) while Kod is shown. */
  docked() { return !!this.area.dock && this.area.dock.showing(this.id); }
  reveal() { this.area.show(this, true); }
  onDidChangeViewState(cb) { this.viewHandlers.push(cb); return { dispose() {} }; }
  viewChanged() { for (const cb of this.viewHandlers) { try { cb({ webviewPanel: this }); } catch { /* a listener's error is its own */ } } }
  onDidDispose(cb) { this.disposers.push(cb); return { dispose() {} }; }
  dispose() {
    if (this.gone) { return; }
    this.gone = true;
    const list = this.disposers;
    this.disposers = [];
    for (const cb of list) { try { cb(); } catch { /* the others still run */ } }
  }

  receive(msg) { for (const cb of this.handlers) { cb(msg); } }
}

/** A text's lines; the end of its last line is not a line of its own. */
function linesOf(text) {
  if (!text) { return []; }
  const lines = String(text).split('\n');
  if (lines[lines.length - 1] === '') { lines.pop(); }
  return lines;
}

/** Lines added and removed between two texts (an edit's diff), counted line by line. */
function lineCounts(oldText, newText) {
  const a = linesOf(oldText);
  const b = linesOf(newText);
  const left = new Map();
  for (const l of a) { left.set(l, (left.get(l) || 0) + 1); }
  let add = 0;
  for (const l of b) { const n = left.get(l) || 0; if (n) { left.set(l, n - 1); } else { add++; } }
  let del = 0;
  for (const n of left.values()) { del += n; }
  return { add, del: oldText ? del : 0 };
}

/** Line diff of two texts (longest common subsequence), null when too long; as media/steps.js does it. */
function diffLines(oldText, newText) {
  const a = linesOf(oldText);
  const b = linesOf(newText);
  if (a.length * b.length > 400000) { return null; }
  const n = a.length;
  const m = b.length;
  const t = Array.from({ length: n + 1 }, () => new Uint16Array(m + 1));
  for (let i = n - 1; i >= 0; i--) { for (let j = m - 1; j >= 0; j--) { t[i][j] = a[i] === b[j] ? t[i + 1][j + 1] + 1 : Math.max(t[i + 1][j], t[i][j + 1]); } }
  const all = [];
  let i = 0;
  let j = 0;
  while (i < n && j < m) {
    if (a[i] === b[j]) { all.push([' ', a[i]]); i++; j++; } else if (t[i + 1][j] >= t[i][j + 1]) { all.push(['-', a[i++]]); } else { all.push(['+', b[j++]]); }
  }
  while (i < n) { all.push(['-', a[i++]]); }
  while (j < m) { all.push(['+', b[j++]]); }
  return all;
}

/** The branch a folder's checkout is on, read from its .git (no git run); '' when it has none, null when no git. */
function branchOf(dir) {
  try {
    let git = path.join(dir, '.git');
    const st = fs.statSync(git);
    if (st.isFile()) { const m = /^gitdir: (.*)$/m.exec(fs.readFileSync(git, 'utf8')); if (!m) { return ''; } git = path.resolve(dir, m[1].trim()); }
    const head = fs.readFileSync(path.join(git, 'HEAD'), 'utf8');
    const m = /^ref: refs\/heads\/(.+)$/m.exec(head);
    return m ? m[1].trim().slice(0, 80) : '';
  } catch { return null; }
}

function readStart(file, max) {
  const fd = fs.openSync(file, 'r');
  try { const buf = Buffer.alloc(max); const n = fs.readSync(fd, buf, 0, max, 0); return buf.subarray(0, n).toString('utf8'); } finally { fs.closeSync(fd); }
}

/**
 * The emptiest account to start with ("EN BOŞ"): signed in, not at a limit, with usage read, the one
 * whose fullest window is lowest. None when fewer than two could be picked from, or none was read.
 */
function bestAccount(accounts) {
  const fill = (a) => Math.max(a.h5 || 0, a.week || 0, ...(a.windows || []).map((w) => w.percent || 0));
  const free = accounts.filter((a) => a.signedIn && !a.full && !a.opens && (a.h5 != null || a.week != null || (a.windows || []).length));
  if (free.length < 2) { return null; }
  return free.reduce((x, y) => (fill(y) < fill(x) ? y : x)).id;
}

const dayStart = (ms) => { const d = new Date(ms); d.setHours(0, 0, 0, 0); return d.getTime(); };

/**
 * @param {import('../window').Shell} shell
 * @param {object} deps What the extension gives: its open chats and the actions on them (extension.js).
 */
function register(shell, deps) {
  const area = new Ajanlar(shell, deps);
  shell.registerArea('ajanlar', {
    data: () => area.data(),
    onMessage: (msg) => area.onMessage(msg),
    onArea: () => area.viewChanged(),
    // The page was loaded again: the chats' frames and the preview are made again in it.
    onReady: () => { area.framesAsked.clear(); if (area.pv) { area.pv.mount(); } },
    onClose: () => { if (area.pv) { area.pv.dispose(); area.pv = null; } },
  });
  return area;
}

class Ajanlar {
  constructor(shell, deps) {
    this.shell = shell;
    this.deps = deps;
    /** Every chat held by the shell, by session id. @type {Map<string, ChatHost>} */
    this.hosts = new Map();
    /** The chat shown in Ajanlar. @type {ChatHost|null} */
    this.shown = null;
    this.route = 'chat';
    this.reviewId = null;
    this.history = { days: 7, pick: null, cache: null, at: 0 };
    this.framesAsked = new Set();
    this.media = path.join(shell.context.extensionUri.fsPath, 'media');
    this.mdRender = null;
    /** Kod's agent dock (shell/kod.js), which shows the chats too: it gets every message a chat's page gets. */
    this.dock = null;
    /** The preview in the right column (shell/preview.js), made when PreviewPanel first asks for it. */
    this.pv = null;
  }

  /**
   * Where the preview (preview.js) draws while the shell holds the chats: the right column's
   * Önizleme, the same for every chat (PreviewPanel shows the chat in front). One at a time.
   */
  previewHost() {
    if (!this.pv || this.pv.gone) {
      const { PreviewHost } = require('../preview');
      this.pv = new PreviewHost(this);
      const pv = this.pv;
      pv.onDidDispose(() => { if (this.pv === pv) { this.pv = null; } });
    }
    return this.pv;
  }

  log(what, data) { this.deps.log(what, data); }

  /** Chats go into the shell while it is open and draws Ajanlar; with the shell off they get a tab. */
  takesChat() { return !!this.shell.panel && this.shell.drawn().includes('ajanlar'); }

  /**
   * Holds a new chat. A chat the user started comes to the front in Ajanlar; one brought back at start
   * (while the shell is quiet) is held without taking the window away from the area shown.
   * @returns {ChatHost}
   */
  host(sessionId) {
    const host = new ChatHost(this, sessionId);
    this.hosts.set(sessionId, host);
    host.onDidDispose(() => {
      this.hosts.delete(sessionId);
      this.framesAsked.delete(sessionId);
      this.shell.postArea('ajanlar', { op: 'chatGone', id: sessionId });
      const next = this.shown === host ? [...this.hosts.values()].pop() || null : undefined;
      if (next !== undefined) { this.shown = null; }
      // The extension forgets the chat in its own listener (attachPanel's), which runs after this one:
      // drawn now, the closed chat would stay in the lists (Ajanlar's, Pano's) until something else changed.
      setTimeout(() => { if (next && this.hosts.has(next.id) && !this.shown) { this.show(next, false); } else { this.shell.refresh(); } }, 0);
    });
    const focus = !this.shell.quiet;
    if (focus || !this.shown) { this.shown = host; }
    // Started from Kod, a chat shows in Kod's agent dock, beside the code.
    if (focus && this.dock && this.dock.takes(host)) { setTimeout(() => this.shell.refresh(), 0); return host; }
    if (focus) { this.route = 'chat'; setTimeout(() => this.shell.setArea('ajanlar'), 0); } else { setTimeout(() => this.shell.refresh(), 0); }
    return host;
  }

  /** Shows a held chat in Ajanlar's middle column. */
  show(host, toFront) {
    if (!this.hosts.has(host.id)) { return; }
    this.route = 'chat';
    if (this.shown !== host) {
      const before = this.shown;
      this.shown = host;
      if (before) { before.viewChanged(); }
      host.viewChanged();
    }
    if (this.pv) { this.pv.viewChanged(); }
    if (toFront) { this.shell.setArea('ajanlar'); } else { this.shell.refresh(); }
  }

  /** The area shown or the shell's tab changed: the chat shown may have become (in)active, and the preview with it. */
  viewChanged() { if (this.shown) { this.shown.viewChanged(); } if (this.pv) { this.pv.viewChanged(); } }

  /** attachPanel set the chat's page: a frame made before is made again. */
  reload(host) {
    if (this.framesAsked.has(host.id)) { this.framesAsked.delete(host.id); this.shell.postArea('ajanlar', { op: 'chatGone', id: host.id }); }
    setTimeout(() => this.shell.refresh(), 0);
  }

  toChat(host, msg) {
    if (this.hosts.get(host.id) !== host) { return; }
    this.shell.postArea('ajanlar', { op: 'chatMsg', id: host.id, msg });
    if (this.dock) { this.dock.toChat(host.id, msg); }
  }

  entry(id) { return this.deps.entries().find((o) => o.session.id === id) || null; }

  /** The chat page's files, for the shell page to make the sandboxed frame from. */
  frameOf(id) {
    const read = (f) => fs.readFileSync(path.join(this.media, f), 'utf8');
    return {
      // A subagent's tool calls are its steps, as 2-ajan.html counts them.
      op: 'chatOpen', id, strings: { ...this.deps.strings(), ...(this.deps.strings().lang === 'tr' ? { subTool1: '1 adım', subTools: '{0} adım' } : {}) }, agent: this.agentOf(id),
      css: [read('shared/tokens.css'), read('steps.css'), read('chat.css'), read('shell/chat-skin.css')],
      js: [read('md.js'), read('steps.js'), read('chat.js'), read('shell/chat-skin.js'), read('shell/chat-clip.js')],
    };
  }

  /** The agent's name, colour and tool mark that the chat frame draws (shell/chat-skin.js). */
  agentOf(id) {
    const entry = this.entry(id);
    if (!entry) { return {}; }
    const ss = entry.session;
    let logo = '';
    try { if (/^[a-z0-9-]+$/.test(ss.account.tool)) { logo = fs.readFileSync(path.join(this.media, 'tools', `${ss.account.tool}.svg`), 'utf8'); } } catch { /* no logo */ }
    return { name: String(ss.nickname).slice(0, 40), color: HEX.test(ss.account.color || '') ? ss.account.color : this.deps.toolColor(ss.account.tool), logo: logo.length < 20000 ? logo : '' };
  }

  // ------------------------------------------------------------------ what the columns show

  data() {
    const shown = this.shown && this.hosts.has(this.shown.id) ? this.shown.id : null;
    const out = { route: this.route, chat: shown, held: [...this.hosts.keys()], detail: shown ? this.detailOf(shown) : null, words: this.flagWords() };
    if (this.route === 'review') { out.review = this.reviewOf(this.reviewId || shown); out.queue = this.reviewQueue(); }
    if (this.route === 'history') { out.history = this.historyOf(); }
    return out;
  }

  /** The words of the chats' marks (Takip et, Önemli: chatflags.js) in the editor's language. */
  flagWords() {
    const all = this.deps.strings ? this.deps.strings() : {};
    return { lang: String(all.lang || ''), ...Object.fromEntries(Object.entries(all).filter(([k, v]) => k.startsWith('flag') && typeof v === 'string')) };
  }

  /** The shown chat's right column (2-ajan.html): files to preview, changes, subagents and commands. */
  detailOf(id) {
    const entry = this.entry(id);
    if (!entry) { return null; }
    const ss = entry.session;
    const changes = this.changesOf(ss);
    const subs = ss.items.filter((i) => i.kind === 'subagent');
    const runs = ss.items.filter((i) => i.kind === 'tool' && i.toolKind === 'execute').slice(-20);
    const kindOf = (f) => { const e = path.extname(f).slice(1).toLowerCase(); return IMG[e] ? 'image' : e === 'md' ? 'md' : ['csv', 'tsv'].includes(e) ? 'csv' : e === 'pdf' ? 'pdf' : e; };
    return {
      id: ss.id,
      branch: ss.cwd && ss.cwd !== HOME ? branchOf(ss.cwd) || '' : '',
      // Picked by the user, else the newest document (what the agent wrote to be read), else the newest file.
      select: entry.select && entry.files.includes(entry.select) ? entry.select : entry.files.find((f) => ['md', 'image', 'csv', 'pdf'].includes(kindOf(f))) || entry.files[0] || null,
      files: entry.files.slice(0, 12).map((f) => ({ path: f, name: path.basename(f).slice(0, 60), kind: kindOf(f).slice(0, 6) })),
      changes: changes.map((c) => ({ path: c.path, dir: c.dir, name: c.name, add: c.add, del: c.del })),
      subagents: subs.slice(-20).reverse().map((i) => ({ title: String(i.title || i.agentType || '').slice(0, 80), state: i.state, steps: (i.tools || []).length })),
      terminal: runs.reverse().map((i) => ({ cmd: String(i.input || i.title || '').slice(0, 160), status: i.status })),
      phones: this.deps.phonesOn ? !!this.deps.phonesOn(ss) : false,
      reach: this.reachOf(ss),
      level: String(((ss.options || []).find((o) => !isModelOpt(o) && isLevelOpt(o)) || {}).currentName || '').slice(0, 20),
      lines: this.editLines(ss),
    };
  }

  /**
   * Whom the chat's agent can message through the faustian MCP server (2-ajan's "Konuşabilir"): the
   * other open chats it may reach, by the rule list_chats gives as canMessage. null when the agent
   * has no faustian server (turned off, or off for this agent).
   */
  reachOf(ss) {
    const r = this.deps.reach ? this.deps.reach(ss) : null;
    if (!r) { return null; }
    const names = r.filter((x) => x.can).slice(0, 12).map((x) => ({ name: String(x.name).slice(0, 40), ask: x.can === 'ask' }));
    return { n: names.length, names };
  }

  /**
   * Where each of the chat's latest edits stands in its file now: its first line, for the diff's line
   * numbers in the chat. An edit changed since has none. Files are read again only when they change.
   */
  editLines(ss) {
    const out = {};
    this.fileCache = this.fileCache || new Map();
    const edits = ss.items.filter((i) => i.kind === 'tool' && Array.isArray(i.diffs) && i.diffs.length).slice(-20);
    for (const item of edits) {
      item.diffs.forEach((d, index) => {
        if (!d.path || !d.newText || index > 4) { return; }
        const full = path.isAbsolute(d.path) ? d.path : path.join(ss.cwd, d.path);
        let text = null;
        try {
          const st = fs.statSync(full);
          const hit = this.fileCache.get(full);
          if (hit && hit.mtime === st.mtimeMs) { text = hit.text; } else if (st.size < 2e6) { text = fs.readFileSync(full, 'utf8'); this.fileCache.set(full, { mtime: st.mtimeMs, text }); }
        } catch { /* gone */ }
        const pos = text ? text.indexOf(d.newText) : -1;
        if (pos >= 0) { out[`${item.id}|${index}`] = text.slice(0, pos).split('\n').length; }
      });
    }
    if (this.fileCache.size > 60) { this.fileCache.clear(); }
    return out;
  }

  /**
   * "Geri al" on a change in the chat: puts the edit's old text back in the file, after asking. Only
   * an edit of this chat, only while the file still holds the edit's text exactly once; a new file is
   * left alone (deleting it is for the user to do in Kod).
   */
  async revert(host, itemId, index) {
    const entry = this.entry(host.id);
    const item = entry && entry.session.findItem ? entry.session.findItem(itemId) : entry && entry.session.items.find((i) => i.id === itemId);
    const d = item && item.kind === 'tool' && Array.isArray(item.diffs) ? item.diffs[index] : null;
    if (!d || !d.path) { return { error: 'Değişiklik bulunamadı.' }; }
    const ss = entry.session;
    const full = path.isAbsolute(d.path) ? d.path : path.join(ss.cwd, d.path);
    const name = path.basename(full);
    if (!d.oldText) { return { error: `${name} bu sohbette yeni yazıldı; geri almak için Kodda açıp sil.` }; }
    let text;
    try { text = fs.readFileSync(full, 'utf8'); } catch { return { error: `${name} artık yok.` }; }
    const at = text.indexOf(d.newText);
    if (at < 0 || text.indexOf(d.newText, at + 1) >= 0) { return { error: `${name} bu değişiklikten sonra değişti; geri alınamadı. Kodda açıp elle düzelt.` }; }
    const yes = 'Geri al';
    const pick = await vscode.window.showWarningMessage(`${name} dosyasındaki bu değişiklik geri alınsın mı?`, { modal: true, detail: `${ss.nickname} bunu bilmez; gerekirse ona sen yaz.` }, yes);
    if (pick !== yes) { return { cancelled: true }; }
    fs.writeFileSync(full, text.slice(0, at) + d.oldText + text.slice(at + d.newText.length));
    if (ss.append) { ss.append({ kind: 'notice', text: `${name} dosyasındaki bir değişiklik geri alındı.` }); }
    this.log('shell revert', { chat: ss.nickname });
    this.shell.refresh();
    return { ok: true };
  }

  /** Every file a chat's agent changed, newest first, with its lines added and removed and its edits. */
  changesOf(ss) {
    const rel = (f) => { const r = ss.cwd && f.startsWith(ss.cwd + path.sep) ? f.slice(ss.cwd.length + 1) : f.replace(HOME, '~'); return r.slice(-120); };
    const changes = new Map();
    for (const item of ss.items) {
      if (item.kind !== 'tool') { continue; }
      (item.diffs || []).forEach((d, index) => {
        if (!d.path) { return; }
        const full = path.isAbsolute(d.path) ? d.path : path.join(ss.cwd, d.path);
        const c = lineCounts(d.oldText, d.newText);
        const was = changes.get(full) || { add: 0, del: 0, edits: [] };
        was.add += c.add;
        was.del += c.del;
        was.edits.push({ item: item.id, index, oldText: d.oldText, newText: d.newText });
        changes.delete(full);
        changes.set(full, was);
      });
    }
    return [...changes.entries()].reverse().slice(0, 40).map(([f, c]) => { const r = rel(f); const cut = r.lastIndexOf('/') + 1; return { path: f, dir: r.slice(0, cut), name: r.slice(cut), ...c }; });
  }

  // ------------------------------------------------------------------ review (9-inceleme.html)

  /** The work item a chat works on, when it is bound to one (Projeler). */
  bindingOf(ss) {
    const projects = this.deps.workitems ? this.deps.workitems() : null;
    if (!projects || !ss.sessionId) { return null; }
    for (const p of projects.values()) {
      for (const it of p.items || []) {
        const chat = (it.runtime && it.runtime.chats || []).find((c) => c.sessionId === ss.sessionId);
        if (chat) { return { p, it, chat }; }
      }
    }
    return null;
  }

  /** The chats with changes to look at, newest first: the review queue. */
  reviewQueue() {
    return this.deps.entries().map((o) => {
      const ss = o.session;
      const changes = this.changesOf(ss);
      if (!changes.length) { return null; }
      const b = this.bindingOf(ss);
      const crit = b && Array.isArray(b.it.criteria) ? b.it.criteria : [];
      const last = ss.items.length ? ss.items[ss.items.length - 1].time || 0 : 0;
      return {
        id: ss.id, name: ss.nickname, tool: ss.account.tool, logo: require('../../vendors').logoFor(ss.account.tool, ((ss.options || []).find((o) => o.category === 'model') || {}).current || ''), color: HEX.test(ss.account.color || '') ? ss.account.color : this.deps.toolColor(ss.account.tool),
        title: String(b ? `${b.it.number ? `${b.it.number} ` : ''}${b.it.title}` : this.deps.topicOf(ss)).slice(0, 120),
        files: changes.length, last, project: ss.cwd && ss.cwd !== HOME ? path.basename(ss.cwd) : '',
        criteria: crit.length ? { done: crit.filter((c) => c.done).length, total: crit.length } : null,
      };
    }).filter(Boolean).sort((a, b) => b.last - a.last).slice(0, 30);
  }

  /** One chat's changes for the review page: the edits as diffs, the item's criteria, the commands that tested. */
  reviewOf(id) {
    const entry = id && this.entry(id);
    if (!entry) { return null; }
    const ss = entry.session;
    const changes = this.changesOf(ss);
    const b = this.bindingOf(ss);
    const first = ss.items.find((i) => i.time);
    const last = [...ss.items].reverse().find((i) => i.time);
    const tests = ss.items.filter((i) => i.kind === 'tool' && i.toolKind === 'execute' && TEST_CMD.test(String(i.input || i.title || ''))).slice(-8).map((i) => ({ cmd: String(i.input || i.title || '').slice(0, 120), status: i.status }));
    const files = changes.slice(0, 12).map((c) => {
      let disk = null;
      try { if (fs.statSync(c.path).size < 2e6) { disk = fs.readFileSync(c.path, 'utf8'); } } catch { /* gone */ }
      const edits = c.edits.slice(-6).map((e) => {
        const all = diffLines(e.oldText, e.newText);
        // Where the edit stands in the file now gives its line numbers; an edit changed since has none.
        let at = 0;
        const pos = disk && e.newText ? disk.indexOf(e.newText) : -1;
        if (pos >= 0) { at = disk.slice(0, pos).split('\n').length; }
        if (!all) { return { item: e.item, index: e.index, long: true, lines: [] }; }
        let n = at;
        const lines = all.slice(0, 400).map(([mark, text]) => { const ln = mark === '-' || !at ? null : n++; return { m: mark, n: ln, t: String(text).slice(0, 400) }; });
        return { item: e.item, index: e.index, lines, more: all.length > 400 };
      });
      return { path: c.path, dir: c.dir, name: c.name, add: c.add, del: c.del, edits };
    });
    const cost = ss.cost && Number.isFinite(ss.cost.amount) ? ss.cost : null;
    return {
      id: ss.id, name: ss.nickname, tool: ss.account.tool, logo: require('../../vendors').logoFor(ss.account.tool, ((ss.options || []).find((o) => o.category === 'model') || {}).current || ''), color: HEX.test(ss.account.color || '') ? ss.account.color : this.deps.toolColor(ss.account.tool),
      account: this.deps.accountName(ss.account), model: ss.modelName ? String(ss.modelName() || '').slice(0, 30) : '',
      title: String(this.deps.topicOf(ss)).slice(0, 160), project: ss.cwd && ss.cwd !== HOME ? path.basename(ss.cwd) : '',
      branch: ss.cwd && ss.cwd !== HOME ? branchOf(ss.cwd) || '' : '', state: ss.state,
      add: changes.reduce((n, c) => n + c.add, 0), del: changes.reduce((n, c) => n + c.del, 0), count: changes.length,
      ms: first && last ? Math.max(0, last.time - first.time) : 0, cost: cost ? { amount: cost.amount, currency: String(cost.currency || 'USD').slice(0, 4) } : null,
      files, more: Math.max(0, changes.length - files.length), tests, previews: entry.files.length,
      item: b ? {
        number: String(b.it.number || ''), title: String(b.it.title || '').slice(0, 160), status: b.it.status, project: String(b.p.title || '').slice(0, 80),
        criteria: (Array.isArray(b.it.criteria) ? b.it.criteria : []).slice(0, 20).map((c) => ({ text: String(c.text || '').slice(0, 300), done: !!c.done })),
        canDecide: ['done', 'toReview'].includes(b.it.status),
      } : null,
    };
  }

  // ------------------------------------------------------------------ history (12-gecmis.html)

  /** Past chats with what they used here, the period's totals, the daily spend by account and the chosen chat. */
  historyOf() {
    const h = this.history;
    if (h.cache && Date.now() - h.at < 5000) { return { ...h.cache, pick: this.historyPick(h.cache) }; }
    const accounts = this.deps.loadAccounts();
    const accName = new Map(accounts.map((a) => [a.id, this.deps.accountName(a)]));
    const accColor = new Map(accounts.map((a) => [a.id, HEX.test(a.color || '') ? a.color : this.deps.toolColor(a.tool)]));
    const accTool = new Map(accounts.map((a) => [a.id, a.tool]));
    const rows = this.deps.turns();
    const now = Date.now();
    const days = [1, 7, 30].includes(h.days) ? h.days : 7;
    const from = dayStart(now) - (days - 1) * 86400000;
    const prevFrom = from - days * 86400000;
    // Per chat, from the whole log: who, where, how long, what it cost.
    const byChat = new Map();
    for (const r of rows) {
      if (!r.chat) { continue; }
      const at = Date.parse(r.at);
      const c = byChat.get(r.chat) || { turns: 0, ms: 0, tokens: 0, cost: 0, first: at, last: at, models: new Set(), stop: '' };
      c.turns++;
      c.ms += Number(r.ms) || 0;
      c.tokens += (r.tokens && Number(r.tokens.total)) || 0;
      if (r.cost && Number.isFinite(r.cost.amount) && (r.cost.currency || 'USD') === 'USD') { c.cost += r.cost.amount; }
      c.first = Math.min(c.first, at);
      c.last = Math.max(c.last, at);
      if (r.model) { c.models.add(String(r.model).slice(0, 30)); }
      c.nickname = r.nickname || c.nickname;
      c.cwd = r.cwd || c.cwd;
      c.account = r.account || c.account;
      c.tab = r.tab || c.tab;
      c.stop = r.stop || c.stop;
      byChat.set(r.chat, c);
    }
    const notes = this.deps.chatNotes ? this.deps.chatNotes() : new Map();
    // Open chats: their topic (the first thing asked) when the log has no title yet.
    const openOnes = this.deps.entries().filter((o) => o.session.sessionId);
    const openTopics = new Map(openOnes.map((o) => [o.session.sessionId, this.deps.topicOf(o.session)]));
    const openNames = new Map(openOnes.map((o) => [o.session.sessionId, o.session.nickname]));
    const openIds = new Set(openTopics.keys());
    const known = this.deps.pastChats(accounts.map((a) => a.id));
    const seen = new Set();
    const list = [];
    for (const k of known) {
      if (seen.has(k.sessionId)) { continue; }
      seen.add(k.sessionId);
      const used = byChat.get(k.sessionId);
      const note = notes.get(k.sessionId);
      const title = k.title || (note && note.title) || openTopics.get(k.sessionId) || (used && used.tab) || '';
      list.push({ id: String(k.sessionId).slice(0, 200), account: k.account, cwd: k.cwd || '', title: String(title).slice(0, 120), at: Math.max(k.updatedAt || 0, used ? used.last : 0), used, open: openIds.has(k.sessionId) });
    }
    for (const [id, used] of byChat) {
      if (seen.has(id) || !accName.has(used.account)) { continue; }
      const note = notes.get(id);
      list.push({ id: String(id).slice(0, 200), account: used.account, cwd: used.cwd || '', title: String((note && note.title) || openTopics.get(id) || used.tab || '').slice(0, 120), at: used.last, used, open: openIds.has(id) });
    }
    list.sort((a, b) => b.at - a.at);
    const chats = list.slice(0, 300).map((c) => ({
      id: c.id, account: c.account, color: accColor.get(c.account) || '', tool: accTool.get(c.account) || '', accountName: accName.get(c.account) || c.account,
      cwd: c.cwd.replace(HOME, '~').slice(-120), project: c.cwd && c.cwd !== HOME ? path.basename(c.cwd) : '', title: c.title || 'Adsız sohbet', at: c.at, open: c.open,
      name: String((c.used && c.used.nickname) || openNames.get(c.id) || '').slice(0, 40), ms: c.used ? c.used.ms : 0,
      cost: c.used ? Math.round(c.used.cost * 100) / 100 : 0, tokens: c.used ? c.used.tokens : 0, turns: c.used ? c.used.turns : 0,
      models: c.used ? [...c.used.models].slice(0, 3) : [], stop: c.used ? String(c.used.stop).slice(0, 20) : '',
    }));
    // The period: totals, the busiest moment, the daily bars by account, the projects.
    const inPeriod = rows.filter((r) => Date.parse(r.at) >= from);
    const before = rows.filter((r) => { const t = Date.parse(r.at); return t >= prevFrom && t < from; });
    const costOf = (r) => (r.cost && Number.isFinite(r.cost.amount) && (r.cost.currency || 'USD') === 'USD' ? r.cost.amount : 0);
    const tokOf = (r) => (r.tokens && Number(r.tokens.total)) || 0;
    const money = inPeriod.some((r) => costOf(r) > 0);
    const val = money ? costOf : tokOf;
    const total = inPeriod.reduce((n, r) => n + val(r), 0);
    const byAcc = new Map();
    for (const r of inPeriod) { byAcc.set(r.account, (byAcc.get(r.account) || 0) + val(r)); }
    const topAcc = [...byAcc.entries()].sort((a, b) => b[1] - a[1])[0];
    // The most agents at work at once: turns as stretches of time.
    const edges = inPeriod.flatMap((r) => { const end = Date.parse(r.at); const ms = Number(r.ms) || 0; return ms > 0 ? [[end - ms, 1], [end, -1]] : []; }).sort((a, b) => a[0] - b[0] || a[1] - b[1]);
    let live = 0;
    let most = 0;
    for (const [, d] of edges) { live += d; most = Math.max(most, live); }
    const projects = this.deps.workitems ? this.deps.workitems() : null;
    const accepted = [];
    if (projects) { for (const p of projects.values()) { for (const it of p.items || []) { if (it.status === 'accepted' && Date.parse(it.updated) >= from) { accepted.push({ folder: p.folder || '', reopened: !!(it.reopens || it.reopened) }); } } } }
    const bucket = days === 1 ? 3 * 3600000 : 86400000;
    const n = days === 1 ? 8 : days;
    const start = days === 1 ? dayStart(now) : from;
    const bars = Array.from({ length: n }, (_, i) => ({ at: start + i * bucket, byAccount: {} }));
    for (const r of inPeriod) {
      const i = Math.floor((Date.parse(r.at) - start) / bucket);
      if (i < 0 || i >= n) { continue; }
      bars[i].byAccount[r.account] = (bars[i].byAccount[r.account] || 0) + val(r);
    }
    const legend = [...byAcc.entries()].sort((a, b) => b[1] - a[1]).slice(0, 6).map(([id]) => ({ id, name: accName.get(id) || String(id).slice(0, 30), color: accColor.get(id) || '' }));
    const byProject = new Map();
    for (const r of inPeriod) {
      const key = r.cwd && r.cwd !== HOME ? path.basename(r.cwd) : '';
      const p = byProject.get(key) || { ms: 0, value: 0, accepted: 0 };
      p.ms += Number(r.ms) || 0;
      p.value += val(r);
      byProject.set(key, p);
    }
    for (const a of accepted) { const key = a.folder ? path.basename(a.folder) : ''; if (byProject.has(key)) { byProject.get(key).accepted++; } }
    const topChats = [...byChat.entries()].filter(([, c]) => c.last >= from).map(([id, c]) => ({ id, title: String((notes.get(id) && notes.get(id).title) || c.tab || '').slice(0, 80), name: c.nickname || '', value: money ? c.cost : c.tokens })).sort((a, b) => b.value - a.value).slice(0, 5);
    const cache = {
      days, money, chats, total, before: before.reduce((nn, r) => nn + val(r), 0),
      top: topAcc ? { name: accName.get(topAcc[0]) || topAcc[0], share: total ? Math.round((topAcc[1] * 100) / total) : 0 } : null,
      ms: inPeriod.reduce((nn, r) => nn + (Number(r.ms) || 0), 0), most, turns: inPeriod.length,
      tokens: inPeriod.reduce((nn, r) => nn + tokOf(r), 0), chatsInPeriod: new Set(inPeriod.map((r) => r.chat).filter(Boolean)).size,
      accepted: projects ? accepted.length : null, reopened: accepted.filter((a) => a.reopened).length,
      bars, bucket, legend, accounts: [...new Map(chats.map((c) => [c.account, { id: c.account, name: c.accountName, color: c.color, n: 0 }])).values()].map((a) => ({ ...a, n: chats.filter((c) => c.account === a.id).length })),
      projects: [...byProject.entries()].sort((a, b) => b[1].value - a[1].value).slice(0, 6).map(([name, p]) => ({ name: name || 'Klasörsüz', ms: p.ms, value: p.value, accepted: projects ? p.accepted : null })),
      topChats, here: os.hostname().replace(/\.local$/, '').slice(0, 40),
    };
    h.cache = cache;
    h.at = Date.now();
    return { ...cache, pick: this.historyPick(cache) };
  }

  /** The chosen past chat with its first message. */
  historyPick(cache) {
    const h = this.history;
    const c = cache.chats.find((x) => x.id === h.pick) || cache.chats[0];
    if (!c) { return null; }
    if (!h.first || h.first.id !== c.id) {
      let text = '';
      try { text = this.deps.firstMessage(c.account, c.id) || ''; } catch { /* unreadable */ }
      // The tool's own chat file may be gone: the note kept next to the token log has it too.
      if (!text && this.deps.chatNotes) { const note = this.deps.chatNotes().get(c.id); text = (note && note.first) || ''; }
      h.first = { id: c.id, text: String(text).replace(/\s+/g, ' ').trim().slice(0, 600) };
    }
    return { ...c, first: h.first.text };
  }

  // ------------------------------------------------------------------ new agent (3-yeni-ajan.html)

  /** What the new agent dialog offers: accounts with their limits, places, computers, a name. */
  newAgentData() {
    const entries = this.deps.entries();
    const accounts = this.accountCards(entries);
    const places = this.deps.places().slice(0, 6).map((p) => {
      const branch = branchOf(p.path);
      return { path: p.path, name: path.basename(p.path).slice(0, 40), shown: p.path.replace(HOME, '~').slice(-80), branch, agents: entries.filter((o) => o.session.cwd === p.path).length };
    });
    const m = this.deps.machines();
    const team = this.deps.team ? this.deps.team() : { agents: true, mayStart: true };
    return {
      accounts, best: bestAccount(accounts), places, nickname: this.deps.nextNickname(),
      machines: m ? m.list.filter((x) => x.online && x.canThere === 'start').map((x) => ({ id: String(x.id).slice(0, 80), name: String(x.name).slice(0, 40) })).slice(0, 4) : [],
      here: os.hostname().replace(/\.local$/, '').slice(0, 40),
      team: { agents: team.agents !== false, mayStart: team.mayStart !== false },
    };
  }

  /**
   * The accounts as the dialog's cards draw them: the usage the Accounts panel reads (the same status,
   * the same windows), the agents at work, the tool's own model and levels, and the account's group.
   */
  accountCards(entries) {
    this.optionsSeen = this.optionsSeen || new Map();
    // The choices of model and level the agents gave lately, per account and per tool: offered before
    // the new agent has started (its own list comes once it runs).
    for (const o of entries) {
      const opts = o.session.options || [];
      const model = opts.find(isModelOpt);
      const level = opts.find((x) => !isModelOpt(x) && isLevelOpt(x));
      if (!model && !level) { continue; }
      const seen = { model: model ? { current: model.current, choices: model.choices.slice(0, 30) } : null, level: level ? { current: level.current, choices: level.choices.slice(0, 10) } : null };
      this.optionsSeen.set(`a:${o.session.account.id}`, seen);
      this.optionsSeen.set(`t:${o.session.account.tool}`, seen);
    }
    return this.deps.loadAccounts().map((a) => {
      const u = this.deps.usageOf(a);
      const mine = entries.filter((o) => o.session.account.id === a.id);
      const running = mine.filter((o) => ['running', 'permission', 'starting'].includes(o.session.state)).length;
      const said = [...mine.map((o) => (o.session.modelName ? o.session.modelName() : '')), this.deps.lastModel(a.id) || ''].filter((x) => modelOfTool(a.tool, x));
      const fallback = this.deps.defaultModel ? this.deps.defaultModel(a) || '' : '';
      const seen = this.optionsSeen.get(`a:${a.id}`) || this.optionsSeen.get(`t:${a.tool}`) || null;
      const clip = (c) => ({ value: String(c.value).slice(0, 60), name: String(c.name || c.value).slice(0, 40) });
      const choices = seen && seen.model ? seen.model.choices.filter((c) => modelOfTool(a.tool, c.name)).map(clip) : [];
      // A zero balance: the free model the tool offers is what the dialog starts it on (balance.js).
      const free = u.noCredit ? balance.freeModel([{ id: 'model', category: 'model', current: '', choices }], a.tool) : null;
      return {
        id: a.id, tool: a.tool, label: this.deps.accountName(a).slice(0, 40), plan: u.plan, h5: u.h5, week: u.week, windows: (u.windows || []).slice(0, 2),
        opens: u.opens, full: !!u.full, signedIn: u.signedIn, read: u.read !== false, expired: !!u.expired,
        color: HEX.test(a.color || '') ? a.color : this.deps.toolColor(a.tool), running, group: String(a.group || '').replace(/\s+/g, ' ').trim().slice(0, 40),
        model: String(said[0] || fallback).slice(0, 30), modelKnown: !!(said[0] || fallback),
        models: choices.map((c) => (balance.isFreeModel(c) ? { ...c, free: true } : c)), levels: seen && seen.level ? seen.level.choices.map(clip) : [], level: seen && seen.level ? String(seen.level.current || '').slice(0, 60) : '',
        noCredit: !!u.noCredit, balance: String(u.balance || '').slice(0, 80), freeModel: free ? free.value : '',
      };
    }).slice(0, 12);
  }

  /** The accounts' usage was read again: an open dialog's cards follow. */
  accountsChanged() {
    if (!this.newData || !this.newOpen) { return; }
    const accounts = this.accountCards(this.deps.entries());
    this.newData = { ...this.newData, accounts, best: bestAccount(accounts) };
    this.shell.postArea('ajanlar', { op: 'newAccounts', accounts, best: this.newData.best });
  }

  /** Opens the new agent dialog in the shell page; false when the shell cannot show it now. */
  openNew(text) {
    if (!this.shell.panel || !this.shell.drawn().includes(this.shell.area)) { return false; }
    this.newData = this.newAgentData();
    this.newOpen = true;
    this.shell.postArea('ajanlar', { op: 'newAgent', data: this.newData, text: typeof text === 'string' ? text.slice(0, 4000) : '' });
    this.shell.panel.reveal(this.shell.panel.viewColumn, false);
    return true;
  }

  /** Starts the agent the dialog describes, every field checked against what the dialog was offered. */
  async startNew(m) {
    const offered = this.newData || this.newAgentData();
    const account = this.deps.loadAccounts().find((a) => a.id === m.account);
    if (!account) { return { error: 'Hesap seçilmedi.' }; }
    if (m.where && m.where !== 'here') {
      if (!offered.machines.some((x) => x.id === m.where)) { return { error: 'Bilgisayar bulunamadı.' }; }
      this.deps.startThere(m.where);
      return { ok: true };
    }
    // A signed-out account would only fail in its chat: the dialog offers its sign-in instead.
    const u = this.deps.usageOf(account) || {};
    if (u.read !== false && u.signedIn === false) { return { error: 'Bu hesabın oturumu kapalı: önce giriş yap.' }; }
    const places = new Set([...offered.places.map((p) => p.path), ...(this.pickedFolders || [])]);
    let cwd = typeof m.cwd === 'string' && places.has(m.cwd) ? m.cwd : HOME;
    try { if (!fs.statSync(cwd).isDirectory()) { cwd = HOME; } } catch { cwd = HOME; }
    const task = typeof m.task === 'string' ? m.task.trim().slice(0, 20000) : '';
    const files = Array.isArray(m.files) ? m.files.filter((f) => typeof f === 'string' && (this.attached || new Set()).has(f)).slice(0, 20) : [];
    const text = [task, ...files.map((f) => `@${path.relative(cwd, f) || f}`)].filter(Boolean).join(' ');
    let resume = null;
    if (typeof m.resume === 'string' && m.resume) {
      const earlier = this.deps.pastChats([account.id]).find((c) => c.sessionId === m.resume && c.cwd === cwd);
      if (!earlier) { return { error: 'Devam edilecek sohbet bulunamadı.' }; }
      resume = earlier.sessionId;
    }
    if (m.branch && !resume) {
      const branch = String(m.branch);
      if (!/^[A-Za-z0-9][A-Za-z0-9._/-]{0,79}$/.test(branch) || branch.includes('..') || branch.endsWith('/') || branch.endsWith('.lock')) { return { error: 'Dal adı geçersiz.' }; }
      if (branchOf(cwd) === null) { return { error: 'Bu klasörde git yok: yeni worktree açılamaz.' }; }
      try {
        const git = require('../../workitems/git');
        const base = (await git.currentBranch(cwd)) || 'HEAD';
        const wt = await git.ensureWorktree(cwd, git.slug(branch), branch, base);
        this.deps.remember(cwd);
        cwd = wt.worktree;
      } catch (err) { return { error: `Worktree açılamadı: ${String(err && err.message || err).slice(0, 200)}` }; }
    }
    if (resume) {
      const session = await this.deps.resumeChat(account.id, resume, cwd);
      if (session && text) { session.send(text); }
      return { ok: true };
    }
    const taken = new Set(this.deps.entries().map((o) => o.session.nickname));
    const nickname = typeof m.nickname === 'string' && m.nickname === offered.nickname && !taken.has(m.nickname) ? m.nickname : this.deps.nextNickname();
    let session;
    try { session = this.deps.newSession(account, nickname, cwd); } catch (err) { return { error: String(err && err.message || err).slice(0, 300) }; }
    if (cwd !== HOME) { this.deps.remember(cwd); }
    this.deps.openPanel(session);
    const mode = Object.prototype.hasOwnProperty.call(MODES, m.mode) ? m.mode : m.mode === 'auto' ? 'auto' : 'ask';
    // The team: with it off, this agent gets no faustian server (no messages to others, no helpers).
    if (m.team === false) { session.noTeam = true; }
    const card = offered.accounts.find((a) => a.id === account.id) || { models: [], levels: [] };
    const pickOf = (want, list) => (typeof want === 'string' && want ? list.find((c) => c.value === want || c.name === want) || null : null);
    const model = pickOf(m.model, card.models);
    const level = pickOf(m.level, card.levels);
    session.start().then(() => {
      if (mode === 'auto') { session.setAutoApprove(true); } else {
        // The agent's own modes, when it has them (Claude: default, acceptEdits, plan).
        const opt = (session.options || []).find((o) => o.category === 'mode' || o.id === 'mode');
        const want = MODES[mode];
        if (opt && opt.current !== want && opt.choices.some((c) => c.value === want)) { session.setOption(opt.id, want); }
      }
      // The model and level picked, by the agent's own choices (matched by value, else by name).
      for (const [picked, is] of [[model, isModelOpt], [level, (o) => !isModelOpt(o) && isLevelOpt(o)]]) {
        const opt = picked && (session.options || []).find(is);
        const choice = opt && (opt.choices.find((c) => c.value === picked.value) || opt.choices.find((c) => c.name === picked.name));
        if (choice && opt.current !== choice.value) { session.setOption(opt.id, choice.value); }
      }
      if (text) { session.send(text); }
    }, (err) => this.log('shell new agent failed', { error: String(err && err.message || err) }));
    this.log('shell new agent', { account: account.id, place: cwd === HOME ? 'home' : 'folder', mode, files: files.length, model: !!model, level: !!level, team: m.team !== false });
    return { ok: true };
  }

  // ------------------------------------------------------------------ the page's messages

  onMessage(m) {
    if (!m || typeof m !== 'object') { return; }
    const held = (id) => (typeof id === 'string' ? this.hosts.get(id) : null);
    switch (m.op) {
      case 'frame': {
        // The page makes a chat's frame: only for a chat the shell holds.
        const host = held(m.chat);
        if (!host) { return; }
        this.framesAsked.add(host.id);
        this.shell.postArea('ajanlar', this.frameOf(host.id));
        return;
      }
      case 'chatMsg': {
        const host = held(m.id);
        // The shell's own buttons in the chat: undo a change, open a file at a line in Kod.
        if (host && validSkinMsg(m.msg)) {
          if (m.msg.type === 'revert') { this.revert(host, m.msg.item, m.msg.index).then((r) => { if (r && r.error) { vscode.window.showWarningMessage(r.error); } }, () => {}); return; }
          this.openFile(host.id, m.msg.path, m.msg.line);
          return;
        }
        if (!host || !validChatMsg(m.msg)) { this.log('shell chat message dropped', { type: String(m.msg && m.msg.type).slice(0, 30) }); return; }
        const msg = m.msg;
        if (msg.type === 'showSubagent') { this.show(host, true); this.shell.postArea('ajanlar', { op: 'rightTab', tab: 'subs' }); return; }
        // A file or a diff opens in Kod, beside the code.
        if (msg.type === 'openFile' || msg.type === 'openDiff') { this.shell.setArea('kod').then(() => host.receive(msg)); return; }
        host.receive(msg);
        return;
      }
      case 'show': { const host = held(m.chat); if (host) { this.show(host, true); } return; }
      // A chat's mark (chatflags.js): the star (Takip et) or the flag (Önemli), from its row or its head.
      case 'flag': {
        const host = held(m.chat);
        const e = host && this.entry(host.id);
        if (!e || !['starred', 'important'].includes(m.flag) || typeof m.on !== 'boolean' || !this.deps.setChatFlag) { return; }
        this.deps.setChatFlag(e.session, m.flag, m.on);
        return;
      }
      case 'close': {
        // A chat whose agent is at work closes only once the user said "Durdur ve kapat" (stop):
        // the page asks, and asks again here when the chat started working after it was drawn.
        const host = held(m.chat);
        if (!host) { return; }
        const e = this.entry(host.id);
        if (e && AT_WORK.includes(e.session.state) && m.stop !== true) {
          this.shell.postArea('ajanlar', { op: 'askClose', id: host.id, name: String(e.session.nickname || '').slice(0, 60) });
          return;
        }
        if (e && m.stop === true) { this.log('shell chat stopped and closed', { state: e.session.state }); }
        host.dispose();
        return;
      }
      // Text copied in a frame of the page that has no way to the editor (the review's document); said in the status bar.
      case 'copy': if (str(m.text, MAX.text) && m.text) { vscode.env.clipboard.writeText(m.text); vscode.window.setStatusBarMessage('Panoya kopyalandı', 2000); } return;
      case 'route': {
        if (!ROUTES.includes(m.route)) { return; }
        if (m.route === 'review') { if (!held(m.chat)) { return; } this.reviewId = m.chat; }
        this.route = m.route;
        this.shell.refresh();
        if (this.pv) { this.pv.viewChanged(); }
        return;
      }
      // The preview's page in the right column (shell/preview.js checks what it passes on).
      case 'pv': if (this.pv) { this.pv.receive(m.msg); } return;
      case 'act': this.act(m); return;
      case 'preview': {
        const host = held(m.chat);
        if (!host || typeof m.path !== 'string') { return; }
        const p = this.previewOf(host.id, m.path, m.raw === true);
        if (p) { this.shell.postArea('ajanlar', { op: 'preview', chat: host.id, ...p }); }
        return;
      }
      case 'openFile': this.openFile(m.chat, m.path); return;
      case 'reviewSend': {
        const entry = held(m.chat) && this.entry(m.chat);
        if (!entry || !str(m.text, MAX.text) || !m.text.trim()) { return; }
        entry.session.send(m.text.trim());
        this.show(held(m.chat), true);
        return;
      }
      case 'reviewDecide': {
        const entry = held(m.chat) && this.entry(m.chat);
        const b = entry && this.bindingOf(entry.session);
        if (!b || !['accept', 'reopen'].includes(m.decision) || !this.deps.itemAct) { return; }
        this.deps.itemAct(m.decision, { p: b.p, it: b.it, comment: str(m.text, MAX.text) && m.text.trim() ? m.text.trim() : undefined });
        return;
      }
      case 'historyDays': if ([1, 7, 30].includes(m.days)) { this.history.days = m.days; this.history.cache = null; this.shell.refresh(); } return;
      case 'historyPick': if (str(m.id)) { this.history.pick = m.id; this.shell.refresh(); } return;
      case 'resume': case 'resumeOther': {
        const c = this.history.cache && this.history.cache.chats.find((x) => x.id === m.id);
        if (!c) { return; }
        const cwd = c.cwd.replace(/^~/, HOME);
        if (m.op === 'resume') { this.deps.resumeChat(c.account, c.id, cwd); } else { this.deps.resumeWithOther(c.account, c.id, cwd); }
        return;
      }
      case 'saveJob': vscode.commands.executeCommand('faustian.jobs.new', this.jobDraft(m) || undefined); return;
      case 'newAgent': this.openNew(typeof m.text === 'string' ? m.text : ''); return;
      case 'newEarlier': {
        if (!str(m.account) || !str(m.cwd, 4096)) { return; }
        const cwd = m.cwd || HOME;
        const list = this.deps.pastChats([m.account]).filter((c) => c.cwd === cwd).slice(0, 20).map((c) => ({ id: c.sessionId, title: String(c.title || 'Adsız sohbet').slice(0, 80), at: c.updatedAt || 0 }));
        this.shell.postArea('ajanlar', { op: 'newEarlier', account: m.account, cwd: m.cwd, list });
        return;
      }
      case 'newClosed': this.newOpen = false; return;
      case 'newAttach': this.pickFiles(); return;
      case 'newFolder': this.pickFolder(); return;
      case 'newSignIn': {
        const account = str(m.account) && this.deps.loadAccounts().find((a) => a.id === m.account);
        if (account && this.deps.signIn) { this.deps.signIn(account); }
        return;
      }
      case 'newStart': this.startNew(m).then((r) => this.shell.postArea('ajanlar', { op: 'newDone', ...r }), (err) => this.shell.postArea('ajanlar', { op: 'newDone', error: String(err && err.message || err).slice(0, 300) })); return;
      default:
    }
  }

  /**
   * "İş olarak kaydet": what the job starts from, so its steps are not asked again. From the new agent
   * dialog its task, account and folder (only a folder it offered); from the history the chosen past
   * chat's account, folder and first message. null when there is nothing of it.
   */
  jobDraft(m) {
    if (typeof m.id === 'string') {
      const c = this.history.cache && this.history.cache.chats.find((x) => x.id === m.id);
      if (!c) { return null; }
      let first = '';
      try { first = this.deps.firstMessage(c.account, c.id) || ''; } catch { /* unreadable */ }
      if (!first && this.deps.chatNotes) { const note = this.deps.chatNotes().get(c.id); first = (note && note.first) || ''; }
      return { nickname: c.title !== 'Adsız sohbet' ? c.title : c.name, accountId: c.account, cwd: c.cwd.replace(/^~/, HOME), prompt: String(first).slice(0, 20000) };
    }
    const account = str(m.account) ? this.deps.loadAccounts().find((a) => a.id === m.account) : null;
    const offered = this.newData ? [...this.newData.places.map((p) => p.path), ...(this.pickedFolders || [])] : [];
    const cwd = typeof m.cwd === 'string' && offered.includes(m.cwd) ? m.cwd : m.cwd == null && account ? HOME : '';
    const prompt = typeof m.task === 'string' ? m.task.trim().slice(0, 20000) : '';
    if (!account && !prompt) { return null; }
    return { nickname: this.newData ? this.newData.nickname : '', accountId: account ? account.id : '', cwd, prompt };
  }

  async pickFiles() {
    const uris = await vscode.window.showOpenDialog({ canSelectMany: true, openLabel: 'Ekle' });
    if (!uris) { return; }
    this.attached = this.attached || new Set();
    const files = uris.map((u) => u.fsPath).slice(0, 20);
    for (const f of files) { this.attached.add(f); }
    this.shell.postArea('ajanlar', { op: 'newFiles', files: files.map((f) => ({ path: f, name: path.basename(f).slice(0, 60) })) });
  }

  async pickFolder() {
    const uris = await vscode.window.showOpenDialog({ canSelectFolders: true, canSelectFiles: false, openLabel: 'Seç' });
    if (!uris || !uris[0]) { return; }
    const dir = uris[0].fsPath;
    this.pickedFolders = [...(this.pickedFolders || []), dir].slice(-10);
    const branch = branchOf(dir);
    this.shell.postArea('ajanlar', { op: 'newPlace', place: { path: dir, name: path.basename(dir).slice(0, 40), shown: dir.replace(HOME, '~').slice(-80), branch, agents: this.deps.entries().filter((o) => o.session.cwd === dir).length } });
  }

  /** The buttons of the chat head and the right column: hand over, open in Kod, review the changes. */
  async act(m) {
    const host = typeof m.chat === 'string' ? this.hosts.get(m.chat) : null;
    const entry = host && this.entry(host.id);
    if (!entry) { return; }
    if (m.act === 'handover') { this.deps.pickHandOver(entry.session); return; }
    // "Devam et" on a chat that stopped half way (chatoutcome.js).
    if (m.act === 'continue' && this.deps.continueChat) { this.deps.continueChat(entry.session); return; }
    if (m.act === 'openCode') {
      const first = this.changesOf(entry.session)[0];
      await this.shell.setArea('kod');
      if (first) { this.deps.showFile(first.path); }
      return;
    }
    if (m.act === 'reviewAll') { this.reviewId = host.id; this.route = 'review'; this.shell.refresh(); }
  }

  /** "Kodda aç" on a file of the shown chat: only a file this chat made, showed or changed. */
  async openFile(chatId, file, line) {
    const entry = typeof chatId === 'string' && this.hosts.has(chatId) ? this.entry(chatId) : null;
    if (!entry || typeof file !== 'string') { return; }
    const ss = entry.session;
    const full = path.isAbsolute(file) ? file : path.join(ss.cwd, file);
    if (!entry.files.includes(full) && !this.changesOf(ss).some((c) => c.path === full)) { return; }
    await this.shell.setArea('kod');
    this.deps.showFile(full, Number.isInteger(line) && line > 0 ? line : undefined);
  }

  /** A file of a chat for the right column's preview: Markdown as HTML (shown without scripts), images as data, text as text. */
  previewOf(chatId, file, raw) {
    const entry = this.entry(chatId);
    if (!entry || !(entry.files.includes(file) || this.changesOf(entry.session).some((c) => c.path === file))) { return null; }
    if (entry.files.includes(file)) { entry.select = file; }
    const ext = path.extname(file).slice(1).toLowerCase();
    let size = 0;
    try { size = fs.statSync(file).size; } catch { return { path: file, kind: 'gone' }; }
    if (raw) { try { return { path: file, kind: 'text', raw: true, text: readStart(file, 60000) }; } catch { return { path: file, kind: 'gone' }; } }
    if (IMG[ext]) { return size < 4e6 ? { path: file, kind: 'image', data: `data:${IMG[ext]};base64,${fs.readFileSync(file).toString('base64')}` } : { path: file, kind: 'big' }; }
    if (ext === 'md') { return size < 4e5 ? { path: file, kind: 'md', html: this.markdownHtml(fs.readFileSync(file, 'utf8')) } : { path: file, kind: 'big' }; }
    if (['csv', 'tsv'].includes(ext)) { return { path: file, kind: ext, text: readStart(file, 60000) }; }
    if (size < 4e5) { try { const head = readStart(file, 60000); if (!head.slice(0, 8000).includes('\u0000')) { return { path: file, kind: 'text', text: head }; } } catch { /* unreadable */ } }
    return { path: file, kind: 'other', ext: ext.slice(0, 6) };
  }

  /** Markdown made into HTML here with the chat's own renderer (media/md.js, run in a bare context). */
  markdownHtml(text) {
    if (!this.mdRender) {
      const sandbox = { window: {} };
      require('vm').runInNewContext(fs.readFileSync(path.join(this.media, 'md.js'), 'utf8'), sandbox);
      const m = sandbox.window.FaustianMarkdown;
      this.mdRender = typeof m === 'function' ? m : (m && (m.markdown || m.render)) || (() => '');
    }
    return String(this.mdRender(text));
  }
}

module.exports = { register, validChatMsg, validSkinMsg, modelOfTool, bestAccount, lineCounts, diffLines, branchOf, ChatHost, Ajanlar };
