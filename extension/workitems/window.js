// Work items in a window: the Projects activity bar entry (the Work tree and the To Review queue),
// the commands, starting and continuing items in chats, and the text protocols read at the end of a
// turn. The window never writes item files: every change is an operation sent to the hub's projects
// service (remote/projects.js), and the window draws what the hub sends back.
const vscode = require('vscode');
const fs = require('fs');
const path = require('path');
const remote = require('../remote/client');
const { t } = require('../i18n');
const balance = require('../balance');
const model = require('./model');
const protocol = require('./protocol');
const gitm = require('./git');
const pages = require('./page');

const MIME = 'application/vnd.code.tree.faustian.work';
const STATUS_ICONS = {
  todo: ['circle-large-outline', undefined],
  running: ['sync~spin', 'charts.blue'],
  done: ['check', 'charts.yellow'],
  toReview: ['eye', 'charts.yellow'],
  accepted: ['pass-filled', 'testing.iconPassed'],
  reopened: ['issue-reopened', 'charts.orange'],
  dropped: ['circle-slash', 'disabledForeground'],
};
const FILTERS = ['all', 'mine', 'running', 'needsYou', 'toReview', 'blocked'];

let host = null;
/** project id -> the snapshot the hub sent last. */
const projects = new Map();
let filter = 'all';
let work = null;
let review = null;
let workView = null;
let iconDir = '';

const log = (...a) => host.log(...a);
const call = (op, args, as) => remote.call(op, args, as);

function init(h) {
  host = h;
  iconDir = path.join(h.context.globalStorageUri.fsPath, 'project-icons');
  work = new WorkTree();
  review = new ReviewTree();
  workView = vscode.window.createTreeView('faustian.work', { treeDataProvider: work, dragAndDropController: work, showCollapseAll: true, canSelectMany: true });
  const reviewView = vscode.window.createTreeView('faustian.review', { treeDataProvider: review });
  pages.init({ host, projects, act, call, open: openItemPage });
  const reg = (name, fn) => vscode.commands.registerCommand(`faustian.projects.${name}`, fn);
  h.context.subscriptions.push(
    workView, reviewView,
    reg('newProject', newProject),
    reg('plan', (node) => plan(node)),
    reg('commit', commitChanges),
    reg('filter', pickFilter),
    reg('refresh', () => list()),
    reg('workItems', searchItems),
    reg('reviewQueue', () => vscode.commands.executeCommand('faustian.review.focus')),
    ...['start', 'continue', 'openChat', 'review', 'askReviewer', 'accept', 'reopen', 'addChild', 'breakDown', 'open', 'setStatus', 'flags', 'blockedBy', 'drop', 'delete', 'acceptPlan', 'discardPlan', 'openWorktree', 'copyId', 'moveInto']
      .map((name) => reg(name, (node, more) => act(name, nodeOf(node, more)))),
    vscode.workspace.onDidChangeConfiguration((e) => { if (e.affectsConfiguration('faustian.projects')) { sendSettings(); } }),
    vscode.workspace.onDidChangeWorkspaceFolders(() => list()),
  );
  vscode.commands.executeCommand('setContext', 'faustian.workFilter', filter);
  remote.useProjects({ connected: () => { sendSettings(); list(); }, changed, gone, byAgent, openChat: openChatFromHub, deliver });
}

function sendSettings() {
  const cfg = vscode.workspace.getConfiguration('faustian.projects');
  call('settings', { agentsMayClaim: cfg.get('agentsMayClaim', false), agentsMayCreate: cfg.get('agentsMayCreate', true), contextChars: cfg.get('contextChars', 12000) });
}

/** Asks the hub for every project this window should show: the open folders' and the known ones. */
async function list() {
  const folders = [...(vscode.workspace.workspaceFolders || []).map((f) => f.uri.fsPath), ...host.knownFolders()];
  const r = await call('project.list', { folders: [...new Set(folders)].slice(0, 200), full: true });
  if (!r.ok) { log('projects not listed', { error: r.error }); return; }
  projects.clear();
  for (const s of r.data) { projects.set(s.id, s); }
  redraw();
}

// ---------------------------------------------------------------- what the hub sends

/** A project changed: redraw it, and tell the user when an item waits for them. */
function changed(snapshot) {
  const before = projects.get(snapshot.id);
  projects.set(snapshot.id, snapshot);
  redraw();
  noteFinished(before, snapshot);
  if (!before || !vscode.window.state.focused) { return; }
  const was = new Map(before.items.map((i) => [i.id, i]));
  for (const it of snapshot.items) {
    const old = was.get(it.id);
    if (!old || it.error) { continue; }
    if ((it.status === 'toReview' || it.status === 'done') && old.status !== it.status && old.status !== 'toReview' && old.status !== 'done') {
      vscode.window.showInformationMessage(t('wiReadyForReview', it.title), t('wiReview')).then((pick) => { if (pick) { act('review', { p: snapshot, it }); } });
    } else if (it.needsYou && !old.needsYou) {
      const q = it.runtime && it.runtime.question ? it.runtime.question.text : '';
      vscode.window.showInformationMessage(t('wiNeedsYouNote', it.title, q.slice(0, 120)), t('wiOpen')).then((pick) => { if (pick) { act(q ? 'open' : 'continue', { p: snapshot, it }); } });
    }
  }
}

/** A project's files were deleted: it leaves the tree. */
function gone(id) {
  if (projects.delete(id)) { redraw(); }
}

/**
 * An agent created a project: the user is told, with Open (the project in the Projects sidebar and
 * its goal's page) and Delete (its files, after asking). The project is in the tree already.
 */
