// The preview panel: one tab beside the chats that shows the files produced by the agent of the
// chat in front. Every chat keeps its own list; switching chats switches what the panel shows.
const vscode = require('vscode');
const fs = require('fs');
const os = require('os');
const path = require('path');
const { readTable } = require('./tables');
const i18n = require('./i18n');
const htmlserve = require('./htmlserve');
const hub = require('./remote/client');
const ios = require('./devices/ios');
const web = require('./previewbrowser');
const { sessionOf } = require('./agentbrowser');

const HOME = os.homedir();
const IMAGES = new Set(['.png', '.jpg', '.jpeg', '.gif', '.webp', '.svg']);
const TABLES = new Set(['.xlsx', '.xlsm', '.csv', '.tsv']);
const TEXT_LIMIT = 400 * 1024;

/** True for a web address shown in the panel instead of a file. */
const isWeb = (item) => /^https?:\/\//i.test(item);

/** The kind of preview a file gets. */
function kindOf(file) {
  if (isWeb(file)) { return 'web'; }
  const ext = path.extname(file).toLowerCase();
  if (IMAGES.has(ext)) { return 'image'; }
  if (ext === '.pdf') { return 'pdf'; }
  if (TABLES.has(ext)) { return 'table'; }
  if (ext === '.md' || ext === '.markdown') { return 'markdown'; }
  return 'text';
}

/** The text of a file, or `null` when it is too large or not text. */
function readText(file, limit = TEXT_LIMIT) {
  try {
    if (fs.statSync(file).size > limit) { return null; }
    const text = fs.readFileSync(file, 'utf8');
    return text.includes('\u0000') ? null : text;
  } catch {
    return null;
  }
}

class PreviewPanel {
  /**
   * @param {vscode.Uri} root Extension root.
   * @param {(file: string, viewColumn: number) => void} openFile Opens a file in its full viewer.
   * @param {(...parts: any[]) => void} log
   * @param {(m: {type: string, chat: string}) => void} act Asks the chat shown to open a file or a
   *   diff of its subagent, or tells it which file or subagent was picked.
   */
  constructor(root, openFile, log, act) {
    this.root = root;
    this.openFile = openFile;
    this.log = log;
    this.act = act;
    /** What the subagent shown last looked like, so an unchanged one is not sent again. */
    this.subMark = '';
    this.panel = null;
    this.ready = false;
    /** What is shown: the chat, its files (newest first) and the subagent picked in it. */
    this.current = { chat: null, files: [], select: null, sub: null };
    /**
     * The running devices (from the hub's device service), shown as cards after the files, and the
     * runs of the chat's folder. A picked device's screen streams from the hub while the panel is
     * in sight; the hub sends a new frame each time the page says it has shown the last one.
     */
    this.sims = [];
    this.runs = new Map();
    /** The device whose frames this panel receives, and its newest frame (for Save). */
    this.streaming = null;
    this.lastFrame = null;
    this.lastFrameDevice = null;
    /** Set by devicesui.js: the device toolbar's actions (appearance, link, location…). */
    this.deviceAction = null;
    hub.devEvents.on('devEvent', (m) => this.onDeviceEvent(m));
    hub.devEvents.on('devFrame', (m) => this.onFrame(m));
    hub.devEvents.on('connected', () => { if (this.panel && this.panel.visible) { hub.devSend({ t: 'devList', on: true }); } if (this.streaming) { hub.devSend({ t: 'devWatch', device: this.streaming, on: true }); } });
    /**
     * Cards another part of Faustian adds after the files, in every chat's strip (Docker logs and
     * inspect views, keys starting with `dk:`): `{cards(), open(key, post), close(), message(m)}`.
     */
    this.extra = null;
    /**
     * Set by extension.js: each chat's browser cards (previewbrowser.js), and what puts a card's
     * screenshot into the chat shown: `(chatId, name, base64) => void`.
     */
    this.browsers = null;
    this.onShot = null;
    /**
     * Set by extension.js: what the user's "Stop agent" on an agent's card does
     * (`(chat, id) => void`, agentbrowser.js).
     */
    this.onAgentStop = null;
    /**
     * Set by extension.js: where the page goes instead of a tab of its own, or null for a tab. With
     * the shell on, it is Ajanlar's right column (shell/preview.js): an object with what this class
     * uses of a WebviewPanel.
     * @type {(() => any)|null}
     */
    this.surface = null;
    /** Whether the page reached the editor's browser: null until it says, then true or false. */
    this.bridge = null;
    /** Agents' steps handed to the editor's browser, waiting for its answer: id → done. */
    this.agentWaits = new Map();
  }

