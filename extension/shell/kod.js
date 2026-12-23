// Kod, the editor's own workbench, with Faustian's parts around it (docs/plans/redesign/5-kod.html,
// shell-architecture.md §7 step 5). Only with the shell on (faustian.shell.enabled):
// - the agent dock: the chats in the right side bar, the one shown and a row of the others; a chat
//   is the same page Ajanlar shows (shell/areas/ajanlar.js), run in a sandboxed frame of the dock;
// - the files: the project's name and branch, a switch between the files the agents changed and all
//   files, the tree, and what this branch changed against main (per agent);
// - "ask the agent" about the selected lines (Sor, Düzelt, Test yaz, Açıkla), as an inline box;
// - Kod, Fark and Geçmiş in the editor's title; Docker and the simulators in the bottom panel.
// The page code is media/shell/kod/; the look of the editor's own parts is in build/frame (Kod).
const vscode = require('vscode');
const fs = require('fs');
const path = require('path');
const { execFile } = require('child_process');
const { validChatMsg, lineCounts, branchOf } = require('./areas/ajanlar');

const HEX = /^#[0-9a-f]{6}$/i;
const FILTERS = ['agents', 'all'];
/** The ask box's actions: what each puts before the lines, and what it asks when nothing was written. */
const VERBS = {
  sor: { label: 'Sor', lead: 'Soru', ask: 'Bu satırlar hakkında ne düşünüyorsun? Dosyayı değiştirme.' },
  duzelt: { label: 'Düzelt', lead: 'Düzelt', ask: 'Bu satırlardaki sorunu bul ve düzelt.' },
  test: { label: 'Test yaz', lead: 'Test yaz', ask: 'Bu satırlar için test yaz ve çalıştır.' },
  acikla: { label: 'Açıkla', lead: 'Açıkla', ask: 'Bu satırların ne yaptığını açıkla. Dosyayı değiştirme.' },
};
/** What the dock's page may send. */
const DOCK_OPS = ['ready', 'frame', 'chatMsg', 'pick', 'newChat', 'openAjanlar'];
const HEAD_OPS = ['ready', 'filter'];
const initialsOf = (name) => String(name || '').trim().split(/\s+/).filter(Boolean).slice(0, 2).map((w) => w[0].toLocaleUpperCase('tr')).join('') || '•';

/**
 * Every file under the open folders that an agent changed, from the chats' edits (their diffs):
 * which agents, when last, lines added and removed, and whether it was new.
 * @param {{ session: object }[]} entries the open chats
 * @param {string[]} roots the open folders
 * @param {(ss: object) => string} colorOf an agent's colour
 */
function agentChanges(entries, roots, colorOf) {
  const files = new Map();
  for (const { session: ss } of entries) {
    for (const item of ss.items || []) {
      if (item.kind !== 'tool' || !Array.isArray(item.diffs)) { continue; }
      for (const d of item.diffs) {
        if (!d || typeof d.path !== 'string' || !d.path) { continue; }
        const full = path.resolve(ss.cwd || '/', d.path);
        const root = roots.find((r) => full === r || full.startsWith(r + path.sep));
        if (!root || full === root) { continue; }
        const c = lineCounts(d.oldText, d.newText);
        let f = files.get(full);
        if (!f) { f = { path: full, rel: path.relative(root, full).split(path.sep).join('/'), root, added: !d.oldText, add: 0, del: 0, agents: [], time: 0 }; files.set(full, f); }
        f.add += c.add;
        f.del += c.del;
        const time = Number(item.time) || 0;
        const who = f.agents.find((a) => a.id === ss.id);
        if (who) { who.time = Math.max(who.time, time); } else { f.agents.push({ id: ss.id, name: String(ss.nickname || ''), color: colorOf(ss), time }); }
        f.time = Math.max(f.time, time);
      }
    }
  }
  for (const f of files.values()) { f.agents.sort((a, b) => b.time - a.time); }
  return [...files.values()].sort((a, b) => a.rel.localeCompare(b.rel));
}

/** The folders and files of a list of paths (relative, with /), as a tree: { name, rel, dir, kids }. */
function treeOf(rels) {
  const root = { name: '', rel: '', dir: true, kids: [] };
  for (const rel of rels) {
    let at = root;
    const parts = rel.split('/');
    parts.forEach((name, i) => {
      const dir = i < parts.length - 1;
      const r = parts.slice(0, i + 1).join('/');
      let next = at.kids.find((k) => k.name === name && k.dir === dir);
      if (!next) { next = { name, rel: r, dir, kids: [] }; at.kids.push(next); }
      at = next;
    });
  }
  const sort = (n) => { n.kids.sort((a, b) => (a.dir === b.dir ? a.name.localeCompare(b.name) : a.dir ? -1 : 1)); n.kids.forEach(sort); };
  sort(root);
  return root;
}