async function byAgent(m) {
  const info = m && m.project;
  if (!info || !info.id) { return; }
  log('project created by an agent', { project: info.id, by: m.by });
  const open = t('wiOpen');
  const del = t('wiDeleteProjectButton');
  const pick = await vscode.window.showInformationMessage(t('wiAgentCreatedProject', m.by || '', info.title || info.id, info.folder || ''), open, del);
  const p = projectOf(info.id);
  if (pick === open) {
    await vscode.commands.executeCommand('faustian.work.focus');
    if (p) {
      try { await workView.reveal({ p }, { select: true, focus: true, expand: true }); } catch { /* not drawn yet */ }
      const root = p.items.find((i) => i.id === p.rootId);
      if (root) { openItemPage(p, root); }
    }
  } else if (pick === del) {
    const yes = t('wiDeleteProjectYes');
    const where = p ? p.dir : info.dir;
    if ((await vscode.window.showWarningMessage(t('wiDeleteProjectAsk', info.title || info.id), { modal: true, detail: t('wiDeleteProjectDetail', where || info.folder || '') }, yes)) !== yes) { return; }
    const r = await call('project.delete', { project: info.id });
    if (!r.ok) { vscode.window.showWarningMessage(r.error); return; }
    gone(info.id);
    log('project deleted', { project: info.id });
  }
}

/**
 * Projeyi kaldır (the shell's Projeler, after the user said yes): off Faustian's list only, its files
 * kept; with `files` (a box the user ticked) its item files are deleted too. The code in the
 * project's folder is never touched either way.
 */
async function removeProject(id, files) {
  const r = await call(files ? 'project.delete' : 'project.forget', { project: id });
  if (!r.ok) { return r; }
  gone(id);
  log(files ? 'project deleted' : 'project removed from the list', { project: id });
  return r;
}

/** Called after the projects changed (the shell's Pano and Projeler redraw). */
const listeners = [];
function onChange(fn) { listeners.push(fn); return { dispose: () => { const i = listeners.indexOf(fn); if (i >= 0) { listeners.splice(i, 1); } } }; }

let redrawTimer = null;
function redraw() {
  clearTimeout(redrawTimer);
  redrawTimer = setTimeout(() => {
    for (const fn of listeners) { try { fn(); } catch (err) { log('projects listener failed', { error: String(err && err.message || err) }); } }
    work.refresh();
    review.refresh();
    pages.refresh();
    const waiting = queue().length;
    if (workView) { workView.badge = waiting ? { value: waiting, tooltip: t('wiWaitingReview', waiting) } : undefined; }
  }, 30);
}

// ---------------------------------------------------------------- the tree

const projectOf = (id) => projects.get(id);
const childrenOf = (p, id) => p.items.filter((i) => !i.error && i.id !== p.rootId && (i.parent === id || (id === p.rootId && !p.items.some((x) => x.id === i.parent && !x.error)))).sort((a, b) => (a.order < b.order ? -1 : a.order > b.order ? 1 : a.id < b.id ? -1 : 1));
const lastChat = (it) => { const chats = (it.runtime && it.runtime.chats || []).filter((c) => c.role === 'worker'); return chats.length ? chats[chats.length - 1] : null; };
/** The item's worker chat was closed when its work was finished, and is not open again anywhere. */
const chatClosed = (it) => { const c = lastChat(it); return !!(c && c.closed && !c.live); };

function matches(p, it) {
  switch (filter) {
    case 'mine': return it.owner === 'user';
    case 'running': return it.status === 'running';
    case 'needsYou': return it.needsYou;
    case 'toReview': return it.status === 'toReview' || it.status === 'done';
    case 'blocked': return it.blocked && it.blocked.length > 0;
    default: return true;
  }
}

/** Shown under the filter: it matches, or something under it does. */
function shown(p, it) {
  if (filter === 'all') { return true; }
  if (matches(p, it)) { return true; }
  return childrenOf(p, it.id).some((c) => shown(p, c));
}

function nodeOf(node, more) {
  // Commands from the item page and the palette pass `{ project, item }`.
  if (node && node.p) { return node; }
  if (node && node.project) { const p = projectOf(node.project); const it = p && p.items.find((i) => i.id === node.item); return p ? { p, it } : null; }
  if (Array.isArray(more) && more[0] && more[0].p) { return more[0]; }
  const sel = workView && workView.selection[0];
  return sel || null;
}

/** A progress ring for a parent: an SVG file per twelfth, made once (as chat tab icons are). */
function ring(done, total) {
  const k = total ? Math.round((done / total) * 12) : 0;
  const file = path.join(iconDir, `ring-${k}.svg`);
  if (!fs.existsSync(file)) {
    fs.mkdirSync(iconDir, { recursive: true });
    const r = 6, c = 2 * Math.PI * r, len = (k / 12) * c;
    fs.writeFileSync(file, `<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16"><circle cx="8" cy="8" r="${r}" fill="none" stroke="#8b8b8b" stroke-opacity="0.45" stroke-width="2.2"/><circle cx="8" cy="8" r="${r}" fill="none" stroke="#3fb950" stroke-width="2.2" stroke-dasharray="${len.toFixed(2)} ${c.toFixed(2)}" transform="rotate(-90 8 8)" stroke-linecap="round"/></svg>`);
  }
  return vscode.Uri.file(file);
}

function iconFor(p, it, isParent) {
  if (it.needsYou) { return new vscode.ThemeIcon('bell-dot', new vscode.ThemeColor('charts.orange')); }
  if (isParent && it.progress && it.progress.complete) { return new vscode.ThemeIcon('pass-filled', new vscode.ThemeColor('testing.iconPassed')); }
  if (it.blocked && it.blocked.length && !['accepted', 'dropped'].includes(it.status)) { return new vscode.ThemeIcon('lock'); }
  if (isParent && !['running', 'dropped'].includes(it.status)) { return ring(it.progress.done, it.progress.total); }
  const [icon, color] = STATUS_ICONS[it.status] || STATUS_ICONS.todo;
  return new vscode.ThemeIcon(icon, color ? new vscode.ThemeColor(color) : undefined);
}