  /**
   * Makes sure the page is there and has reached the editor's browser, for an agent's step: opens
   * the panel when it is not open (beside the chat in front, or in the active column).
   * @returns {Promise<string>} '' when ready, else why not.
   */
  async browserBridge(column) {
    if (!this.panel) { this.openPanel(column); }
    for (let i = 0; i < 100 && (!this.ready || this.bridge === null); i++) { await new Promise((r) => setTimeout(r, 100)); }
    if (!this.panel || !this.ready) { return 'the preview did not open'; }
    return this.bridge ? '' : 'this build of Faustian has no integrated browser for agents';
  }

  /**
   * Hands an agent's step to the editor's browser (build/frame/faustian-browser.js) through the page.
   * @returns {Promise<{ok: boolean, data?: any, error?: string}>}
   */
  relayAgent(step, timeout = 60000) {
    if (!this.panel || !this.ready) { return Promise.resolve({ ok: false, error: 'the preview is not open' }); }
    const rid = `ar-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 10)}`;
    return new Promise((resolve) => {
      const timer = setTimeout(() => { this.agentWaits.delete(rid); resolve({ ok: false, error: 'the browser did not answer in time' }); }, timeout);
      this.agentWaits.set(rid, (answer) => { clearTimeout(timer); this.agentWaits.delete(rid); resolve(answer); });
      this.panel.webview.postMessage({ type: 'browserAgent', rid, ...step });
    });
  }

  /** The editor's browser answered an agent's step. */
  agentDone(m) {
    const done = this.agentWaits.get(String(m.rid));
    if (!done) { return; }
    done(m.ok === true ? { ok: true, data: m.data && typeof m.data === 'object' ? m.data : {} } : { ok: false, error: String(m.error || 'the browser failed').slice(0, 500) });
  }

  /** The chat shown, as the browser cards know it. */
  browserChat() {
    const c = this.current.chat;
    return c && c.id ? { id: c.id, sessionId: c.sessionId || '' } : null;
  }

  /**
   * Shows a web address in a browser card of a chat (a link opened in the preview): the card that
   * shows it already, or a new one.
   * @returns {string|null} The card's key; null when the chat has no room for another.
   */
  openBrowser(chat, url) {
    if (!this.browsers || !chat || !web.isWebAddress(url)) { return null; }
    const key = this.browsers.add(chat, url);
    if (!key) { vscode.window.showWarningMessage(i18n.t('browserTooMany')); }
    return key;
  }

