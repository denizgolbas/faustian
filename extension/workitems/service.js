// The projects service: runs in the hub, the only writer of work item files. Every change, from a
// window, an agent, the CLI or the phone, is an operation applied here one at a time per project,
// written with a temporary file and a rename, and then sent to every window. A file watcher reads
// back hand edits, `git pull` and branch switches; an operation re-reads what is on disk first, so a
// hand edit is never overwritten with an older copy.
//
// Files:
// - in the repository: <folder>/.faustian/project/{project.json, .gitattributes, items/<id>.md, items/<id>.log.jsonl}
// - personal: ~/.faustian/projects/<id>/{project.json, items/...}
// - per computer, always: ~/.faustian/projects/<id>/runtime.json (accounts, chats, worktrees), owner-only.
const fs = require('fs');
const os = require('os');
const path = require('path');
const fm = require('./frontmatter');
const model = require('./model');
const gitm = require('./git');
const prompts = require('./prompts');

// Not stops: an agent past either one waits for the user's "Allow?" (opts.askMore). The user's own
// calls are not counted.
const MAX_PER_CALL = 50;
const MAX_PER_CHAT = 200;
const PUBLIC_FIELDS = ['id', 'parent', 'order', 'title', 'status', 'flags', 'owner', 'folder', 'branch', 'blockedBy', 'pr', 'size', 'createdBy', 'draft', 'created', 'updated', 'rev'];
/** An item's size as the planner guessed it: S, M or L ('' when not given). */
const sizeWord = (v) => (['S', 'M', 'L'].includes(String(v || '').trim().toUpperCase()) ? String(v).trim().toUpperCase() : '');
/** Draft versions kept per planned item. */
const MAX_VERSIONS = 30;

class OpError extends Error {
  constructor(message, extra) { super(message); Object.assign(this, extra || {}); }
}
const fail = (message, extra) => { throw new OpError(message, extra); };

const nowIso = () => new Date().toISOString().replace(/\.\d{3}Z$/, 'Z');
const str = (v, max = 10000) => (typeof v === 'string' ? v.slice(0, max) : '');
const flagWord = (f) => String(f || '').trim().toLowerCase().replace(/[^\p{L}\p{N}-]+/gu, '-').replace(/^-+|-+$/g, '').slice(0, 40);

function readJson(file, fallback) { try { return JSON.parse(fs.readFileSync(file, 'utf8')); } catch { return fallback; } }
function writeAtomic(file, text, mode) {
  fs.mkdirSync(path.dirname(file), { recursive: true });
  const tmp = `${file}.${process.pid}.tmp`;
  fs.writeFileSync(tmp, text, mode ? { mode } : undefined);
  fs.renameSync(tmp, file);
}

class ProjectsService {
  /**
   * @param {{home?: string, onChange?: (snapshot: object) => void, liveState?: (sessionId: string) => string|null,
   *   onRemove?: (id: string) => void, settings?: () => {agentsMayClaim?: boolean, agentsMayCreate?: boolean, contextChars?: number},
   *   log?: Function, pollMs?: number}} opts
   */
  constructor(opts = {}) {
    this.home = opts.home || os.homedir();
    this.base = path.join(this.home, '.faustian', 'projects');
    this.onChange = opts.onChange || (() => {});
    this.onRemove = opts.onRemove || (() => {});
    this.liveState = opts.liveState || (() => null);
    this.settings = opts.settings || (() => ({}));
    this.log = opts.log || (() => {});
    /** Asks the user whether an agent may go past the usual amount of items: (caller, 'call' | 'chat', count) => allowed. */
    this.askMore = opts.askMore || null;
    this.pollMs = opts.pollMs === undefined ? 2000 : opts.pollMs;
    /** @type {Map<string, object>} */
    this.projects = new Map();
    /** Items created per chat, for the cap. */
    this.createdBy = new Map();
  }

  // -------------------------------------------------------------- loading

  /** Loads every project this computer knows (its runtime files) and those in `folders`. */
  discover(folders = []) {
    let ids = [];
    try { ids = fs.readdirSync(this.base); } catch { /* none yet */ }
    for (const id of ids) {
      if (this.projects.has(id)) { continue; }
      const runtime = readJson(path.join(this.base, id, 'runtime.json'), null);
      // A project the user took off the list (forget) is not found again until it is brought back.
      if (!runtime || !runtime.folder || runtime.hidden) { continue; }
      const personal = path.join(this.base, id);
      if (fs.existsSync(path.join(personal, 'project.json'))) { this.load(personal, runtime.folder, true); }
      else { this.load(path.join(runtime.folder, '.faustian', 'project'), runtime.folder, false); }
    }
    for (const folder of folders) {
      if (typeof folder !== 'string' || !folder) { continue; }
      const dir = path.join(path.resolve(folder), '.faustian', 'project');
      if (fs.existsSync(path.join(dir, 'project.json'))) { this.load(dir, path.resolve(folder), false); }
    }
    return [...this.projects.values()];
  }

  /** @param {boolean} [unhide] bring back a project taken off the list (forget); otherwise it stays off. */
  load(dir, folder, personal, unhide = false) {
    const config = readJson(path.join(dir, 'project.json'), null);
    if (!config || typeof config.id !== 'string' || !/^[0-9a-z]{4,32}$/.test(config.id)) { return null; }
    if (this.projects.has(config.id)) { return this.projects.get(config.id); }
    const runtimeFile = path.join(this.base, config.id, 'runtime.json');
    const runtime = readJson(runtimeFile, null) || { folder, items: {} };
    if (runtime.hidden && !unhide) { return null; }
    delete runtime.hidden;
    runtime.items = runtime.items && typeof runtime.items === 'object' ? runtime.items : {};
    const p = { id: config.id, dir, itemsDir: path.join(dir, 'items'), folder, personal, config, configText: '', items: new Map(), known: new Map(), runtime, runtimeFile, queue: Promise.resolve(), seq: 0, needYou: '', watchers: [] };
    if (runtime.folder !== folder) { runtime.folder = folder; }
    this.projects.set(p.id, p);
    this.saveRuntime(p);
    this.rescan(p);
    this.watch(p);
    return p;
  }

  /** Re-reads what changed on disk. Returns true when anything did. */
  rescan(p) {
    let changed = false;
    let cfgText = '';
    try { cfgText = fs.readFileSync(path.join(p.dir, 'project.json'), 'utf8'); } catch { /* removed */ }
    if (cfgText && cfgText !== p.configText) {
      try { const cfg = JSON.parse(cfgText); if (cfg.id === p.id) { p.config = cfg; } } catch { /* keep the last good one */ }
      p.configText = cfgText;
      changed = true;
    }
    let files = [];
    try { files = fs.readdirSync(p.itemsDir).filter((f) => f.endsWith('.md')); } catch { /* no items yet */ }
    const seen = new Set();
    for (const f of files) {
      const id = f.slice(0, -3);
      const full = path.join(p.itemsDir, f);
      let st;
      try { st = fs.statSync(full); } catch { continue; }
      seen.add(id);
      const k = p.known.get(id);
      if (k && k.mtimeMs === st.mtimeMs && k.size === st.size) { continue; }
      let text = '';
      try { text = fs.readFileSync(full, 'utf8'); } catch { continue; }
      p.known.set(id, { mtimeMs: st.mtimeMs, size: st.size, text });
      if (k && k.text === text) { continue; }
      p.items.set(id, this.readItem(text, id, full));
      changed = true;
    }
    for (const id of [...p.items.keys()]) {
      if (!seen.has(id)) { p.items.delete(id); p.known.delete(id); changed = true; }
    }
    if (changed) { p.seq++; }
    return changed;
  }

  readItem(text, id, file) {
    try {
      const { data, body } = fm.parse(text);
      if (data.id !== undefined && String(data.id) !== id) { throw new fm.FrontMatterError(`its id ${data.id} is not its file name`); }
      if (data.status !== undefined && !model.STATUSES.includes(data.status)) { throw new fm.FrontMatterError(`unknown status ${data.status}`); }
      const list = (v) => (Array.isArray(v) ? v.map(String) : v === null || v === undefined ? [] : [String(v)]);
      const extra = {};
      for (const [k, v] of Object.entries(data)) { if (!PUBLIC_FIELDS.includes(k)) { extra[k] = v; } }
      return {
        id,
        parent: data.parent === null || data.parent === undefined ? null : String(data.parent),
        order: data.order === null || data.order === undefined ? 'n' : String(data.order),
        title: data.title === null || data.title === undefined ? id : String(data.title),
        status: data.status || 'todo',
        flags: list(data.flags),
        owner: data.owner === null || data.owner === undefined ? '' : String(data.owner),
        folder: data.folder ? String(data.folder) : '',
        branch: data.branch ? String(data.branch) : '',
        blockedBy: list(data.blockedBy),
        pr: data.pr ? String(data.pr) : '',
        size: sizeWord(data.size),
        createdBy: data.createdBy ? String(data.createdBy) : 'user',
        draft: data.draft === true,
        created: data.created ? String(data.created) : '',
        updated: data.updated ? String(data.updated) : '',
        rev: Number.isInteger(data.rev) ? data.rev : 0,
        ...fm.parseBody(body),
        extra,
      };
    } catch (err) {
      return { id, file, error: err.message || 'unreadable' };
    }
  }