/** `git diff --numstat` lines: [{ path, add, del }] (a binary file counts no lines). */
function parseNumstat(text) {
  return String(text || '').split('\n').map((l) => /^(\d+|-)\t(\d+|-)\t(.+)$/.exec(l)).filter(Boolean)
    .map(([, a, d, p]) => ({ path: p.includes(' => ') ? p.replace(/\{([^{}]*) => ([^{}]*)\}/, '$2').replace(/^.* => /, '') : p, add: a === '-' ? 0 : Number(a), del: d === '-' ? 0 : Number(d) }));
}

/**
 * What this branch changed against its base, per agent (5-kod "Bu dalda"): each changed file goes to
 * the agent that changed it last; files no agent changed are counted apart.
 * @param {{ path: string, add: number, del: number }[]} stat the branch's files (relative to the root)
 * @param {object[]} changes agentChanges() of the same root
 */
function branchRows(stat, changes) {
  const byRel = new Map(changes.map((c) => [c.rel, c]));
  const rows = new Map();
  const others = { add: 0, del: 0, files: [] };
  for (const s of stat) {
    const c = byRel.get(s.path);
    const who = c && c.agents[0];
    if (!who) { others.add += s.add; others.del += s.del; others.files.push(s.path); continue; }
    const row = rows.get(who.id) || { id: who.id, name: who.name, color: who.color, initials: initialsOf(who.name), add: 0, del: 0, files: [] };
    row.add += s.add;
    row.del += s.del;
    row.files.push(s.path);
    rows.set(who.id, row);
  }
  return { rows: [...rows.values()].sort((a, b) => b.add + b.del - (a.add + a.del)), others };
}

/** The message an ask box sends: what to do, the file and lines, the lines themselves, what was written. */
function askPrompt(verb, { rel, from, to, lang, code, text }) {
  const v = VERBS[verb];
  if (!v) { return null; }
  const where = from === to ? `${rel}, satır ${from}` : `${rel}, satır ${from}–${to}`;
  const fence = String(code).includes('```') ? '````' : '```';
  return `${v.lead} · ${where}\n\n${fence}${lang || ''}\n${code}\n${fence}\n\n${String(text || '').trim() || v.ask}`;
}

/** A message from the dock's page: a known op with fields of the right types. */
function validDockMsg(m) {
  if (!m || typeof m !== 'object' || Array.isArray(m) || !DOCK_OPS.includes(m.op)) { return false; }
  if (['frame', 'pick', 'openAjanlar'].includes(m.op)) { return typeof m.id === 'string' && m.id.length <= 100; }
  if (m.op === 'chatMsg') { return typeof m.id === 'string' && m.id.length <= 100 && validChatMsg(m.msg); }
  return true;
}

function validHeadMsg(m) {
  if (!m || typeof m !== 'object' || Array.isArray(m) || !HEAD_OPS.includes(m.op)) { return false; }
  return m.op !== 'filter' || FILTERS.includes(m.value);
}

const git = (cwd, args) => new Promise((resolve) => {
  execFile('git', args, { cwd, timeout: 8000, maxBuffer: 8 * 1024 * 1024 }, (err, out) => resolve(err ? null : String(out)));
});

/** The branch's base: main, master or the remote's of them; null when the folder is no git checkout or is on its base. */
async function branchBase(root) {
  const branch = branchOf(root);
  if (branch == null) { return null; }
  for (const ref of ['main', 'master', 'origin/main', 'origin/master']) {
    if (ref === branch) { return null; }
    const ok = await git(root, ['rev-parse', '--verify', '--quiet', ref]);
    if (ok) { const base = await git(root, ['merge-base', 'HEAD', ref]); return base ? { ref, sha: base.trim() } : null; }
  }
  return null;
}

/** Files changed on this branch against its base (the working tree too, new files counted whole). */
async function branchStat(root) {
  const base = await branchBase(root);
  if (!base) { return null; }
  const [numstat, untracked] = await Promise.all([git(root, ['diff', '--numstat', base.sha]), git(root, ['ls-files', '--others', '--exclude-standard'])]);
  const stat = parseNumstat(numstat);
  for (const rel of String(untracked || '').split('\n').filter(Boolean).slice(0, 500)) {
    let lines = 0;
    try { const st = fs.statSync(path.join(root, rel)); if (st.size < 2e6) { lines = fs.readFileSync(path.join(root, rel), 'utf8').split('\n').filter((l, i, a) => i < a.length - 1 || l).length; } } catch { /* gone */ }
    stat.push({ path: rel, add: lines, del: 0 });
  }
  return { base: base.ref, stat };
}

