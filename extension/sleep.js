// Idle chats go to sleep (docs/plans/memory.md): after faustian.chats.sleepAfterMinutes without
// anything happening, a chat's agent (the ACP adapter, the agent program and its MCP servers) is
// stopped, and the chat stays as it is. The next message, or any action that needs the agent,
// wakes it with the agent's own resume (session.js: sleep, wake).
//
// A chat sleeps only when nothing of its agent's could still be at work. Every rule must hold;
// when one cannot be checked, the chat stays awake:
//   - the chat: idle, something said in it already, no permission card or sign-in waiting, nothing queued, no tool call pending
//     or running, no subagent running, no compaction running, no turn the agent started on its own
//     (a wakeup or cron firing) in the last minutes, nothing scheduled inside the agent
//     (ScheduleWakeup, CronCreate and /loop, Monitor), no agent waiting for its reply, not
//     followed live (a phone, another computer, a remote tab), not running a job, not bound to a
//     work item that is running;
//   - the agent's processes: nothing under the agent but the agent itself and the MCP servers it
//     was given, matched by their exact program and arguments (a shell never is one). A background
//     shell, a dev server, a test run, a watcher keeps it awake, and so does anything an MCP server
//     started (a browser, a dev server); and next to no CPU used over the last minute.
// Only tools that continue a chat reliably sleep (SLEEPS).
const path = require('path');

/**
 * Which tools' chats may sleep. Claude Code continues a chat with `session/resume` without playing
 * it back, keeps its settings and has been tested across sleeps. The others stay awake until their
 * resume has been tried as well: Codex's adapter has `session/resume` but is untested here; Gemini
 * CLI, OpenCode, Grok and Antigravity either cannot resume or only by playing the chat back.
 */
const SLEEPS = { claude: true, codex: false, gemini: false, grok: false, opencode: false, deepseek: false, antigravity: false };

/** How long the agent's CPU use is watched before it may sleep, and the most it may use meanwhile (% of one core). */
const CPU_WINDOW_MS = 50 * 1000;
const CPU_LIMIT = 2;

/** Programs that start an MCP server's real program: their name alone says nothing. */
const LAUNCHERS = new Set(['node', 'npx', 'npm', 'bun', 'bunx', 'deno', 'python', 'python3', 'uv', 'uvx', 'pipx', 'docker', 'podman', 'cmd', 'sh', 'bash', 'zsh', 'pwsh', 'powershell', 'java', 'go', 'ruby']);

const base = (p) => path.basename(String(p || '').replace(/\\/g, '/')).replace(/\.(exe|cmd|bat|js|mjs|cjs)$/i, '').toLowerCase();

/** True when a tool's chats may sleep. */
const toolSleeps = (tool) => SLEEPS[tool] === true;

/** True when this chat could sleep at all: its tool sleeps and its agent said it can continue a chat. */
function canSleep(session) {
  if (!session || !toolSleeps(session.account && session.account.tool) || !session.sessionId) { return false; }
  const caps = session.capabilities || {};
  return !!((caps.sessionCapabilities || {}).resume || caps.loadSession);
}

/** A reason a chat stays awake, as `{key, arg?}`; null when there is none. */
const why = (key, arg) => ({ key, ...(arg !== undefined ? { arg } : {}) });

/**
 * The reason, from the chat itself and what the window knows of it, that it must stay awake.
 * @param {object} s The session.
 * @param {{followed?: (s: object) => boolean, job?: (s: object) => boolean, workItemRunning?: (s: object) => boolean}} [ctx]
 * @returns {{key: string, arg?: any}|null}
 */