function tooltip(p, it, isParent) {
  const md = new vscode.MarkdownString(undefined, true);
  md.appendMarkdown(`**${it.number ? `${it.number} ` : ''}${esc(it.title)}**  \n`);
  md.appendMarkdown(`${t(`wiStatus.${it.status}`)}${it.draft ? ` · ${t('wiDraft')}` : ''}${it.owner ? ` · ${esc(it.owner)}` : ''}  \n`);
  if (isParent && it.progress) {
    const b = it.progress.bar;
    md.appendMarkdown(`${t('wiProgressWords', b.accepted, it.progress.leaves, b.review)}  \n`);
  }
  if (it.blocked && it.blocked.length) { md.appendMarkdown(`$(lock) ${t('wiBlockedBy', it.blocked.map((id) => (p.items.find((x) => x.id === id) || {}).title || id).join(', '))}  \n`); }
  if (it.runtime && it.runtime.question) { md.appendMarkdown(`$(bell-dot) ${esc(it.runtime.question.text)}  \n`); }
  if (chatClosed(it)) { md.appendMarkdown(`$(comment-discussion) ${esc(t('wiChatClosedTip'))}  \n`); }
  if (it.branch) { md.appendMarkdown(`$(git-branch) \`${it.branch}\`  \n`); }
  if (it.flags.length) { md.appendMarkdown(it.flags.map((f) => `\`${f}\``).join(' ')); }
  return md;
}
const esc = (s) => String(s || '').replace(/[\\`*_{}[\]()#+\-.!|<>]/g, '\\$&');

class WorkTree {
  constructor() {
    this.changed = new vscode.EventEmitter();
    this.onDidChangeTreeData = this.changed.event;
    this.dragMimeTypes = [MIME];
    this.dropMimeTypes = [MIME];
  }

  refresh() { this.changed.fire(); }

  getChildren(node) {
    if (!node) {
      const open = new Set((vscode.workspace.workspaceFolders || []).map((f) => f.uri.fsPath));
      return [...projects.values()].sort((a, b) => (open.has(b.folder) - open.has(a.folder)) || a.title.localeCompare(b.title)).map((p) => ({ p }));
    }
    const p = projectOf(node.p.id);
    if (!p) { return []; }
    const at = node.it ? node.it.id : p.rootId;
    const errors = node.it ? [] : p.items.filter((i) => i.error).map((it) => ({ p, it, error: true }));
    return [...errors, ...childrenOf(p, at).filter((it) => shown(p, it)).map((it) => ({ p, it }))];
  }

  getParent(node) {
    if (!node.it) { return null; }
    const p = projectOf(node.p.id);
    const parent = p && p.items.find((x) => x.id === node.it.parent && x.id !== p.rootId);
    return parent ? { p, it: parent } : { p };
  }

  getTreeItem(node) {
    const p = node.p;
    if (!node.it) {
      const root = p.items.find((i) => i.id === p.rootId);
      const item = new vscode.TreeItem(p.title, vscode.TreeItemCollapsibleState.Expanded);
      item.id = p.id;
      item.description = [root && root.progress ? model.progressText(root.progress) : '', p.personal ? t('wiPersonal') : path.basename(p.folder)].filter(Boolean).join(' · ');
      item.iconPath = root && root.progress && root.progress.complete ? new vscode.ThemeIcon('pass-filled', new vscode.ThemeColor('testing.iconPassed')) : root && root.progress && root.progress.total ? ring(root.progress.done, root.progress.total) : new vscode.ThemeIcon('project');
      item.tooltip = `${p.title}\n${p.folder}`;
      item.contextValue = 'wiProject';
      item.command = root ? { command: 'faustian.projects.open', title: '', arguments: [{ p, it: root }] } : undefined;
      return item;
    }
    const it = node.it;
    if (node.error) {
      const item = new vscode.TreeItem(t('wiUnreadable', `${it.id}.md`), vscode.TreeItemCollapsibleState.None);
      item.id = `${p.id}/${it.id}`;
      item.description = it.error;
      item.iconPath = new vscode.ThemeIcon('error', new vscode.ThemeColor('errorForeground'));
      item.tooltip = t('wiUnreadableTip');
      item.command = { command: 'vscode.open', title: '', arguments: [vscode.Uri.file(it.file)] };
      item.contextValue = 'wiError';
      return item;
    }
    const kids = childrenOf(p, it.id);
    const isParent = kids.some((k) => !k.draft) || kids.length > 0;
    const depth = (it.number || '').split('.').length;
    const item = new vscode.TreeItem(`${it.number ? `${it.number} ` : ''}${it.title}`, kids.length ? (depth < 2 ? vscode.TreeItemCollapsibleState.Expanded : vscode.TreeItemCollapsibleState.Collapsed) : vscode.TreeItemCollapsibleState.None);
    item.id = `${p.id}/${it.id}`;
    const parts = [];
    if (it.draft) { parts.push(t('wiDraft')); }
    if (isParent && it.progress && it.progress.total) {
      parts.push(model.progressText(it.progress));
      if (it.progress.needYou) { parts.push(t('wiNeedYouCount', it.progress.needYou)); }
      if (it.progress.toReview) { parts.push(t('wiToReviewCount', it.progress.toReview)); }
    } else {
      const chat = lastChat(it);
      if (chat && ['running', 'reopened'].includes(it.status)) { parts.push([chat.nickname, chat.account].filter(Boolean).join(' · ')); }
      if (chatClosed(it)) { parts.push(t('wiChatClosed')); }
    }
    if (it.flags.length) { parts.push(it.flags.map((f) => `#${f}`).join(' ')); }
    item.description = parts.join(' · ');
    item.iconPath = iconFor(p, it, isParent && it.progress && it.progress.total > 0);
    item.tooltip = tooltip(p, it, isParent);
    const blocked = it.blocked && it.blocked.length > 0;
    const tokens = ['wi', `st-${it.status}`];
    // A parent that is complete has nothing to start; starting it would give it work of its own.
    if (!it.draft && !blocked && it.status === 'todo' && !(it.progress && it.progress.complete)) { tokens.push('start'); }
    if (!it.draft && lastChat(it) && ['running', 'reopened', 'todo'].includes(it.status)) { tokens.push('continue'); }
    if (['done', 'toReview'].includes(it.status)) { tokens.push('review'); }
    if (chatClosed(it)) { tokens.push('openChat'); }
    if (kids.some((k) => k.draft)) { tokens.push('drafts'); }
    if (it.draft) { tokens.push('draft'); }
    if (it.runtime && it.runtime.worktree) { tokens.push('worktree'); }
    item.contextValue = tokens.join(' ');
    item.command = { command: 'faustian.projects.open', title: '', arguments: [{ p, it }] };
    return item;
  }

  handleDrag(sources, data) {
    data.set(MIME, new vscode.DataTransferItem(sources.filter((s) => s.it && !s.error).map((s) => ({ project: s.p.id, item: s.it.id }))));
  }

  /**
   * Dropping onto a sibling puts the item before it; onto any other item, under it as its last
   * child; onto the project, at the top level.
   */
  async handleDrop(target, data) {
    const entry = data.get(MIME);
    if (!entry || !target) { return; }
    const dragged = entry.value || [];
    for (const d of dragged) {
      const p = projectOf(d.project);
      if (!p || p.id !== target.p.id) { continue; }
      const it = p.items.find((x) => x.id === d.item);
      if (!it || (target.it && target.it.id === it.id)) { continue; }
      let args;
      if (!target.it) { args = { parent: p.rootId }; }
      else if (target.it.parent === it.parent) { args = { before: target.it.id }; }
      else { args = { parent: target.it.id }; }
      const r = await call('item.move', { project: p.id, item: it.id, ...args });
      if (!r.ok) { vscode.window.showWarningMessage(r.error); }
    }
  }
}