  /** What a browser card of the page asks: a new card, an address, a screenshot… */
  browserMessage(m) {
    if (!this.browsers) { return; }
    // With no chat shown (the panel opened for an agent's page), a card's page still reports for its chat.
    const chat = this.browserChat() || { id: '', sessionId: '' };
    const id = web.idOf(m.key);
    const select = (key) => { if (!key) { return; } this.current.select = key; if (this.act) { this.act({ type: 'select', chat: chat.id, file: key }); } this.post(); };
    // A card's page reports for the chat the card is in, which is not always the chat shown (an
    // agent's page in a chat behind).
    const owner = (cardId) => (cardId && this.browsers.chatOf(cardId)) || chat.id;
    if (m.type === 'browserNew') {
      if (!chat.id) { return; }
      const key = this.browsers.add(chat, '');
      if (!key) { vscode.window.showWarningMessage(i18n.t('browserTooMany')); return; }
      select(key);
    } else if (m.type === 'browserPopup') {
      // A page a card opened (a popup, a sign-in window): a card of its own, already loaded, in the
      // chat of the card that opened it; an agent's page opens an agent's card.
      const parentId = /^[A-Za-z0-9-]{8,64}$/.test(String(m.parent)) ? String(m.parent) : '';
      const chatId = owner(parentId);
      const parent = parentId ? this.browsers.find(chatId, parentId) : null;
      const target = chatId === chat.id ? chat : { id: chatId };
      const key = chatId && /^[A-Za-z0-9-]{8,64}$/.test(String(m.id)) ? this.browsers.add(target, web.isWebAddress(m.url) ? m.url : '', String(m.id), { agent: !!(parent && parent.agent && !parent.stopped) }) : null;
      if (!key) { this.panel.webview.postMessage({ type: 'browserDrop', id: String(m.id) }); return; }
      if (chatId === chat.id) { select(key); }
    } else if (m.type === 'browserGo' && id) {
      const engine = vscode.workspace.getConfiguration('workbench.browser').get('searchEngine');
      const url = web.toAddress(m.input, engine);
      if (!url) { vscode.window.setStatusBarMessage(i18n.t('browserBadAddress', String(m.input || '').slice(0, 80)), 5000); return; }
      this.browsers.update(owner(id), id, url, '');
      this.panel.webview.postMessage({ type: 'browserNav', key: m.key, url });
    } else if (m.type === 'browserState' && id) {
      this.browsers.update(owner(id), id, m.url, m.title);
    } else if (m.type === 'browserAgentStop' && id) {
      if (this.onAgentStop) { this.onAgentStop({ id: owner(id) }, id); }
    } else if (m.type === 'browserClose' && id) {
      const chatId = owner(id);
      if (chatId !== chat.id) { if (this.browsers.remove(chatId, id)) { this.post(); } return; }
      const keys = this.browsers.list(chat).map((c) => web.keyOf(c.id));
      const at = keys.indexOf(m.key);
      if (!this.browsers.remove(chat.id, id)) { return; }
      if (this.current.select === m.key) {
        const rest = keys.filter((k) => k !== m.key);
        this.current.select = rest[Math.min(at, rest.length - 1)] || this.current.files[0] || null;
        if (this.act) { this.act({ type: 'select', chat: chat.id, file: this.current.select }); }
      }
      this.post();
    } else if (m.type === 'browserExternal' && web.isWebAddress(m.url)) {
      require('./browser').openUsual(m.url);
    } else if (m.type === 'browserCopy' && web.isWebAddress(m.url)) {
      vscode.env.clipboard.writeText(m.url).then(() => vscode.window.setStatusBarMessage(i18n.t('linkCopied'), 2000));
    } else if (m.type === 'browserShot' && typeof m.data === 'string' && m.data.length < 40 * 1024 * 1024) {
      const name = web.shotName(m.title, m.url);
      if (this.onShot && this.onShot(owner(id), name, m.data)) { return; }
      const target = path.join(HOME, 'Desktop', name);
      try {
        fs.writeFileSync(target, Buffer.from(m.data, 'base64'));
        vscode.window.setStatusBarMessage(i18n.t('browserShotSaved', name), 5000);
      } catch (err) {
        vscode.window.showWarningMessage(i18n.t('browserShotFailed', String(err.message || err)));
      }
    } else if (m.type === 'browserShotFailed') {
      vscode.window.showWarningMessage(i18n.t('browserShotFailed', String(m.error || '').slice(0, 200)));
    }
  }

  /** Sets the device list ahead of the hub's next one, so a device can be shown at once. */
  setSims(list) {
    this.sims = list.filter((d) => d.state === 'booted').map((d) => ({ udid: d.id, name: d.name, runtime: d.runtime, platform: d.platform }));
  }