  watch(p) {
    const changedSoon = () => {
      clearTimeout(p.watchTimer);
      p.watchTimer = setTimeout(() => this.enqueue(p, () => { if (this.rescan(p)) { this.changed(p); } }).catch(() => {}), 80);
    };
    try { fs.mkdirSync(p.itemsDir, { recursive: true }); } catch { /* read-only: polling still reads */ }
    for (const dir of [p.dir, p.itemsDir]) {
      try { const w = fs.watch(dir, changedSoon); w.on('error', () => {}); p.watchers.push(w); } catch { /* polling covers it */ }
    }
    // Watchers miss a folder that is removed and made again (a branch switch); a slow poll does not.
    if (this.pollMs) { p.poll = setInterval(changedSoon, this.pollMs); if (p.poll.unref) { p.poll.unref(); } }
  }

  close() {
    for (const p of this.projects.values()) { this.unwatch(p); }
  }

  /** Stops watching a project's files. */
  unwatch(p) {
    for (const w of p.watchers) { try { w.close(); } catch { /* gone */ } }
    clearInterval(p.poll);
    clearTimeout(p.watchTimer);
    p.watchers = [];
  }

  // -------------------------------------------------------------- writing

  writeItem(p, item) {
    item.rev = (item.rev || 0) + 1;
    item.updated = nowIso();
    const data = { ...item.extra };
    for (const k of PUBLIC_FIELDS) { data[k] = item[k]; }
    if (!data.draft) { delete data.draft; }
    for (const k of ['owner', 'folder', 'branch', 'pr', 'size']) { if (!data[k]) { delete data[k]; } }
    const text = fm.stringify(data, fm.stringifyBody(item));
    const file = path.join(p.itemsDir, `${item.id}.md`);
    writeAtomic(file, text);
    const st = fs.statSync(file);
    p.known.set(item.id, { mtimeMs: st.mtimeMs, size: st.size, text });
    p.items.set(item.id, item);
    p.dirty = true;
  }

  removeItem(p, id) {
    for (const f of [`${id}.md`, `${id}.log.jsonl`]) { fs.rmSync(path.join(p.itemsDir, f), { force: true }); }
    p.items.delete(id);
    p.known.delete(id);
    delete p.runtime.items[id];
    p.dirty = true;
  }

  appendLog(p, id, entry) {
    const file = path.join(p.itemsDir, `${id}.log.jsonl`);
    fs.mkdirSync(p.itemsDir, { recursive: true });
    fs.appendFileSync(file, JSON.stringify({ at: nowIso(), ...entry }) + '\n');
  }

  readLog(p, id, limit = 100) {
    let text = '';
    try { text = fs.readFileSync(path.join(p.itemsDir, `${id}.log.jsonl`), 'utf8'); } catch { return []; }
    return text.split('\n').filter(Boolean).slice(-limit).map((l) => { try { return JSON.parse(l); } catch { return null; } }).filter(Boolean);
  }

  saveRuntime(p) {
    fs.mkdirSync(path.dirname(p.runtimeFile), { recursive: true, mode: 0o700 });
    writeAtomic(p.runtimeFile, JSON.stringify(p.runtime, null, 2), 0o600);
    p.dirty = true;
  }

  rt(p, id) {
    if (!p.runtime.items[id]) { p.runtime.items[id] = { machine: 'local', account: '', worktree: '', base: '', chats: [], question: null, queued: false, auto: false }; }
    const r = p.runtime.items[id];
    if (!Array.isArray(r.chats)) { r.chats = []; }
    return r;
  }

  // -------------------------------------------------------------- reading

  rootId(p) {
    if (p.config.root && p.items.has(p.config.root)) { return p.config.root; }
    const roots = [...p.items.values()].filter((i) => !i.error && !i.parent);
    return roots.length ? roots[0].id : (p.config.root || '');
  }

  ownWork(p, id) { const r = p.runtime.items[id]; return !!(r && r.chats && r.chats.some((c) => c.role === 'worker')); }

  needsYou(p, id) {
    const r = p.runtime.items[id];
    if (!r) { return false; }
    return !!r.question || (r.chats || []).some((c) => !c.ended && this.liveState(c.sessionId) === 'permission');
  }

  /** The whole project for windows: items with numbers, progress, blockers and their runtime. */
  snapshot(p) {
    const rootId = this.rootId(p);
    const { numbers } = model.index(p.items, rootId);
    const roll = model.rollup(p.items, rootId, (id) => this.ownWork(p, id), (id) => this.needsYou(p, id));
    const depsNeed = p.config.depsNeed || 'accepted';
    const items = [...p.items.values()].map((it) => {
      if (it.error) { return { id: it.id, error: it.error, file: it.file }; }
      const r = p.runtime.items[it.id];
      const { extra, ...pub } = it;
      return {
        ...pub,
        number: numbers.get(it.id) || '',
        progress: roll.get(it.id),
        blocked: model.blockers(p.items, it, depsNeed),
        needsYou: this.needsYou(p, it.id),
        runtime: r ? { account: r.account, worktree: r.worktree, base: r.base, question: r.question, chats: r.chats.map((c) => ({ sessionId: c.sessionId, account: c.account, nickname: c.nickname, role: c.role, started: c.started, ended: c.ended || null, closed: c.closed || null, mayAccept: !!c.mayAccept, live: this.liveState(c.sessionId) || null })) } : null,
      };
    });
    return { id: p.id, title: p.config.title || p.id, folder: p.folder, personal: p.personal, dir: p.dir, config: p.config, rootId, seq: p.seq, items };
  }

  summary(p) {
    const s = this.snapshot(p);
    const root = s.items.find((i) => i.id === s.rootId);
    return { id: s.id, title: s.title, folder: s.folder, personal: s.personal, items: s.items.length, progress: root && root.progress ? model.progressText(root.progress) : '', complete: !!(root && root.progress && root.progress.complete) };
  }

  changed(p) { this.onChange(this.snapshot(p)); }

  /** The windows' chats changed state: items whose chat now waits for the user are sent again. */
  chatsChanged() {
    for (const p of this.projects.values()) {
      const now = [...p.items.keys()].filter((id) => this.needsYou(p, id)).join(',') + '|' + Object.values(p.runtime.items).flatMap((r) => (r.chats || []).map((c) => this.liveState(c.sessionId) || '')).join(',');
      if (now !== p.needYou) { p.needYou = now; p.seq++; this.changed(p); }
    }
  }

  // -------------------------------------------------------------- callers and names

  /** Who is calling: the user, or an agent whose chat is bound to an item in a runtime. */
  resolveCaller(caller) {
    if (!caller || caller.kind === 'user') { return { kind: 'user', by: (caller && caller.by) || 'user' }; }
    if (caller.sessionId) {
      for (const p of this.projects.values()) {
        for (const [id, r] of Object.entries(p.runtime.items)) {
          const chat = (r.chats || []).find((c) => c.sessionId === caller.sessionId);
          if (chat) { return { kind: 'agent', project: p.id, item: id, role: chat.role || 'worker', mayAccept: !!chat.mayAccept, sessionId: caller.sessionId, nickname: chat.nickname || '', by: `agent ${chat.nickname || chat.account || ''}`.trim() }; }
        }
      }
      return { kind: 'agent', sessionId: caller.sessionId, by: 'agent' };
    }
    return { kind: 'agent', by: 'agent' };
  }

  projectOf(ref, caller) {
    const all = [...this.projects.values()];
    if (ref) {
      const text = String(ref).trim();
      const hit = all.find((p) => p.id === text) || all.find((p) => require('../platform').samePath(p.folder, text))
        || all.filter((p) => String(p.config.title || '').toLowerCase() === text.toLowerCase()).reduce((a, p, _, l) => (l.length === 1 ? p : a), null);
      if (!hit) { fail(`no project ${text}`); }
      return hit;
    }
    if (caller && caller.project) { return this.projects.get(caller.project); }
    if (all.length === 1) { return all[0]; }
    return fail(all.length ? 'which project? give its id, folder or title' : 'no project is open');
  }