class Kod {
  /**
   * @param {vscode.ExtensionContext} context
   * @param {import('./window').Shell} shell
   * @param {import('./areas/ajanlar').Ajanlar} ajanlar the chats held by the shell
   * @param {{ log: Function, colorOf: (ss: object) => string, topicOf: (ss: object) => string, newChat: () => void, startChat: (account: object, cwd: string, prompt: string) => object, dockerView?: (view: vscode.WebviewView) => void, dockerCount?: () => number, devices?: () => Promise<object[]>, showDevice?: (d: object) => void }} deps
   */
  constructor(context, shell, ajanlar, deps) {
    this.context = context;
    this.shell = shell;
    this.ajanlar = ajanlar;
    this.deps = deps;
    /** The chat the dock shows (a session id), or null for Ajanlar's. */
    this.dockChat = null;
    this.dockView = null;
    this.dockReady = false;
    this.headView = null;
    this.filter = context.workspaceState.get('faustian.kod.filter', 'agents');
    this.changes = [];
    this.branch = null;
    this.sig = '';
    this.dockSig = '';
    this.media = vscode.Uri.joinPath(context.extensionUri, 'media');
    this.filesChanged = new vscode.EventEmitter();
    this.branchChanged = new vscode.EventEmitter();
    this.simChanged = new vscode.EventEmitter();
    this.decoChanged = new vscode.EventEmitter();
  }

  roots() { return (vscode.workspace.workspaceFolders || []).filter((f) => f.uri.scheme === 'file').map((f) => f.uri.fsPath); }
  entries() { return [...this.ajanlar.hosts.keys()].map((id) => this.ajanlar.entry(id)).filter(Boolean); }
  inKod() { return !!this.shell.panel && this.shell.area === 'kod'; }

  activate() {
    const { context } = this;
    const files = vscode.window.createTreeView('faustian.kodFiles', { treeDataProvider: this.filesProvider(), showCollapseAll: true });
    const branch = vscode.window.createTreeView('faustian.kodBranch', { treeDataProvider: this.branchProvider() });
    const sims = vscode.window.createTreeView('faustian.kodSim', { treeDataProvider: this.simProvider() });
    this.filesView = files;
    this.branchView = branch;
    this.ask = vscode.comments.createCommentController('faustian.ask', 'Ajana sor');
    this.ask.options = { placeHolder: 'Ajana ne sormak istersin? (boş bırakırsan düğmenin işini yapar)', prompt: 'Sor' };
    context.subscriptions.push(
      files, branch, sims, this.ask,
      vscode.window.registerWebviewViewProvider('faustian.kodChat', { resolveWebviewView: (view) => this.resolveDock(view) }, { webviewOptions: { retainContextWhenHidden: true } }),
      vscode.window.registerWebviewViewProvider('faustian.kodHead', { resolveWebviewView: (view) => this.resolveHead(view) }),
      vscode.window.registerWebviewViewProvider('faustian.kodDocker', { resolveWebviewView: (view) => { if (this.deps.dockerView) { this.deps.dockerView(view); } } }),
      vscode.languages.registerCodeActionsProvider({ scheme: 'file' }, { provideCodeActions: (doc, range) => this.codeActions(doc, range) }, { providedCodeActionKinds: [vscode.CodeActionKind.Refactor.append('faustian')] }),
      vscode.commands.registerCommand('faustian.kod.ask', (uri, range) => this.openAsk(uri, range)),
      ...Object.keys(VERBS).map((verb) => vscode.commands.registerCommand(`faustian.kod.ask.${verb}`, (reply) => this.sendAsk(verb, reply))),
      vscode.commands.registerCommand('faustian.kod.ask.new', (reply) => this.sendAsk('sor', reply, true)),
      vscode.commands.registerCommand('faustian.kod.ask.close', (thread) => { if (thread && thread.dispose) { thread.dispose(); } }),
      vscode.commands.registerCommand('faustian.kod.filter', (value) => this.setFilter(FILTERS.includes(value) ? value : this.filter === 'agents' ? 'all' : 'agents')),
      vscode.commands.registerCommand('faustian.kod.viewCode', () => this.viewCode()),
      vscode.commands.registerCommand('faustian.kod.viewDiff', () => this.viewDiff()),
      vscode.commands.registerCommand('faustian.kod.viewHistory', () => vscode.commands.executeCommand('files.openTimeline')),
      vscode.commands.registerCommand('faustian.kod.revealInExplorer', (node) => node && node.uri && vscode.commands.executeCommand('revealInExplorer', node.uri)),
      vscode.commands.registerCommand('faustian.kod.simRefresh', () => this.simChanged.fire()),
      vscode.commands.registerCommand('faustian.kod.showDevice', (d) => { if (d && this.deps.showDevice) { this.deps.showDevice(d); } }),
      vscode.window.onDidChangeActiveTextEditor((ed) => this.revealActive(ed)),
      vscode.workspace.onDidChangeWorkspaceFolders(() => this.refresh(true)),
      this.filesChanged, this.branchChanged, this.simChanged,
    );
    const watcher = vscode.workspace.createFileSystemWatcher('**/*', false, true, false);
    let soon = null;
    const later = () => { if (!soon) { soon = setTimeout(() => { soon = null; this.filesChanged.fire(); this.loadBranch(); }, 400); } };
    context.subscriptions.push(watcher, watcher.onDidCreate(later), watcher.onDidDelete(later));
    vscode.commands.executeCommand('setContext', 'faustian.kodFilter', this.filter);
    this.shell.onKod = () => this.enter();
    this.ajanlar.dock = this;
    // The chats and their edits change all the time: what Kod shows is checked every 1.5 s, and drawn again when it changed.
    const tick = setInterval(() => this.refresh(), 1500);
    context.subscriptions.push({ dispose: () => clearInterval(tick) });
    this.refresh(true);
  }