  onDeviceEvent(m) {
    if (m.kind === 'list' && Array.isArray(m.list)) {
      const next = m.list.filter((d) => d.state === 'booted').map((d) => ({ udid: d.id, name: d.name, runtime: d.runtime, platform: d.platform }));
      if (JSON.stringify(next) === JSON.stringify(this.sims)) { return; }
      this.sims = next;
      this.post();
    } else if (m.kind === 'run' && m.run) {
      const before = this.runs.get(m.run.id);
      this.runs.set(m.run.id, m.run);
      if (!this.panel || !this.ready) { return; }
      if (!before) { this.post(); return; }
      this.panel.webview.postMessage({ type: 'run', run: { ...m.run, key: `run:${m.run.id}` } });
    }
  }

  /** Keeps the list of running devices fresh while the panel is in sight, and only then. */
  watchSims() {
    const sync = () => {
      const on = !!(this.panel && this.panel.visible);
      hub.devSend({ t: 'devList', on });
      // A hidden panel takes no frames; it asks again when it is back.
      if (this.streaming) { hub.devSend({ t: 'devWatch', device: this.streaming, on }); }
    };
    sync();
    this.panel.onDidChangeViewState(sync);
    hub.devCall('runs.list', {}, { timeout: 10000 }).then((data) => { for (const r of data.runs || []) { this.runs.set(r.id, r); } this.post(); }).catch(() => {});
  }

  /** Streams a device's screen from the hub. */
  startStream(udid) {
    if (this.streaming === udid) { return; }
    this.stopStream();
    this.streaming = udid;
    if (this.panel && this.panel.visible) { hub.devSend({ t: 'devWatch', device: udid, on: true }); }
  }

  stopStream() {
    if (this.streaming) { hub.devSend({ t: 'devWatch', device: this.streaming, on: false }); }
    this.streaming = null;
  }

  onFrame(m) {
    if (!this.panel || m.device !== this.streaming) { return; }
    this.lastFrame = m.jpeg;
    this.lastFrameDevice = m.device;
    this.panel.webview.postMessage({ type: 'frame', device: m.device, src: `data:image/${m.jpeg.startsWith('iVBOR') ? 'png' : 'jpeg'};base64,${m.jpeg}` });
  }

  /** The device of the card shown: a device card, or the device of a run card. */
  shownDevice() {
    const key = this.current.select || '';
    if (key.startsWith('sim:')) { return key.slice(4); }
    if (key.startsWith('run:')) { const r = this.runs.get(key.slice(4)); return r ? r.device.id : null; }
    return null;
  }

  /** What the page asks of the device shown: a touch, a swipe, typing, the home button. */
  async simInput(m) {
    const key = this.current.select || '';
    if (m.file !== key) { return; }
    const udid = this.shownDevice();
    if (!udid) { return; }
    const a = Array.isArray(m.a) ? m.a.map(Number) : [];
    const input = (args) => hub.devCall('device.input', { device: udid, ...args }, { timeout: 30000 });
    try {
      if (m.type === 'simTap' && a.length === 2) { await input({ action: 'tap', x: a[0], y: a[1] }); }
      else if (m.type === 'simSwipe' && a.length === 4) { await input({ action: 'swipe', x: a[0], y: a[1], x2: a[2], y2: a[3] }); }
      else if (m.type === 'simText' && typeof m.text === 'string' && m.text) { await input({ action: 'text', text: m.text }); }
      else if (m.type === 'simKey') { await input({ action: 'key', key: String(m.key) }); }
      else if (m.type === 'simHome') { await input({ action: 'home' }); }
    } catch (err) {
      this.log('simulator input failed', { type: m.type, error: String(err && err.message || err).slice(0, 300) });
      vscode.window.setStatusBarMessage(i18n.t('simFailed', String(err && err.message || err).split('\n')[0].slice(0, 120)), 5000);
    }
  }

