// Compose projects: found from the labels compose puts on containers, and from the compose files of
// the open folders even when nothing runs yet. Projects of open folders come first; two worktrees of
// one repository with the same service names stay two projects, each named with its worktree.
// Compose itself runs as `docker compose` (or `podman compose`), pointed at the chosen engine.
const fs = require('fs');
const path = require('path');

const L = {
  project: 'com.docker.compose.project',
  workingDir: 'com.docker.compose.project.working_dir',
  configFiles: 'com.docker.compose.project.config_files',
  envFile: 'com.docker.compose.project.environment_file',
  service: 'com.docker.compose.service',
  number: 'com.docker.compose.container-number',
  oneoff: 'com.docker.compose.oneoff',
};

const FILE_NAMES = ['compose.yaml', 'compose.yml', 'docker-compose.yaml', 'docker-compose.yml'];
const SUBFOLDERS = ['docker', 'deploy', '.devcontainer'];
const HEALTH_RANK = { unhealthy: 3, starting: 2, healthy: 1, none: 0 };

/** A container from `GET /containers/json`, in the shape the view, Link and the tests use. */
function normalize(c) {
  const labels = c.Labels || {};
  const status = String(c.Status || '');
  const healthText = /\((healthy|unhealthy|health: starting)\)/.exec(status);
  // A stopped container keeps its last health in newer engines; it says nothing once it is stopped.
  const health = c.State !== 'running' ? 'none' : (c.Health && c.Health.Status) || (healthText ? (healthText[1] === 'health: starting' ? 'starting' : healthText[1]) : 'none');
  const exited = /^Exited \((-?\d+)\)/.exec(status);
  const ports = [];
  for (const p of c.Ports || []) {
    if (!p.PublicPort) { continue; }
    // The same port published on IPv4 and IPv6 is one port to the user.
    if (ports.some((x) => x.public === p.PublicPort && x.type === p.Type)) { continue; }
    ports.push({ ip: p.IP || '', private: p.PrivatePort, public: p.PublicPort, type: p.Type || 'tcp' });
  }
  return {
    id: c.Id,
    short: String(c.Id || '').slice(0, 12),
    name: String((c.Names && c.Names[0]) || c.Id || '').replace(/^\//, ''),
    image: c.Image || '',
    imageId: c.ImageID || '',
    state: c.State || 'unknown',
    status,
    created: Number(c.Created) || 0,
    health: health || 'none',
    exitCode: exited ? Number(exited[1]) : null,
    ports: ports.sort((a, b) => a.public - b.public),
    project: labels[L.project] || '',
    service: labels[L.service] || '',
    number: Number(labels[L.number]) || 0,
    oneoff: labels[L.oneoff] === 'True',
    workingDir: labels[L.workingDir] || '',
    configFiles: labels[L.configFiles] ? labels[L.configFiles].split(',').filter(Boolean) : [],
    envFiles: labels[L.envFile] ? labels[L.envFile].split(',').filter(Boolean) : [],
    networks: Object.keys((c.NetworkSettings && c.NetworkSettings.Networks) || {}),
    volumes: (c.Mounts || []).filter((m) => m.Type === 'volume' && m.Name).map((m) => m.Name),
  };
}

/** Compose's own rule for a project name: lower case letters, digits, dashes and underscores. */
function normalizeName(name) {
  return String(name || '').toLowerCase().replace(/[^a-z0-9_-]/g, '').replace(/^[^a-z0-9]+/, '');
}

/** A repository and worktree a folder belongs to, from its `.git` (a file in a worktree). */
const repoCache = new Map();
function repoOf(dir) {
  if (!dir) { return null; }
  if (repoCache.has(dir)) { return repoCache.get(dir); }
  let found = null;
  let at = dir;
  for (let i = 0; i < 6 && at && at !== path.dirname(at); i++, at = path.dirname(at)) {
    const git = path.join(at, '.git');
    let stat = null;
    try { stat = fs.statSync(git); } catch { continue; }
    if (stat.isDirectory()) { found = { repo: path.basename(at), root: at, worktree: null }; break; }
    try {
      const m = /^gitdir:\s*(.+?)\s*$/m.exec(fs.readFileSync(git, 'utf8'));
      const main = m && /^(.*)[/\\]\.git[/\\]worktrees[/\\][^/\\]+$/.exec(m[1]);
      found = main ? { repo: path.basename(main[1]), root: at, worktree: path.basename(at) } : { repo: path.basename(at), root: at, worktree: null };
    } catch { /* unreadable */ }
    break;
  }
  repoCache.set(dir, found);
  return found;
}

/** The open folder a project's folder is, or is inside of, or contains. */
function folderOf(dir, folders) {
  if (!dir) { return null; }
  // Case and slashes do not matter on Windows.
  const inside = (a, b) => require('../platform').isInside(a, b);
  return folders.find((f) => inside(dir, f)) || folders.find((f) => inside(f, dir)) || null;
}

/** The worst health of a set of containers (unhealthy, starting, healthy, none). */
function worstHealth(list) {
  return list.reduce((worst, c) => (HEALTH_RANK[c.health] > HEALTH_RANK[worst] ? c.health : worst), 'none');
}

/**
 * Groups containers into compose projects. Projects of the open folders first, then the other
 * projects with something running, then those with nothing running; containers without a project
 * are returned apart (`other`).
 * @param {object[]} containers normalize()d.
 * @param {string[]} folders Open folders.
 * @param {object[]} [files] Compose projects found in the open folders (composeProjectsIn()).
 */
function group(containers, folders = [], files = []) {
  const byName = new Map();
  const other = [];
  for (const c of containers) {
    if (!c.project) { other.push(c); continue; }
    let p = byName.get(c.project);
    if (!p) {
      p = { name: c.project, workingDir: c.workingDir, configFiles: c.configFiles, envFiles: c.envFiles, services: [] };
      byName.set(c.project, p);
    }
    p.services.push(c);
    if (!p.workingDir && c.workingDir) { p.workingDir = c.workingDir; }
    if (!p.configFiles.length && c.configFiles.length) { p.configFiles = c.configFiles; }
  }
  // Compose files of open folders that nothing runs from yet.
  for (const f of files) {
    if (!byName.has(f.name)) { byName.set(f.name, { name: f.name, workingDir: f.dir, configFiles: f.files, envFiles: [], services: [], notStarted: true }); }
  }
  const projects = [...byName.values()].map((p) => {
    p.services.sort((a, b) => (a.service || a.name).localeCompare(b.service || b.name) || a.number - b.number);
    const live = p.services.filter((c) => !c.oneoff);
    const running = live.filter((c) => c.state === 'running').length;
    const repo = repoOf(p.workingDir);
    return {
      ...p,
      folder: folderOf(p.workingDir, folders),
      repo: repo ? repo.repo : '',
      worktree: repo ? repo.worktree : null,
      running,
      total: live.length,
      health: worstHealth(live.filter((c) => c.state === 'running')),
      problems: live.filter((c) => c.state === 'restarting' || (c.state === 'exited' && c.exitCode)).length,
      filesExist: p.configFiles.length > 0 && p.configFiles.every((f) => { try { return fs.statSync(f).isFile(); } catch { return false; } }),
    };
  });
  const rank = (p) => (p.folder ? 0 : p.running ? 1 : 2);
  projects.sort((a, b) => rank(a) - rank(b) || a.name.localeCompare(b.name));
  other.sort((a, b) => (a.state === 'running' ? 0 : 1) - (b.state === 'running' ? 0 : 1) || a.name.localeCompare(b.name));
  return { projects, other };
}

/** The `name:` at the top of a compose file, when it sets one. */
function nameInFile(file) {
  try {
    const m = /^name:\s*["']?([^"'\s#]+)["']?\s*(?:#.*)?$/m.exec(fs.readFileSync(file, 'utf8'));
    return m ? m[1] : '';
  } catch { return ''; }
}

/** COMPOSE_PROJECT_NAME or COMPOSE_FILE from a folder's `.env`. */
function dotEnvValue(dir, name) {
  try {
    const m = new RegExp(`^\\s*${name}\\s*=\\s*["']?([^"'\\n#]*?)["']?\\s*$`, 'm').exec(fs.readFileSync(path.join(dir, '.env'), 'utf8'));
    return m ? m[1].trim() : '';
  } catch { return ''; }
}

/**
 * The compose projects of a folder: its own compose file, and those one level down in docker/,
 * deploy/ and .devcontainer/, each with its override file when there is one.
 * @returns {{name: string, dir: string, files: string[]}[]}
 */
function composeProjectsIn(folder) {
  const out = [];
  const fromEnv = dotEnvValue(folder, 'COMPOSE_FILE');
  if (fromEnv) {
    const files = fromEnv.split(/[:;]/).filter(Boolean).map((f) => path.resolve(folder, f)).filter((f) => fs.existsSync(f));
    if (files.length) { out.push({ name: normalizeName(nameInFile(files[0]) || dotEnvValue(folder, 'COMPOSE_PROJECT_NAME') || path.basename(folder)), dir: folder, files }); }
  }
  for (const dir of [folder, ...SUBFOLDERS.map((s) => path.join(folder, s))]) {
    if (out.some((p) => p.dir === dir)) { continue; }
    const base = FILE_NAMES.map((n) => path.join(dir, n)).find((f) => { try { return fs.statSync(f).isFile(); } catch { return false; } });
    if (!base) { continue; }
    const ext = path.extname(base);
    const override = path.join(dir, `${path.basename(base, ext)}.override${ext}`);
    const files = fs.existsSync(override) ? [base, override] : [base];
    const name = normalizeName(nameInFile(base) || dotEnvValue(dir, 'COMPOSE_PROJECT_NAME') || path.basename(dir));
    if (name) { out.push({ name, dir, files }); }
  }
  return out;
}

/**
 * The command that runs a compose action for a project on the chosen engine.
 * @param {{bin: string, engine: object, project: object, action: 'up'|'rebuild'|'down'|'downVolumes'|'pull'|'restart'|'stop'|'config', services?: string[]}} o
 * @returns {{command: string, args: string[], env: object, cwd: string}}
 */
function composeCommand({ bin, engine, project, action, services = [] }) {
  const base = ['compose', '-p', project.name];
  if (project.workingDir) { base.push('--project-directory', project.workingDir); }
  for (const f of project.configFiles || []) { base.push('-f', f); }
  for (const f of project.envFiles || []) { base.push('--env-file', f); }
  const tail = {
    up: ['up', '-d', '--wait', ...services],
    rebuild: ['up', '-d', '--build', '--wait', ...services],
    down: ['down'],
    downVolumes: ['down', '-v'],
    pull: ['pull', ...services],
    restart: ['restart', ...services],
    stop: ['stop', ...services],
    config: ['config', '--format', 'json'],
  }[action];
  if (!tail) { throw new Error(`unknown compose action ${action}`); }
  return { command: bin, args: [...base, ...tail], env: engineEnv(engine), cwd: project.workingDir || undefined };
}

/**
 * What a child process (compose, a terminal) needs to reach the chosen engine: its context, or its
 * address. Faustian's choice is its own: the global current context is not changed.
 */
function engineEnv(engine) {
  if (!engine) { return {}; }
  if (engine.context) { return { DOCKER_CONTEXT: engine.context, DOCKER_HOST: '' }; }
  return { DOCKER_HOST: engine.host, DOCKER_CONTEXT: '' };
}

module.exports = { normalize, group, repoOf, folderOf, worstHealth, normalizeName, composeProjectsIn, composeCommand, engineEnv, nameInFile, LABELS: L, FILE_NAMES };
