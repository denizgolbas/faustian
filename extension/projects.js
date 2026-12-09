// Projects: the folders an agent can be started in. A project remembers when it was last used and,
// per account, the last chat that ran in it, so that chat can be continued.
const fs = require('fs');
const os = require('os');
const path = require('path');

const HOME = os.homedir();
const FILE = path.join(HOME, '.faustian', 'projects.json');

/** @returns {{path: string, lastUsed: number, sessions: Record<string, string>}[]} */
function load() {
  try { return JSON.parse(fs.readFileSync(FILE, 'utf8')); } catch { return []; }
}

function save(projects) {
  fs.mkdirSync(path.dirname(FILE), { recursive: true });
  fs.writeFileSync(FILE, JSON.stringify(projects, null, 2));
}

/** Marks a project as used now and, when given, remembers the chat an account has in it. */
function remember(folder, accountId, sessionId) {
  const projects = load();
  let project = projects.find((p) => p.path === folder);
  if (!project) { project = { path: folder, lastUsed: 0, sessions: {} }; projects.push(project); }
  project.lastUsed = Date.now();
  if (accountId && sessionId) { project.sessions = { ...(project.sessions || {}), [accountId]: sessionId }; }
  save(projects);
}

/** The chat an account last had in a project, if any. */
function lastSession(folder, accountId) {
  return load().find((p) => p.path === folder)?.sessions?.[accountId] || null;
}

/**
 * Git repositories found one or two levels under the usual code folders. Worktrees (where `.git`
 * is a file) are left out so the list stays short; they can still be picked with "Choose Folder".
 */
function discover() {
  const found = [];
  const isRepo = (dir) => { try { return fs.statSync(path.join(dir, '.git')).isDirectory(); } catch { return false; } };
  const children = (dir) => { try { return fs.readdirSync(dir, { withFileTypes: true }).filter((e) => e.isDirectory() && !e.name.startsWith('.')).map((e) => path.join(dir, e.name)); } catch { return []; } };
  // On a case-insensitive disk "Projects" and "projects" are one folder; the real path tells them apart.
  const real = (dir) => { try { return fs.realpathSync.native(dir); } catch { return null; } };
  const roots = new Set(['Projects', 'projects', 'Code', 'code', 'src', 'dev', 'Developer', 'workspace', 'repos'].map((n) => real(path.join(HOME, n))).filter(Boolean));
  for (const root of roots) {
    for (const dir of children(root)) {
      if (isRepo(dir)) { found.push(dir); } else { found.push(...children(dir).filter(isRepo)); }
    }
  }
  return [...new Set(found)];
}

/**
 * Everything to offer in the picker: used projects first (most recent first), then discovered ones.
 * @returns {{path: string, lastUsed: number}[]}
 */
function list() {
  const used = load().filter((p) => fs.existsSync(p.path)).sort((a, b) => b.lastUsed - a.lastUsed);
  const known = new Set(used.map((p) => p.path));
  return [...used, ...discover().filter((d) => !known.has(d)).sort().map((d) => ({ path: d, lastUsed: 0 }))];
}

module.exports = { list, remember, lastSession };