// ---------------------------------------------------------------- the review queue

/** Done and to-review items of every project, oldest first. */
function queue() {
  const out = [];
  for (const p of projects.values()) { for (const it of p.items) { if (!it.error && !it.draft && (it.status === 'done' || it.status === 'toReview')) { out.push({ p, it }); } } }
  return out.sort((a, b) => String(a.it.updated).localeCompare(String(b.it.updated)));
}

const fileCounts = new Map(); // `${folder}|${base}|${branch}|${rev}` -> number | 'pending'

class ReviewTree {
  constructor() {
    this.changed = new vscode.EventEmitter();
    this.onDidChangeTreeData = this.changed.event;
  }

  refresh() { this.changed.fire(); }

  getChildren(node) { return node ? [] : queue(); }

  getTreeItem({ p, it }) {
    const item = new vscode.TreeItem(`${it.number ? `${it.number} ` : ''}${it.title}`, vscode.TreeItemCollapsibleState.None);
    item.id = `review/${p.id}/${it.id}`;
    const chat = lastChat(it);
    const parts = [chat ? chat.nickname : '', it.branch || ''];
    const base = it.runtime && it.runtime.base;
    if (it.branch && base) {
      const key = `${p.folder}|${base}|${it.branch}|${it.rev}`;
      const n = fileCounts.get(key);
      if (n === undefined) {
        fileCounts.set(key, 'pending');
        gitm.changedFiles(p.folder, base, it.branch).then((files) => { fileCounts.set(key, files ? files.length : 0); this.refresh(); });
      } else if (n !== 'pending') { parts.push(n === 1 ? t('wiFiles1') : t('wiFiles', n)); }
    }
    item.description = [...parts.filter(Boolean), p.title].join(' · ');
    item.iconPath = iconFor(p, it, false);
    item.tooltip = tooltip(p, it, false);
    item.contextValue = 'wi review';
    item.command = { command: 'faustian.projects.review', title: '', arguments: [{ p, it }] };
    return item;
  }
}

// ---------------------------------------------------------------- commands

async function pickFilter() {
  const pick = await vscode.window.showQuickPick(FILTERS.map((f) => ({ label: `${f === filter ? '$(check) ' : ''}${t(`wiFilter.${f}`)}`, f })), { placeHolder: t('wiFilterPick') });
  if (!pick) { return; }
  filter = pick.f;
  vscode.commands.executeCommand('setContext', 'faustian.workFilter', filter);
  workView.description = filter === 'all' ? undefined : t(`wiFilter.${filter}`);
  work.refresh();
}

async function searchItems() {
  const all = [];
  for (const p of projects.values()) { for (const it of p.items) { if (!it.error && it.id !== p.rootId) { all.push({ label: `${it.number} ${it.title}`, description: `${t(`wiStatus.${it.status}`)} · ${p.title}`, detail: it.id, p, it }); } } }
  const pick = await vscode.window.showQuickPick(all, { placeHolder: t('wiSearch'), matchOnDescription: true, matchOnDetail: true });
  if (pick) { openItemPage(pick.p, pick.it); }
}

async function pickProject() {
  const list = [...projects.values()];
  if (list.length <= 1) { return list[0] || null; }
  const pick = await vscode.window.showQuickPick(list.map((p) => ({ label: p.title, description: p.folder, p })), { placeHolder: t('wiPickProject') });
  return pick ? pick.p : null;
}

/**
 * An account for an item: the one it used last, then the project's others, then the rest. One with a
 * zero balance stays on the list with its balance said (it works on free models), after the others.
 */
