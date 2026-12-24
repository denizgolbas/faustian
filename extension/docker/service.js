// The Docker service: the engine in use, its containers kept current by the event stream, the
// compose projects, logs and stats, and every operation with its tier enforced. It has no `vscode`
// dependency, so the hub can load it later (phase 3 of docs/plans/docker.md); for now each window
// runs it, and the Docker view and Faustian Link call it.
const fs = require('fs');
const os = require('os');
const path = require('path');
const platform = require('../platform');
const { EventEmitter } = require('events');
const engines = require('./engines');
const compose = require('./compose');
const redact = require('./redact');
const { Watch } = require('./watch');
const { LogHub, matcher } = require('./logs');
const { StatsSampler } = require('./stats');
const { resolve, resolveProject } = require('./resolve');
const ops = require('./ops');

class DockerService extends EventEmitter {
  /**
   * @param {{home?: string, env?: object, searchPath?: string[], log?: Function, folders?: () => string[], setting?: () => string}} o
   */
  /** `system: false`: no engine outside `home` but DOCKER_HOST's (a test's own engine only; see engines.candidates). */
  constructor({ home = os.homedir(), env = process.env, searchPath = [], log = () => {}, folders = () => [], setting = () => 'auto', system = true } = {}) {
    super();
    this.home = home;
    this.system = system;
    this.env = env;
    this.searchPath = searchPath;
    this.log = log;
    this.folders = folders;
    this.setting = setting;
    this.stateFile = path.join(home, '.faustian', 'docker', 'state.json');
    /** Every engine found, and the one in use. */
    this.engines = [];
    this.engine = null;
    this.watch = null;
    this.logs = null;
    this.stats = null;
    /** Who wants stats of which containers now: source → ids. */
    this.wantedBy = new Map();
    this.shellEnv = null;
    this.dfCache = null;
    this.searching = null;
    this.composeFiles = [];
  }

  // ------------------------------------------------------------ engines

  /** Looks for engines again and keeps (or picks) the one in use. */
  refreshEngines() {
    if (this.searching) { return this.searching; }
    this.searching = (async () => {
      if (!this.shellEnv) { this.shellEnv = process.platform === 'win32' ? {} : await engines.shellDockerEnv(this.env).catch(() => ({})); }
      const found = await engines.find({ home: this.home, env: this.env, shellEnv: this.shellEnv, searchPath: this.searchPath, system: this.system });
      for (const e of this.engines) { if (e.api && e !== this.engine) { e.api.close(); } }
      this.engines = found;
      const keep = this.engine && found.find((e) => e.id === this.engine.id);
      const pick = keep && keep.state === 'running' && this.engine.state === 'running' ? null : engines.choose(found, { setting: this.setting(), saved: this.savedChoice() });
      if (keep && !pick) {
        // The same engine still runs: its connection stays, the fresh one is let go.
        if (keep.api && keep.api !== this.engine.api) { keep.api.close(); }
        Object.assign(keep, { api: this.engine.api });
        this.engine = keep;
      } else {
        await this.connect(pick);
      }
      this.log('docker engines', { found: found.map((e) => `${e.name}:${e.state}`), using: this.engine ? this.engine.name : null });
      this.emit('change', { engines: true });
      return this.engines;
    })().finally(() => { this.searching = null; });
    return this.searching;
  }

  /** Starts watching an engine (stopping the one before). */
  async connect(engine) {
    if (this.watch) { this.watch.stop(); this.watch = null; }
    if (this.stats) { this.stats.stop(); this.stats = null; }
    if (this.logs) { this.logs.closeAll(); this.logs = null; }
    if (this.engine && this.engine !== engine && this.engine.api) { this.engine.api.close(); }
    this.engine = engine || null;
    this.dfCache = null;
    if (!engine || engine.state !== 'running') { this.emit('change', { reset: true }); return; }
    this.logs = new LogHub(engine.api, { log: this.log });
    this.watch = new Watch(engine.api);
    this.watch.on('change', (e) => this.emit('change', e));
    this.watch.on('other', (e) => { this.dfCache = null; this.emit('other', e); });
    this.watch.on('event', (e) => { if (e.action === 'start' && this.logs) { this.logs.started(e.id); } this.emit('event', e); });
    this.watch.on('engine', (e) => { this.engine.state = e.up ? 'running' : 'stopped'; this.emit('change', { engine: true }); });
    this.stats = new StatsSampler(engine.api, () => this.wantedIds(), () => this.emit('stats'));
    try { await this.watch.start(); } catch (err) { this.log('docker watch failed', { error: err.message }); }
    this.syncStats();
  }

