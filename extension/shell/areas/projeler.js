// The shell's Projeler area (docs/plans/redesign/4*.html): the projects and their work items as the
// hub sends them to workitems/window.js, drawn by media/shell/areas/projeler.js. Every button is a
// work item operation: the same act() the Projects sidebar uses, or a hub operation through call().
// The page only says what was clicked; everything it sends is checked here first.
const vscode = require('vscode');

const VIEWS = ['agac', 'pano', 'harita', 'akis', 'kadro', 'planla', 'sohbet'];
/** act() names the page may ask for (workitems/window.js act). */
const ACTS = ['open', 'start', 'continue', 'review', 'askReviewer', 'accept', 'reopen', 'addChild', 'breakDown', 'setStatus', 'drop', 'acceptPlan', 'discardPlan', 'answer', 'blockedBy', 'openWorktree'];
const STATUSES = ['todo', 'running', 'done', 'toReview', 'accepted', 'reopened', 'dropped'];
const TOOL_TOKENS = { claude: '--a-violet', codex: '--a-teal', gemini: '--a-blue', antigravity: '--a-blue', grok: '--a-amber', opencode: '--a-pink', deepseek: '--a-pink' };
const isId = (v) => typeof v === 'string' && /^[0-9a-z]{1,40}$/.test(v);
const clip = (v, n) => String(v == null ? '' : v).slice(0, n);

/** An item as the page needs it: the snapshot's fields, cut to size. */
function itemOut(it) {
  if (it.error) { return { id: it.id, error: clip(it.error, 200), title: it.id, status: 'todo', number: '', progress: null, blocked: [], blockedBy: [], children: [] }; }
  const rt = it.runtime;
  return {
    id: it.id, parent: it.parent || null, order: it.order, title: clip(it.title, 200), status: STATUSES.includes(it.status) ? it.status : 'todo',
    number: it.number || '', draft: !!it.draft, flags: (it.flags || []).slice(0, 8).map((f) => clip(f, 40)),
    branch: clip(it.branch, 200), pr: /^https?:\/\//.test(it.pr || '') ? clip(it.pr, 500) : '',
    blockedBy: (it.blockedBy || []).slice(0, 50), blocked: (it.blocked || []).slice(0, 50), needsYou: !!it.needsYou,
    progress: it.progress || null, description: clip(it.description, 800), result: clip(it.result, 300),
    criteria: (it.criteria || []).slice(0, 30).map((c) => ({ text: clip(c.text, 300), done: !!c.done })),
    owner: clip(it.owner, 60), created: it.created || '', updated: it.updated || '',
    runtime: rt ? {
      account: clip(rt.account, 200), worktree: clip(rt.worktree, 500), base: clip(rt.base, 200),
      question: rt.question ? { text: clip(rt.question.text, 1000), at: rt.question.at || 0 } : null,
      chats: (rt.chats || []).slice(-6).map((c) => ({ sessionId: clip(c.sessionId, 200), account: clip(c.account, 200), nickname: clip(c.nickname, 60), role: c.role || 'worker', started: c.started || 0, ended: c.ended || null, live: c.live || null })),
    } : null,
  };
}

/** A project for the page: its config words and every item, the goal first. */
function projectOut(p) {
  const cfg = p.config || {};
  return {
    id: p.id, title: clip(p.title, 200), folder: clip(p.folder, 500), personal: !!p.personal, rootId: p.rootId,
    baseBranch: clip(cfg.baseBranch || 'main', 200), depsNeed: cfg.depsNeed === 'done' ? 'done' : 'accepted', branching: cfg.branching === 'flat' ? 'flat' : 'nested',
    defaults: { tool: clip(cfg.defaults && cfg.defaults.tool, 40), mode: clip(cfg.defaults && cfg.defaults.mode, 40) },
    items: (p.items || []).map(itemOut),
  };
}