function chatReason(s, ctx = {}) {
  if (s.state !== 'idle') { return why('state', s.state); }
  // An agent keeps a chat to resume only once something was said in it (Claude Code: "Resource
  // not found" for a chat never prompted). A reopened chat's playback counts.
  if (!(s.items || []).some((i) => i.kind === 'user')) { return why('empty'); }
  if ((s.waiters && s.waiters.size) || (s.items || []).some((i) => (i.kind === 'permission' && !i.decision) || (i.kind === 'signin' && i.state === 'ask'))) { return why('permission'); }
  if ((s.queued || []).length) { return why('queued'); }
  const live = (tool) => tool.status === 'pending' || tool.status === 'in_progress';
  for (const i of s.items || []) {
    if (i.kind === 'tool' && live(i)) { return why('toolCall'); }
    if (i.kind === 'subagent' && (i.state === 'running' || (i.tools || []).some(live))) { return why('subagent'); }
    if (i.kind === 'compaction' && i.status === 'in_progress') { return why('compaction'); }
  }
  const now = ctx.now ? ctx.now() : Date.now();
  // A turn the agent started on its own (a scheduled wakeup or cron firing) never goes through
  // session/prompt: the chat stays 'idle' while the agent works. Its updates say it is at work.
  if (s.selfTurnAt && now - s.selfTurnAt < SELF_TURN_QUIET_MS) { return why('selfTurn'); }
  const planned = scheduledWork(s, now);
  if (planned) { return why('scheduled', planned); }
  if (s.mcpIncoming && s.mcpIncoming.size) { return why('awaited'); }
  if (ctx.followed && ctx.followed(s)) { return why('followed'); }
  if (s.policy || (ctx.job && ctx.job(s))) { return why('job'); }
  if (ctx.workItemRunning && ctx.workItemRunning(s)) { return why('workItem'); }
  return null;
}

/** How long after the last update of a turn the agent started on its own the chat counts as busy. */
const SELF_TURN_QUIET_MS = 10 * 60 * 1000;
/** How long after its due time a scheduled wakeup still keeps the chat awake. */
const DUE_MARGIN_MS = 5 * 60 * 1000;
/** Claude Code's tools that leave work inside the agent's own process: timers, crons, watches. */
const SCHEDULERS = new Set(['ScheduleWakeup', 'CronCreate', 'CronDelete', 'Monitor', 'TaskStop']);

/** Every tool call of the chat, its subagents' too, oldest first. */
function allTools(s) {
  const tools = [];
  for (const i of s.items || []) {
    if (i.kind === 'tool') { tools.push(i); } else if (i.kind === 'subagent') { tools.push(...(i.tools || [])); }
  }
  return tools.sort((a, b) => (a.time || 0) - (b.time || 0));
}

/** A tool result as an object, when the agent gave one (or as JSON text); else null. */
function outputOf(tool) {
  const raw = tool.rawOutput;
  if (raw && typeof raw === 'object' && !Array.isArray(raw)) { return raw; }
  const text = typeof raw === 'string' ? raw : Array.isArray(raw) ? raw.map((b) => (b && typeof b.text === 'string' ? b.text : '')).join('') : tool.output || '';
  try { const o = JSON.parse(text); return o && typeof o === 'object' ? o : null; } catch { return null; }
}

/** All the text of a tool result, to find an id in. */
const resultText = (tool) => `${tool.output || ''} ${typeof tool.rawOutput === 'string' ? tool.rawOutput : JSON.stringify(tool.rawOutput || '')}`;

/**
 * What Claude Code still has scheduled inside its own process, as words for the user ("a wakeup",
 * "a cron job", "a watch"); null when nothing is. ScheduleWakeup, CronCreate (with /loop) and
 * Monitor live as timers in the agent, with no process and no CPU: stopping the agent would end
 * them unseen. What cannot be told for sure counts as still scheduled.
 *   - A wakeup: until its time (from the result, else the delay asked for) and a margin; with
 *     neither, until a turn the agent started on its own came after it. `stop` ends the wakeups.
 *   - A cron job: until a CronDelete of its id; a one-off job until it fired. A delete whose id
 *     matches no known job ends the oldest job whose id is unknown.
 *   - A watch (Monitor): until its timeout (at most 30 minutes); a persistent one for good.
 */