  /** Keeps the picture shown last on the Desktop. */
  saveFrame() {
    if (!this.lastFrame || this.lastFrameDevice !== this.shownDevice()) { return; }
    const sim = this.sims.find((s) => s.udid === this.lastFrameDevice);
    const d = new Date();
    const two = (n) => String(n).padStart(2, '0');
    const stamp = `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())} ${two(d.getHours())}.${two(d.getMinutes())}.${two(d.getSeconds())}`;
    const name = `${(sim ? sim.name : 'Simulator').replace(/[/\\:]/g, '-')} ${stamp}.jpg`;
    const target = path.join(HOME, 'Desktop', name);
    try {
      fs.writeFileSync(target, Buffer.from(this.lastFrame, 'base64'));
      vscode.window.setStatusBarMessage(i18n.t('simSaved', name), 5000);
    } catch (err) {
      vscode.window.showWarningMessage(String(err.message || err));
    }
  }

  /**
   * Shows a chat's files. The tab is created beside the chat the first time there is something to
   * show; after that it is only updated, so switching chats never opens or closes tabs.
   * @param {{title: string, color: string}} chat
   * @param {string[]} files Newest first.
   * @param {number} chatColumn Editor column of the chat.
   * @param {string} [select] File to show (or `sub:<id>` for the subagent); the newest when left out.
   * @param {object} [sub] The chat's subagent to show, live (a transcript item).
   */
  show(chat, files, chatColumn, select, sub) {
    this.current = { chat, files, select: select || files[0] || (sub ? `sub:${sub.id}` : null), sub: sub || null };
    this.subMark = '';
    // In the shell's column the preview is always there (its "+ Browser" too): it is made at once.
    if (!this.panel && this.surface && this.surface()) { this.openPanel(); return; }
    if (!this.panel) {
      const browsers = this.browsers && chat && chat.id ? this.browsers.list({ id: chat.id, sessionId: chat.sessionId }).length : 0;
      if (!files.length && !sub && !browsers && !/^(sim|run|dk|web):/.test(String(this.current.select || ''))) { return; }
      this.openPanel((chatColumn || 1) + 1);
      return;
    }
    this.allow();
    this.post();
  }

  /**
   * A chat was closed: when the preview showed it, it shows no chat now (not the closed chat's files),
   * still watching a device, run or Docker card picked in it. Another chat in front shows itself after.
   */
  forgetChat(id) {
    if (!id || !this.current.chat || this.current.chat.id !== id) { return; }
    const keep = /^(sim|run|dk):/.test(String(this.current.select || '')) ? this.current.select : null;
    this.current = { chat: null, files: [], select: keep, sub: null };
    this.subMark = '';
    if (this.panel) { this.post(); }
  }

  /** Creates the tab (in `column`), showing what `current` holds. */
  openPanel(column) {
    if (this.panel) { return; }
    const surface = this.surface ? this.surface() : null;
    this.panel = surface || vscode.window.createWebviewPanel('faustianPreview', i18n.t('previewTitle'), { viewColumn: column || vscode.ViewColumn.Beside, preserveFocus: true }, { enableScripts: true, retainContextWhenHidden: true });
    this.panel.iconPath = new vscode.ThemeIcon('eye');
    this.panel.webview.onDidReceiveMessage((m) => this.receive(m));
    this.panel.onDidDispose(() => {
      this.stopStream(); hub.devSend({ t: 'devList', on: false }); this.panel = null; this.ready = false; this.bridge = null;
      for (const done of [...this.agentWaits.values()]) { done({ ok: false, error: 'the preview was closed' }); }
    });
    this.watchSims();
    this.allow();
    this.panel.webview.html = this.html(this.panel.webview);
  }

  /** Brings the tab to the front of its group without taking the focus from the chat. */
  reveal() {
    if (this.panel && !this.panel.visible) { this.panel.reveal(this.panel.viewColumn, true); }
  }