  /** An item by id, outline number, or a unique title prefix; an agent's own item by default. */
  itemOf(p, ref, caller, { allowError = false } = {}) {
    if (ref === undefined || ref === null || ref === '') {
      if (caller && caller.item && caller.project === p.id && p.items.has(caller.item)) { return p.items.get(caller.item); }
      fail('which item? give its id, number or title');
    }
    const text = String(ref).trim();
    let item = p.items.get(text);
    if (!item) {
      const { numbers } = model.index(p.items, this.rootId(p));
      const byNumber = [...numbers.entries()].find(([, n]) => n === text);
      if (byNumber) { item = p.items.get(byNumber[0]); }
    }
    if (!item) {
      const lower = text.toLowerCase();
      const hits = [...p.items.values()].filter((i) => !i.error && i.title.toLowerCase().startsWith(lower));
      const exact = hits.filter((i) => i.title.toLowerCase() === lower);
      if (exact.length === 1) { item = exact[0]; } else if (hits.length === 1) { item = hits[0]; } else if (hits.length > 1) { fail(`${text} names ${hits.length} items: ${hits.slice(0, 5).map((i) => `${i.title} (${i.id})`).join(', ')}`); }
    }
    if (!item) { fail(`no item ${text}`); }
    if (item.error && !allowError) { fail(`the file of item ${item.id} cannot be read (${item.error}); fix it by hand`); }
    return item;
  }

  allow(p, caller, action, target) {
    const why = model.may(caller, action, target, { items: p.items, rootId: this.rootId(p), settings: this.settings() });
    if (why) {
      if (caller.kind === 'agent' && target && p.items.has(target.id)) { this.appendLog(p, target.id, { by: caller.by, kind: 'refused', action, why }); }
      this.log('work item refused', { project: p.id, item: target && target.id, action, by: caller.by });
      fail(`not allowed: ${why}`);
    }
  }

  // -------------------------------------------------------------- running operations

  enqueue(p, fn) {
    const run = p.queue.then(fn);
    p.queue = run.catch(() => {});
    return run;
  }

  /**
   * Runs an operation for a caller. Resolves `{ ok: true, data }` or `{ ok: false, error, current? }`.
   * @param {{kind: 'user'|'agent', sessionId?: string, by?: string}} caller
   */
  async run(callerIn, op, args = {}) {
    try {
      const caller = this.resolveCaller(callerIn);
      if (op === 'project.list') {
        this.discover(Array.isArray(args.folders) ? args.folders : []);
        return { ok: true, data: [...this.projects.values()].map((p) => (args.full ? this.snapshot(p) : this.summary(p))) };
      }
      if (op === 'project.create') {
        if (caller.kind !== 'user') { return { ok: true, data: this.snapshot(this.createForAgent(callerIn, caller, args)) }; }
        const p = this.create(args);
        const data = this.snapshot(p);
        // The folder had a project taken off the list: it came back as it was (create's args unused).
        if (p.restored) { data.restored = true; delete p.restored; }
        return { ok: true, data };
      }
      if (op === 'project.forget') {
        // Off Faustian's list only: no file is deleted. From a window or a phone, the user's.
        if (caller.kind !== 'user') { fail('not allowed: only the user removes projects from the list'); }
        this.discover([]);
        const p = this.projectOf(args.project, caller);
        return await this.enqueue(p, async () => ({ ok: true, data: this.forget(p) }));
      }
      if (op === 'project.delete') {
        // From a window only (the notice of a project an agent made), after the user said yes.
        if (caller.kind !== 'user') { fail('not allowed: only the user deletes projects'); }
        this.discover([]);
        const p = this.projectOf(args.project, caller);
        return await this.enqueue(p, async () => ({ ok: true, data: this.remove(p) }));
      }
      this.discover([]);
      // An item id is unique across projects, so it names its project too.
      const owner = !args.project && !caller.project && typeof args.item === 'string' ? [...this.projects.values()].filter((x) => x.items.has(args.item)) : [];
      const p = owner.length === 1 ? owner[0] : this.projectOf(args.project, caller);
      // Asked before the project's queue, so a question the user has not answered holds nothing up.
      if (caller.kind === 'agent' && (op === 'items.create' || op === 'items.update')) { await this.askedMore(callerIn, caller, op, args); }
      return await this.enqueue(p, async () => {
        this.rescan(p);
        p.dirty = false;
        try {
          const data = await this.apply(p, caller, op, args);
          return { ok: true, data };
        } finally {
          if (p.dirty) { p.seq++; this.changed(p); }
        }
      });
    } catch (err) {
      if (!(err instanceof OpError)) { this.log('work item operation failed', { op, error: err.message }); }
      return { ok: false, error: err.message, ...(err.current ? { current: err.current } : {}) };
    }
  }

  /**
   * A project an agent creates (faustian.projects.agentsMayCreate): only a chat inside Faustian,
   * whose window told the hub its folder (`callerIn.chat`: key, nickname, cwd, and `known`, the
   * folders open in Faustian); in that folder or one inside it, or in a known one; in a folder that
   * exists. How many is not limited: the user turned the setting on, is told of each one, and
   * may delete it. The project records who made it.
   */
  createForAgent(callerIn, caller, args) {
    const why = model.may(caller, 'createProject', null, { items: new Map(), rootId: '', settings: this.settings() });
    if (why) { this.log('project refused', { by: caller.by, why }); fail(`not allowed: ${why}`); }
    const chat = callerIn && callerIn.chat;
    if (!chat || !chat.cwd) { fail('not allowed: only the user and the agents inside Faustian create projects'); }
    const folder = this.agentFolder(args.folder, chat);
    const name = str(chat.nickname, 100).trim() || String(chat.key || 'agent');
    return this.create({ ...args, folder, personal: !!args.personal }, { by: `agent ${name}`, createdBy: name, chat: chat.key || '' });
  }

  /** The folder an agent asked for, or why it may not have it. Compared as the system does, links followed. */
  agentFolder(raw, chat) {
    const platform = require('../platform');
    const text = str(raw, 2000).trim();
    if (!text) { fail('the folder is required'); }
    const folder = path.resolve(platform.expandHome(text, this.home));
    let real = '';
    try { real = fs.realpathSync(folder); } catch { fail(`the folder ${text} does not exist; an agent cannot create folders for a project, so pick one that exists`); }
    if (!fs.statSync(real).isDirectory()) { fail(`${text} is not a folder`); }
    const realOf = (p) => { try { return fs.realpathSync(p); } catch { return path.resolve(p); } };
    const home = realOf(this.home);
    if (platform.samePath(real, home)) { fail('not allowed: an agent may not make the home folder a project'); }
    const own = realOf(chat.cwd);
    // A chat working in the home folder or a drive's root gets that folder itself only, not all under it.
    const broad = platform.samePath(own, home) || path.dirname(own) === own;
    const mine = platform.samePath(real, own) || (!broad && platform.isInside(real, own));
    const known = (Array.isArray(chat.known) ? chat.known : []).some((k) => typeof k === 'string' && k && platform.samePath(realOf(k), real));
    if (!mine && !known) {
      fail(`not allowed: an agent creates a project only in its own folder (${chat.cwd}) or a folder inside it, or in a folder open in Faustian (list_projects); ${text} is neither`);
    }
    return folder;
  }

  /**
   * Deletes a project's files: its folder of items (in the repository or personal) and its runtime
   * file on this computer. Worktrees and branches stay; the user removes those as usual.
   */
  remove(p) {
    this.unwatch(p);
    const inRepo = !p.personal && path.basename(p.dir) === 'project' && path.basename(path.dirname(p.dir)) === '.faustian';
    const personal = p.personal && require('../platform').samePath(path.dirname(p.dir), this.base);
    // A watcher just closed may hold the folder a moment longer on Windows: a few tries.
    if (inRepo || personal) { fs.rmSync(p.dir, { recursive: true, force: true, maxRetries: 5, retryDelay: 100 }); }
    // The .faustian folder the project made, when nothing else is in it now.
    if (inRepo) { try { fs.rmdirSync(path.dirname(p.dir)); } catch { /* other files in it */ } }
    fs.rmSync(path.join(this.base, p.id), { recursive: true, force: true, maxRetries: 5, retryDelay: 100 });
    this.projects.delete(p.id);
    this.log('project deleted', { project: p.id });
    this.onRemove(p.id);
    return { id: p.id, folder: p.folder };
  }