function scheduledWork(s, now) {
  let wakeups = [];
  const crons = [];
  const watches = [];
  for (const tool of allTools(s)) {
    if (!SCHEDULERS.has(tool.name) || tool.status === 'failed') { continue; }
    const input = tool.rawInput && typeof tool.rawInput === 'object' ? tool.rawInput : {};
    const out = outputOf(tool) || {};
    // From when the call was done: one that waited for permission set its timer only then.
    const at = tool.doneAt || tool.time || 0;
    if (tool.name === 'ScheduleWakeup') {
      if (input.stop === true || out.stopped === true) { wakeups = []; continue; }
      const delay = Number(out.clampedDelaySeconds ?? input.delaySeconds);
      const due = Number(out.scheduledFor) || (Number.isFinite(delay) && delay > 0 ? at + Math.min(Math.max(delay, 60), 3600) * 1000 : 0);
      wakeups.push({ at, due });
    } else if (tool.name === 'CronCreate') {
      const id = typeof out.id === 'string' ? out.id : '';
      const once = input.recurring === false || out.recurring === false;
      crons.push({ at, id, text: resultText(tool), once, due: once ? Number(out.nextFireAt) || 0 : 0 });
    } else if (tool.name === 'CronDelete') {
      const id = String(input.id || out.id || '');
      let n = id ? crons.findIndex((c) => (c.id ? c.id === id : c.text.includes(id))) : -1;
      if (n < 0) { n = crons.findIndex((c) => !c.id); }
      if (n >= 0) { crons.splice(n, 1); }
      if (out.endedLoopWakeup === true) { wakeups = []; }
    } else if (tool.name === 'Monitor') {
      const ms = Math.min(Number(input.timeout_ms) || 300000, 1800000);
      watches.push({ id: typeof out.taskId === 'string' ? out.taskId : '', until: input.persistent === true || out.persistent === true ? Infinity : at + ms + DUE_MARGIN_MS });
    } else if (tool.name === 'TaskStop') {
      const id = String(input.task_id || input.taskId || input.id || '');
      const n = id ? watches.findIndex((w) => w.id === id) : -1;
      if (n >= 0) { watches.splice(n, 1); }
    }
  }
  // A wakeup or one-off job with no known time has fired once the agent began a turn on its own after it.
  const firedSince = (at) => !!(s.selfTurnStartedAt && s.selfTurnStartedAt > at);
  if (wakeups.some((w) => (w.due ? now < w.due + DUE_MARGIN_MS : !firedSince(w.at)))) { return 'wakeup'; }
  if (crons.some((c) => !c.once || (c.due ? now < c.due + DUE_MARGIN_MS : !firedSince(c.at)))) { return 'cron'; }
  if (watches.some((w) => now < w.until)) { return 'watch'; }
  return null;
}

/** Shells: never taken for an MCP server, whatever they run. */
const SHELLS = new Set(['sh', 'bash', 'zsh', 'dash', 'ksh', 'fish', 'cmd', 'powershell', 'pwsh']);
/** Programs that run a script given as their first argument (a server whose program is a script). */
const INTERPRETERS = new Set(['node', 'python', 'python3', 'bun', 'deno', 'ruby', 'perl']);
/** Programs that fetch and start a package's program: the processes they start are still the server. */
const PACKAGE_RUNNERS = new Set(['npx', 'npm', 'pnpm', 'yarn', 'bunx', 'uvx', 'uv', 'pipx']);

const slashes = (s) => String(s || '').replace(/\\/g, '/');

/**
 * A process's program and its arguments as one line. The program is the executable's path when
 * the command line starts with it (it may hold spaces), else the command line's first word.
 * Windows' quotes are dropped.
 */
