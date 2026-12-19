// The item page and the review page: editor tabs (webviews) drawn by media/workitem.js from the
// state sent here. Edits go to the hub as operations with the revision they were made from, so an
// edit from a stale page is refused and the page shows the current text.
const vscode = require('vscode');
const fs = require('fs');
const path = require('path');
const i18n = require('../i18n');
const gitm = require('./git');

const { t } = i18n;
const SCHEME = 'faustian-git';
let ctx = null; // { host, projects, act, call, open }
/** `${mode}:${project}/${item}` -> { panel, project, item, mode } */
const open = new Map();

function init(c) {
  ctx = c;
  c.host.context.subscriptions.push(vscode.workspace.registerTextDocumentContentProvider(SCHEME, {
    provideTextDocumentContent(uri) {
      const q = JSON.parse(decodeURIComponent(uri.query));
      return q.ref ? gitm.show(q.folder, q.ref, q.file) : '';
    },
  }));
}

const openItem = (p, it) => show('item', p, it);
const openReview = (p, it) => show('review', p, it);

function show(mode, p, it) {
  const key = `${mode}:${p.id}/${it.id}`;
  const there = open.get(key);
  if (there) { there.panel.reveal(); draw(there); return; }
  const root = ctx.host.context.extensionUri;
  const panel = vscode.window.createWebviewPanel(`faustian.${mode === 'review' ? 'review' : 'item'}Page`, `${mode === 'review' ? '◉ ' : '▣ '}${it.title}`, vscode.ViewColumn.Active, { enableScripts: true, retainContextWhenHidden: true, localResourceRoots: [vscode.Uri.joinPath(root, 'media')] });
  panel.iconPath = vscode.Uri.joinPath(root, 'media', 'projects.svg');
  const entry = { panel, project: p.id, item: it.id, mode, git: null, gitKey: '' };
  open.set(key, entry);
  panel.onDidDispose(() => open.delete(key));
  panel.webview.html = html(panel.webview, root, mode);
  panel.webview.onDidReceiveMessage((m) => onMessage(entry, m).catch((err) => vscode.window.showWarningMessage(err.message)));
}

/** Redraws every open page (the hub sent a change). */
function refresh() { for (const entry of open.values()) { draw(entry); } }

async function draw(entry) {
  const p = ctx.projects.get(entry.project);
  const it = p && p.items.find((x) => x.id === entry.item);
  if (!p || !it) { entry.panel.webview.postMessage({ type: 'gone' }); return; }
  entry.panel.title = `${entry.mode === 'review' ? '◉ ' : '▣ '}${it.title}`;
  const detail = await ctx.call('item.get', { project: p.id, item: it.id });
  const base = it.runtime && it.runtime.base;
  // Git facts come from git, not from the agent's word; read again when the item changes.
  const gitKey = `${it.branch}|${base}|${it.rev}`;
  if (it.branch && base && entry.gitKey !== gitKey) {
    entry.gitKey = gitKey;
    const [files, commits, mergeBase] = await Promise.all([gitm.changedFiles(p.folder, base, it.branch), gitm.commits(p.folder, base, it.branch), gitm.git(p.folder, ['merge-base', base, it.branch])]);
    entry.git = { base, branch: it.branch, files: files || [], commits: commits || [], mergeBase: mergeBase.stdout.trim(), missing: files === null };
  }
  const projectRel = p.personal ? null : path.relative(p.folder, p.dir).split(path.sep).join('/');
  const log = detail.ok ? detail.data.log : [];
  const reviews = log.filter((e) => e.kind === 'review');
  const claims = log.filter((e) => e.kind === 'claims').pop();
  const kids = p.items.filter((x) => !x.error && x.parent === it.id).sort((a, b) => (a.order < b.order ? -1 : 1));
  entry.panel.webview.postMessage({
    type: 'state',
    mode: entry.mode,
    project: { id: p.id, title: p.title, folder: p.folder, personal: p.personal, isRoot: p.rootId === it.id },
    item: it,
    ancestors: detail.ok ? detail.data.ancestors : [],
    dependencies: it.blockedBy.map((id) => p.items.find((x) => x.id === id)).filter((x) => x && !x.error).map((x) => ({ id: x.id, number: x.number, title: x.title, status: x.status })),
    children: kids.map((x) => ({ id: x.id, number: x.number, title: x.title, status: x.status, draft: x.draft, progress: x.progress })),
    log: log.slice().reverse(),
    reviews,
    claims: claims ? claims.criteria : [],
    git: entry.git ? { ...entry.git, projectChanged: projectRel ? entry.git.files.filter((f) => f.path.startsWith(`${projectRel}/`)).map((f) => f.path) : [] } : null,
    accountNames: Object.fromEntries(ctx.host.accounts().map((a) => [a.id, `${ctx.host.toolName(a.tool)} · ${a.label}`])),
  });
}