  /**
   * Takes a project off Faustian's list and nothing more: its items, their logs and the folder stay
   * where they are. Its runtime file is marked hidden so it is not found again; creating a project
   * in the same folder brings it back as it was (create).
   */
  forget(p) {
    this.unwatch(p);
    p.runtime.hidden = true;
    writeAtomic(p.runtimeFile, JSON.stringify(p.runtime, null, 2), 0o600);
    this.projects.delete(p.id);
    this.log('project removed from the list', { project: p.id });
    this.onRemove(p.id);
    return { id: p.id, folder: p.folder, kept: true };
  }

  /** The project taken off the list (forget) in a folder: `{ dir, personal }`, or null. */
  hiddenIn(folder) {
    const same = require('../platform').samePath;
    let ids = [];
    try { ids = fs.readdirSync(this.base); } catch { return null; }
    for (const id of ids) {
      const runtime = readJson(path.join(this.base, id, 'runtime.json'), null);
      if (!runtime || !runtime.hidden || typeof runtime.folder !== 'string' || !same(runtime.folder, folder)) { continue; }
      const personal = fs.existsSync(path.join(this.base, id, 'project.json'));
      const dir = personal ? path.join(this.base, id) : path.join(runtime.folder, '.faustian', 'project');
      if (fs.existsSync(path.join(dir, 'project.json'))) { return { dir, personal }; }
    }
    return null;
  }

  /** @param {{by?: string, createdBy?: string, chat?: string}} [who] an agent's project: who made it */
  create(args, who = null) {
    const folder = path.resolve(str(args.folder));
    if (!args.folder || !fs.existsSync(folder) || !fs.statSync(folder).isDirectory()) { fail('the folder does not exist'); }
    const title = str(args.title, 200).trim();
    if (!title) { fail('a project needs a title'); }
    // A project the user took off the list comes back as it was (its files were kept), never
    // written over; only the user brings it back.
    const hidden = this.hiddenIn(folder);
    if (hidden) {
      if (who) { fail('not allowed: this folder has a project the user removed from the list; only the user brings it back'); }
      const back = this.load(hidden.dir, folder, hidden.personal, true);
      if (back) {
        back.restored = true;
        this.log('project brought back', { project: back.id });
        this.changed(back);
        return back;
      }
    }
    this.discover([folder]);
    if ([...this.projects.values()].some((p) => require('../platform').samePath(p.folder, folder))) { fail('this folder already has a project'); }
    const id = model.newId(new Set(this.projects.keys()));
    const personal = !!args.personal;
    const dir = personal ? path.join(this.base, id) : path.join(folder, '.faustian', 'project');
    const rootId = model.newId();
    const config = {
      v: 1, id, title, root: rootId, baseBranch: str(args.baseBranch, 200) || 'main',
      review: args.review === 'onRequest' ? 'onRequest' : 'always', depsNeed: args.depsNeed === 'done' ? 'done' : 'accepted', branching: args.branching === 'flat' ? 'flat' : 'nested',
      defaults: { tool: 'claude', mode: 'default' },
      ...(who ? { createdBy: { agent: who.createdBy, chat: who.chat } } : {}),
    };
    fs.mkdirSync(path.join(dir, 'items'), { recursive: true, ...(personal ? { mode: 0o700 } : {}) });
    writeAtomic(path.join(dir, 'project.json'), JSON.stringify(config, null, 2) + '\n');
    // Two branches that both added log lines merge without a conflict.
    fs.writeFileSync(path.join(dir, '.gitattributes'), '*.jsonl merge=union\n');
    const p = this.load(dir, folder, personal);
    const root = { id: rootId, parent: null, order: 'n', title, status: 'todo', flags: [], owner: 'user', folder: '', branch: '', blockedBy: [], pr: '', createdBy: who ? who.createdBy : 'user', draft: false, created: nowIso(), updated: '', rev: 0, description: str(args.goal), criteria: [], result: '', extra: {} };
    this.writeItem(p, root);
    this.appendLog(p, rootId, { by: who ? who.by : 'user', kind: 'created', title, ...(who && who.chat ? { chat: who.chat } : {}) });
    p.seq++;
    this.log('project created', { project: id, personal, ...(who ? { by: who.by } : {}) });
    this.changed(p);
    return p;
  }

