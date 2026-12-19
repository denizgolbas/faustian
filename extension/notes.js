// Notes panel: the markdown files agents live by, in one tree. Agent instructions, Claude memory,
// specs and notes, skills and commands. Files open in the editor's markdown preview; edit and save
// with the editor itself.
const vscode = require('vscode');
const fs = require('fs');
const os = require('os');
const path = require('path');
const { t } = require('./i18n');

const HOME = os.homedir();
const SKIP = new Set(['node_modules', 'vendor', '.git', '.trash', 'dist', 'build']);

function exists(file) {
  try { return fs.lstatSync(file); } catch { return null; }
}

/** Markdown files under `dir`, at most `depth` levels down, newest first. */
function markdownFiles(dir, depth, onlyName) {
  const out = [];
  const walk = (current, level) => {
    let entries = [];
    try { entries = fs.readdirSync(current, { withFileTypes: true }); } catch { return; }
    for (const e of entries) {
      const full = path.join(current, e.name);
      if (e.isDirectory()) {
        if (level < depth && !SKIP.has(e.name)) { walk(full, level + 1); }
      } else if (e.name.endsWith('.md') && (!onlyName || e.name === onlyName)) {
        try { out.push({ file: full, mtime: fs.statSync(full).mtimeMs }); } catch { /* vanished */ }
      }
    }
  };
  walk(dir, 0);
  return out.sort((a, b) => b.mtime - a.mtime);
}