/** A chat as the page draws it: who, in which state, and the card it waits on. */
function chatOut(s, toolName) {
  const ask = s.items.find((i) => i.kind === 'permission' && !i.decision);
  const lastTool = [...s.items].reverse().find((i) => i.kind === 'tool');
  const color = /^#[0-9a-f]{6}$/i.test(s.account.color || '') ? s.account.color : `var(${TOOL_TOKENS[s.account.tool] || '--a-violet'})`;
  return {
    chatId: s.id, nickname: clip(s.nickname, 60), state: s.sleeping ? 'sleeping' : s.state, tool: s.account.tool, toolName: clip(toolName(s.account.tool), 40),
    account: clip(s.account.label, 60), model: s.modelName ? clip(s.modelName() || '', 40) : '', color,
    ask: ask ? { id: ask.id, title: clip(ask.title, 160), detail: clip(ask.detail, 240) } : null,
    live: lastTool && lastTool.status !== 'completed' && lastTool.status !== 'failed' ? { what: clip(lastTool.title, 120), kind: lastTool.toolKind || 'other' } : null,
  };
}

/** A chat's messages for the planner column (4c, 4f): what was said, and the tools in between. */
function messagesOut(s) {
  const out = [];
  for (const i of s.items.slice(-80)) {
    if (i.kind === 'user') { out.push({ kind: 'user', text: clip(i.label || i.text, 2000), time: i.time || 0 }); }
    else if (i.kind === 'agent') { out.push({ kind: 'agent', text: clip(String(i.text || '').replace(/```faustian-items[\s\S]*?(```|$)/g, '').trim(), 3000), time: i.time || 0, items: /```faustian-items/.test(i.text || '') }); }
    else if (i.kind === 'tool') { out.push({ kind: 'tool', title: clip(i.title, 120), status: i.status || '', toolKind: i.toolKind || 'other' }); }
  }
  // Agent text arrives in chunks of one message: neighbours are joined.
  const joined = [];
  for (const m of out) {
    const last = joined[joined.length - 1];
    if (last && m.kind === 'agent' && last.kind === 'agent') { last.text = `${last.text}${last.text && m.text ? '\n\n' : ''}${m.text}`.slice(0, 3000); last.items = last.items || m.items; continue; }
    joined.push(m);
  }
  return joined.slice(-24);
}

/** The ops a chat can use as MCP tools (4f's right column): the faustian server's own list. */
function mcpTools() {
  try {
    return require('../../link/ops').OPS.filter((op) => op.tool).map((op) => ({ tool: op.tool, grant: op.grant, about: clip(op.description, 140) }));
  } catch { return []; }
}

/** The item the board shows first when none is picked: the first running leaf under the node. */
function boardPick(p, node) {
  const kids = new Map();
  for (const i of p.items) { if (i.parent) { if (!kids.has(i.parent)) { kids.set(i.parent, []); } kids.get(i.parent).push(i); } }
  const stack = [...(kids.get(node) || [])];
  while (stack.length) {
    const i = stack.shift();
    const sub = kids.get(i.id);
    if (sub) { stack.unshift(...sub); } else if (['running', 'reopened'].includes(i.status)) { return i.id; }
  }
  return '';
}

class ProjelerArea {
  /**
   * @param {{ refresh: () => void }} shell
   * @param {{ workitems: object, sessions: () => object[], accounts: () => object[], usage: () => object[],
   *   decide: (chatId: string, item: string, kind: string) => void, toolName: (tool: string) => string, log: Function }} deps
   */
  constructor(shell, deps) {
    this.shell = shell;
    this.deps = deps;
    this.sel = { project: '', node: '', item: '', view: 'agac' };
    /** item id -> its log lines (item.get), asked for the item shown in detail. */
    this.logs = new Map();
    this.loading = new Set();
    this.follow = null;
    this.followed = -1;
  }

  projects() { return this.deps.workitems.projects; }
  project(id) { return this.projects().get(id) || null; }

  /** The selection, put right when a project or item went away. */
  current() {
    const all = [...this.projects().values()];
    let p = this.project(this.sel.project) || all[0] || null;
    if (!p) { return { p: null }; }
    if (p.id !== this.sel.project) { this.sel = { ...this.sel, project: p.id, node: '', item: '' }; }
    const has = (id) => id && p.items.some((i) => i.id === id && !i.error);
    if (!has(this.sel.node)) { this.sel.node = p.rootId; }
    if (this.sel.item && !has(this.sel.item)) { this.sel.item = ''; }
    return { p };
  }

  data() {
    const { p } = this.current();
    const sessions = this.deps.sessions();
    const toolName = this.deps.toolName;
    const chats = {};
    for (const s of sessions) { if (s.sessionId) { chats[s.sessionId] = chatOut(s, toolName); } }
    const usage = this.deps.usage();
    const accounts = this.deps.accounts().slice(0, 12).map((a, i) => {
      const u = usage[i] || {};
      return { id: clip(a.id, 200), label: clip(a.label, 60), tool: a.tool, toolName: clip(toolName(a.tool), 40), color: /^#[0-9a-f]{6}$/i.test(a.color || '') ? a.color : `var(${TOOL_TOKENS[a.tool] || '--a-violet'})`, used: u.used || 0, h5: u.h5 ?? null, week: u.week ?? null, opens: u.opens || null, plan: clip(u.plan, 30) };
    });
    let planner = null;
    if (p && (this.sel.view === 'planla' || this.sel.view === 'sohbet')) {
      const node = p.items.find((i) => i.id === (this.sel.view === 'sohbet' ? p.rootId : this.sel.node));
      const chat = node && node.runtime && [...(node.runtime.chats || [])].reverse().find((c) => c.role === 'planner');
      const s = chat && sessions.find((x) => x.sessionId === chat.sessionId);
      planner = chat ? { sessionId: chat.sessionId, nickname: clip(chat.nickname, 60), account: clip(chat.account, 200), open: !!s, messages: s ? messagesOut(s) : [] } : null;
      // The shell redraws when a chat's state changes; the planner's words arrive in between, so
      // while it works the column is drawn again shortly (once more after it stopped).
      if (s && !this.follow && (s.state !== 'idle' || this.followed !== s.items.length)) {
        this.followed = s.items.length;
        this.follow = setTimeout(() => { this.follow = null; if (this.shell.area === 'projeler') { this.shell.refresh(); } }, 700);
      }
    }
    const shown = this.sel.item || (p && this.sel.view === 'pano' ? boardPick(p, this.sel.node) : '') || this.sel.node;
    if (p && shown && (this.sel.view === 'pano' || this.sel.view === 'sohbet')) { this.fetchLog(p, this.sel.view === 'sohbet' ? p.rootId : shown); }
    const logId = this.sel.view === 'sohbet' && p ? p.rootId : shown;
    return {
      projects: [...this.projects().values()].map(projectOut),
      sel: { ...this.sel },
      chats,
      accounts,
      planner,
      log: logId && this.logs.has(logId) ? { item: logId, lines: this.logs.get(logId) } : null,
      tools: this.sel.view === 'sohbet' ? mcpTools() : [],
      now: Date.now(),
    };
  }

  /** Asks the hub for an item's log once (and again after the item changed). */
  async fetchLog(p, id) {
    const it = p.items.find((i) => i.id === id);
    const key = `${id}:${it ? it.updated : ''}`;
    if (this.loading.has(key) || this.logs.get(`${id}#key`) === key) { return; }
    this.loading.add(key);
    try {
      const r = await this.deps.workitems.call('item.get', { project: p.id, item: id });
      if (r && r.ok && r.data) {
        this.logs.set(id, (r.data.log || []).slice(-30).map((e) => ({ at: Date.parse(e.at || '') || e.at || 0, by: clip(e.by, 80), kind: clip(e.kind, 40), text: clip(e.text || e.summary || e.comment || e.note || e.title || (e.to ? `${e.from || ''}→${e.to}` : ''), 200) })));
        this.logs.set(`${id}#key`, key);
        this.shell.refresh();
      }
    } catch (err) {
      this.deps.log('shell projeler log failed', { error: String(err && err.message || err) });
    } finally {
      this.loading.delete(key);
    }
  }

  /** The project and item a message names, or null. */
  target(m) {
    const p = isId(m.project) ? this.project(m.project) : null;
    if (!p) { return null; }
    const it = isId(m.item) ? p.items.find((i) => i.id === m.item && !i.error) : null;
    // An item named but not found (or not an id) drops the message rather than act on the project.
    if (m.item !== undefined && m.item !== '' && m.item !== null && !it) { return null; }
    return { p, it };
  }

  onMessage(m) {
    if (!m || typeof m !== 'object' || typeof m.op !== 'string') { return; }
    const run = (fn) => Promise.resolve().then(fn).catch((err) => this.deps.log('shell projeler action failed', { op: m.op, error: String(err && err.message || err) }));
    const wi = this.deps.workitems;
    switch (m.op) {
      case 'ui': {
        const next = { ...this.sel };
        if (isId(m.project) && this.project(m.project)) { if (m.project !== next.project) { next.node = ''; next.item = ''; } next.project = m.project; }
        if (m.node === '' || isId(m.node)) { next.node = m.node; }
        if (m.item === '' || isId(m.item)) { next.item = m.item; }
        if (VIEWS.includes(m.view)) { next.view = m.view; }
        this.sel = next;
        this.shell.refresh();
        return;
      }
      case 'act': {
        const tg = this.target(m);
        if (!tg || !ACTS.includes(m.name)) { return; }
        const node = { p: tg.p, it: tg.it || undefined };
        if (m.name === 'answer') { if (typeof m.text !== 'string' || !m.text.trim()) { return; } node.text = m.text.slice(0, 8000); }
        run(() => wi.act(m.name, node));
        return;
      }
      case 'plan': {
        // Planla: the drafts under the item when it has some, otherwise a planner chat for it first.
        const tg = this.target(m);
        if (!tg || !tg.it) { return; }
        const drafts = tg.p.items.some((i) => i.draft && i.parent === tg.it.id);
        this.sel = { ...this.sel, project: tg.p.id, node: tg.it.id, view: 'planla' };
        this.shell.refresh();
        if (!drafts && !(tg.it.runtime && (tg.it.runtime.chats || []).some((c) => c.role === 'planner'))) { run(() => wi.act('breakDown', { p: tg.p, it: tg.it })); }
        return;
      }
      case 'startMany': {
        const tg = this.target(m);
        if (!tg || !Array.isArray(m.items)) { return; }
        const accounts = new Set(this.deps.accounts().map((a) => a.id));
        const list = m.items.slice(0, 50).map((x) => ({ it: x && isId(x.item) ? tg.p.items.find((i) => i.id === x.item && !i.error) : null, account: x && typeof x.account === 'string' && accounts.has(x.account) ? x.account : '' })).filter((x) => x.it);
        if (list.length) { run(() => wi.startMany(tg.p, list)); }
        return;
      }
      case 'acceptAndStart': {
        const tg = this.target(m);
        if (!tg || !tg.it) { return; }
        run(async () => {
          const r = await wi.call('plan.accept', { project: tg.p.id, item: tg.it.id });
          if (!r.ok) { vscode.window.showWarningMessage(r.error); return; }
          this.sel = { ...this.sel, view: 'agac' };
          const first = isId(m.first) ? m.first : '';
          // The snapshot with the accepted items comes a moment later; the item is started from it.
          setTimeout(() => {
            const p = this.project(tg.p.id);
            const it = p && p.items.find((i) => i.id === first);
            if (it) { wi.act('start', { p, it }); }
          }, 400);
          this.shell.refresh();
        });
        return;
      }
      case 'decide': {
        const tg = this.target(m);
        if (!tg || !tg.it || !['allow_once', 'allow_always', 'reject_once'].includes(m.kind)) { return; }
        const ids = new Set(((tg.it.runtime && tg.it.runtime.chats) || []).map((c) => c.sessionId));
        const s = this.deps.sessions().find((x) => ids.has(x.sessionId) && x.items.some((i) => i.kind === 'permission' && !i.decision));
        if (!s) { this.shell.refresh(); return; }
        const ask = s.items.find((i) => i.kind === 'permission' && !i.decision);
        this.deps.decide(s.id, ask.id, m.kind);
        return;
      }
      case 'openChat': {
        const tg = this.target(m);
        if (!tg || !tg.it || !['worker', 'planner', 'reviewer'].includes(m.role)) { return; }
        run(() => wi.openRoleChat(tg.p, tg.it, m.role));
        return;
      }
      case 'send': {
        // A message to the planner chat drawn in Planla (4c): only to a chat bound to this item as planner.
        const tg = this.target(m);
        if (!tg || !tg.it || typeof m.text !== 'string' || !m.text.trim()) { return; }
        const chat = [...((tg.it.runtime && tg.it.runtime.chats) || [])].reverse().find((c) => c.role === 'planner');
        const s = chat && this.deps.sessions().find((x) => x.sessionId === chat.sessionId);
        if (s) { s.send(m.text.slice(0, 20000)); } else if (chat) { run(async () => { const opened = await wi.openRoleChat(tg.p, tg.it, 'planner'); if (opened) { opened.send(m.text.slice(0, 20000)); } }); }
        return;
      }
      case 'mode': {
        // Sırayla: each child waits for the one before it; Birlikte: no child waits for a sibling.
        const tg = this.target(m);
        if (!tg || !tg.it || !['seq', 'par'].includes(m.mode)) { return; }
        run(() => this.setMode(tg.p, tg.it, m.mode));
        return;
      }
      case 'move': {
        const tg = this.target(m);
        if (!tg || !tg.it || ![-1, 1].includes(m.dir)) { return; }
        const sibs = siblings(tg.p, tg.it);
        const at = sibs.findIndex((x) => x.id === tg.it.id);
        const other = sibs[at + m.dir];
        if (!other) { return; }
        run(async () => {
          // Sırayla stays Sırayla: each waits for the one before it in the new order.
          const ids = new Set(sibs.map((x) => x.id));
          const seq = sibs.some((x) => x.blockedBy.some((id) => ids.has(id)));
          const r = await wi.call('item.move', { project: tg.p.id, item: tg.it.id, ...(m.dir < 0 ? { before: other.id } : { after: other.id }) });
          if (!r.ok) { vscode.window.showWarningMessage(r.error); return; }
          if (seq) {
            const order = sibs.slice();
            order[at] = other;
            order[at + m.dir] = tg.it;
            await this.chain(tg.p, order.filter((x) => x.status !== 'dropped'), 'seq');
          }
        });
        return;
      }
      case 'unblock': {
        const tg = this.target(m);
        if (!tg || !tg.it || !isId(m.blocker)) { return; }
        run(async () => {
          const r = await wi.call('item.edit', { project: tg.p.id, item: tg.it.id, blockedBy: tg.it.blockedBy.filter((id) => id !== m.blocker) });
          if (!r.ok) { vscode.window.showWarningMessage(r.error); }
        });
        return;
      }
      case 'openPr': {
        const tg = this.target(m);
        if (tg && tg.it && /^https:\/\//.test(tg.it.pr || '')) { vscode.env.openExternal(vscode.Uri.parse(tg.it.pr)); }
        return;
      }
      case 'newProject': run(() => wi.newProject()); return;
      default:
    }
  }

  async setMode(p, parent, mode) {
    const kids = p.items.filter((i) => !i.error && i.parent === parent.id && i.status !== 'dropped').sort(byOrder);
    await this.chain(p, kids, mode);
  }

  /** Rewrites the siblings' waits for `mode`, in the order given; waits on other items are kept. */
  async chain(p, kids, mode) {
    const ids = new Set(kids.map((k) => k.id));
    for (let n = 0; n < kids.length; n++) {
      const own = kids[n].blockedBy.filter((id) => !ids.has(id));
      const next = mode === 'seq' && n > 0 ? [...own, kids[n - 1].id] : own;
      if (next.join() === kids[n].blockedBy.join()) { continue; }
      const r = await this.deps.workitems.call('item.edit', { project: p.id, item: kids[n].id, blockedBy: next });
      if (!r.ok) { vscode.window.showWarningMessage(r.error); return; }
    }
  }
}

const byOrder = (a, b) => (a.order < b.order ? -1 : a.order > b.order ? 1 : a.id < b.id ? -1 : 1);
const siblings = (p, it) => p.items.filter((i) => !i.error && i.id !== p.rootId && (i.parent || p.rootId) === (it.parent || p.rootId)).sort(byOrder);

/** Registers the area with the shell (extension.js refreshes the shell when a project changes). */
function register(shell, deps) {
  const area = new ProjelerArea(shell, deps);
  if (!shell.registerArea('projeler', { data: () => area.data(), onMessage: (m) => area.onMessage(m) })) { return null; }
  return area;
}

module.exports = { register, ProjelerArea, itemOut, projectOut, chatOut, messagesOut, ACTS, VIEWS };
