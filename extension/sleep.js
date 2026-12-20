// Idle chats go to sleep (docs/plans/memory.md): after faustian.chats.sleepAfterMinutes without
// anything happening, a chat's agent (the ACP adapter, the agent program and its MCP servers) is
// stopped, and the chat stays as it is. The next message, or any action that needs the agent,
// wakes it with the agent's own resume (session.js: sleep, wake).
//
// A chat sleeps only when nothing of its agent's could still be at work. Every rule must hold;
// when one cannot be checked, the chat stays awake:
//   - the chat: idle, something said in it already, no permission card or sign-in waiting, nothing queued, no tool call pending
//     or running, no subagent running, no compaction running, no agent waiting for its reply, not
//     followed live (a phone, another computer, a remote tab), not running a job, not bound to a
//     work item that is running;
//   - the agent's processes: nothing under the agent but the agent itself and its known MCP servers
//     (a background shell, a dev server, a test run or a watcher keeps it awake), and next to no CPU
//     used over the last minute.
// Only tools that continue a chat reliably sleep (SLEEPS).
const path = require('path');

/**
 * Which tools' chats may sleep. Claude Code continues a chat with `session/resume` without playing
 * it back, keeps its settings and has been tested across sleeps. The others stay awake until their
 * resume has been tried as well: Codex's adapter has `session/resume` but is untested here; Gemini
 * CLI, OpenCode, Grok and Antigravity either cannot resume or only by playing the chat back.
 */
const SLEEPS = { claude: true, codex: false, gemini: false, grok: false, opencode: false, antigravity: false };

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
  if (s.mcpIncoming && s.mcpIncoming.size) { return why('awaited'); }
  if (ctx.followed && ctx.followed(s)) { return why('followed'); }
  if (s.policy || (ctx.job && ctx.job(s))) { return why('job'); }
  if (ctx.workItemRunning && ctx.workItemRunning(s)) { return why('workItem'); }
  return null;
}

/**
 * True when a process is the MCP server `server` (as the chat or the tool's own settings start it):
 * its command line holds the server's arguments (flags aside) and, unless the command is a mere
 * launcher such as npx or node, the command's name.
 * @param {string} command The process's command line.
 * @param {{command?: string, args?: string[]}} server
 */
function isServer(command, server) {
  if (!server || !server.command) { return false; }
  const line = ` ${String(command || '').replace(/\\/g, '/')} `;
  const args = (server.args || []).map((a) => String(a).replace(/\\/g, '/')).filter((a) => a.length > 1 && !a.startsWith('-'));
  const name = base(server.command);
  const nameShown = line.toLowerCase().includes(name);
  if (!args.length) { return !!name && nameShown; }
  return args.every((a) => line.includes(a)) && (LAUNCHERS.has(name) || nameShown);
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
 * What runs under a chat's agent: whether anything there is neither the agent nor one of its known
 * MCP servers (with what those started), and the tree's memory and CPU time.
 * @param {number} rootPid The process Faustian started (the adapter, or the agent itself).
 * @param {{pid: number, ppid: number, rss: number, cpuTime: number, comm: string, command: string}[]} procs
 * @param {{agent?: string, servers?: object[]}} known `agent`: the agent program's path or name, when
 *   an adapter starts it; `servers`: the MCP servers the agent may start.
 * @returns {{found: boolean, stranger: object|null, pids: number[], rss: number, cpuTime: number}}
 */
function treeCheck(rootPid, procs, known = {}) {
  const byPid = new Map(procs.map((p) => [p.pid, p]));
  const root = byPid.get(rootPid);
  if (!root) { return { found: false, stranger: null, pids: [], rss: 0, cpuTime: 0 }; }
  const children = new Map();
  for (const p of procs) { if (p.pid !== p.ppid) { if (!children.has(p.ppid)) { children.set(p.ppid, []); } children.get(p.ppid).push(p); } }
  const agentName = base(known.agent);
  const servers = known.servers || [];
  const pids = [];
  let rss = 0;
  let cpuTime = 0;
  let stranger = null;
  // Each process is taken as: the agent's own (the root, and the agent program the adapter
  // started), part of an MCP server (everything under one), or a stranger.
  const stack = [{ p: root, role: 'agent' }];
  const seen = new Set();
  while (stack.length) {
    const { p, role } = stack.pop();
    if (seen.has(p.pid)) { continue; }
    seen.add(p.pid);
    pids.push(p.pid);
    rss += p.rss || 0;
    cpuTime += Number.isFinite(p.cpuTime) ? p.cpuTime : 0;
    for (const c of children.get(p.pid) || []) {
      // Older than its parent: not its child but a process whose dead parent had the same id
      // (Windows reuses ids). Neither counted nor ever killed.
      if (c.started && p.started && c.started < p.started) { continue; }
      let next = role;
      if (role === 'agent') {
        // On Windows every console program gets a console host as its child: part of it, not work.
        if (base(c.comm) === 'conhost') { next = role; }
        else if (p === root && agentName && (base(c.comm) === agentName || String(c.command || '').replace(/\\/g, '/').includes(String(known.agent).replace(/\\/g, '/')))) { next = 'agent'; }
        else if (servers.some((s) => isServer(c.command, s))) { next = 'mcp'; }
        else { next = 'stranger'; if (!stranger) { stranger = c; } }
      }
      stack.push({ p: c, role: next });
    }
  }
  return { found: true, stranger, pids, rss, cpuTime };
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
    const ctx = this.h.ctx || {};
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
    if (tree.stranger) { this.awake(s, why('background', shownName(tree.stranger))); return; }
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
    // ended a moment later, only the processes this check saw, under the same pid and program.
    const rest = tree.pids.filter((p) => p !== pid).map((p) => procs.find((x) => x.pid === p)).filter(Boolean);
    if (rest.length && this.h.kill) {
      setTimeout(() => {
        Promise.resolve(this.h.list()).then((after2) => {
          for (const p of rest) {
            const still = after2.find((x) => x.pid === p.pid && x.comm === p.comm);
            if (still) { try { this.h.kill(p.pid); } catch { /* gone */ } }
          }
        }).catch(() => {});
      }, this.h.killAfterMs === undefined ? 3000 : this.h.killAfterMs);
    }
  }
}

/** A reason as words, with `t` (i18n.t). */
function reasonText(r, t) {
  if (!r) { return ''; }
  switch (r.key) {
    case 'background': return t('slpBackground', r.arg);
    case 'cpu': return t('slpCpu', r.arg);
    default: return t(`slp${r.key[0].toUpperCase()}${r.key.slice(1)}`);
  }
}

module.exports = { SLEEPS, CPU_WINDOW_MS, CPU_LIMIT, toolSleeps, canSleep, chatReason, isServer, shownName, treeCheck, Sleeper, reasonText };