/** `name` and `description` from a file's YAML front matter (Claude memory and skill files have it). */
function frontMatter(file) {
  let head = '';
  try {
    const fd = fs.openSync(file, 'r');
    const buffer = Buffer.alloc(900);
    head = buffer.toString('utf8', 0, fs.readSync(fd, buffer, 0, 900, 0));
    fs.closeSync(fd);
  } catch { return {}; }
  if (!head.startsWith('---')) { return {}; }
  const block = head.slice(3, head.indexOf('\n---', 3) > 0 ? head.indexOf('\n---', 3) : head.length);
  const field = (key) => {
    const m = block.match(new RegExp(`^${key}:\\s*(.*)$`, 'm'));
    return m ? m[1].trim().replace(/^"(.*)"$/, '$1').replace(/\\"/g, '"') : null;
  };
  return { name: field('name'), description: field('description') };
}

class NotesProvider {
  constructor() {
    this.changed = new vscode.EventEmitter();
    this.onDidChangeTreeData = this.changed.event;
  }

  refresh() {
    this.changed.fire();
  }

  getTreeItem(node) {
    if (node.children) {
      const item = new vscode.TreeItem(node.label, node.expanded ? vscode.TreeItemCollapsibleState.Expanded : vscode.TreeItemCollapsibleState.Collapsed);
      item.description = node.description || String(node.children().length);
      item.iconPath = new vscode.ThemeIcon(node.icon || 'folder');
      return item;
    }
    const item = new vscode.TreeItem(node.label, vscode.TreeItemCollapsibleState.None);
    item.description = node.description || '';
    item.tooltip = node.file;
    item.resourceUri = vscode.Uri.file(node.file);
    item.iconPath = new vscode.ThemeIcon(node.warn ? 'warning' : 'markdown');
    item.contextValue = node.warn ? 'noteMissingClaude' : 'note';
    item.command = { command: 'markdown.showPreview', title: '', arguments: [vscode.Uri.file(node.file)] };
    return item;
  }

  getChildren(node) {
    if (node) { return node.children ? node.children() : []; }
    return [
      { label: t('nInstructions'), icon: 'law', expanded: true, children: () => this.instructions() },
      { label: t('nMemory'), icon: 'database', expanded: true, children: () => this.memory() },
      { label: t('nSpecs'), icon: 'notebook', children: () => this.specs() },
      { label: t('nSkills'), icon: 'tools', children: () => this.skills() },
    ];
  }

  workspaceFolders() {
    return (vscode.workspace.workspaceFolders || []).map((f) => f.uri.fsPath);
  }

  /** AGENTS.md / CLAUDE.md / GEMINI.md of each open folder, plus the user-level files. */
  instructions() {
    const out = [];
    for (const folder of this.workspaceFolders()) {
      const name = path.basename(folder);
      const agents = exists(path.join(folder, 'AGENTS.md'));
      const claude = exists(path.join(folder, 'CLAUDE.md'));
      if (agents) { out.push({ label: 'AGENTS.md', file: path.join(folder, 'AGENTS.md'), description: !claude ? `${name} · ${t('nClaudeMissing')}` : name, warn: !claude, folder }); }
      // A CLAUDE.md that only links to AGENTS.md is the same file; list it once.
      if (claude && !(claude.isSymbolicLink() && agents)) { out.push({ label: 'CLAUDE.md', file: path.join(folder, 'CLAUDE.md'), description: name }); }
      if (exists(path.join(folder, 'GEMINI.md'))) { out.push({ label: 'GEMINI.md', file: path.join(folder, 'GEMINI.md'), description: name }); }
    }
    for (const [dir, file] of [['.claude', 'CLAUDE.md'], ['.codex', 'AGENTS.md'], ['.gemini', 'GEMINI.md']]) {
      const full = path.join(HOME, dir, file);
      if (exists(full)) { out.push({ label: file, file: full, description: `~/${dir} · ${t('nUser')}` }); }
    }
    return out;
  }

  /** Claude's memory files, grouped by project; the open folder's project comes first. */
  memory() {
    const root = path.join(HOME, '.claude', 'projects');
    let projects = [];
    try { projects = fs.readdirSync(root); } catch { return []; }
    // Claude names a project directory after its path, with separators turned into dashes.
    const current = new Set(this.workspaceFolders().map((f) => f.replace(/[^A-Za-z0-9]/g, '-')));
    return projects
      .map((dir) => ({ dir, files: markdownFiles(path.join(root, dir, 'memory'), 1) }))
      .filter((p) => p.files.length)
      .sort((a, b) => current.has(b.dir) - current.has(a.dir) || b.files[0].mtime - a.files[0].mtime)
      .map((p) => ({
        label: p.dir.replace(/^-/, '').split('-').slice(-2).join('-'),
        description: `${current.has(p.dir) ? t('nThisProject') + ' · ' : ''}${p.files.length}`,
        icon: 'folder',
        expanded: false,
        children: () => p.files.map(({ file }) => {
          const meta = frontMatter(file);
          return { label: meta.name || path.basename(file, '.md'), file, description: meta.description || '' };
        }),
      }));
  }

  /** Specs and notes kept in the open folders. */
  specs() {
    const out = [];
    for (const folder of this.workspaceFolders()) {
      for (const [dir, depth] of [['.scratch', 4], [path.join('docs', '.ai'), 4]]) {
        for (const { file } of markdownFiles(path.join(folder, dir), depth).slice(0, 300)) {
          out.push({ label: path.basename(file), file, description: path.relative(folder, path.dirname(file)) });
        }
      }
    }
    return out;
  }

  /** Skills and slash commands: the user's and each open folder's. */
  skills() {
    const out = [];
    const roots = [[path.join(HOME, '.claude'), '~/.claude'], ...this.workspaceFolders().map((f) => [path.join(f, '.claude'), path.basename(f)])];
    for (const [root, where] of roots) {
      for (const { file } of markdownFiles(path.join(root, 'skills'), 3, 'SKILL.md')) {
        const meta = frontMatter(file);
        out.push({ label: meta.name || path.basename(path.dirname(file)), file, description: meta.description || `${where} · skill` });
      }
      for (const { file } of markdownFiles(path.join(root, 'commands'), 2)) {
        out.push({ label: '/' + path.basename(file, '.md'), file, description: `${where} · command` });
      }
    }
    return out;
  }

  /** Every note as a flat list, for search. */
  all() {
    const flat = [];
    const visit = (nodes) => { for (const n of nodes) { if (n.children) { visit(n.children()); } else { flat.push(n); } } };
    visit(this.getChildren());
    return flat;
  }

  /** Makes Claude read a folder's AGENTS.md by linking CLAUDE.md to it. */
  linkClaude(node) {
    if (!node || !node.folder) { return; }
    try {
      // Windows links files only in developer mode; there CLAUDE.md imports AGENTS.md instead.
      try { fs.symlinkSync('AGENTS.md', path.join(node.folder, 'CLAUDE.md')); } catch (err) {
        if (process.platform !== 'win32') { throw err; }
        fs.writeFileSync(path.join(node.folder, 'CLAUDE.md'), '@AGENTS.md\n', { flag: 'wx' });
      }
      vscode.window.showInformationMessage(t('nLinked'));
    } catch (err) {
      vscode.window.showErrorMessage(err.message);
    }
    this.refresh();
  }

  /** Quick search over note names and summaries. */
  async search() {
    const picked = await vscode.window.showQuickPick(
      this.all().map((n) => ({ label: n.label, description: n.description, detail: n.file.replace(HOME, '~'), file: n.file })),
      { placeHolder: t('nSearch'), matchOnDescription: true, matchOnDetail: true },
    );
    if (picked) { vscode.commands.executeCommand('markdown.showPreview', vscode.Uri.file(picked.file)); }
  }
}

module.exports = { NotesProvider };