  /**
   * A subagent of the chat shown changed: the page redraws it when it is the one picked. Unchanged
   * subagents are not sent again.
   */
  updateSub(chatId, sub) {
    if (!this.panel || !this.ready || !sub || !this.current.chat || this.current.chat.id !== chatId) { return; }
    const last = sub.tools[sub.tools.length - 1];
    const mark = [sub.id, sub.state, sub.stopReason, sub.title, sub.prompt.length, sub.report.length, sub.tools.length, sub.tools.filter((x) => x.status === 'completed' || x.status === 'failed').length, last && last.status, last && (last.output || '').length, last && last.diffs.length].join('|');
    if (mark === this.subMark) { return; }
    this.subMark = mark;
    this.current.sub = sub;
    this.panel.webview.postMessage({ type: 'sub', sub });
  }

  receive(m) {
    const chat = this.current.chat && this.current.chat.id;
    if (m.type === 'ready') { this.ready = true; this.post(); }
    else if (m.type === 'browserReady') { this.bridge = m.ok === true; }
    else if (m.type === 'browserAgentDone') { this.agentDone(m); }
    else if (this.extra && /^docker[A-Z]/.test(String(m.type))) { this.extra.message(m); }
    else if (m.type === 'select') {
      if (this.act && chat) { this.act({ type: 'select', chat, file: m.file }); }
      this.sendContent(m.file);
    }
    else if (m.type === 'htmlPage') { this.sendPage(String(m.file || '')); }
    else if (m.type === 'frameShown') { if (this.streaming) { hub.devSend({ t: 'devAck', device: this.streaming }); } }
    else if (['simTap', 'simSwipe', 'simText', 'simKey', 'simHome'].includes(m.type)) { this.simInput(m); }
    else if (m.type === 'simSave') { this.saveFrame(); }
    else if (m.type === 'simAction' && this.deviceAction) { const d = this.shownDevice(); if (d) { this.deviceAction(d, String(m.action), this.runs.get(String(this.current.select || '').slice(4))); } }
    else if (m.type === 'runAction' && this.deviceAction) { const r = this.runs.get(String(m.run)); if (r) { this.deviceAction(r.device.id, `run.${m.action}`, r, m); } }
    else if (m.type === 'open' && String(m.file).startsWith('sim:')) { require('./devicesui').front(String(m.file).slice(4)); }
    else if (m.type === 'open' && String(m.file).startsWith('run:')) { const r = this.runs.get(String(m.file).slice(4)); if (r && this.deviceAction) { this.deviceAction(r.device.id, 'run.log', r); } }
    else if ((m.type === 'openFile' || m.type === 'openDiff') && this.act && chat) { this.act({ ...m, chat }); }
    else if (m.type === 'open' && isWeb(m.file)) { require('./browser').openUsual(m.file); }
    else if (m.type === 'open') { this.openFile(m.file, this.panel.viewColumn); }
    else if (/^browser[A-Z]/.test(String(m.type))) { this.browserMessage(m); }
    else if (m.type === 'rendered') { this.log('preview rendered', m); }
  }

  /** Lets the page load the files it shows (by their folders) and its own scripts. */
  allow() {
    const folders = [...new Set(this.current.files.filter((f) => !isWeb(f)).map((f) => path.dirname(f)))].map((d) => vscode.Uri.file(d));
    this.panel.webview.options = { enableScripts: true, localResourceRoots: [vscode.Uri.joinPath(this.root, 'media'), ...folders] };
  }

  /**
   * Address of a file for the page; the modified time makes a rewritten file show its new content.
   * @param {boolean} [thumb] for a card of the strip
   */
  src(file, thumb) {
    // The shell's page cannot be given the files' folders (that would load it again): it gets data.
    if (typeof this.panel.dataSrc === 'function') { return this.panel.dataSrc(file, !!thumb); }
    let version = 0;
    try { version = Math.round(fs.statSync(file).mtimeMs); } catch { /* shown as missing by the page */ }
    return `${this.panel.webview.asWebviewUri(vscode.Uri.file(file))}?v=${version}`;
  }