  /** Kod was picked: its files on the left, the agent dock on the right, the panel below; the editor keeps the focus. */
  async enter() {
    const run = (c) => vscode.commands.executeCommand(c).then(undefined, () => undefined);
    await run('workbench.view.extension.faustian-kod');
    await run('workbench.view.extension.faustian-kod-agent');
    await run('workbench.action.focusPanel');
    await run('workbench.action.focusActiveEditorGroup');
    this.refresh(true);
    this.revealActive(vscode.window.activeTextEditor);
  }

  // ------------------------------------------------------------------ what changed

  /** Reads the chats again; draws again what changed. `force`: also the branch (git) and the header. */
  refresh(force) {
    this.changes = agentChanges(this.entries(), this.roots(), this.deps.colorOf);
    const files = JSON.stringify(this.changes.map((c) => [c.rel, c.add, c.del, c.agents.map((a) => a.id + a.time)]));
    const dock = JSON.stringify([this.dockChats(), this.dockShown()]);
    if (files !== this.sig) { this.sig = files; this.filesChanged.fire(); this.loadBranch(); this.postHead(); } else if (force) { this.loadBranch(); this.postHead(); }
    if (dock !== this.dockSig) { this.dockSig = dock; this.postDock(); }
  }

  async loadBranch() {
    const root = this.roots()[0];
    const got = root ? await branchStat(root) : null;
    this.branch = got ? { base: got.base, ...branchRows(got.stat, this.changes.filter((c) => c.root === root)) } : null;
    vscode.commands.executeCommand('setContext', 'faustian.kodBranch', !!(this.branch && (this.branch.rows.length || this.branch.others.files.length)));
    if (this.branchView) { this.branchView.description = this.branch ? `${this.branch.base} ile` : ''; }
    this.branchChanged.fire();
  }

  setFilter(value) {
    if (!FILTERS.includes(value)) { return; }
    this.filter = value;
    this.context.workspaceState.update('faustian.kod.filter', value);
    vscode.commands.executeCommand('setContext', 'faustian.kodFilter', value);
    this.filesChanged.fire();
    this.postHead();
    this.revealActive(vscode.window.activeTextEditor);
  }

  // ------------------------------------------------------------------ the files (left)

  headState() {
    const root = this.roots()[0];
    return {
      op: 'state', name: root ? path.basename(root) : '', branch: root ? branchOf(root) || '' : '',
      filter: this.filter, count: this.changes.length,
    };
  }

  postHead() { if (this.headView) { this.headView.webview.postMessage(this.headState()); } }

  resolveHead(view) {
    this.headView = view;
    view.webview.options = { enableScripts: true, localResourceRoots: [vscode.Uri.joinPath(this.media, 'shell'), vscode.Uri.joinPath(this.media, 'shared')] };
    view.webview.html = this.page(view.webview, 'head');
    view.webview.onDidReceiveMessage((m) => {
      if (!validHeadMsg(m)) { this.deps.log('kod head message dropped', { op: String(m && m.op).slice(0, 20) }); return; }
      if (m.op === 'ready') { this.postHead(); return; }
      if (m.op === 'filter') { this.setFilter(m.value); }
    });
    view.onDidDispose(() => { this.headView = null; });
  }