function splitProcess(p) {
  const line = slashes(p.command).replace(/"/g, '').trim();
  const exe = slashes(p.comm).replace(/"/g, '').trim();
  if (exe && (line === exe || line.startsWith(`${exe} `))) { return { exe, rest: line.slice(exe.length).trim() }; }
  const m = /^(\S+)\s*(.*)$/.exec(line);
  return m ? { exe: m[1], rest: m[2].trim() } : { exe, rest: '' };
}

/**
 * True when a process is the MCP server `server`, as the agent starts it: the server's program
 * with exactly its arguments (all of them, in order, nothing more); a script server run by its
 * interpreter; or an npx server, which npm shows as `npm exec <package> …`. A shell never is.
 * @param {{comm?: string, command: string}|string} proc The process (or its command line).
 * @param {{command?: string, args?: string[]}} server
 */
function isServer(proc, server) {
  if (!server || !server.command) { return false; }
  const p = typeof proc === 'string' ? { comm: '', command: proc } : proc;
  const { exe, rest } = splitProcess(p);
  const name = base(server.command);
  if (!name || SHELLS.has(name) || SHELLS.has(base(exe))) { return false; }
  const args = (server.args || []).map((a) => slashes(a).replace(/"/g, ''));
  const want = args.join(' ');
  if (base(exe) === name && rest === want) { return true; }
  // A script started through its interpreter: `node /usr/local/bin/npx -y pkg`, `python3 /x/server`.
  if (INTERPRETERS.has(base(exe))) {
    const m = /^(\S+)\s*(.*)$/.exec(rest);
    if (m && [name, `${name}-cli`].includes(base(m[1])) && m[2].trim() === want) { return true; }
  }
  // bunx (and the like) becomes the package's program run by its interpreter, from a folder named
  // after the package: `node /tmp/bunx-501-@playwright/mcp@latest/node_modules/.bin/playwright-mcp --x`.
  if (PACKAGE_RUNNERS.has(name) && INTERPRETERS.has(base(exe))) {
    const i = args.findIndex((a) => !a.startsWith('-'));
    const spec = i >= 0 ? args[i] : '';
    const m = /^(\S+)\s*(.*)$/.exec(rest);
    if (spec && m && m[1].includes(`${spec}/node_modules/`) && m[2].trim() === args.slice(i + 1).join(' ')) { return true; }
  }
  // npx: npm names itself `npm exec` with the package and its arguments, npx's own options gone.
  if (name === 'npx' || (name === 'npm' && args[0] === 'exec')) {
    const own = new Set(['-y', '--yes', '-q', '--quiet', 'exec']);
    let i = 0;
    while (i < args.length && own.has(args[i])) { i++; }
    if (`${exe} ${rest}`.trim() === `npm exec ${args.slice(i).join(' ')}`.trim()) { return true; }
  }
  return false;
}

/** True when a process only starts the server's real program (npx, uvx, npm exec, the shell npm uses for it). */
function runsPackage(p) {
  const { exe, rest } = splitProcess(p);
  if (PACKAGE_RUNNERS.has(base(exe)) || /^npm exec /.test(slashes(p.command).replace(/"/g, ''))) { return true; }
  // The runner as a script of its interpreter: `node /usr/local/bin/npx …`, `node npx-cli.js …`.
  const script = base((/^(\S+)/.exec(rest) || [])[1]).replace(/-cli$/, '');
  return INTERPRETERS.has(base(exe)) && PACKAGE_RUNNERS.has(script);
}

/** A process's name for the user: the program, and for a launcher the script or package it runs. */
function shownName(p) {
  const name = base(p.comm) || '?';
  if (!LAUNCHERS.has(name)) { return name; }
  const words = String(p.command || '').split(/\s+/).slice(1).filter((w) => w && !w.startsWith('-'));
  const what = words.find((w) => !/^(exec|run|x)$/.test(w));
  return what ? `${name} ${base(what)}` : name;
}

/**
 * What runs under a chat's agent: whether anything there is neither the agent nor one of the MCP
 * servers it was given, and the tree's memory and CPU time. An MCP server is only its own program
 * (with the npx, bunx or uvx steps that start it): whatever a server starts in turn (a browser, a
 * dev server, a shell) is work and keeps the chat awake, as does anything else under the agent.
 * @param {number} rootPid The process Faustian started (the adapter, or the agent itself).
 * @param {{pid: number, ppid: number, rss: number, cpuTime: number, comm: string, command: string, started?: number}[]} procs
 * @param {{agent?: string, servers?: object[]}} known `agent`: the agent program's path or name, when
 *   an adapter starts it; `servers`: the MCP servers the agent was given (`name`, `command`, `args`).
 * @returns {{found: boolean, stranger: object|null, by: string, pids: number[], rss: number, cpuTime: number}}
 *   `by`: the name of the MCP server that started the stranger, if one did.
 */
function treeCheck(rootPid, procs, known = {}) {
  const byPid = new Map(procs.map((p) => [p.pid, p]));
  const root = byPid.get(rootPid);
  if (!root) { return { found: false, stranger: null, by: '', pids: [], rss: 0, cpuTime: 0 }; }
  const children = new Map();
  for (const p of procs) { if (p.pid !== p.ppid) { if (!children.has(p.ppid)) { children.set(p.ppid, []); } children.get(p.ppid).push(p); } }
  const agentName = base(known.agent);
  const servers = known.servers || [];
  const reusedIds = known.reusedIds === undefined ? process.platform === 'win32' : !!known.reusedIds;
  const pids = [];
  let rss = 0;
  let cpuTime = 0;
  let stranger = null;
  let by = '';
  const odd = (c, server) => { if (!stranger) { stranger = c; by = server ? server.name || base(server.command) : ''; } return 'stranger'; };
  // Each process is taken as: the agent's own (the root, and the agent program the adapter
  // started); a step that starts an MCP server ('run': npx, npm exec and its shell, bunx, uvx);
  // an MCP server's program ('mcp'); or a stranger, with everything under it.
  const stack = [{ p: root, role: 'agent', server: null }];
  const seen = new Set();
  while (stack.length) {
    const { p, role, server } = stack.pop();
    if (seen.has(p.pid)) { continue; }
    seen.add(p.pid);
    pids.push(p.pid);
    rss += p.rss || 0;
    cpuTime += Number.isFinite(p.cpuTime) ? p.cpuTime : 0;
    for (const c of children.get(p.pid) || []) {
      // On Windows, older than its parent: not its child but a process whose dead parent had the
      // same id (Windows reuses ids and keeps a dead parent's). Neither counted nor ever killed.
      // Elsewhere a child is a child (a clock turned back must not hide one).
      if (reusedIds && c.started && p.started && c.started < p.started) { continue; }
      let next = role;
      let of = server;
      // On Windows every console program gets a console host as its child: part of it, not work.
      if (base(c.comm) === 'conhost' && role !== 'stranger') { stack.push({ p: c, role, server }); continue; }
      if (role === 'agent') {
        const match = servers.find((s) => isServer(c, s));
        if (p === root && agentName && (base(c.comm) === agentName || slashes(c.command).includes(slashes(known.agent)))) { next = 'agent'; }
        else if (match) { of = match; next = runsPackage(c) ? 'run' : 'mcp'; }
        else { next = odd(c, null); }
      } else if (role === 'run') {
        // The steps that start the server: a shell npm runs it through, another runner, then the program.
        const shell = SHELLS.has(base(splitProcess(c).exe));
        next = shell || runsPackage(c) ? 'run' : 'mcp';
      } else if (role === 'mcp') {
        next = odd(c, server);
      }
      stack.push({ p: c, role: next, server: of });
    }
  }
  return { found: true, stranger, by, pids, rss, cpuTime };
}

/**
 * Puts idle chats to sleep. `check` runs every `tickMs`; each chat gets `sleepReason`, why it is
 * awake (shown in the Resources view), or null when it is about to sleep.
 */
class Sleeper {
  /**
   * @param {{
   *   sessions: () => object[],
   *   afterMs: () => number,
   *   list: () => Promise<object[]>,
   *   known: (s: object) => {agent?: string, servers?: object[]},
   *   ctx?: object,
   *   kill?: (pid: number) => void,
   *   log?: (...a: any[]) => void,
   *   now?: () => number,
   *   cpuWindowMs?: number,
   *   killAfterMs?: number,
   * }} h
   */
  constructor(h) {
    this.h = h;
    this.now = h.now || Date.now;
    this.cpuWindowMs = h.cpuWindowMs === undefined ? CPU_WINDOW_MS : h.cpuWindowMs;
    /** Per chat: the CPU time of its agent's tree at the start of the window. */
    this.samples = new Map();
    this.busy = false;
  }

  /** Sets a chat's reason and forgets its CPU window when the reason is not about the processes. */
  awake(s, reason, keepSample = false) {
    s.sleepReason = reason;
    if (!keepSample) { this.samples.delete(s.id); }
  }

  async check() {
    if (this.busy) { return; }
    this.busy = true;
    try { await this.round(); } finally { this.busy = false; }
  }

  async round() {
    const after = Number(this.h.afterMs()) || 0;
    const sessions = this.h.sessions();
    const live = new Set(sessions.map((s) => s.id));
    for (const id of [...this.samples.keys()]) { if (!live.has(id)) { this.samples.delete(id); } }
    if (after <= 0) { for (const s of sessions) { this.awake(s, null); } return; }
    const ctx = { ...(this.h.ctx || {}), now: this.now };
    const candidates = [];
    for (const s of sessions) {
      if (s.sleeping) { s.sleepReason = null; continue; }
      if (!canSleep(s)) { this.awake(s, why('agent')); continue; }
      const r = chatReason(s, ctx);
      if (r) { this.awake(s, r); continue; }
      // The CPU window is opened a little before the chat has been idle long enough.
      if (this.now() - s.activeAt < after - this.cpuWindowMs - 15000) { this.awake(s, why('recent')); continue; }
      candidates.push(s);
    }
    if (!candidates.length) { return; }
    let procs;
    try { procs = await this.h.list(); } catch (err) {
      for (const s of candidates) { this.awake(s, why('noCheck')); }
      if (this.h.log) { this.h.log('sleep check failed', { error: String(err && err.message || err).slice(0, 200) }); }
      return;
    }
    for (const s of candidates) {
      try { this.decide(s, procs, after, ctx); } catch (err) {
        this.awake(s, why('noCheck'));
        if (this.h.log) { this.h.log('sleep check failed', { chat: s.nickname, error: String(err && err.message || err).slice(0, 200) }); }
      }
    }
  }

  /** The process rules for one chat, then sleep when every rule holds. */
  decide(s, procs, after, ctx) {
    // Anything may have changed while the processes were listed.
    const r = chatReason(s, ctx);
    if (r || s.sleeping) { this.awake(s, r); return; }
    const pid = s.connection && s.connection.child && s.connection.child.pid;
    const tree = pid ? treeCheck(pid, procs, this.h.known(s) || {}) : null;
    if (!tree || !tree.found) { this.awake(s, why('noCheck')); return; }
    if (tree.stranger) { this.awake(s, tree.by ? why('mcpChild', { what: shownName(tree.stranger), server: tree.by }) : why('background', shownName(tree.stranger))); return; }
    const now = this.now();
    const sample = this.samples.get(s.id);
    if (!sample || sample.pid !== pid || !Number.isFinite(sample.cpuTime) || !Number.isFinite(tree.cpuTime)) {
      this.samples.set(s.id, { at: now, cpuTime: tree.cpuTime, pid });
      this.awake(s, why('measuring'), true);
      return;
    }
    if (now - sample.at < this.cpuWindowMs) { this.awake(s, why('measuring'), true); return; }
    const percent = ((tree.cpuTime - sample.cpuTime) / ((now - sample.at) / 1000)) * 100;
    this.samples.set(s.id, { at: now, cpuTime: tree.cpuTime, pid });
    if (percent > CPU_LIMIT) { s.sleepReason = why('cpu', Math.round(percent)); return; }
    if (now - s.activeAt < after) { s.sleepReason = why('recent'); return; }
    s.sleepReason = null;
    this.samples.delete(s.id);
    s.freedBytes = tree.rss;
    if (!s.sleep()) { return; }
    if (this.h.log) { this.h.log('chat sleeps', { chat: s.nickname, processes: tree.pids.length, mb: Math.round(tree.rss / 1048576), idleMin: Math.round((now - s.activeAt) / 60000) }); }
    // The adapter is stopped by the session; what it leaves behind (the agent, its MCP servers) is
    // ended a moment later: only the processes this check saw, each still the same process (same
    // id, program and start time), one by one (never with what it started since).
    const rest = tree.pids.filter((p) => p !== pid).map((p) => procs.find((x) => x.pid === p)).filter(Boolean);
    if (rest.length && this.h.kill) {
      setTimeout(() => {
        Promise.resolve(this.h.list()).then((after2) => {
          for (const p of rest) {
            const still = after2.find((x) => sameProcess(x, p));
            if (still) { try { this.h.kill(p.pid); } catch { /* gone */ } }
          }
        }).catch(() => {});
      }, this.h.killAfterMs === undefined ? 3000 : this.h.killAfterMs);
    }
  }
}

/**
 * True when two listings show the same process: same id, program and start time (within 2 seconds:
 * procps rounds `lstart` and it can move by a second between listings). A process whose start time
 * is not known is never taken for the same (its id may have been given to another).
 */
const sameProcess = (a, b) => !!(a && b && a.pid === b.pid && a.comm === b.comm && a.started && b.started && Math.abs(a.started - b.started) <= 2000);

/** A reason as words, with `t` (i18n.t). */
function reasonText(r, t) {
  if (!r) { return ''; }
  switch (r.key) {
    case 'background': return t('slpBackground', r.arg);
    case 'cpu': return t('slpCpu', r.arg);
    case 'mcpChild': return t('slpMcpChild', r.arg.what, r.arg.server);
    case 'scheduled': return t(`slpScheduled${r.arg[0].toUpperCase()}${r.arg.slice(1)}`);
    default: return t(`slp${r.key[0].toUpperCase()}${r.key.slice(1)}`);
  }
}

/**
 * The MCP servers Claude Code starts by itself for an account in a folder, from the account's own
 * `.claude.json` (all projects, and this folder's) and the folder's `.mcp.json` (only the servers
 * approved there). Those switched off for the folder are left out.
 * @param {object|null} claudeJson The account's `.claude.json`.
 * @param {object|null} mcpJson The folder's `.mcp.json`.
 * @param {string} cwd
 * @returns {{name: string, command: string, args: string[]}[]}
 */
function claudeOwnServers(claudeJson, mcpJson, cwd) {
  const project = ((claudeJson && claudeJson.projects) || {})[cwd] || {};
  const off = new Set(Array.isArray(project.disabledMcpServers) ? project.disabledMcpServers : []);
  const list = [];
  const add = (map, ok) => {
    for (const [name, x] of Object.entries(map || {})) {
      if (x && typeof x.command === 'string' && x.command && (!x.type || x.type === 'stdio') && !off.has(name) && ok(name)) {
        list.push({ name, command: x.command, args: Array.isArray(x.args) ? x.args.map(String) : [] });
      }
    }
  };
  add(claudeJson && claudeJson.mcpServers, () => true);
  add(project.mcpServers, () => true);
  const enabled = new Set(Array.isArray(project.enabledMcpjsonServers) ? project.enabledMcpjsonServers : []);
  const disabled = new Set(Array.isArray(project.disabledMcpjsonServers) ? project.disabledMcpjsonServers : []);
  add(mcpJson && mcpJson.mcpServers, (name) => !disabled.has(name) && (project.enableAllProjectMcpServers === true || enabled.has(name)));
  return list;
}

/**
 * Where Claude Code keeps an account's settings with its MCP servers: `.claude.json` in the
 * account's own folder, else in CLAUDE_CONFIG_DIR as the agent gets it (or as Faustian has it),
 * else in the home folder (the default account).
 */
function claudeJsonPath(account, agentEnv, env, home) {
  const dir = (account && account.directory) || (agentEnv && agentEnv.CLAUDE_CONFIG_DIR) || (env && env.CLAUDE_CONFIG_DIR) || '';
  return path.join(dir || home, '.claude.json');
}

module.exports = { claudeJsonPath, SLEEPS, CPU_WINDOW_MS, CPU_LIMIT, SELF_TURN_QUIET_MS, DUE_MARGIN_MS, SCHEDULERS, toolSleeps, canSleep, chatReason, scheduledWork, isServer, shownName, treeCheck, sameProcess, claudeOwnServers, Sleeper, reasonText };