  /** Sends the list of files with what the strip needs: a small image or the first lines of text. */
  post() {
    if (!this.panel || !this.ready) { return; }
    const files = this.current.files.filter((f) => isWeb(f) || fs.existsSync(f)).map((file) => {
      const kind = kindOf(file);
      if (kind === 'web') {
        let u = null;
        try { u = new URL(file); } catch { /* shown as given */ }
        return { path: file, name: u ? (u.host + u.pathname).replace(/\/$/, '') : file, ext: '', where: u ? u.host : '', host: u ? u.host : '', kind };
      }
      const card = { path: file, name: path.basename(file), ext: path.extname(file).toLowerCase(), where: path.dirname(file).replace(HOME, '~'), kind };
      if (kind === 'image') { card.src = this.src(file, true); }
      else if (kind === 'text' || kind === 'markdown') { card.text = (readText(file) || '').split('\n').slice(0, 14).map((l) => l.slice(0, 60)).join('\n'); }
      return card;
    });
    const sims = this.sims.map((s) => ({ ...s, key: `sim:${s.udid}` }));
    // The runs of the chat's folder, newest first; a run another folder started is not shown here.
    const folder = this.current.chat && this.current.chat.cwd;
    const runs = [...this.runs.values()].filter((r) => !folder || require('./platform').isInside(r.folder, folder)).sort((a, b) => b.startedAt - a.startedAt).slice(0, 4).map((r) => ({ ...r, key: `run:${r.id}` }));
    const docker = this.extra ? this.extra.cards() : [];
    const chat = this.browserChat();
    const browsers = this.browsers && chat ? this.browsers.list(chat).map((c) => ({ key: web.keyOf(c.id), id: c.id, url: c.url, title: c.title, ...(c.agent ? { agent: sessionOf(chat.id), stopped: !!c.stopped } : {}) })) : [];
    this.panel.webview.postMessage({ type: 'state', chat: this.current.chat, files, select: this.current.select, sub: this.current.sub, sims, runs, docker, browsers });
  }

  /**
   * An HTML file as a page (the panel's Preview button): served from this computer only
   * (htmlserve.js), so its scripts run and the files beside it load, as in a browser.
   */
  async sendPage(file) {
    if (!this.panel || !this.current.files.includes(file) || !htmlserve.isPage(file)) { return; }
    const url = await htmlserve.urlFor(file);
    if (!this.panel || this.current.select !== file) { return; }
    if (!url) { this.log('preview page failed', { file }); this.panel.webview.postMessage({ type: 'content', file, kind: 'none' }); return; }
    this.panel.webview.postMessage({ type: 'content', file, kind: 'page', url });
  }