  /** Switches to another engine and remembers the choice (for a folder, or for all). */
  async use(id, folder) {
    const engine = this.engines.find((e) => e.id === id);
    if (!engine) { throw new Error(`no engine ${id}`); }
    const saved = this.readState();
    if (folder) { saved.folders = { ...(saved.folders || {}), [folder]: id }; } else { saved.global = id; }
    this.writeState(saved);
    await this.connect(engine);
    this.emit('change', { engines: true });
  }

  savedChoice() {
    const saved = this.readState();
    const folder = (this.folders() || []).find((f) => saved.folders && saved.folders[f]);
    return (folder && saved.folders[folder]) || saved.global || null;
  }

  readState() { try { return JSON.parse(fs.readFileSync(this.stateFile, 'utf8')) || {}; } catch { return {}; } }
  writeState(value) {
    if (!require('../ownerguard').allow('docker')) { return; }
    fs.mkdirSync(path.dirname(this.stateFile), { recursive: true, mode: 0o700 });
    fs.writeFileSync(this.stateFile, JSON.stringify(value, null, 2), { mode: 0o600 });
  }

  /** The engines as the view and Link show them (no connections, no certificates). */
  engineList() {
    return this.engines.map((e) => ({ id: e.id, name: e.name, kind: e.kind, product: e.product, state: e.state, label: engines.label(e), host: e.host, context: e.context, current: e.current, using: !!this.engine && e.id === this.engine.id, start: e.start ? e.start.text : '', error: e.state === 'running' ? '' : e.error || '' }));
  }

  // ------------------------------------------------------------ state

  containers() { return this.watch && this.watch.ready ? this.watch.list() : []; }

  /** Compose files of the open folders, read again when the folders change. */
  scanFolders() {
    this.composeFiles = (this.folders() || []).flatMap((f) => { try { return compose.composeProjectsIn(f); } catch { return []; } });
  }

  /** Projects (open folders first) and containers without a project. */
  grouped() { return compose.group(this.containers(), this.folders() || [], this.composeFiles); }

  /** A container's figures from the last stats round, or null. */
  statsOf(id) { return this.stats ? this.stats.get(id) : null; }

  /** Says which containers a viewer looks at now; stats run only while some are wanted. */
  want(source, ids) {
    if (ids && ids.length) { this.wantedBy.set(source, ids); } else { this.wantedBy.delete(source); }
    this.syncStats();
  }

  wantedIds() {
    const running = new Set(this.containers().filter((c) => c.state === 'running').map((c) => c.id));
    return [...new Set([...this.wantedBy.values()].flat())].filter((id) => running.has(id));
  }

  syncStats() {
    if (!this.stats) { return; }
    if (this.wantedBy.size) { this.stats.start(); this.stats.poke(); } else { this.stats.stop(); }
  }

  // ------------------------------------------------------------ resources

  api() {
    if (!this.engine || this.engine.state !== 'running' || !this.engine.api) { throw new Error('no container engine is running'); }
    return this.engine.api;
  }

  /** `system/df`, which can be slow: asked when a section needs it, kept for 30 seconds. */
  async df() {
    if (this.dfCache && Date.now() - this.dfCache.at < 30000) { return this.dfCache.data; }
    const data = await this.api().get('/system/df', null, { timeout: 60000 });
    this.dfCache = { at: Date.now(), data };
    return data;
  }

  async images() {
    const list = await this.api().get('/images/json', { all: 0 });
    const users = new Map();
    for (const c of this.containers()) { users.set(c.imageId, [...(users.get(c.imageId) || []), c.name]); }
    return (list || []).map((i) => {
      const tags = (i.RepoTags || []).filter((t) => t && t !== '<none>:<none>');
      return { id: i.Id, short: String(i.Id).replace(/^sha256:/, '').slice(0, 12), tags, name: tags[0] || (i.RepoDigests && i.RepoDigests[0] ? i.RepoDigests[0].split('@')[0] + ' (untagged)' : '<none>'), size: Number(i.Size) || 0, created: Number(i.Created) || 0, dangling: !tags.length, usedBy: users.get(i.Id) || [] };
    }).sort((a, b) => b.created - a.created);
  }