async function pickAccount(p, it, placeHolder, exclude) {
  const accounts = host.accounts().filter((a) => !exclude || !exclude.has(a.id));
  if (!accounts.length) { vscode.window.showWarningMessage(t('wiNoAccounts')); return null; }
  const used = new Map();
  for (const x of p.items) { for (const c of (x.runtime && x.runtime.chats) || []) { used.set(c.account, Math.max(used.get(c.account) || 0, c.started || 0)); } }
  const mine = it && it.runtime && it.runtime.account;
  const statusOf = (a) => (host.statusOf ? host.statusOf(a.id) : null);
  const rank = (a) => (a.id === mine ? 2e15 : used.get(a.id) || 0);
  const sorted = balance.creditFirst(accounts.sort((a, b) => rank(b) - rank(a)), (a) => a.id !== mine && balance.isEmpty(statusOf(a)));
  const pick = await vscode.window.showQuickPick(sorted.map((a) => ({
    label: `${host.toolName(a.tool)} · ${a.label}`,
    description: [a.id === mine ? t('wiLastUsed') : used.has(a.id) ? t('wiUsedHere') : '', balance.line(statusOf(a), { tool: a.tool })].filter(Boolean).join(' · '),
    account: a,
  })), { placeHolder });
  return pick ? pick.account : null;
}

async function newProject() {
  const open = (vscode.workspace.workspaceFolders || []).map((f) => f.uri.fsPath);
  const taken = new Set([...projects.values()].map((p) => p.folder));
  const folders = [...new Set([...open, ...host.knownFolders()])].filter((f) => !taken.has(f));
  const pick = await vscode.window.showQuickPick([
    ...folders.slice(0, 60).map((f) => ({ label: `$(folder) ${path.basename(f)}`, description: f.replace(require('os').homedir(), '~'), folder: f })),
    { label: `$(folder-opened) ${t('chooseFolder')}`, choose: true },
  ], { placeHolder: t('wiNewFolder') });
  if (!pick) { return; }
  let folder = pick.folder;
  if (pick.choose) {
    const chosen = await vscode.window.showOpenDialog({ canSelectFolders: true, canSelectFiles: false, canSelectMany: false, openLabel: t('chooseFolderDo') });
    if (!chosen || !chosen[0]) { return; }
    folder = chosen[0].fsPath;
  }
  const title = await vscode.window.showInputBox({ title: t('wiNewProject'), prompt: t('wiNewTitle'), value: path.basename(folder), ignoreFocusOut: true });
  if (!title) { return; }
  const goal = await vscode.window.showInputBox({ title: t('wiNewProject'), prompt: t('wiNewGoal'), ignoreFocusOut: true });
  if (goal === undefined) { return; }
  const repo = await gitm.isRepo(folder);
  const current = repo ? await gitm.currentBranch(folder) : '';
  const baseBranch = repo ? await vscode.window.showInputBox({ title: t('wiNewProject'), prompt: t('wiNewBase'), value: current || 'main', ignoreFocusOut: true }) : 'main';
  if (baseBranch === undefined) { return; }
  const where = await vscode.window.showQuickPick([
    { label: t('wiWhereRepo'), description: '.faustian/project/', detail: t('wiWhereRepoHint'), personal: false },
    { label: t('wiWherePersonal'), description: '~/.faustian/projects/', detail: t('wiWherePersonalHint'), personal: true },
  ], { placeHolder: t('wiWhere') });
  if (!where) { return; }
  const r = await call('project.create', { folder, title, goal, baseBranch: baseBranch || 'main', personal: where.personal });
  if (!r.ok) { vscode.window.showErrorMessage(r.error); return; }
  projects.set(r.data.id, r.data);
  redraw();
  // The folder's project taken off the list earlier came back instead (its items were kept).
  if (r.data.restored) { log('project brought back', { project: r.data.id }); vscode.window.showInformationMessage(t('wiRestored', r.data.title || title)); return; }
  log('project created', { project: r.data.id, personal: where.personal });
  const planNow = await vscode.window.showInformationMessage(t('wiCreated', title), t('wiPlanWithAgent'));
  if (planNow) { plan({ p: r.data, it: r.data.items.find((i) => i.id === r.data.rootId) }); }
}

/** Plan With An Agent on the goal, or Break Down on an item: a planner chat whose reply makes drafts. */
async function plan(node) {
  let target = node && node.p ? node : null;
  if (!target) { const p = await pickProject(); if (!p) { return; } target = { p, it: p.items.find((i) => i.id === p.rootId) }; }
  if (!target.it) { target = { p: target.p, it: target.p.items.find((i) => i.id === target.p.rootId) }; }
  const account = await pickAccount(target.p, null, t('wiPlannerAccount'));
  if (!account || !canStart(account)) { return; }
  const r = await call('plan.start', { project: target.p.id, item: target.it.id, account: account.id });
  if (!r.ok) { vscode.window.showErrorMessage(r.error); return; }
  openItemChat(account, r.data);
}

async function commitChanges() {
  const p = await pickProject();
  if (!p) { vscode.window.showInformationMessage(t('wiNoProjects')); return; }
  const r = await call('project.commit', { project: p.id });
  if (!r.ok) { vscode.window.showWarningMessage(r.error); return; }
  vscode.window.showInformationMessage(r.data.committed ? t('wiCommitted', r.data.message.split('\n')[0]) : t('wiNothingToCommit'));
}

/** Whether the account's agent can start here; says why not. Checked before a worktree is made. */
function canStart(account) {
  const why = host.canStart(account);
  if (why) { vscode.window.showErrorMessage(why); }
  return !why;
}

/** Opens a chat for an item (worker, planner or reviewer) and binds it once the agent gives its id. */
function openItemChat(account, start) {
  const session = host.startChat(account, start.cwd);
  if (!session) { return null; }
  const bind = (sessionId) => call('item.bind', { project: start.project, item: start.item, sessionId, account: account.id, nickname: session.nickname, role: start.role || 'worker', tool: account.tool, ...(start.role === 'reviewer' ? { mayAccept: !!start.mayAccept } : {}) })
    .then((r) => { if (!r.ok) { log('item chat not bound', { error: r.error }); } });
  const before = session.onSessionId;
  let bound = false;
  session.onSessionId = (id) => { before(id); if (!bound && id) { bound = true; bind(id); } };
  session.send(start.prompt, { label: start.label });
  log('item chat started', { project: start.project, item: start.item, role: start.role || 'worker', account: account.id });
  return session;
}

