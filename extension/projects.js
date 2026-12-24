// Projects: the folders an agent can be started in. A project remembers when it was last used, so
// it is offered first. Which chats a folder has is asked from the agents themselves.
const fs = require('fs');
const os = require('os');
const path = require('path');

const HOME = os.homedir();
const FILE = path.join(HOME, '.faustian', 'projects.json');

/** @returns {{path: string, lastUsed: number}[]} */
function load() {
  try { return JSON.parse(fs.readFileSync(FILE, 'utf8')); } catch { return []; }
}

function save(projects) {
  // Faustian 3 merges this list at its takeover: a folder opened here afterwards is not kept, and the user is told.
  if (!require('./ownerguard').allow('projects')) { return; }
  fs.mkdirSync(path.dirname(FILE), { recursive: true });
  fs.writeFileSync(FILE, JSON.stringify(projects, null, 2), { mode: 0o600 });
}

/** Marks a project as used now, so it is offered first next time. */
function remember(folder) {
  const projects = load();
  let project = projects.find((p) => require('./platform').samePath(p.path, folder));
  if (!project) { project = { path: folder, lastUsed: 0 }; projects.push(project); }
  project.lastUsed = Date.now();
  save(projects);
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

module.exports = { list, remember };