  async volumes(withSizes = true) {
    const [list, df] = await Promise.all([this.api().get('/volumes'), withSizes ? this.df().catch(() => null) : null]);
    const sizes = new Map(((df && df.Volumes) || []).map((v) => [v.Name, v.UsageData ? Number(v.UsageData.Size) : -1]));
    const users = new Map();
    for (const c of this.containers()) { for (const v of c.volumes) { users.set(v, [...(users.get(v) || []), c.name]); } }
    return ((list && list.Volumes) || []).map((v) => ({
      name: v.Name, driver: v.Driver, created: v.CreatedAt || '', size: sizes.has(v.Name) ? sizes.get(v.Name) : -1,
      project: (v.Labels && v.Labels['com.docker.compose.project']) || '', anonymous: /^[0-9a-f]{64}$/.test(v.Name) || !!(v.Labels && v.Labels['com.docker.volume.anonymous'] !== undefined),
      usedBy: users.get(v.Name) || [],
    })).sort((a, b) => (a.project || '~').localeCompare(b.project || '~') || a.name.localeCompare(b.name));
  }

  async networks() {
    const list = await this.api().get('/networks');
    const users = new Map();
    for (const c of this.containers()) { for (const n of c.networks) { users.set(n, [...(users.get(n) || []), c.name]); } }
    return (list || []).map((n) => ({
      id: n.Id, name: n.Name, driver: n.Driver, scope: n.Scope, project: (n.Labels && n.Labels['com.docker.compose.project']) || '',
      builtIn: ['bridge', 'host', 'none'].includes(n.Name) || n.Driver === 'null', usedBy: users.get(n.Name) || [],
    })).sort((a, b) => Number(a.builtIn) - Number(b.builtIn) || a.name.localeCompare(b.name));
  }

  /**
   * A container's inspect answer. Environment values and secret-looking labels are hidden unless
   * `reveal` is set, which only the inspect view on the computer does, after Show Values.
   */
  async inspect(id, { reveal = false, kind = 'container' } = {}) {
    const p = { container: `/containers/${encodeURIComponent(id)}/json`, image: `/images/${encodeURIComponent(id)}/json`, volume: `/volumes/${encodeURIComponent(id)}`, network: `/networks/${encodeURIComponent(id)}` }[kind];
    const raw = await this.api().get(p);
    if (reveal) { return { data: raw, hidden: 0, summary: kind === 'container' ? redact.summary(raw) : null }; }
    const { data, hidden } = redact.inspect(raw);
    return { data, hidden, summary: kind === 'container' ? redact.summary(raw) : null };
  }

  // ------------------------------------------------------------ operations

  /** Finds a container by what a caller wrote (see resolve.js). */
  find(handle, from) {
    const found = resolve(handle, this.containers(), from);
    if (found.error) { throw new Error(found.error); }
    return found.container;
  }

  findProject(name, from) {
    const found = resolveProject(name, this.grouped().projects, from);
    if (found.error) { throw new Error(found.error); }
    return found.project;
  }

  /** start, stop, restart, pause, unpause, kill or remove of one container, through the API. */
  async containerAction(action, id) {
    const api = this.api();
    const p = `/containers/${encodeURIComponent(id)}`;
    if (action === 'start') { await api.post(`${p}/start`); }
    // The container's own stop timeout applies (compose sets it from stop_grace_period).
    else if (action === 'stop') { await api.post(`${p}/stop`, null, undefined, { timeout: 120000 }); }
    else if (action === 'restart') { await api.post(`${p}/restart`, null, undefined, { timeout: 120000 }); }
    else if (action === 'pause') { await api.post(`${p}/pause`); }
    else if (action === 'unpause') { await api.post(`${p}/unpause`); }
    else if (action === 'kill') { await api.post(`${p}/kill`); }
    else if (action === 'remove') { await api.del(p, { force: 1 }); }
    else { throw new Error(`unknown action ${action}`); }
    this.log('docker action', { action, container: id.slice(0, 12) });
  }

