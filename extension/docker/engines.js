// Finding the container engines on this computer: DOCKER_HOST and DOCKER_CONTEXT, the docker CLI's
// contexts (read as files; `docker context` is not run), and the sockets each known engine makes.
// Every candidate that answers is listed with what it is ("OrbStack · 8 CPUs · 16 GB"); a socket
// that exists but does not answer is listed as stopped, with how to start it.
const fs = require('fs');
const os = require('os');
const path = require('path');
const crypto = require('crypto');
const { execFile } = require('child_process');
const { EngineApi } = require('./api');
const platform = require('../platform');

const NAMES = { desktop: 'Docker Desktop', orbstack: 'OrbStack', colima: 'colima', podman: 'Podman', rancher: 'Rancher Desktop', lima: 'Lima', engine: 'Docker Engine', remote: 'Remote engine' };

/**
 * An endpoint from a DOCKER_HOST style address.
 * @returns {{kind: string, path?: string, host?: string, port?: number, target?: string}|null}
 */
function parseHost(url) {
  const text = String(url || '').trim();
  let m;
  if ((m = /^unix:\/\/(.+)$/.exec(text))) { return { kind: 'unix', path: m[1] }; }
  // Docker Desktop on Windows: npipe:////./pipe/docker_engine. A named pipe is reached like a Unix
  // socket (http's socketPath takes either), so it is one here too.
  if ((m = /^npipe:\/\/(.+)$/.exec(text))) { return { kind: 'unix', path: m[1].replace(/\//g, '\\') }; }
  if ((m = /^tcp:\/\/\[?([^\]/]+?)\]?:(\d+)\/?$/.exec(text))) { return { kind: 'tcp', host: m[1], port: Number(m[2]) }; }
  if ((m = /^tcp:\/\/([^:/]+)\/?$/.exec(text))) { return { kind: 'tcp', host: m[1], port: 2375 }; }
  if ((m = /^ssh:\/\/([^/:]+)(?::(\d+))?\/?$/.exec(text))) { return { kind: 'ssh', target: m[1], port: m[2] ? Number(m[2]) : undefined }; }
  if (text.startsWith('/')) { return { kind: 'unix', path: text }; }
  return null;
}

/** The engine a socket's path suggests, before it is asked. */
function kindFromPath(p) {
  const s = String(p || '').replace(/\\/g, '/');
  if (/\/pipe\/docker/i.test(s)) { return 'desktop'; }
  if (/\/pipe\/podman/i.test(s)) { return 'podman'; }
  if (s.includes('/.orbstack/')) { return 'orbstack'; }
  if (s.includes('/.colima/') || s.includes('/colima/')) { return 'colima'; }
  if (s.includes('/.rd/')) { return 'rancher'; }
  if (s.includes('/.lima/')) { return 'lima'; }
  if (s.includes('podman')) { return 'podman'; }
  if (s.includes('/.docker/run/') || s.includes('/.docker/desktop/')) { return 'desktop'; }
  return 'engine';
}

/** What an engine is, from its `/info` and `/version` answers and where it was found. */
function describe(info, version, endpoint) {
  const osName = String((info && info.OperatingSystem) || '');
  const components = ((version && version.Components) || []).map((c) => String(c.Name || ''));
  let kind;
  if (/docker desktop/i.test(osName)) { kind = 'desktop'; }
  else if (/orbstack/i.test(osName)) { kind = 'orbstack'; }
  else if (components.some((n) => /podman/i.test(n)) || /podman/i.test(String((version && version.Platform && version.Platform.Name) || ''))) { kind = 'podman'; }
  else if (/rancher/i.test(osName)) { kind = 'rancher'; }
  else if (endpoint && endpoint.kind === 'unix') { kind = kindFromPath(endpoint.path); }
  else { kind = endpoint && endpoint.kind !== 'unix' ? 'remote' : 'engine'; }
  if (kind === 'engine' && /^colima/i.test(String((info && info.Name) || ''))) { kind = 'colima'; }
  return {
    kind,
    product: NAMES[kind],
    os: osName,
    cpus: Number(info && info.NCPU) || 0,
    memory: Number(info && info.MemTotal) || 0,
    serverVersion: String((version && version.Version) || (info && info.ServerVersion) || ''),
    apiVersion: String((version && version.ApiVersion) || ''),
    hostName: String((info && info.Name) || ''),
  };
}

/** How to start an engine of this kind, shown beside a stopped one. */
function startHint(kind, endpoint) {
  if (process.platform === 'win32') {
    const desktop = path.join(process.env.ProgramFiles || 'C:\\Program Files', 'Docker', 'Docker', 'Docker Desktop.exe');
    if (kind === 'desktop') { return { command: desktop, args: [], text: `"${desktop}"` }; }
    if (kind === 'podman') { return { command: 'podman', args: ['machine', 'start'], text: 'podman machine start' }; }
    if (kind === 'rancher') { return null; }
  }
  if (kind === 'desktop') { return { command: 'open', args: ['-a', 'Docker'], text: 'open -a Docker' }; }
  if (kind === 'orbstack') { return { command: 'open', args: ['-a', 'OrbStack'], text: 'open -a OrbStack' }; }
  if (kind === 'rancher') { return { command: 'open', args: ['-a', 'Rancher Desktop'], text: 'open -a "Rancher Desktop"' }; }
  if (kind === 'colima') {
    const m = /\/colima\/([^/]+)\/docker\.sock$/.exec(String(endpoint && endpoint.path || '')) || /\/\.colima\/([^/]+)\/docker\.sock$/.exec(String(endpoint && endpoint.path || ''));
    const profile = m && m[1] !== 'default' ? ['--profile', m[1]] : [];
    return { command: 'colima', args: ['start', ...profile], text: ['colima', 'start', ...profile].join(' ') };
  }
  if (kind === 'podman') { return process.platform === 'darwin' ? { command: 'podman', args: ['machine', 'start'], text: 'podman machine start' } : { command: 'systemctl', args: ['--user', 'start', 'podman.socket'], text: 'systemctl --user start podman.socket' }; }
  if (kind === 'lima') { return { command: 'limactl', args: ['start'], text: 'limactl start' }; }
  return null;
}

const readJson = (file) => { try { return JSON.parse(fs.readFileSync(file, 'utf8')); } catch { return null; } };
const exists = (p) => { if (platform.isPipe(p)) { return platform.pipeExists(p); } try { fs.statSync(p); return true; } catch { return false; } };
const real = (p) => { try { return fs.realpathSync(p); } catch { return p; } };

/**
 * The docker CLI's contexts: `~/.docker/config.json` names the current one and each context keeps
 * its endpoint in `contexts/meta/<sha256 of the name>/meta.json` (TLS files beside, under `tls/`).
 */
function readContexts(home) {
  const dir = path.join(home, '.docker');
  const config = readJson(path.join(dir, 'config.json')) || {};
  const list = [];
  let metas = [];
  try { metas = fs.readdirSync(path.join(dir, 'contexts', 'meta')); } catch { /* none */ }
  for (const hash of metas) {
    const meta = readJson(path.join(dir, 'contexts', 'meta', hash, 'meta.json'));
    const ep = meta && meta.Endpoints && meta.Endpoints.docker;
    if (!meta || !meta.Name || !ep || !ep.Host) { continue; }
    const endpoint = parseHost(ep.Host);
    if (!endpoint) { continue; }
    if (endpoint.kind === 'tcp') {
      const tlsDir = path.join(dir, 'contexts', 'tls', hash, 'docker');
      const file = (name) => { try { return fs.readFileSync(path.join(tlsDir, name)); } catch { return undefined; } };
      const ca = file('ca.pem');
      const cert = file('cert.pem');
      const key = file('key.pem');
      if (ca || cert) { endpoint.tls = { ca, cert, key, verify: !ep.SkipTLSVerify }; }
    }
    list.push({ name: meta.Name, description: (meta.Metadata && meta.Metadata.Description) || '', host: ep.Host, endpoint });
  }
  // `default` is the docker CLI's own: DOCKER_HOST, else the usual socket.
  if (!list.some((c) => c.name === 'default')) {
    // On Windows the docker CLI's default is Docker Desktop's named pipe.
    const host = process.platform === 'win32' ? 'npipe:////./pipe/docker_engine' : 'unix:///var/run/docker.sock';
    list.push({ name: 'default', description: '', host, endpoint: parseHost(host) });
  }
  return { current: config.currentContext || 'default', list };
}

/** The sha256 a context's folder is named after (as the docker CLI makes it). */
const contextHash = (name) => crypto.createHash('sha256').update(name).digest('hex');

/** Sockets known engines make, in the order they are offered. */
function knownSockets(home, env = process.env, platformName = process.platform) {
  // Windows: the named pipes of Docker Desktop (its Linux engine) and of Podman's default machine.
  if (platformName === 'win32') { return ['\\\\.\\pipe\\docker_engine', '\\\\.\\pipe\\dockerDesktopLinuxEngine', '\\\\.\\pipe\\podman-machine-default']; }
  const list = [
    path.join(home, '.docker', 'run', 'docker.sock'),
    path.join(home, '.docker', 'desktop', 'docker.sock'),
    path.join(home, '.orbstack', 'run', 'docker.sock'),
    path.join(home, '.rd', 'docker.sock'),
  ];
  const colimaDirs = [path.join(home, '.colima'), path.join(env.XDG_CONFIG_HOME || path.join(home, '.config'), 'colima')];
  for (const dir of colimaDirs) {
    let profiles = [];
    try { profiles = fs.readdirSync(dir); } catch { /* none */ }
    for (const p of profiles) { list.push(path.join(dir, p, 'docker.sock')); }
  }
  let limas = [];
  try { limas = fs.readdirSync(path.join(home, '.lima')); } catch { /* none */ }
  for (const l of limas) { list.push(path.join(home, '.lima', l, 'sock', 'docker.sock')); }
  if (env.XDG_RUNTIME_DIR) { list.push(path.join(env.XDG_RUNTIME_DIR, 'podman', 'podman.sock'), path.join(env.XDG_RUNTIME_DIR, 'docker.sock')); }
  list.push('/run/podman/podman.sock', '/var/run/docker.sock');
  return list;
}

/** The socket of the Podman machine on macOS, asked of `podman` when it is installed. */
function podmanMachineSocket(searchPath) {
  if (process.platform !== 'darwin') { return Promise.resolve(null); }
  const bin = (searchPath || []).map((d) => path.join(d, 'podman')).find(exists);
  if (!bin) { return Promise.resolve(null); }
  return new Promise((resolve) => {
    execFile(bin, ['machine', 'inspect', '--format', '{{.ConnectionInfo.PodmanSocket.Path}}'], { timeout: 4000 }, (err, out) => {
      const p = String(out || '').trim().split('\n')[0];
      resolve(!err && p ? p : null);
    });
  });
}

/**
 * Every candidate engine, before any is asked: from the environment, the contexts and the known
 * sockets, without two for the same socket.
 * @param {{home: string, env: object, shellEnv?: object, podmanSocket?: string|null, platformName?: string}} o
 */
function candidates({ home, env, shellEnv = {}, podmanSocket = null, platformName = process.platform, system = true }) {
  const out = [];
  // `system: false`: no socket outside `home` (the default context's, /var/run/docker.sock, the
  // named pipes), for a test that wants its own engine only; DOCKER_HOST is still followed.
  const mine = (p) => system || (!platform.isPipe(p) && path.resolve(p).startsWith(path.resolve(home) + path.sep));
  const seen = new Set();
  const key = (ep) => (ep.kind === 'unix' ? `unix:${real(ep.path)}` : ep.kind === 'tcp' ? `tcp:${ep.host}:${ep.port}` : `ssh:${ep.target}:${ep.port || ''}`);
  const add = (c) => {
    const k = key(c.endpoint);
    if (seen.has(k)) { const had = out.find((x) => key(x.endpoint) === k); if (had && c.current) { had.current = true; } return; }
    seen.add(k);
    out.push(c);
  };
  const dockerHost = env.DOCKER_HOST || shellEnv.DOCKER_HOST;
  const dockerContext = env.DOCKER_CONTEXT || shellEnv.DOCKER_CONTEXT;
  const contexts = readContexts(home);
  const currentName = dockerContext || contexts.current;
  if (dockerHost) {
    const ep = parseHost(dockerHost);
    if (ep) {
      if (ep.kind === 'tcp' && (env.DOCKER_TLS_VERIFY || shellEnv.DOCKER_TLS_VERIFY)) {
        const certs = env.DOCKER_CERT_PATH || shellEnv.DOCKER_CERT_PATH || path.join(home, '.docker');
        const file = (n) => { try { return fs.readFileSync(path.join(certs, n)); } catch { return undefined; } };
        ep.tls = { ca: file('ca.pem'), cert: file('cert.pem'), key: file('key.pem'), verify: true };
      }
      add({ id: `host:${dockerHost}`, name: 'DOCKER_HOST', source: 'env', context: null, host: dockerHost, endpoint: ep, current: true });
    }
  }
  // The current context first, then the others by name.
  const ordered = [...contexts.list].sort((a, b) => (a.name === currentName ? -1 : b.name === currentName ? 1 : a.name.localeCompare(b.name)));
  for (const c of ordered) {
    if (c.endpoint.kind === 'unix' && (!exists(c.endpoint.path) || !mine(c.endpoint.path))) { continue; }
    add({ id: `context:${c.name}`, name: c.name, source: 'context', context: c.name, description: c.description, host: c.host, endpoint: c.endpoint, current: !dockerHost && c.name === currentName });
  }
  for (const p of [...(podmanSocket ? [podmanSocket] : []), ...knownSockets(home, env, platformName)]) {
    if (!exists(p) || !mine(p)) { continue; }
    const host = platform.isPipe(p) ? `npipe://${p.replace(/\\/g, '/')}` : `unix://${p}`;
    add({ id: `host:${host}`, name: kindFromPath(p) === 'engine' ? path.basename(path.dirname(p)) || p : NAMES[kindFromPath(p)], source: 'socket', context: null, host, endpoint: { kind: 'unix', path: p }, current: false });
  }
  return out;
}

/** DOCKER_HOST and DOCKER_CONTEXT from the login shell, which a GUI app on macOS does not inherit. */
function shellDockerEnv(env = process.env) {
  const shell = env.SHELL || '/bin/zsh';
  return new Promise((resolve) => {
    execFile(shell, ['-l', '-c', 'printf "%s\\n%s\\n%s\\n%s" "$DOCKER_HOST" "$DOCKER_CONTEXT" "$DOCKER_TLS_VERIFY" "$DOCKER_CERT_PATH"'], { timeout: 4000, env }, (err, out) => {
      if (err) { resolve({}); return; }
      const [DOCKER_HOST, DOCKER_CONTEXT, DOCKER_TLS_VERIFY, DOCKER_CERT_PATH] = String(out).split('\n');
      resolve(Object.fromEntries(Object.entries({ DOCKER_HOST, DOCKER_CONTEXT, DOCKER_TLS_VERIFY, DOCKER_CERT_PATH }).filter(([, v]) => v)));
    });
  });
}

/**
 * Asks every candidate whether it runs and what it is.
 * @returns {Promise<object[]>} Engines with `state` (running, stopped, unreachable) and, when
 *   running, `about` (describe()) and a ready `api`.
 */
async function find({ home = os.homedir(), env = process.env, shellEnv = {}, searchPath = [], system = true } = {}) {
  const podmanSocket = await podmanMachineSocket(searchPath).catch(() => null);
  const list = candidates({ home, env, shellEnv, podmanSocket, system });
  return Promise.all(list.map(async (c) => {
    const api = new EngineApi(c.endpoint);
    const pong = await api.ping(c.endpoint.kind === 'unix' ? 1500 : 5000);
    if (!pong.ok) {
      api.close();
      const kind = c.endpoint.kind === 'unix' ? kindFromPath(c.endpoint.path) : 'remote';
      return { ...c, state: c.endpoint.kind === 'unix' ? 'stopped' : 'unreachable', error: pong.error, kind, product: NAMES[kind], start: startHint(kind, c.endpoint) };
    }
    const [info, version] = await Promise.all([api.get('/info').catch(() => ({})), api.get('/version').catch(() => ({}))]);
    const about = describe(info, version, c.endpoint);
    return { ...c, state: 'running', kind: about.kind, product: about.product, about, api, start: null };
  }));
}

/** "Docker Desktop · 9 CPUs · 23.4 GB" */
function label(engine) {
  const a = engine.about;
  if (!a) { return engine.product || engine.name; }
  const gb = a.memory ? `${(a.memory / 1024 ** 3).toFixed(1)} GB` : '';
  return [a.product, a.cpus ? `${a.cpus} CPUs` : '', gb].filter(Boolean).join(' · ');
}

/**
 * The engine to show: the one named in the settings, then the one chosen before (per folder, then
 * for all), then DOCKER_HOST or the current context, then the first that runs.
 */
function choose(engines, { setting = 'auto', saved = null } = {}) {
  const running = engines.filter((e) => e.state === 'running');
  const byName = (n) => n && n !== 'auto' && engines.find((e) => e.id === n || e.name === n || e.context === n);
  return byName(setting) || byName(saved) || engines.find((e) => e.current && e.state === 'running') || running[0] || engines.find((e) => e.current) || engines[0] || null;
}

module.exports = { find, candidates, readContexts, contextHash, knownSockets, parseHost, kindFromPath, describe, startHint, label, choose, shellDockerEnv, NAMES };