/** The hub asks this window to open an item's chat (an agent started its child, or the CLI). */
function openChatFromHub(start) {
  const account = host.accounts().find((a) => a.id === start.account);
  if (!account) { return { ok: false, error: t('remoteNoAccount') }; }
  const session = openItemChat(account, start);
  return session ? { ok: true, data: { chat: session.id } } : { ok: false, error: t('remoteStartFailed') };
}

/** Something for an item's chat: a notice, or a message (resuming the chat when it is closed). */
async function deliver(d) {
  if (!d || !d.sessionId) { return { ok: false, error: 'no chat' }; }
  try {
    const open = host.sessions().find((s) => s.sessionId === d.sessionId);
    if (d.kind === 'notice') { if (open) { open.append({ kind: 'notice', text: d.text }); } return { ok: true }; }
    const session = open || await host.resumeChat(d.account, d.sessionId, d.cwd);
    if (!session) { return { ok: false, error: t('remoteNoChat') }; }
    session.send(d.text, { label: d.label });
    return { ok: true };
  } catch (err) {
    return { ok: false, error: err.message };
  }
}

/** Runs an item command; from the tree, the item page or the palette. */
async function act(name, node) {
  if (!node || !node.p) { return; }
  const p = projectOf(node.p.id) || node.p;
  const it = node.it ? (p.items.find((x) => x.id === node.it.id) || node.it) : p.items.find((x) => x.id === p.rootId);
  if (!it) { return; }
  const base = { project: p.id, item: it.id };
  const show = (r) => { if (!r.ok) { vscode.window.showWarningMessage(r.error); } return r; };
  switch (name) {
    case 'open': openItemPage(p, it); return;
    case 'review': pages.openReview(p, it); return;
    case 'start': {
      const account = await pickAccount(p, it, t('wiStartAccount', it.title));
      if (!account || !canStart(account)) { return; }
      const r = show(await call('item.start', { ...base, account: account.id }));
      if (r.ok) { openItemChat(account, r.data); }
      return;
    }
    // Sohbeti aç: the chat closed when the item's work was finished, resumed as Continue does.
    case 'openChat':
    case 'continue': {
      const r = show(await call('item.continue', base));
      if (!r.ok) { return; }
      const session = await host.resumeChat(r.data.account, r.data.sessionId, r.data.cwd);
      if (!session) { vscode.window.showWarningMessage(t('wiChatGone')); }
      return;
    }
    case 'askReviewer': {
      const own = new Set();
      const account = await pickAccount(p, null, t('wiReviewerAccount'), own);
      if (!account || !canStart(account)) { return; }
      const may = await vscode.window.showQuickPick([{ label: t('wiMayAcceptNo'), may: false }, { label: t('wiMayAcceptYes'), detail: t('wiMayAcceptHint'), may: true }], { placeHolder: t('wiMayAccept') });
      if (!may) { return; }
      const r = show(await call('review.start', { ...base, account: account.id, mayAccept: may.may }));
      if (r.ok) { openItemChat(account, r.data); }
      return;
    }
    case 'accept': {
      const r = show(await call('item.accept', base));
      if (r.ok && r.data.deliver) { deliver(r.data.deliver); }
      return;
    }
    case 'reopen': {
      // The shell's review page (shell/areas/ajanlar.js) gives the comment written there.
      const comment = (typeof node.comment === 'string' && node.comment.trim()) || await vscode.window.showInputBox({ title: t('wiReopenTitle', it.title), prompt: t('wiReopenPrompt'), ignoreFocusOut: true, validateInput: (v) => (v.trim() ? null : t('wiReopenNeeded')) });
      if (!comment) { return; }
      const r = show(await call('item.reopen', { ...base, comment }));
      if (r.ok && r.data.deliver) { const d = await deliver(r.data.deliver); if (!d.ok) { vscode.window.showWarningMessage(d.error); } }
      return;
    }
    case 'addChild': {
      const title = await vscode.window.showInputBox({ title: t('wiAddChild'), prompt: t('wiAddChildPrompt', it.title), ignoreFocusOut: true });
      if (title && title.trim()) { show(await call('items.create', { project: p.id, parent: it.id, ...(node.draft === true ? { draft: true } : {}), items: [{ title: title.trim() }] })); }
      return;
    }
    case 'breakDown': await plan({ p, it }); return;
    case 'setStatus': {
      const pick = await vscode.window.showQuickPick(model.STATUSES.filter((s) => s !== it.status).map((s) => ({ label: t(`wiStatus.${s}`), s })), { placeHolder: t('wiSetStatus') });
      if (!pick) { return; }
      if (pick.s === 'reopened') { act('reopen', { p, it }); return; }
      if (pick.s === 'accepted') { act('accept', { p, it }); return; }
      show(await call('item.setStatus', { ...base, status: pick.s }));
      return;
    }
    case 'flags': {
      const v = await vscode.window.showInputBox({ title: t('wiFlags'), prompt: t('wiFlagsPrompt'), value: it.flags.join(', '), ignoreFocusOut: true });
      if (v !== undefined) { show(await call('item.edit', { ...base, flags: v.split(/[,\s]+/).filter(Boolean) })); }
      return;
    }
    case 'blockedBy': {
      const picks = await vscode.window.showQuickPick(p.items.filter((x) => !x.error && x.id !== it.id && x.id !== p.rootId).map((x) => ({ label: `${x.number} ${x.title}`, description: t(`wiStatus.${x.status}`), id: x.id, picked: it.blockedBy.includes(x.id) })), { canPickMany: true, placeHolder: t('wiBlockedByPick', it.title) });
      if (picks) { show(await call('item.edit', { ...base, blockedBy: picks.map((x) => x.id) })); }
      return;
    }
    case 'drop': show(await call('item.drop', base)); return;
    case 'delete': {
      const kids = childrenOf(p, it.id).length;
      const yes = t('wiDeleteYes');
      if ((await vscode.window.showWarningMessage(kids ? t('wiDeleteAskKids', it.title, kids) : t('wiDeleteAsk', it.title), { modal: true }, yes)) !== yes) { return; }
      show(await call('item.delete', { ...base, withChildren: true }));
      return;
    }
    case 'acceptPlan': show(await call('plan.accept', base)); return;
    case 'discardPlan': {
      const yes = t('wiDiscardYes');
      if ((await vscode.window.showWarningMessage(t('wiDiscardAsk', it.title), { modal: true }, yes)) === yes) { show(await call('plan.discard', base)); }
      return;
    }
    case 'openWorktree': {
      const dir = it.runtime && it.runtime.worktree;
      if (dir && fs.existsSync(dir)) { vscode.commands.executeCommand('vscode.openFolder', vscode.Uri.file(dir), { forceNewWindow: true }); }
      return;
    }
    case 'copyId': vscode.env.clipboard.writeText(it.id); return;
    case 'moveInto': {
      const pick = await vscode.window.showQuickPick([{ label: `$(project) ${p.title}`, id: p.rootId }, ...p.items.filter((x) => !x.error && x.id !== it.id && x.id !== p.rootId).map((x) => ({ label: `${x.number} ${x.title}`, id: x.id }))], { placeHolder: t('wiMoveInto', it.title) });
      if (pick) { show(await call('item.move', { ...base, parent: pick.id })); }
      return;
    }
    case 'answer': {
      const r = show(await call('item.answer', { ...base, answer: node.text }));
      if (r.ok && r.data.deliver) { deliver(r.data.deliver); }
      return;
    }
    default:
  }
}