  filesProvider() {
    const kod = this;
    const node = (root, rel, dir) => ({ root, rel, dir, uri: vscode.Uri.file(path.join(root, ...rel.split('/'))) });
    const excluded = (root) => {
      const conf = vscode.workspace.getConfiguration('files', vscode.Uri.file(root)).get('exclude') || {};
      const names = Object.entries(conf).filter(([, on]) => on === true).map(([g]) => g.replace(/^\*\*\//, '')).filter((g) => !/[*?[{]/.test(g));
      return new Set(['.git', ...names]);
    };
    return {
      onDidChangeTreeData: this.filesChanged.event,
      getChildren(el) {
        const roots = kod.roots();
        if (kod.filter === 'agents') {
          const multi = roots.length > 1;
          if (!el) {
            if (multi) { return roots.filter((r) => kod.changes.some((c) => c.root === r)).map((r) => ({ ...node(r, '', true), top: true })); }
            if (!roots[0]) { return []; }
            el = { root: roots[0], rel: '', dir: true };
          }
          const tree = treeOf(kod.changes.filter((c) => c.root === el.root).map((c) => c.rel));
          let at = tree;
          if (el.rel) { for (const part of el.rel.split('/')) { at = at && at.kids.find((k) => k.name === part && k.dir); } }
          return at ? at.kids.map((k) => node(el.root, k.rel, k.dir)) : [];
        }
        if (!el) {
          if (roots.length > 1) { return roots.map((r) => ({ ...node(r, '', true), top: true })); }
          if (!roots[0]) { return []; }
          el = { root: roots[0], rel: '', dir: true };
        }
        const dir = path.join(el.root, ...el.rel.split('/').filter(Boolean));
        const skip = excluded(el.root);
        let list = [];
        try { list = fs.readdirSync(dir, { withFileTypes: true }); } catch { return []; }
        return list.filter((d) => !skip.has(d.name))
          .map((d) => node(el.root, el.rel ? `${el.rel}/${d.name}` : d.name, d.isDirectory()))
          .sort((a, b) => (a.dir === b.dir ? path.basename(a.rel).localeCompare(path.basename(b.rel)) : a.dir ? -1 : 1));
      },
      getTreeItem(n) {
        const agents = kod.filter === 'agents';
        const item = new vscode.TreeItem(n.uri, n.dir ? (agents ? vscode.TreeItemCollapsibleState.Expanded : vscode.TreeItemCollapsibleState.Collapsed) : vscode.TreeItemCollapsibleState.None);
        item.id = `${kod.filter}:${n.root}:${n.rel}`;
        if (n.top) { item.label = path.basename(n.root); }
        if (!n.dir) {
          item.command = { command: 'vscode.open', title: 'Aç', arguments: [n.uri] };
          const c = kod.changes.find((x) => x.path === n.uri.fsPath);
          if (c) { item.tooltip = `${c.agents.map((a) => a.name).join(', ')} değiştirdi · +${c.add} −${c.del}`; }
        }
        item.contextValue = n.dir ? 'kodDir' : 'kodFile';
        return item;
      },
      getParent(n) {
        if (!n.rel) { return undefined; }
        const up = n.rel.split('/').slice(0, -1).join('/');
        if (!up) { return kod.roots().length > 1 ? { ...node(n.root, '', true), top: true } : undefined; }
        return node(n.root, up, true);
      },
    };
  }

  /** The file in front is shown in the tree (when the tree has it). */
  revealActive(ed) {
    if (!this.filesView || !this.filesView.visible || !ed || ed.document.uri.scheme !== 'file') { return; }
    const file = ed.document.uri.fsPath;
    const root = this.roots().find((r) => file.startsWith(r + path.sep));
    if (!root) { return; }
    if (this.filter === 'agents' && !this.changes.some((c) => c.path === file)) { return; }
    const rel = path.relative(root, file).split(path.sep).join('/');
    this.filesView.reveal({ root, rel, dir: false, uri: vscode.Uri.file(file) }, { select: true, focus: false, expand: false }).then(undefined, () => {});
  }

  branchProvider() {
    const kod = this;
    return {
      onDidChangeTreeData: this.branchChanged.event,
      getChildren(el) {
        const b = kod.branch;
        if (!b) { return []; }
        if (!el) { return [...b.rows.map((r) => ({ row: r })), ...(b.others.files.length ? [{ row: { id: '', name: 'Elle ya da başka yerden', add: b.others.add, del: b.others.del, files: b.others.files } }] : [])]; }
        if (el.row) { return el.row.files.map((rel) => ({ rel, root: kod.roots()[0] })); }
        return [];
      },
      getTreeItem(n) {
        if (n.row) {
          const item = new vscode.TreeItem(n.row.name, vscode.TreeItemCollapsibleState.Collapsed);
          item.description = `+${n.row.add}${n.row.del ? ` −${n.row.del}` : ''}`;
          item.tooltip = `${n.row.files.length} dosya · +${n.row.add} −${n.row.del}`;
          item.iconPath = n.row.id ? kod.avatarIcon(n.row.initials, n.row.color) : new vscode.ThemeIcon('person');
          item.id = `row:${n.row.id || 'others'}`;
          return item;
        }
        const uri = vscode.Uri.file(path.join(n.root, ...n.rel.split('/')));
        const item = new vscode.TreeItem(uri, vscode.TreeItemCollapsibleState.None);
        item.description = path.dirname(n.rel) === '.' ? '' : path.dirname(n.rel);
        item.command = { command: 'vscode.open', title: 'Aç', arguments: [uri] };
        return item;
      },
    };
  }

  /** An agent's initials on its colour, as a small picture for a tree row (written once per agent and colour). */
  avatarIcon(initials, color) {
    if (!HEX.test(color || '')) { return new vscode.ThemeIcon('person'); }
    const c = color;
    const dir = path.join(this.context.globalStorageUri.fsPath, 'kod-avatars');
    const file = path.join(dir, `${Buffer.from(initials).toString('hex')}-${c.slice(1)}.svg`);
    if (!fs.existsSync(file)) {
      const esc = (s) => String(s).replace(/[&<>"]/g, (x) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[x]));
      fs.mkdirSync(dir, { recursive: true });
      fs.writeFileSync(file, `<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16"><rect x="0.5" y="0.5" width="15" height="15" rx="4" fill="${c}" fill-opacity=".18" stroke="${c}" stroke-opacity=".4"/><text x="8" y="11" text-anchor="middle" font-family="-apple-system,'SF Pro Text','Inter','Segoe UI',sans-serif" font-size="7.5" font-weight="700" fill="${c}">${esc(initials)}</text></svg>`);
    }
    return vscode.Uri.file(file);
  }

  // ------------------------------------------------------------------ the simulators (bottom panel)

  simProvider() {
    const kod = this;
    return {
      onDidChangeTreeData: this.simChanged.event,
      async getChildren(el) {
        if (el || !kod.deps.devices) { return []; }
        let list = [];
        try { list = await kod.deps.devices(); } catch { list = []; }
        return (list || []).slice(0, 60);
      },
      getTreeItem(d) {
        const on = /booted|online|running/i.test(String(d.state || ''));
        const item = new vscode.TreeItem(String(d.name || d.id || '?'), vscode.TreeItemCollapsibleState.None);
        item.description = [d.platform === 'ios' ? 'iOS' : d.platform === 'android' ? 'Android' : d.platform, d.runtime || d.os || '', on ? 'açık' : ''].filter(Boolean).join(' · ');
        item.iconPath = new vscode.ThemeIcon(on ? 'device-mobile' : 'circle-outline');
        item.command = { command: 'faustian.kod.showDevice', title: 'Önizlemede göster', arguments: [d] };
        return item;
      },
    };
  }

  // ------------------------------------------------------------------ the agent dock (right)

  /** The chat the dock shows: the one picked there, else Ajanlar's, else the newest. */
  dockShown() {
    const held = this.ajanlar.hosts;
    if (this.dockChat && held.has(this.dockChat)) { return this.dockChat; }
    if (this.ajanlar.shown && held.has(this.ajanlar.shown.id)) { return this.ajanlar.shown.id; }
    const ids = [...held.keys()];
    return ids.length ? ids[ids.length - 1] : null;
  }

  /** True when the dock shows this chat now (for the chat's "in front": previews, ask box). */
  showing(id) { return !!this.dockView && this.dockView.visible && this.inKod() && this.dockShown() === id; }

  /** A chat started while Kod is shown stays beside the code, in the dock. */
  takes(host) {
    if (!this.inKod()) { return false; }
    this.pick(host.id);
    vscode.commands.executeCommand('workbench.view.extension.faustian-kod-agent').then(undefined, () => {});
    return true;
  }

  pick(id) {
    const before = this.dockShown();
    this.dockChat = id;
    const now = this.dockShown();
    for (const x of [before, now]) { const h = x && this.ajanlar.hosts.get(x); if (h) { h.viewChanged(); } }
    this.postDock();
  }

  dockChats() {
    return this.entries().map(({ session: ss }) => ({
      id: ss.id, name: String(ss.nickname || '').slice(0, 40), color: this.deps.colorOf(ss), tool: /^[a-z0-9-]+$/.test(ss.account.tool || '') ? ss.account.tool : '',
      topic: String(this.deps.topicOf(ss) || '').slice(0, 120), state: String(ss.state || ''),
    }));
  }

  postDock() {
    if (!this.dockView || !this.dockReady) { return; }
    this.dockView.webview.postMessage({ op: 'state', chats: this.dockChats(), current: this.dockShown() });
  }

  toChat(id, msg) { if (this.dockView && this.dockReady) { this.dockView.webview.postMessage({ op: 'chatMsg', id, msg }); } }

  resolveDock(view) {
    this.dockView = view;
    this.dockReady = false;
    view.webview.options = { enableScripts: true, localResourceRoots: ['shell', 'shared', 'tools'].map((d) => vscode.Uri.joinPath(this.media, d)) };
    view.webview.html = this.page(view.webview, 'dock');
    view.webview.onDidReceiveMessage((m) => this.onDock(m));
    view.onDidChangeVisibility(() => { const h = this.ajanlar.hosts.get(this.dockShown()); if (h) { h.viewChanged(); } this.postDock(); });
    view.onDidDispose(() => { this.dockView = null; this.dockReady = false; });
  }

  onDock(m) {
    if (!validDockMsg(m)) { this.deps.log('kod dock message dropped', { op: String(m && m.op).slice(0, 20) }); return; }
    const host = typeof m.id === 'string' ? this.ajanlar.hosts.get(m.id) : null;
    switch (m.op) {
      case 'ready': this.dockReady = true; this.postDock(); return;
      case 'frame': {
        if (!host) { return; }
        // Ajanlar's chat, with the dock's narrower look laid last.
        const frame = this.ajanlar.frameOf(host.id);
        try { frame.css = [...frame.css, fs.readFileSync(path.join(this.media.fsPath, 'shell', 'kod', 'dock-chat.css'), 'utf8')]; } catch { /* Ajanlar's look */ }
        this.dockView.webview.postMessage(frame);
        return;
      }
      case 'pick': if (host) { this.pick(host.id); } return;
      case 'newChat': this.deps.newChat(); return;
      case 'openAjanlar': if (host) { this.ajanlar.show(host, true); } return;
      case 'chatMsg': {
        if (!host) { return; }
        // Subagents are shown in Ajanlar's right column.
        if (m.msg.type === 'showSubagent') { this.ajanlar.show(host, true); this.shell.postArea('ajanlar', { op: 'rightTab', tab: 'subs' }); return; }
        host.receive(m.msg);
        return;
      }
      default:
    }
  }

  /** A page of Kod's (media/shell/kod/<name>.js and .css), with the shell's CSP. */
  page(webview, name) {
    const asset = (...p) => webview.asWebviewUri(vscode.Uri.joinPath(this.media, ...p));
    const nonce = Math.random().toString(36).slice(2) + Date.now().toString(36);
    return `<!DOCTYPE html>
<html lang="tr">
<head>
  <meta charset="utf-8">
  <meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src ${webview.cspSource} data:; style-src ${webview.cspSource} 'unsafe-inline'; script-src 'nonce-${nonce}' ${webview.cspSource};">
  <link rel="stylesheet" href="${asset('shared', 'tokens.css')}">
  <link rel="stylesheet" href="${asset('shell', 'kod', 'kod.css')}">
</head>
<body class="k-${name}" data-logos="${asset('tools')}/">
  <main id="root"></main>
  <script nonce="${nonce}" src="${asset('shell', 'clip.js')}"></script>
  <script nonce="${nonce}" src="${asset('shell', 'kod', `${name}.js`)}"></script>
</body>
</html>`;
  }

  // ------------------------------------------------------------------ ask the agent (selected lines)

  /** The chat an ask goes to: the dock's, else the newest chat working in the file's folder. */
  frontFor(file) {
    const shown = this.dockShown();
    const entries = this.entries();
    const e = entries.find((x) => x.session.id === shown);
    if (e) { return e; }
    return entries.filter((x) => file && x.session.cwd && file.startsWith(x.session.cwd + path.sep)).pop() || entries[entries.length - 1] || null;
  }

  codeActions(doc, range) {
    if (!this.shell.panel || range.isEmpty) { return []; }
    const lines = range.end.line - range.start.line + (range.end.character > 0 || range.end.line === range.start.line ? 1 : 0);
    const action = new vscode.CodeAction(`Ajana sor: seçili ${Math.max(1, lines)} satır`, vscode.CodeActionKind.Refactor.append('faustian'));
    action.command = { command: 'faustian.kod.ask', title: 'Ajana sor', arguments: [doc.uri, range] };
    return [action];
  }

  /** Opens the ask box under the selected lines. */
  openAsk(uri, range) {
    const ed = vscode.window.activeTextEditor;
    const doc = uri ? vscode.workspace.textDocuments.find((d) => d.uri.toString() === uri.toString()) : ed && ed.document;
    const sel = range || (ed && ed.selection);
    if (!doc || !sel) { return null; }
    const last = sel.end.character === 0 && sel.end.line > sel.start.line ? sel.end.line - 1 : sel.end.line;
    const lines = new vscode.Range(sel.start.line, 0, last, doc.lineAt(last).text.length);
    for (const t of this.threads || []) { t.dispose(); }
    const thread = this.ask.createCommentThread(doc.uri, lines, []);
    const front = this.frontFor(doc.uri.fsPath);
    const n = last - sel.start.line + 1;
    thread.label = `✦ Seçili ${n} satır için${front ? ` · ${front.session.nickname}` : ''}`;
    thread.canReply = true;
    thread.contextValue = 'faustianAsk';
    thread.collapsibleState = vscode.CommentThreadCollapsibleState.Expanded;
    this.threads = [thread];
    // The cursor is on the selection: the box under it takes the focus, to write in at once.
    if (ed && ed.document === doc) { vscode.commands.executeCommand('workbench.action.focusCommentOnCurrentLine').then(undefined, () => {}); }
    return thread;
  }

  /** Sends the ask: to the front agent, or (`fresh`) to a new agent in the same folder. */
  sendAsk(verb, reply, fresh) {
    const thread = reply && reply.thread;
    if (!thread || !VERBS[verb]) { return false; }
    const doc = vscode.workspace.textDocuments.find((d) => d.uri.toString() === thread.uri.toString());
    if (!doc) { thread.dispose(); return false; }
    const r = thread.range;
    const file = doc.uri.fsPath;
    const root = this.roots().find((x) => file.startsWith(x + path.sep));
    const text = askPrompt(verb, { rel: root ? path.relative(root, file).split(path.sep).join('/') : file, from: r.start.line + 1, to: r.end.line + 1, lang: doc.languageId, code: doc.getText(new vscode.Range(r.start.line, 0, r.end.line, doc.lineAt(r.end.line).text.length)).slice(0, 20000), text: reply.text });
    const front = this.frontFor(file);
    thread.dispose();
    this.threads = [];
    if (fresh || !front) {
      const account = front ? front.session.account : null;
      const cwd = front ? front.session.cwd : root || path.dirname(file);
      if (!account) { this.deps.newChat(); vscode.window.showInformationMessage('Önce bir ajan başlat; sorunu ona yazabilirsin.'); return false; }
      this.deps.startChat(account, cwd, text);
      return true;
    }
    front.session.send(text);
    this.pick(front.session.id);
    vscode.commands.executeCommand('workbench.view.extension.faustian-kod-agent').then(() => vscode.commands.executeCommand('workbench.action.focusActiveEditorGroup'), () => {});
    return true;
  }

  // ------------------------------------------------------------------ Kod, Fark, Geçmiş (the editor's title)

  activeFile() {
    const tab = vscode.window.tabGroups.activeTabGroup.activeTab;
    const input = tab && tab.input;
    if (input instanceof vscode.TabInputTextDiff) { return input.modified; }
    if (input instanceof vscode.TabInputText) { return input.uri; }
    return null;
  }

  async viewCode() {
    const uri = this.activeFile();
    if (uri) { await vscode.commands.executeCommand('vscode.open', uri.scheme === 'file' ? uri : vscode.Uri.file(uri.fsPath)); }
  }

  /** The file against the branch's base (main), else against the last commit. */
  async viewDiff() {
    const uri = this.activeFile();
    if (!uri || uri.scheme !== 'file') { return; }
    const root = this.roots().find((r) => uri.fsPath.startsWith(r + path.sep));
    const base = root ? await branchBase(root) : null;
    const gitExt = vscode.extensions.getExtension('vscode.git');
    const api = gitExt && gitExt.isActive && gitExt.exports && gitExt.exports.getAPI ? gitExt.exports.getAPI(1) : null;
    if (base && api && api.toGitUri) {
      await vscode.commands.executeCommand('vscode.diff', api.toGitUri(uri, base.sha), uri, `${path.basename(uri.fsPath)} (${base.ref} ↔ şimdi)`);
      return;
    }
    await vscode.commands.executeCommand('git.openChange', uri);
  }
}

/** Starts Kod's parts (extension.js, right after Ajanlar). */
function register(context, shell, ajanlar, deps) {
  const kod = new Kod(context, shell, ajanlar, deps);
  kod.activate();
  return kod;
}

module.exports = { register, Kod, agentChanges, treeOf, parseNumstat, branchRows, askPrompt, validDockMsg, validHeadMsg, initialsOf, VERBS };