async function onMessage(entry, m) {
  const p = ctx.projects.get(entry.project);
  const it = p && p.items.find((x) => x.id === entry.item);
  if (!p || !it) { return; }
  const base = { project: p.id, item: it.id };
  switch (m.type) {
    case 'ready': draw(entry); return;
    case 'act': ctx.act(m.name, { p, it, text: m.text }); return;
    case 'edit': {
      const r = await ctx.call('item.edit', { ...base, ...m.fields, expectRev: m.rev });
      if (!r.ok) {
        vscode.window.showWarningMessage(r.error);
        if (r.current) { entry.panel.webview.postMessage({ type: 'stale', current: r.current }); }
      }
      return;
    }
    case 'openItem': { const x = p.items.find((y) => y.id === m.id); if (x) { ctx.open(p, x); } return; }
    case 'openChat': {
      const chat = (it.runtime && it.runtime.chats || []).find((c) => c.sessionId === m.sessionId);
      if (chat) { await ctx.host.resumeChat(chat.account, chat.sessionId, it.runtime.worktree && fs.existsSync(it.runtime.worktree) ? it.runtime.worktree : p.folder); }
      return;
    }
    case 'diff': {
      const g = entry.git;
      if (!g) { return; }
      const uri = (ref, file) => vscode.Uri.from({ scheme: SCHEME, path: `/${file}`, query: encodeURIComponent(JSON.stringify({ folder: p.folder, ref, file })) });
      const left = m.status === 'A' ? uri('', m.path) : uri(g.mergeBase || g.base, m.from || m.path);
      const right = m.status === 'D' ? uri('', m.path) : uri(g.branch, m.path);
      vscode.commands.executeCommand('vscode.diff', left, right, `${path.basename(m.path)} (${g.base} ↔ ${g.branch})`, { preview: true });
      return;
    }
    case 'branchDiff': {
      const g = entry.git;
      if (!g) { return; }
      const doc = await vscode.workspace.openTextDocument({ language: 'diff', content: await gitm.branchDiff(p.folder, g.base, g.branch) });
      vscode.window.showTextDocument(doc, { preview: true });
      return;
    }
    case 'openFile': {
      const dir = it.runtime && it.runtime.worktree && fs.existsSync(it.runtime.worktree) ? it.runtime.worktree : p.folder;
      const file = path.resolve(dir, m.file || '');
      if (!require('../platform').isInside(file, dir) || !fs.existsSync(file)) { vscode.window.showWarningMessage(t('fileOpenFailed', m.file)); return; }
      const line = Math.max(0, (Number(m.line) || 1) - 1);
      vscode.window.showTextDocument(vscode.Uri.file(file), { selection: new vscode.Range(line, 0, line, 0) });
      return;
    }
    case 'openFileMd': vscode.window.showTextDocument(vscode.Uri.file(path.join(p.dir, 'items', `${it.id}.md`))); return;
    case 'openPr': if (/^https?:\/\//.test(it.pr || '')) { vscode.env.openExternal(vscode.Uri.parse(it.pr)); } return;
    default:
  }
}

function html(webview, root, mode) {
  const asset = (file) => webview.asWebviewUri(vscode.Uri.joinPath(root, 'media', file));
  const nonce = Math.random().toString(36).slice(2) + Date.now().toString(36);
  const strings = JSON.stringify({ lang: i18n.language(), ...i18n.all() }).replace(/</g, '\\u003c');
  return `<!DOCTYPE html>
<html lang="${i18n.language()}">
<head>
  <meta charset="utf-8">
  <meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src ${webview.cspSource} data:; style-src ${webview.cspSource} 'unsafe-inline'; script-src 'nonce-${nonce}';">
  <link rel="stylesheet" href="${asset('workitem.css')}">
</head>
<body class="${mode}">
  <div id="root"></div>
  <script nonce="${nonce}">window.STR = ${strings}; window.MODE = ${JSON.stringify(mode)};</script>
  <script nonce="${nonce}" src="${asset('workitem.js')}"></script>
</body>
</html>`;
}

module.exports = { init, openItem, openReview, refresh };