  /** Removes an image, a volume or a network. */
  async removeResource(kind, id) {
    const api = this.api();
    if (kind === 'image') { await api.del(`/images/${encodeURIComponent(id)}`); }
    else if (kind === 'volume') { await api.del(`/volumes/${encodeURIComponent(id)}`); }
    else if (kind === 'network') { await api.del(`/networks/${encodeURIComponent(id)}`); }
    else { throw new Error(`unknown kind ${kind}`); }
    this.dfCache = null;
    this.log('docker removed', { kind, id: String(id).slice(0, 24) });
  }

  /** Pulls an image through the API; resolves when the pull is done. */
  async pull(image) {
    const at = image.lastIndexOf(':');
    const [from, tag] = at > image.lastIndexOf('/') ? [image.slice(0, at), image.slice(at + 1)] : [image, 'latest'];
    const res = await this.api().raw('POST', '/images/create', { query: { fromImage: from, tag }, timeout: 0 });
    let error = '';
    await new Promise((done) => {
      require('./api').jsonLines(res, (o) => { if (o.error) { error = o.error; } });
      res.on('end', done);
      res.on('error', done);
    });
    if (res.statusCode >= 400 || error) { throw new Error(error || `HTTP ${res.statusCode}`); }
  }

  /**
   * What prune would remove, with sizes, from `system/df`.
   * @returns {Promise<object>}
   */
  async pruneEstimate() {
    this.dfCache = null;
    const df = await this.df();
    const containers = (df.Containers || []).filter((c) => c.State !== 'running' && c.State !== 'paused' && c.State !== 'restarting');
    const images = df.Images || [];
    const dangling = images.filter((i) => (!i.RepoTags || !i.RepoTags.length || i.RepoTags[0] === '<none>:<none>') && !i.Containers);
    const unused = images.filter((i) => !i.Containers);
    const volumes = (df.Volumes || []).filter((v) => v.UsageData && v.UsageData.RefCount === 0);
    const cache = (df.BuildCache || []).filter((b) => !b.InUse);
    const sum = (list, f) => list.reduce((s, x) => s + Math.max(0, Number(f(x)) || 0), 0);
    const nets = (await this.networks()).filter((n) => !n.builtIn && !n.usedBy.length);
    return {
      containers: { count: containers.length, size: sum(containers, (c) => c.SizeRw) },
      dangling: { count: dangling.length, size: sum(dangling, (i) => i.Size) },
      unusedImages: { count: unused.length, size: sum(unused, (i) => i.Size) },
      networks: { count: nets.length, size: 0, names: nets.map((n) => n.name) },
      buildCache: { count: cache.length, size: sum(cache, (b) => b.Size) },
      volumes: { count: volumes.length, size: sum(volumes, (v) => v.UsageData.Size), list: volumes.map((v) => ({ name: v.Name, size: Number(v.UsageData.Size) || 0, project: (v.Labels && v.Labels['com.docker.compose.project']) || '', anonymous: /^[0-9a-f]{64}$/.test(v.Name) })) },
      apiMinor: Number(String(this.api().version || '1.0').split('.')[1]) || 0,
    };
  }

  /**
   * Prunes the chosen kinds. Only ever called after the user confirmed it in the window.
   * @param {{containers?: boolean, dangling?: boolean, unusedImages?: boolean, networks?: boolean, buildCache?: boolean, volumes?: boolean}} kinds
   */
  async prune(kinds) {
    const api = this.api();
    const done = {};
    if (kinds.containers) { done.containers = await api.post('/containers/prune'); }
    if (kinds.unusedImages) { done.images = await api.post('/images/prune', { filters: { dangling: ['false'] } }, undefined, { timeout: 300000 }); }
    else if (kinds.dangling) { done.images = await api.post('/images/prune', { filters: { dangling: ['true'] } }, undefined, { timeout: 300000 }); }
    if (kinds.networks) { done.networks = await api.post('/networks/prune'); }
    if (kinds.buildCache) { done.buildCache = await api.post('/build/prune', null, undefined, { timeout: 300000 }); }
    // Since API 1.42 a volume prune removes only anonymous volumes unless `all` is set; the dialog
    // listed every unused volume, so all of them go.
    if (kinds.volumes) { done.volumes = await api.post('/volumes/prune', Number(String(this.api().version).split('.')[1]) >= 42 ? { filters: { all: ['true'] } } : null); }
    this.dfCache = null;
    this.log('docker pruned', { kinds: Object.keys(kinds).filter((k) => kinds[k]) });
    return done;
  }