function openItemPage(p, it) { pages.openItem(p, it); }

/**
 * Starts several items, each in its own worktree and chat: `list` is `[{ it, account? }]` (an
 * account id). Items without an account get the one picked once for all of them. Stops at the
 * first that fails and says why.
 */
async function startMany(p, list) {
  let picked = null;
  let started = 0;
  for (const { it, account: id } of list) {
    let account = id ? host.accounts().find((a) => a.id === id) : null;
    if (!account) {
      if (!picked) { picked = await pickAccount(p, it, t('wiStartAccount', list.length > 1 ? `${list.length}` : it.title)); }
      account = picked;
    }
    if (!account || !canStart(account)) { break; }
    const r = await call('item.start', { project: p.id, item: it.id, account: account.id });
    if (!r.ok) { vscode.window.showWarningMessage(r.error); break; }
    openItemChat(account, r.data);
    started++;
  }
  log('items started together', { project: p.id, asked: list.length, started });
  return started;
}

/** Opens an item's last chat of a role (worker, planner, reviewer), resuming it when it is closed. */
async function openRoleChat(p, it, role) {
  const chats = ((it.runtime && it.runtime.chats) || []).filter((c) => c.role === role);
  const chat = chats[chats.length - 1];
  if (!chat) { return null; }
  const cwd = role === 'worker' && it.runtime.worktree ? it.runtime.worktree : p.folder;
  const session = await host.resumeChat(chat.account, chat.sessionId, cwd);
  if (!session) { vscode.window.showWarningMessage(t('wiChatGone')); }
  return session;
}

// ---------------------------------------------------------------- the end of a turn

/** Where a chat is bound: `{ p, it, chat }`, or null. */
function bindingOf(sessionId) {
  if (!sessionId) { return null; }
  for (const p of projects.values()) {
    for (const it of p.items) {
      const chat = (it.runtime && it.runtime.chats || []).find((c) => c.sessionId === sessionId);
      if (chat) { return { p, it, chat }; }
    }
  }
  return null;
}

/**
 * A turn ended in some chat. A chat bound to an item may report with the text protocols: a planner's
 * `faustian-items` block becomes drafts; a worker's or reviewer's `ITEM:` lines become operations,
 * checked by the hub as that agent.
 */
async function turnEnded(session, reply) {
  if (closing.has(session.sessionId)) { closeSoon(session); }
  const b = bindingOf(session.sessionId);
  if (!b) { return; }
  const as = session.sessionId;
  const notice = (text) => session.append({ kind: 'notice', text });
  const base = { project: b.p.id, item: b.it.id };
  try {
    if (b.chat.role === 'planner') {
      const block = protocol.itemsBlock(reply);
      if (!block) { return; }
      if (block.items.length) {
        // The planner answers a change with the whole block again: it replaces the draft, not adds to it.
        if (b.p.items.some((i) => i.draft && i.parent === b.it.id)) { await call('plan.discard', base); }
        const r = await call('items.create', { ...base, parent: b.it.id, items: block.items }, as);
        notice(r.ok ? t('wiDraftsMade', countItems(block.items)) : t('wiProtocolRefused', r.error));
      }
      for (const problem of block.problems) { notice(t('wiProtocolProblem', problem)); }
      return;
    }
    const { actions, problems } = protocol.itemLines(reply);
    for (const problem of problems) { notice(t('wiProtocolProblem', problem)); }
    const findings = [];
    let verdict = null;
    for (const a of actions) {
      let r = { ok: true };
      if (a.kind === 'done') { r = await call('item.setStatus', { ...base, status: 'done', summary: a.text }, as); }
      else if (a.kind === 'review') { r = await call('item.requestReview', { ...base, note: a.text }, as); }
      else if (a.kind === 'ask') { r = await call('item.ask', { ...base, question: a.text }, as); }
      else if (a.kind === 'flag') { r = await call('item.flags', { ...base, add: a.add, remove: a.remove }, as); }
      else if (a.kind === 'finding') { findings.push({ severity: a.severity, file: a.file, line: a.line, text: a.text }); }
      else if (a.kind === 'verdict') { verdict = a; }
      if (!r.ok) { notice(t('wiProtocolRefused', r.error)); }
    }
    if (findings.length || verdict) {
      const r = await call('review.submit', { ...base, findings, verdict: verdict ? verdict.verdict : undefined, comment: verdict ? verdict.comment : undefined }, as);
      if (!r.ok) { notice(t('wiProtocolRefused', r.error)); }
      else {
        notice(r.data.applied ? t('wiVerdictApplied', t(`wiStatus.${r.data.status}`)) : r.data.recommendation ? t('wiVerdictRecommended', r.data.recommendation) : t('wiFindingsLogged', findings.length));
        if (r.data.deliver) { deliver(r.data.deliver); }
      }
    }
    // A reopened item is running again once its agent has taken the comment up.
    if (b.chat.role === 'worker' && b.it.status === 'reopened' && !actions.some((a) => a.kind === 'done' || a.kind === 'review')) {
      await call('item.setStatus', { ...base, status: 'running' }, as);
    }
  } catch (err) {
    log('work item protocol failed', { error: err.message });
  }
}