  /** Sends the full content of the file picked in the page. */
  sendContent(file) {
    if (!this.panel) { return; }
    if (this.extra && !String(file).startsWith('dk:')) { this.extra.close(); }
    if (this.extra && String(file).startsWith('dk:')) {
      this.stopStream();
      this.current.select = file;
      this.extra.open(file, (message) => { if (this.panel) { this.panel.webview.postMessage(message); } });
      return;
    }
    if (String(file).startsWith('sim:') || String(file).startsWith('run:')) {
      const run = String(file).startsWith('run:') ? this.runs.get(String(file).slice(4)) : null;
      const sim = run ? { udid: run.device.id, name: run.device.name, platform: run.device.platform } : this.sims.find((s) => `sim:${s.udid}` === file);
      if (!sim) { return; }
      this.current.select = file;
      // Touch needs idb on iOS; Android takes input through adb.
      const touch = sim.platform === 'android' ? Promise.resolve(true) : ios.canTouch();
      touch.then((ok) => {
        if (!this.panel || this.current.select !== file) { return; }
        this.panel.webview.postMessage({ type: 'content', file, kind: 'sim', name: sim.name, runtime: sim.runtime, platform: sim.platform || 'ios', touch: ok, run: run ? { ...run, key: file } : null });
        this.startStream(sim.udid);
      });
      return;
    }
    this.stopStream();
    if (web.isKey(file)) {
      const chat = this.browserChat();
      const card = this.browsers && chat ? this.browsers.list(chat).find((c) => web.keyOf(c.id) === file) : null;
      if (!card) { return; }
      this.current.select = file;
      this.panel.webview.postMessage({ type: 'content', file, kind: 'browser', id: card.id, url: card.url, title: card.title, ...(card.agent ? { agent: sessionOf(chat.id), stopped: !!card.stopped } : {}) });
      return;
    }
    const sub = this.current.sub;
    if (sub && file === `sub:${sub.id}`) {
      this.current.select = file;
      this.panel.webview.postMessage({ type: 'content', file, kind: 'subagent', sub });
      return;
    }
    if (!this.current.files.includes(file)) { return; }
    this.current.select = file;
    const kind = kindOf(file);
    const message = { type: 'content', file, kind };
    try {
      if (kind === 'web') { message.url = file; }
      else if (kind === 'image' || kind === 'pdf') { message.src = this.src(file); }
      else if (kind === 'table') { message.table = readTable(file); }
      else {
        message.text = readText(file);
        if (message.text === null) { message.kind = 'none'; }
        // An HTML file can be shown as a page too (sendPage).
        else if (htmlserve.isPage(file)) { message.page = true; }
      }
    } catch (err) {
      this.log('preview content failed', { file, error: String(err && err.message || err) });
      message.kind = 'none';
    }
    this.panel.webview.postMessage(message);
  }

  dispose() {
    htmlserve.stop();
    if (this.panel) { this.panel.dispose(); }
  }

  html(webview) {
    const asset = (...parts) => webview.asWebviewUri(vscode.Uri.joinPath(this.root, 'media', ...parts)).toString();
    const nonce = Math.random().toString(36).slice(2) + Date.now().toString(36);
    const globals = { PDFJS_URL: asset('pdfjs', 'pdf.min.mjs'), PDFJS_WORKER_URL: asset('pdfjs', 'pdf.worker.min.mjs') };
    const strings = JSON.stringify({ lang: i18n.language(), ...i18n.all() }).replace(/</g, '\\u003c');
    return `<!DOCTYPE html>
<html>
<head>
  <meta charset="utf-8">
  <meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src ${webview.cspSource} 'unsafe-inline'; img-src ${webview.cspSource} blob: data:; font-src ${webview.cspSource} data:; connect-src ${webview.cspSource}; frame-src http: https:; worker-src ${webview.cspSource} blob:; script-src 'nonce-${nonce}' ${webview.cspSource} blob: 'wasm-unsafe-eval';">
  <link rel="stylesheet" href="${asset('steps.css')}">
  <link rel="stylesheet" href="${asset('preview.css')}">
  <link rel="stylesheet" href="${asset('browsercard.css')}">
</head>
<body>
  <div id="head"></div>
  <div id="body"><div id="strip"></div><div id="main"></div></div>
  <script nonce="${nonce}">window.STR = ${strings}; Object.assign(window, ${JSON.stringify(globals)});</script>
  <script nonce="${nonce}" src="${asset('md.js')}"></script>
  <script nonce="${nonce}" src="${asset('hljs', 'highlight.min.js')}"></script>
  <script nonce="${nonce}" src="${asset('steps.js')}"></script>
  <script nonce="${nonce}" src="${asset('dockerview.js')}"></script>
  <script nonce="${nonce}" src="${asset('browsercard.js')}"></script>
  <script nonce="${nonce}" type="module" src="${asset('previewview.js')}"></script>
</body>
</html>`;
  }
}

module.exports = { PreviewPanel };