  /** The docker (or podman) program that runs compose and terminals. */
  cli() {
    const find = (name) => platform.which(name, [...this.searchPath, ...platform.envValue(this.env, 'PATH').split(path.delimiter)].filter(Boolean));
    const docker = find('docker');
    if (docker && (!this.engine || this.engine.kind !== 'podman' || !find('podman'))) { return { bin: docker, name: 'docker' }; }
    const podman = find('podman');
    return podman ? { bin: podman, name: 'podman' } : docker ? { bin: docker, name: 'docker' } : null;
  }

  /** The environment a child (compose, a terminal) gets to reach the engine in use. */
  childEnv() {
    const env = platform.withPath(this.env, [...new Set([...platform.envValue(this.env, 'PATH').split(path.delimiter), ...this.searchPath])].filter(Boolean));
    for (const [k, v] of Object.entries(compose.engineEnv(this.engine))) { if (v) { env[k] = v; } else { delete env[k]; } }
    return env;
  }

  /**
   * Starts a compose command for a project. The caller reads its output (the preview shows it as a
   * log) and waits for `exit`.
   */
  composeRun(project, action, services = []) {
    const cli = this.cli();
    if (!cli) { throw new Error('neither docker nor podman was found'); }
    if (!project.configFiles.length || !project.filesExist) { throw new Error(`the compose files of ${project.name} are not on this computer`); }
    const cmd = compose.composeCommand({ bin: cli.bin, engine: this.engine, project, action, services });
    this.log('docker compose', { project: project.name, action });
    return platform.spawnProgram(cmd.command, cmd.args, { cwd: cmd.cwd, env: this.childEnv(), stdio: ['ignore', 'pipe', 'pipe'] });
  }

  /** The exec command for a terminal in a container: bash when it has one, else sh. */
  terminalCommand(id, { shell, user } = {}) {
    const cli = this.cli();
    if (!cli) { throw new Error('neither docker nor podman was found'); }
    const inner = shell ? [shell] : ['sh', '-c', 'command -v bash >/dev/null && exec bash || exec sh'];
    return { shellPath: cli.bin, shellArgs: ['exec', '-it', ...(user ? ['--user', user] : []), id, ...inner], env: this.childEnv() };
  }

  // ------------------------------------------------------------ the operation table

  /**
   * Runs a `docker.*` operation for a caller, with its tier enforced. `confirm` asks a person and
   * resolves true only when they agreed; destroy-tier operations never run without it.
   * @param {string} name
   * @param {object} args
   * @param {{kind: string, grants?: Set<string>, project?: string, confirm?: (question: object) => Promise<boolean>}} caller
   */
  async call(name, args = {}, caller = { kind: 'link' }) {
    const op = ops.byName[name];
    if (!op) { return { ok: false, error: `unknown operation: ${name}` }; }
    const from = { project: caller.project || '' };
    let target = null;
    if (op.args.target && args.target) { target = (args.kind && args.kind !== 'container') ? null : this.find(args.target, from); }
    const verdict = ops.decide(op, { ...caller, ownProject: !!(target && from.project && target.project === from.project) || (!!args.project && args.project === from.project) });
    if (verdict === 'deny') { return { ok: false, error: `not allowed: ${name}` }; }
    if (verdict === 'confirm') {
      const yes = caller.confirm ? await caller.confirm({ op: name, args, target }) : false;
      if (!yes) { return { ok: false, error: 'the user did not allow it' }; }
    }
    return { ok: true, data: await this.perform(op, args, target, from) };
  }