// ---------------------------------------------------------------- closing finished chats

/**
 * sessionId -> `{ project, item }`: worker chats open here whose item just went from running to
 * done or to review (the agent said its work is finished). Each is closed (its tab or frame, and
 * its agent's process) once its last turn has ended and nothing waits for the user; its transcript
 * stays with the agent, and Sohbeti aç resumes it.
 */
const closing = new Map();
/** Kept a moment after the last turn, so its last words are seen before the chat goes. */
const CLOSE_AFTER_MS = 1500;
const closeTimers = new Map();
const WORKING = ['running', 'reopened'];
const FINISHED = ['done', 'toReview'];
/**
 * The user wrote to the chat themselves since Faustian's last message to it (the item's prompt, a
 * review sent back, an answer: those carry a label), or has a message waiting: the chat is theirs.
 */
function userWrote(session) {
  if ((session.queued || []).some((q) => !q.label)) { return true; }
  for (let i = session.items.length - 1; i >= 0; i--) {
    const x = session.items[i];
    if (x.kind === 'user') { if (x.label) { return false; } return true; }
  }
  return false;
}
const closeFinished = () => vscode.workspace.getConfiguration('faustian.projects').get('closeFinishedChats', true);

/** A project changed: items that just finished have their worker chat closed here when it may be. */
function noteFinished(before, snapshot) {
  if (!before || !host) { return; }
  const was = new Map(before.items.map((i) => [i.id, i]));
  for (const it of snapshot.items) {
    const old = was.get(it.id);
    const chat = !it.error && lastChat(it);
    if (!old || old.error || !chat) { continue; }
    // Sent back to work (reopened by a review): its chat is working again.
    if (WORKING.includes(it.status)) { closing.delete(chat.sessionId); continue; }
    if (!FINISHED.includes(it.status) || !WORKING.includes(old.status) || !closeFinished()) { continue; }
    const session = host.sessions().find((s) => s.sessionId === chat.sessionId);
    if (!session) { continue; }
    closing.set(chat.sessionId, { project: snapshot.id, item: it.id });
    log('finished item chat to close', { project: snapshot.id, item: it.id, chat: session.nickname });
    closeSoon(session);
  }
}

function closeSoon(session) {
  clearTimeout(closeTimers.get(session.id));
  closeTimers.set(session.id, setTimeout(() => { closeTimers.delete(session.id); closeIfDone(session); }, CLOSE_AFTER_MS));
}

/**
 * What keeps a finished item's chat open now: '' when nothing does. Mid-turn (running, a permission
 * card, starting), a failed or closed agent, a message waiting to be sent, an open permission or
 * sign-in card, or a question or choices for the user.
 */
function keepsOpen(session, it) {
  if (session.state !== 'idle') { return session.state; }
  if ((session.queued || []).length) { return 'queued'; }
  if (session.items.some((i) => (i.kind === 'permission' && !i.decision) || (i.kind === 'signin' && i.state === 'ask'))) { return 'asks'; }
  if (it.needsYou || (it.runtime && it.runtime.question)) { return 'question'; }
  const last = [...session.items].reverse().find((i) => i.kind === 'agent');
  if (last && /```faustian-choices/.test(last.text || '')) { return 'choices'; }
  return '';
}

function closeIfDone(session) {
  const want = closing.get(session.sessionId);
  if (!want) { return; }
  const p = projectOf(want.project);
  const it = p && p.items.find((x) => x.id === want.item);
  const open = host.sessions().includes(session);
  // The item is not finished any more, the setting was turned off, the chat is gone, or the user wrote to it.
  if (!it || !FINISHED.includes(it.status) || !closeFinished() || !open || userWrote(session)) {
    closing.delete(session.sessionId);
    return;
  }
  // Waits for the end of its turn, or for the user: tried again when a turn ends (turnEnded).
  if (keepsOpen(session, it)) { return; }
  closing.delete(session.sessionId);
  log('finished item chat closed', { project: p.id, item: it.id, chat: session.nickname, account: session.account && session.account.id });
  call('item.chatClosed', { project: p.id, item: it.id, sessionId: session.sessionId }).then((r) => { if (!r.ok) { log('closed chat not marked', { error: r.error }); } });
  host.closeChat(session);
}

const countItems = (list) => list.reduce((n, x) => n + 1 + countItems(x.children || []), 0);

/** True when the chat is bound to a work item that is running (a sleeping chat would hold it up). */
function running(sessionId) {
  const b = bindingOf(sessionId);
  return !!b && ['running', 'reopened'].includes(b.it.status);
}

module.exports = { init, turnEnded, projects, act, running, onChange, startMany, openRoleChat, newProject, removeProject, bindingOf, call: (op, args) => call(op, args) };