  async apply(p, caller, op, args) {
    const item = (ref, o) => this.itemOf(p, ref, caller, o);
    const rootId = this.rootId(p);
    switch (op) {
      case 'project.snapshot': return this.snapshot(p);
      case 'project.overview': return this.overview(p, args.item ? item(args.item) : null, Number.isInteger(args.depth) ? args.depth : 10);
      case 'item.get': return this.detail(p, item(args.item));
      case 'items.create': return this.createItems(p, caller, args);
      case 'items.update': return this.updateItems(p, caller, args);
      case 'item.edit': return this.edit(p, caller, item(args.item), args);
      case 'item.move': return this.move(p, caller, item(args.item), args);
      case 'item.delete': {
        const it = item(args.item, { allowError: true });
        if (it.id === rootId) { fail('the project\'s goal cannot be deleted'); }
        if (!it.error) { this.allow(p, caller, 'delete', it); }
        const kids = model.index(p.items, rootId).childrenOf(it.id);
        if (kids.length && !args.withChildren) { fail(`it has ${kids.length} items under it; give withChildren to delete them too`); }
        const all = this.subtree(p, it.id);
        for (const id of all) { this.removeItem(p, id); }
        this.saveRuntime(p);
        return { deleted: all };
      }
      case 'item.claim': {
        const it = item(args.item);
        this.allow(p, caller, 'claim', it);
        if (it.status !== 'todo' || it.draft) { fail('only a todo item can be claimed'); }
        if (model.blockers(p.items, it, p.config.depsNeed).length) { fail('the item is blocked'); }
        if (caller.kind === 'agent' && caller.sessionId) {
          const r = this.rt(p, it.id);
          // A chat works on one item: claiming binds it here.
          for (const other of Object.values(p.runtime.items)) { other.chats = (other.chats || []).filter((c) => c.sessionId !== caller.sessionId); }
          r.chats.push({ machine: 'local', account: '', sessionId: caller.sessionId, nickname: caller.nickname || '', role: 'worker', started: Date.now(), ended: null });
          this.saveRuntime(p);
        }
        this.setStatus(p, caller, it, 'running');
        return this.brief(p, it);
      }
      case 'item.setStatus': {
        const it = item(args.item);
        const status = String(args.status || '');
        if (!model.STATUSES.includes(status)) { fail(`status must be one of ${model.STATUSES.join(', ')}`); }
        this.allow(p, caller, `status.${status}`, it);
        if (status === 'done' && caller.kind === 'agent' && !str(args.summary).trim()) { fail('done needs a summary of what was done'); }
        if (status === 'reopened' && !str(args.comment).trim()) { fail('reopening needs a comment for the agent'); }
        if (args.summary) { it.result = str(args.summary); }
        if (Array.isArray(args.criteria)) { this.appendLog(p, it.id, { by: caller.by, kind: 'claims', criteria: this.claims(args.criteria) }); }
        let to = status;
        if (status === 'done' && caller.kind === 'agent' && (p.config.review || 'always') === 'always') { to = 'toReview'; }
        this.setStatus(p, caller, it, to, args.comment ? { comment: str(args.comment) } : {});
        return { ...this.brief(p, it), deliver: status === 'reopened' ? this.reviewMessage(p, it, str(args.comment)) : undefined };
      }
      case 'item.flags': {
        const it = item(args.item);
        this.allow(p, caller, 'flags', it);
        const add = (Array.isArray(args.add) ? args.add : []).map(flagWord).filter(Boolean);
        const remove = new Set((Array.isArray(args.remove) ? args.remove : []).map(flagWord));
        const flags = [...new Set([...it.flags.filter((f) => !remove.has(f)), ...add])].slice(0, 20);
        if (flags.join() !== it.flags.join()) {
          it.flags = flags;
          this.writeItem(p, it);
          this.appendLog(p, it.id, { by: caller.by, kind: 'flags', add, remove: [...remove] });
        }
        return this.brief(p, it);
      }
      case 'item.attach': {
        const it = item(args.item);
        this.allow(p, caller, 'attach', it);
        if (caller.role === 'reviewer') { fail('a reviewer attaches findings with review.submit'); }
        if (args.summary !== undefined) { it.result = str(args.summary); }
        if (args.pr !== undefined) { const pr = str(args.pr, 500).trim(); if (pr && !/^https?:\/\//.test(pr)) { fail('pr must be a link'); } it.pr = pr; }
        this.writeItem(p, it);
        this.appendLog(p, it.id, { by: caller.by, kind: 'attach', summary: args.summary !== undefined, pr: it.pr || undefined, notes: str(args.notes, 4000) || undefined, files: Array.isArray(args.files) ? args.files.map((f) => str(f, 500)).slice(0, 200) : undefined });
        return this.brief(p, it);
      }
      case 'item.requestReview': {
        const it = item(args.item);
        this.allow(p, caller, 'status.toReview', it);
        this.setStatus(p, caller, it, 'toReview', args.note ? { note: str(args.note, 4000) } : {});
        return this.brief(p, it);
      }
      case 'item.ask': {
        const it = item(args.item);
        this.allow(p, caller, 'editAppend', it);
        const question = str(args.question, 4000).trim();
        if (!question) { fail('a question is needed'); }
        this.rt(p, it.id).question = { text: question, by: caller.by, at: Date.now() };
        this.saveRuntime(p);
        this.appendLog(p, it.id, { by: caller.by, kind: 'question', text: question });
        return this.brief(p, it);
      }
      case 'item.answer': {
        const it = item(args.item);
        if (caller.kind !== 'user') { fail('not allowed: only the user answers'); }
        const r = this.rt(p, it.id);
        r.question = null;
        this.saveRuntime(p);
        this.appendLog(p, it.id, { by: caller.by, kind: 'answer' });
        const chat = this.lastChat(p, it.id, 'worker');
        return { deliver: chat && args.answer ? { ...chat, text: str(args.answer), label: `▣ ${it.title}`, kind: 'message' } : undefined };
      }
      case 'review.submit': return this.submitReview(p, caller, item(args.item), args);
      case 'item.start': return this.start(p, caller, item(args.item), args);
      case 'item.bind': {
        const it = item(args.item);
        if (caller.kind !== 'user') { fail('not allowed'); }
        const sessionId = str(args.sessionId, 200);
        if (!sessionId) { fail('sessionId is needed'); }
        const role = ['worker', 'planner', 'reviewer'].includes(args.role) ? args.role : 'worker';
        const r = this.rt(p, it.id);
        for (const other of Object.values(p.runtime.items)) { other.chats = (other.chats || []).filter((c) => c.sessionId !== sessionId); }
        r.chats.push({ machine: 'local', account: str(args.account, 200), sessionId, nickname: str(args.nickname, 100), role, started: Date.now(), ended: null, ...(role === 'reviewer' ? { mayAccept: !!args.mayAccept } : {}) });
        if (role === 'worker' && args.account) { r.account = str(args.account, 200); }
        this.saveRuntime(p);
        if (role === 'worker' && args.tool && it.owner !== `agent ${args.tool}`) { it.owner = `agent ${str(args.tool, 40)}`; this.writeItem(p, it); }
        this.appendLog(p, it.id, { by: caller.by, kind: 'chat', role, nickname: str(args.nickname, 100), account: str(args.account, 200), ...(role === 'reviewer' ? { mayAccept: !!args.mayAccept } : {}) });
        return this.brief(p, it);
      }
      case 'item.chatClosed': {
        // A window closed an item's chat on its own once the item's work was finished
        // (faustian.projects.closeFinishedChats): the chat is marked, so every screen offers to open it again.
        const it = item(args.item);
        if (caller.kind !== 'user') { fail('not allowed'); }
        const chat = (this.rt(p, it.id).chats || []).find((c) => c.sessionId === str(args.sessionId, 200));
        if (!chat) { fail('no such chat on this item'); }
        chat.closed = Date.now();
        this.saveRuntime(p);
        this.appendLog(p, it.id, { by: caller.by, kind: 'chat closed', role: chat.role || 'worker', nickname: chat.nickname || '', auto: true });
        return this.brief(p, it);
      }
      case 'item.continue': {
        const it = item(args.item);
        if (caller.kind !== 'user') { this.allow(p, caller, 'start', it); }
        const chat = this.lastChat(p, it.id, 'worker');
        if (!chat) { fail('this item has no chat yet; start it'); }
        return chat;
      }
      case 'item.accept': {
        const it = item(args.item);
        this.allow(p, caller, 'status.accepted', it);
        this.setStatus(p, caller, it, 'accepted', args.comment ? { comment: str(args.comment, 4000) } : {});
        const chat = this.lastChat(p, it.id, 'worker');
        return { ...this.brief(p, it), deliver: chat ? { ...chat, kind: 'notice', text: `accepted: ${it.title}` } : undefined };
      }
      case 'item.reopen': {
        const it = item(args.item);
        this.allow(p, caller, 'status.reopened', it);
        const comment = str(args.comment, 8000).trim();
        if (!comment) { fail('reopening needs a comment for the agent'); }
        this.setStatus(p, caller, it, 'reopened', { comment });
        return { ...this.brief(p, it), deliver: this.reviewMessage(p, it, comment) };
      }
      case 'item.drop': {
        const it = item(args.item);
        if (it.id === rootId) { fail('the project\'s goal cannot be dropped'); }
        if (caller.kind !== 'user') {
          this.allow(p, caller, 'flags', it);
          this.appendLog(p, it.id, { by: caller.by, kind: 'proposal', drop: true, reason: str(args.comment, 2000) });
          return { proposed: true };
        }
        this.setStatus(p, caller, it, 'dropped', args.comment ? { comment: str(args.comment, 4000) } : {});
        return this.brief(p, it);
      }
      case 'plan.start': {
        const it = item(args.item);
        if (caller.kind !== 'user') { fail('not allowed: only the user starts a planner'); }
        const { numbers, childrenOf } = model.index(p.items, rootId);
        const ancestors = model.ancestors(p.items, it.id, rootId).reverse().map((id) => p.items.get(id)).filter(Boolean);
        const prompt = prompts.plannerPrompt({ project: { title: p.config.title }, item: it, isRoot: it.id === rootId, number: numbers.get(it.id) || '', ancestors, children: childrenOf(it.id).map((c) => ({ ...c, number: numbers.get(c.id) })), limit: this.settings().contextChars });
        this.appendLog(p, it.id, { by: caller.by, kind: 'plan', account: str(args.account, 200) });
        return { cwd: p.folder, prompt, label: `▣ ${numbers.get(it.id) ? `${numbers.get(it.id)} ` : ''}${it.title}`, project: p.id, item: it.id, account: str(args.account, 200), role: 'planner' };
      }
      case 'plan.accept': case 'plan.discard': {
        const it = item(args.item);
        if (caller.kind !== 'user') { fail('not allowed: only the user accepts or discards a plan'); }
        const drafts = this.subtree(p, it.id).filter((id) => id !== it.id && p.items.get(id) && p.items.get(id).draft);
        if (op === 'plan.accept') {
          for (const id of drafts) { const d = p.items.get(id); d.draft = false; d.status = 'todo'; this.writeItem(p, d); }
        } else {
          // A draft's whole subtree goes with it.
          const gone = new Set();
          for (const id of drafts) { for (const x of this.subtree(p, id)) { gone.add(x); } }
          for (const id of gone) { this.removeItem(p, id); }
          this.saveRuntime(p);
        }
        this.appendLog(p, it.id, { by: caller.by, kind: op === 'plan.accept' ? 'plan accepted' : 'plan discarded', items: drafts.length });
        return { items: drafts.length };
      }
      case 'review.start': {
        const it = item(args.item);
        if (caller.kind !== 'user') { fail('not allowed: only the user starts a reviewer'); }
        const r = this.rt(p, it.id);
        const base = r.base || p.config.baseBranch || 'main';
        const files = it.branch ? (await gitm.changedFiles(p.folder, base, it.branch)) || [] : [];
        const claims = this.lastClaims(p, it.id);
        const { numbers } = model.index(p.items, rootId);
        const prompt = prompts.reviewerPrompt({ project: { title: p.config.title }, item: it, number: numbers.get(it.id) || '', branch: it.branch, base, files, claims, mayAccept: !!args.mayAccept, limit: this.settings().contextChars });
        if (it.status === 'done') { this.setStatus(p, caller, it, 'toReview'); }
        this.appendLog(p, it.id, { by: caller.by, kind: 'review started', account: str(args.account, 200), mayAccept: !!args.mayAccept });
        const cwd = r.worktree && fs.existsSync(r.worktree) ? r.worktree : p.folder;
        return { cwd, prompt, label: `▣ Review ${numbers.get(it.id) || ''} ${it.title}`.replace(/\s+/g, ' '), project: p.id, item: it.id, account: str(args.account, 200), role: 'reviewer', mayAccept: !!args.mayAccept };
      }
      case 'plan.versions': case 'plan.saveVersion': case 'plan.dropVersion': {
        // The draft under an item as it was after each of the planner's turns, kept on this
        // computer so Planla can show what changed and go back a version (4c). Only the user's window.
        const it = item(args.item);
        if (caller.kind !== 'user') { fail('not allowed: only the user keeps draft versions'); }
        const file = path.join(path.dirname(p.runtimeFile), 'plans', `${it.id}.json`);
        const versions = (readJson(file, null) || []).filter((v) => v && Array.isArray(v.items)).slice(-MAX_VERSIONS);
        const save = () => { fs.mkdirSync(path.dirname(file), { recursive: true, mode: 0o700 }); writeAtomic(file, JSON.stringify(versions), 0o600); };
        if (op === 'plan.saveVersion') {
          const items = this.versionItems(args.items, 0);
          const last = versions[versions.length - 1];
          if (!last || JSON.stringify(last.items) !== JSON.stringify(items)) { versions.push({ at: nowIso(), items }); if (versions.length > MAX_VERSIONS) { versions.shift(); } save(); }
        } else if (op === 'plan.dropVersion') {
          if (versions.length) { versions.pop(); save(); }
        }
        return { versions };
      }
      case 'project.commit': return this.commit(p, caller);
      default: return fail(`not built yet: ${op}`);
    }
  }

  // -------------------------------------------------------------- operations, in detail

  setStatus(p, caller, it, to, extra = {}) {
    const from = it.status;
    if (from !== to) {
      it.status = to;
      this.writeItem(p, it);
    }
    const r = p.runtime.items[it.id];
    if (r && r.question && to !== 'running') { r.question = null; this.saveRuntime(p); }
    this.appendLog(p, it.id, { by: caller.by, kind: 'status', from, to, ...extra });
  }

  claims(list) {
    return list.slice(0, 50).map((c) => (c && typeof c === 'object' ? { met: !!c.met, evidence: str(c.evidence, 500) } : { met: !!c, evidence: '' }));
  }

  lastClaims(p, id) {
    const log = this.readLog(p, id, 200).filter((e) => e.kind === 'claims');
    return log.length ? log[log.length - 1].criteria : [];
  }

  /** The item's last chat of `role`: where Continue goes, and where review comments are sent. */
  lastChat(p, id, role) {
    const r = p.runtime.items[id];
    const chats = r ? (r.chats || []).filter((c) => c.role === role) : [];
    if (!chats.length) { return null; }
    const c = chats.reduce((a, b) => ((b.started || 0) >= (a.started || 0) ? b : a));
    return { project: p.id, item: id, account: c.account || r.account, sessionId: c.sessionId, nickname: c.nickname, cwd: r.worktree && fs.existsSync(r.worktree) ? r.worktree : p.folder };
  }

  reviewMessage(p, it, comment) {
    const chat = this.lastChat(p, it.id, 'worker');
    return chat ? { ...chat, kind: 'message', resume: true, text: comment, label: `Review → ${chat.nickname || 'agent'}` } : undefined;
  }

  subtree(p, id) {
    const { childrenOf } = model.index(p.items, this.rootId(p));
    const out = [];
    const walk = (x) => { out.push(x); for (const c of childrenOf(x)) { walk(c.id); } };
    walk(id);
    return out;
  }

  brief(p, it) {
    const { numbers } = model.index(p.items, this.rootId(p));
    return { project: p.id, id: it.id, number: numbers.get(it.id) || '', title: it.title, status: it.status, flags: it.flags, rev: it.rev, draft: it.draft || undefined };
  }

  overview(p, from, depth) {
    const rootId = this.rootId(p);
    const { numbers, childrenOf } = model.index(p.items, rootId);
    const roll = model.rollup(p.items, rootId, (id) => this.ownWork(p, id), (id) => this.needsYou(p, id));
    const depsNeed = p.config.depsNeed || 'accepted';
    const node = (it, level) => {
      const r = roll.get(it.id);
      const kids = childrenOf(it.id);
      return {
        id: it.id, number: numbers.get(it.id) || '', title: it.title, status: it.status, flags: it.flags.length ? it.flags : undefined, draft: it.draft || undefined,
        progress: r && r.total ? model.progressText(r) : undefined, complete: r ? r.complete : false,
        blocked: model.blockers(p.items, it, depsNeed).length ? true : undefined, needsYou: this.needsYou(p, it.id) || undefined,
        children: kids.length ? (level < depth ? kids.map((c) => node(c, level + 1)) : `${kids.length} more`) : undefined,
      };
    };
    const errors = [...p.items.values()].filter((i) => i.error).map((i) => ({ id: i.id, error: i.error }));
    return { project: { id: p.id, title: p.config.title, folder: p.folder }, tree: node(from || p.items.get(rootId) || { id: rootId, title: p.config.title, status: 'todo', flags: [] }, 0), errors: errors.length ? errors : undefined };
  }

  detail(p, it) {
    const rootId = this.rootId(p);
    const { numbers, childrenOf } = model.index(p.items, rootId);
    const brief = (x) => ({ id: x.id, number: numbers.get(x.id) || '', title: x.title, status: x.status, result: x.result || undefined });
    const depsNeed = p.config.depsNeed || 'accepted';
    const deps = it.blockedBy.map((id) => p.items.get(id)).filter((x) => x && !x.error);
    const siblings = childrenOf(it.parent || rootId).filter((x) => x.id !== it.id && ['done', 'toReview', 'accepted'].includes(x.status));
    const { extra, ...pub } = it;
    return {
      ...pub,
      number: numbers.get(it.id) || '',
      blocked: model.blockers(p.items, it, depsNeed),
      dependencies: deps.map(brief),
      siblings: siblings.map(brief),
      children: childrenOf(it.id).map(brief),
      ancestors: model.ancestors(p.items, it.id, rootId).reverse().map((id) => p.items.get(id)).filter(Boolean).map(brief),
      question: (p.runtime.items[it.id] || {}).question || null,
      log: this.readLog(p, it.id, 50),
    };
  }

  /** Validates a nested batch and counts it. */
  countBatch(list, depth = 0) {
    if (!Array.isArray(list)) { fail('items must be a list'); }
    if (depth > 6) { fail('items are nested too deep'); }
    let n = 0;
    for (const spec of list) {
      if (!spec || typeof spec !== 'object') { fail('every item must be an object with a title'); }
      if (!str(spec.title, 200).trim()) { fail('every item needs a title'); }
      n += 1 + (spec.children ? this.countBatch(spec.children, depth + 1) : 0);
    }
    return n;
  }

  /**
   * An agent's call with more items than usual, or more than usual in its chat: the user is asked
   * (opts.askMore; with nobody to ask it is refused, as before). Allow lets this call through and
   * starts the chat's count again.
   */
  async askedMore(callerIn, caller, op, args) {
    const count = op === 'items.create' ? this.countBatch(args.items) : Array.isArray(args.items) ? args.items.length : 0;
    const ask = async (what, n, why) => {
      const allowed = this.askMore ? await this.askMore(callerIn, what, n) : false;
      this.log('more work items', { by: caller.by || caller.sessionId || 'agent', what, count: n, allowed: !!allowed });
      if (!allowed) { fail(why); }
    };
    if (count > MAX_PER_CALL) { await ask('call', count, `more than ${MAX_PER_CALL} items in one call, and the user did not allow it`); }
    if (op !== 'items.create') { return; }
    const key = caller.sessionId || 'agent';
    const before = this.createdBy.get(key) || 0;
    if (before + count > MAX_PER_CHAT) {
      await ask('chat', before + count, `more than ${MAX_PER_CHAT} items in this chat, and the user did not allow more`);
      this.createdBy.set(key, 0);
    }
  }

  createItems(p, caller, args) {
    const rootId = this.rootId(p);
    const parent = args.parent ? this.itemOf(p, args.parent, caller) : caller.item && caller.project === p.id ? p.items.get(caller.item) : p.items.get(rootId);
    if (!parent) { fail('no parent item'); }
    this.allow(p, caller, 'create', parent);
    const count = this.countBatch(args.items);
    // Past the usual amounts the user was asked already (askedMore).
    if (caller.kind === 'agent') {
      const key = caller.sessionId || 'agent';
      this.createdBy.set(key, (this.createdBy.get(key) || 0) + count);
    }
    const draft = caller.role === 'planner' || !!args.draft;
    const createdBy = caller.kind === 'user' ? 'user' : caller.role === 'planner' ? 'planner' : 'agent';
    const taken = new Set(p.items.keys());
    const made = [];
    const byTitle = new Map();
    const pendingAfter = [];
    const { childrenOf } = model.index(p.items, rootId);
    const make = (spec, parentId, prevOrder) => {
      const id = model.newId(taken);
      taken.add(id);
      const order = model.between(prevOrder, '') || `${prevOrder}n`;
      const it = {
        id, parent: parentId, order, title: str(spec.title, 200).trim(), status: 'todo',
        flags: (Array.isArray(spec.flags) ? spec.flags : []).map(flagWord).filter(Boolean).slice(0, 20),
        owner: caller.kind === 'user' ? 'user' : '', folder: '', branch: '', blockedBy: [], pr: '', size: sizeWord(spec.size), createdBy, draft,
        created: nowIso(), updated: '', rev: 0, description: str(spec.description), result: '', extra: {},
        criteria: (Array.isArray(spec.criteria) ? spec.criteria : []).map((c) => ({ text: str(typeof c === 'object' && c ? c.text : c, 1000).trim(), done: false })).filter((c) => c.text).slice(0, 50),
      };
      this.writeItem(p, it);
      this.appendLog(p, id, { by: caller.by, kind: 'created', draft: draft || undefined });
      byTitle.set(it.title.toLowerCase(), id);
      const after = [...(Array.isArray(spec.after) ? spec.after : []), ...(Array.isArray(spec.blockedBy) ? spec.blockedBy : [])];
      if (after.length) { pendingAfter.push([it, after]); }
      let prev = '';
      const children = (spec.children || []).map((c) => { const child = make(c, id, prev); prev = child.order; return child.out; });
      const out = { id, title: it.title, children: children.length ? children : undefined };
      return { order, out };
    };
    const siblings = childrenOf(parent.id);
    let prev = siblings.length ? siblings[siblings.length - 1].order : '';
    for (const spec of args.items) { const m = make(spec, parent.id, prev); prev = m.order; made.push(m.out); }
    // Dependencies name items of the same batch by title, or any item by id, number or title.
    const problems = [];
    for (const [it, after] of pendingAfter) {
      const ids = [];
      for (const ref of after) {
        const text = str(String(ref), 200).trim();
        const id = byTitle.get(text.toLowerCase()) || (() => { try { return this.itemOf(p, text, caller).id; } catch { return null; } })();
        if (!id || id === it.id) { problems.push(`${it.title}: no item ${text} to wait for`); continue; }
        ids.push(id);
      }
      if (ids.length && !model.makesCycle(p.items, it.id, ids)) { it.blockedBy = [...new Set(ids)]; this.writeItem(p, it); }
      else if (ids.length) { problems.push(`${it.title}: its dependencies would make a cycle`); }
    }
    this.log('work items created', { project: p.id, count, draft, by: caller.kind });
    const { numbers } = model.index(p.items, rootId);
    const number = (list) => list.map((x) => ({ ...x, number: numbers.get(x.id) || '', children: x.children ? number(x.children) : undefined }));
    return { items: number(made), problems: problems.length ? problems : undefined };
  }

  /** A draft as stored in a version: nested `{ key, title, description, size, criteria, after, children }`, checked and cut. */
  versionItems(list, depth) {
    if (!Array.isArray(list)) { fail('items must be a list'); }
    if (depth > 6) { fail('a version is at most six levels deep'); }
    return list.slice(0, 200).map((x) => {
      if (!x || typeof x !== 'object') { fail('every item must be an object'); }
      return {
        key: str(x.key, 64), title: str(x.title, 200).trim(), description: str(x.description, 4000), size: sizeWord(x.size),
        criteria: (Array.isArray(x.criteria) ? x.criteria : []).map((c) => str(c, 1000).trim()).filter(Boolean).slice(0, 50),
        after: (Array.isArray(x.after) ? x.after : []).map((a) => str(a, 200).trim()).filter(Boolean).slice(0, 20),
        children: this.versionItems(Array.isArray(x.children) ? x.children : [], depth + 1),
      };
    });
  }

  updateItems(p, caller, args) {
    if (!Array.isArray(args.items)) { fail('items must be a list'); }
    const out = [];
    for (const spec of args.items) {
      if (!spec || typeof spec !== 'object') { fail('every change must be an object'); }
      const it = this.itemOf(p, spec.item, caller);
      const notes = [];
      if (spec.title !== undefined || spec.description !== undefined) {
        this.allow(p, caller, 'edit', it);
        if (spec.title !== undefined) { const t = str(spec.title, 200).trim(); if (t) { it.title = t; } }
        if (spec.description !== undefined) { it.description = str(spec.description); }
      }
      if (spec.appendDescription !== undefined) {
        this.allow(p, caller, caller.role === 'planner' ? 'edit' : 'editAppend', it);
        const add = str(spec.appendDescription).trim();
        if (add) { it.description = it.description ? `${it.description}\n\n${add}` : add; }
      }
      if (spec.criteria !== undefined) {
        const list = (Array.isArray(spec.criteria) ? spec.criteria : []).map((c) => ({ text: str(typeof c === 'object' && c ? c.text : c, 1000).trim(), done: !!(c && c.done) })).filter((c) => c.text).slice(0, 50);
        if (model.may(caller, 'criteria', it, { items: p.items, rootId: this.rootId(p), settings: this.settings() })) {
          // A worker or reviewer may only propose criteria; the user takes the proposal or not.
          if (caller.kind === 'agent' && (caller.item === it.id)) { this.appendLog(p, it.id, { by: caller.by, kind: 'proposal', criteria: list.map((c) => c.text) }); notes.push('criteria proposed to the user'); }
          else { this.allow(p, caller, 'criteria', it); }
        } else { it.criteria = list; }
      }
      if (spec.flags !== undefined) {
        this.allow(p, caller, 'flags', it);
        it.flags = (Array.isArray(spec.flags) ? spec.flags : []).map(flagWord).filter(Boolean).slice(0, 20);
      }
      if (spec.size !== undefined) { this.allow(p, caller, 'edit', it); it.size = sizeWord(spec.size); }
      this.writeItem(p, it);
      this.appendLog(p, it.id, { by: caller.by, kind: 'edit', fields: Object.keys(spec).filter((k) => k !== 'item') });
      out.push({ ...this.brief(p, it), notes: notes.length ? notes : undefined });
    }
    return { items: out };
  }

  edit(p, caller, it, args) {
    if (Number.isInteger(args.expectRev) && args.expectRev !== it.rev) {
      fail(`changed meanwhile (revision ${it.rev}, not ${args.expectRev}); here is the current text`, { current: this.detail(p, it) });
    }
    const fields = [];
    if (args.title !== undefined || args.description !== undefined) { this.allow(p, caller, 'edit', it); }
    if (args.title !== undefined) { const t = str(args.title, 200).trim(); if (!t) { fail('a title is needed'); } it.title = t; fields.push('title'); }
    if (args.description !== undefined) { it.description = str(args.description, 50000); fields.push('description'); }
    if (args.criteria !== undefined) {
      this.allow(p, caller, 'criteria', it);
      it.criteria = (Array.isArray(args.criteria) ? args.criteria : []).map((c) => ({ text: str(typeof c === 'object' && c ? c.text : c, 1000).trim(), done: !!(c && typeof c === 'object' && c.done) })).filter((c) => c.text).slice(0, 50);
      fields.push('criteria');
    }
    if (args.result !== undefined) { this.allow(p, caller, 'edit', it); it.result = str(args.result, 50000); fields.push('result'); }
    if (args.blockedBy !== undefined) {
      this.allow(p, caller, 'edit', it);
      const ids = (Array.isArray(args.blockedBy) ? args.blockedBy : []).map((ref) => this.itemOf(p, ref, caller).id);
      if (ids.includes(it.id)) { fail('an item cannot wait for itself'); }
      if (model.makesCycle(p.items, it.id, ids)) { fail('these dependencies would make a cycle'); }
      it.blockedBy = [...new Set(ids)];
      fields.push('blockedBy');
    }
    if (args.flags !== undefined) {
      this.allow(p, caller, 'flags', it);
      it.flags = (Array.isArray(args.flags) ? args.flags : []).map(flagWord).filter(Boolean).slice(0, 20);
      fields.push('flags');
    }
    if (args.pr !== undefined) { this.allow(p, caller, 'edit', it); it.pr = str(args.pr, 500).trim(); fields.push('pr'); }
    if (args.size !== undefined) { this.allow(p, caller, 'edit', it); it.size = sizeWord(args.size); fields.push('size'); }
    if (!fields.length) { return this.brief(p, it); }
    this.writeItem(p, it);
    this.appendLog(p, it.id, { by: caller.by, kind: 'edit', fields });
    return this.brief(p, it);
  }

  move(p, caller, it, args) {
    const rootId = this.rootId(p);
    if (it.id === rootId) { fail('the project\'s goal cannot be moved'); }
    this.allow(p, caller, 'move', it);
    const parent = args.parent ? this.itemOf(p, args.parent, caller) : p.items.get(it.parent) || p.items.get(rootId);
    if (model.isUnder(p.items, parent.id, it.id, rootId)) { fail('an item cannot move under itself'); }
    if (caller.kind === 'agent') { this.allow(p, caller, 'create', parent); }
    const siblings = model.index(p.items, rootId).childrenOf(parent.id).filter((x) => x.id !== it.id);
    let at = siblings.length; // the end, by default
    if (args.before) { const b = this.itemOf(p, args.before, caller); at = siblings.findIndex((x) => x.id === b.id); if (at < 0) { fail('before: not a sibling there'); } }
    else if (args.after) { const a = this.itemOf(p, args.after, caller); at = siblings.findIndex((x) => x.id === a.id) + 1; if (at <= 0) { fail('after: not a sibling there'); } }
    const lo = at > 0 ? siblings[at - 1].order : '';
    const hi = at < siblings.length ? siblings[at].order : '';
    let order = model.between(lo, hi);
    const from = it.parent;
    it.parent = parent.id;
    if (!order) {
      // No room between these keys (written by hand): the siblings are numbered again.
      const list = [...siblings.slice(0, at), it, ...siblings.slice(at)];
      const keys = model.spread(list.length);
      list.forEach((x, i) => { if (x !== it && x.order !== keys[i]) { x.order = keys[i]; this.writeItem(p, x); } });
      order = keys[at];
    }
    it.order = order;
    this.writeItem(p, it);
    this.appendLog(p, it.id, { by: caller.by, kind: 'move', from, to: parent.id });
    return this.brief(p, it);
  }

  async start(p, caller, it, args) {
    const rootId = this.rootId(p);
    this.allow(p, caller, 'start', it);
    if (it.draft) { fail('a draft cannot be started; accept the plan first'); }
    if (['accepted', 'dropped'].includes(it.status)) { fail(`the item is ${it.status}`); }
    const waits = model.blockers(p.items, it, p.config.depsNeed || 'accepted');
    if (waits.length) { fail(`the item is blocked by ${waits.map((id) => (p.items.get(id) || {}).title || id).join(', ')}`); }
    const r = this.rt(p, it.id);
    const account = str(args.account, 200) || r.account;
    if (!account) { fail('which account? give account'); }
    let cwd = p.folder;
    let branch = it.branch;
    let base = r.base || '';
    if (args.folder !== 'main' && await gitm.isRepo(p.folder)) {
      // nested: from the nearest ancestor with a branch; flat, or none: from the project's base branch.
      if (!branch) {
        const ancestorBranch = (p.config.branching || 'nested') === 'nested' ? model.ancestors(p.items, it.id, rootId).map((id) => p.items.get(id)).find((a) => a && a.branch) : null;
        base = ancestorBranch ? ancestorBranch.branch : (p.config.baseBranch || 'main');
        if (!(await gitm.refExists(p.folder, base))) { base = (await gitm.currentBranch(p.folder)) || 'HEAD'; }
        branch = gitm.branchName(it);
      }
      const w = await gitm.ensureWorktree(p.folder, it.id, branch, base || p.config.baseBranch || 'main');
      cwd = w.worktree;
      branch = w.branch;
      r.worktree = w.worktree;
      r.base = base || r.base;
    }
    r.account = account;
    this.saveRuntime(p);
    if (branch && it.branch !== branch) { it.branch = branch; }
    const from = it.status;
    it.status = 'running';
    this.writeItem(p, it);
    this.appendLog(p, it.id, { by: caller.by, kind: 'status', from, to: 'running', start: true, account, branch: branch || undefined });
    const { numbers } = model.index(p.items, rootId);
    const withNumber = (x) => ({ ...x, number: numbers.get(x.id) || '' });
    const prompt = prompts.workerPrompt({
      project: { title: p.config.title },
      item: it,
      number: numbers.get(it.id) || '',
      ancestors: model.ancestors(p.items, it.id, rootId).reverse().map((id) => p.items.get(id)).filter(Boolean).map(withNumber),
      deps: it.blockedBy.map((id) => p.items.get(id)).filter((x) => x && !x.error).map(withNumber),
      siblings: model.index(p.items, rootId).childrenOf(it.parent || rootId).filter((x) => x.id !== it.id && ['done', 'toReview', 'accepted'].includes(x.status)).map(withNumber),
      branch,
      worktree: cwd,
      limit: this.settings().contextChars,
    });
    return { project: p.id, item: it.id, cwd, branch, base, account, prompt, label: `▣ ${numbers.get(it.id) ? `${numbers.get(it.id)} ` : ''}${it.title}`, role: 'worker' };
  }

  submitReview(p, caller, it, args) {
    this.allow(p, caller, 'review', it);
    const findings = (Array.isArray(args.findings) ? args.findings : []).slice(0, 100).map((f) => ({
      severity: ['high', 'medium', 'low'].includes(f && f.severity) ? f.severity : 'medium',
      file: str(f && f.file, 500), line: f && Number.isInteger(f.line) ? f.line : null, text: str(f && f.text, 2000),
    })).filter((f) => f.text);
    const verdict = ['accept', 'reopen'].includes(args.verdict) ? args.verdict : '';
    const comment = str(args.comment, 8000).trim();
    const status = verdict === 'accept' ? 'accepted' : 'reopened';
    const mayApply = verdict && !model.may(caller, `status.${status}`, it, { items: p.items, rootId: this.rootId(p), settings: this.settings() });
    this.appendLog(p, it.id, { by: caller.by, kind: 'review', findings, verdict: verdict || undefined, comment: comment || undefined, criteria: Array.isArray(args.criteria) ? this.claims(args.criteria) : undefined, applied: !!mayApply });
    let deliver;
    if (mayApply) {
      if (status === 'reopened' && !comment && !findings.length) { fail('reopening needs a comment for the agent'); }
      const text = comment || findings.map((f) => `- ${f.severity} ${f.file}${f.line ? `:${f.line}` : ''} ${f.text}`).join('\n');
      this.setStatus(p, caller, it, status, { comment: text || undefined, reviewer: true });
      if (status === 'reopened') { deliver = this.reviewMessage(p, it, text); }
    } else { p.dirty = true; }
    return { ...this.brief(p, it), applied: !!mayApply, recommendation: verdict && !mayApply ? verdict : undefined, deliver };
  }

  async commit(p, caller) {
    if (caller.kind !== 'user') { fail('not allowed: only the user commits'); }
    if (p.personal) { fail('a personal project is kept outside the repository; there is nothing to commit'); }
    const rel = path.relative(p.folder, p.dir) || '.';
    const changes = await gitm.status(p.folder, rel);
    if (!changes.length) { return { committed: false, message: '' }; }
    // "Login page: accepted; 2 items added", from the files and what HEAD had.
    const parts = [];
    let added = 0, removed = 0;
    for (const c of changes) {
      const m = /items\/([0-9a-z]+)\.md$/.exec(c.path);
      if (!m) { continue; }
      if (c.code.includes('?') || c.code.includes('A')) { added++; continue; }
      if (c.code.includes('D')) { removed++; continue; }
      const now = p.items.get(m[1]);
      if (!now || now.error) { continue; }
      let before = null;
      try { before = fm.parse(await gitm.show(p.folder, 'HEAD', c.path.split(path.sep).join('/'))).data.status; } catch { /* new or unreadable before */ }
      parts.push(before && before !== now.status ? `${now.title}: ${now.status}` : `${now.title}: edited`);
    }
    if (added) { parts.push(added === 1 ? '1 item added' : `${added} items added`); }
    if (removed) { parts.push(removed === 1 ? '1 item removed' : `${removed} items removed`); }
    const head = parts.length ? parts.join('; ') : 'Project changes';
    const message = `${head.length > 72 ? `${head.slice(0, 69)}...` : head}\n\nWork items of "${p.config.title}", committed from Faustian.${parts.length > 1 ? `\n\n${parts.map((x) => `- ${x}`).join('\n')}` : ''}`;
    const committed = await gitm.commitOnly(p.folder, rel, message);
    this.log('project committed', { project: p.id, committed });
    return { committed, message };
  }
}

module.exports = { ProjectsService, OpError, MAX_PER_CALL, MAX_PER_CHAT };