  async perform(op, args, target, from) {
    const short = (c) => ({ name: c.name, project: c.project, service: c.service, state: c.state, status: c.status, health: c.health, exitCode: c.exitCode, restarts: this.watch ? this.watch.recentCrashes(c.id) : 0, ports: c.ports.map((p) => `${p.public}→${p.private}/${p.type}`), image: c.image, id: c.short });
    const withStats = (c) => { const s = this.statsOf(c.id); return { ...short(c), cpu: s && s.cpu !== null ? Math.round(s.cpu * 10) / 10 : null, memory: s ? s.mem : null, memoryLimit: s ? s.limit : null }; };
    switch (op.name) {
      case 'docker.engines': return this.engineList();
      case 'docker.projects': {
        let list = this.grouped().projects;
        if (args.folder) { const f = path.resolve(args.folder); list = list.filter((p) => platform.isInside(p.workingDir, f)); }
        return list.map((p) => ({ name: p.name, folder: p.workingDir, repo: p.repo, worktree: p.worktree, running: p.running, total: p.total, health: p.health, services: p.services.map(withStats) }));
      }
      case 'docker.containers': {
        let list = this.containers();
        if (args.project) { list = list.filter((c) => c.project === args.project); }
        if (args.all === false) { list = list.filter((c) => c.state === 'running'); }
        return list.map(short);
      }
      case 'docker.stats': {
        let list = this.containers().filter((c) => c.state === 'running');
        if (args.project) { list = list.filter((c) => c.project === args.project); }
        // One round for exactly these, so an outside caller gets numbers without a view open.
        if (this.stats) { this.want('link', list.map((c) => c.id)); await this.stats.round(); await this.stats.round(); this.want('link', []); }
        return list.map(withStats);
      }
      case 'docker.inspect': { const r = await this.inspect(target.id); return { ...r.summary, environment: (r.data.Config && r.data.Config.Env || []).map((e) => String(e).split('=')[0]) }; }
      case 'docker.logs': {
        const info = await this.api().get(`/containers/${encodeURIComponent(target.id)}/json`).catch(() => null);
        const secrets = redact.secretValues(info && info.Config && info.Config.Env);
        const tail = args.tail || 200;
        let lines = await this.logs.read(target.id, target.service || target.name, { tail: args.grep || args.stderrOnly ? 2000 : tail });
        const match = matcher(args.grep);
        lines = lines.filter((l) => (!args.stderrOnly || l.s === 'err') && match(l.text)).slice(-tail);
        return { container: target.name, lines: lines.map((l) => `${l.ts.slice(0, 23)}${l.s === 'err' ? ' [stderr]' : ''} ${redact.maskLine(l.text, secrets).slice(0, 2000)}`) };
      }
      case 'docker.images': return (await this.images()).map(({ id, ...rest }) => rest);
      case 'docker.volumes': return this.volumes();
      case 'docker.networks': return (await this.networks()).map(({ id, ...rest }) => rest);
      case 'docker.start': case 'docker.stop': case 'docker.restart': case 'docker.pause': case 'docker.unpause': case 'docker.kill': {
        await this.containerAction(op.name.slice(7), target.id);
        await new Promise((r) => setTimeout(r, 300));
        const now = this.containers().find((c) => c.id === target.id);
        return now ? short(now) : { name: target.name, state: 'gone' };
      }
      case 'docker.remove': {
        if (!args.kind || args.kind === 'container') { await this.containerAction('remove', target.id); return { removed: target.name }; }
        await this.removeResource(args.kind, args.target);
        return { removed: args.target };
      }
      case 'docker.composeUp': case 'docker.composeDown': {
        const project = this.findProject(args.project, from);
        const action = op.name === 'docker.composeUp' ? (args.build ? 'rebuild' : 'up') : (args.volumes ? 'downVolumes' : 'down');
        const child = this.composeRun(project, action);
        const out = [];
        child.stdout.on('data', (d) => out.push(String(d)));
        child.stderr.on('data', (d) => out.push(String(d)));
        const code = await new Promise((r) => child.on('close', r));
        return { project: project.name, exitCode: code, output: out.join('').split('\n').slice(-40).join('\n') };
      }
      default: throw new Error(`not built yet: ${op.name}`);
    }
  }

  dispose() {
    if (this.watch) { this.watch.stop(); }
    if (this.stats) { this.stats.stop(); }
    if (this.logs) { this.logs.closeAll(); }
    for (const e of this.engines) { if (e.api) { e.api.close(); } }
  }
}

module.exports = { DockerService };
