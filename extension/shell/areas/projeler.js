// The shell's Projeler area (docs/plans/redesign/4*.html): the projects and their work items as the
// hub sends them to workitems/window.js, drawn by media/shell/areas/projeler.js. Every button is a
// work item operation: the same act() the Projects sidebar uses, or a hub operation through call().
// The page only says what was clicked; everything it sends is checked here first.
const fs = require('fs');
const vscode = require('vscode');
const gitm = require('../../workitems/git');
const groups = require('../../accountgroups');

const VIEWS = ['agac', 'pano', 'harita', 'akis', 'kadro', 'planla', 'sohbet', 'inceleme'];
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
    number: it.number || '', draft: !!it.draft, size: ['S', 'M', 'L'].includes(it.size) ? it.size : '', flags: (it.flags || []).slice(0, 8).map((f) => clip(f, 40)),
    branch: clip(it.branch, 200), pr: /^https?:\/\//.test(it.pr || '') ? clip(it.pr, 500) : '',
    blockedBy: (it.blockedBy || []).slice(0, 50), blocked: (it.blocked || []).slice(0, 50), needsYou: !!it.needsYou,
    progress: it.progress || null, description: clip(it.description, 800), result: clip(it.result, 300),
    criteria: (it.criteria || []).slice(0, 30).map((c) => ({ text: clip(c.text, 300), done: !!c.done })),
    owner: clip(it.owner, 60), created: it.created || '', updated: it.updated || '',
    runtime: rt ? {
      account: clip(rt.account, 200), worktree: clip(rt.worktree, 500), base: clip(rt.base, 200),
      question: rt.question ? { text: clip(rt.question.text, 1000), at: rt.question.at || 0 } : null,
      chats: (rt.chats || []).slice(-6).map((c) => ({ sessionId: clip(c.sessionId, 200), account: clip(c.account, 200), nickname: clip(c.nickname, 60), role: c.role || 'worker', started: c.started || 0, ended: c.ended || null, closed: c.closed || null, live: c.live || null })),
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
    chatId: s.id, nickname: clip(s.nickname, 60), state: s.sleeping ? 'sleeping' : s.state, tool: s.account.tool, logo: require('../../vendors').logoFor(s.account.tool, ((s.options || []).find((o) => o.category === 'model') || {}).current || ''), toolName: clip(toolName(s.account.tool), 40),
    account: clip(s.account.label, 60), model: s.modelName ? clip(s.modelName() || '', 40) : '', color,
    ask: ask ? { id: ask.id, title: clip(ask.title, 160), detail: clip(ask.detail, 240) } : null,
    live: lastTool && lastTool.status !== 'completed' && lastTool.status !== 'failed' ? { what: clip(lastTool.title, 120), kind: lastTool.toolKind || 'other' } : null,
    last: lastTool ? { what: clip(lastTool.title, 120), kind: lastTool.toolKind || 'other', status: lastTool.status || '' } : null,
    // The agent's last steps (tool calls), oldest first, for the small bars on the board's cards.
    steps: s.items.filter((i) => i.kind === 'tool').slice(-6).map((i) => (i.status === 'completed' ? 'ok' : i.status === 'failed' ? 'err' : 'run')),
  };
}

/**
 * The planner's questions with options (a `faustian-choices` block, see workitems/prompts.js):
 * `[{ q, options }]`, or null. A line is `1. Question? | Option | Option`.
 */
function choicesOf(text) {
  const m = /```faustian-choices[^\n]*\n([\s\S]*?)```/.exec(String(text || ''));
  if (!m) { return null; }
  const out = [];
  for (const line of m[1].split('\n')) {
    const parts = line.split('|').map((x) => x.trim()).filter(Boolean);
    if (parts.length < 3) { continue; }
    out.push({ q: clip(parts[0].replace(/^\d+[.)]\s*/, ''), 300), options: parts.slice(1, 7).map((x) => clip(x, 80)) });
  }
  return out.length ? out.slice(0, 6) : null;
}

/** A chat's messages for the planner column (4c, 4f): what was said, and the tools in between. */
function messagesOut(s) {
  const out = [];
  for (const i of s.items.slice(-80)) {
    if (i.kind === 'user') { out.push({ kind: 'user', text: clip(i.label || i.text, 2000), time: i.time || 0 }); }
    else if (i.kind === 'agent') { out.push({ kind: 'agent', text: clip(String(i.text || '').replace(/```faustian-(items|choices)[\s\S]*?(```|$)/g, '').trim(), 3000), time: i.time || 0, items: /```faustian-items/.test(i.text || ''), choices: choicesOf(i.text) }); }
    else if (i.kind === 'tool') { out.push({ kind: 'tool', title: clip(i.title, 120), status: i.status || '', toolKind: i.toolKind || 'other', out: clip(String(i.output || '').trim().split('\n')[0], 160) }); }
  }
  // Agent text arrives in chunks of one message: neighbours are joined.
  const joined = [];
  for (const m of out) {
    const last = joined[joined.length - 1];
    if (last && m.kind === 'agent' && last.kind === 'agent') { last.text = `${last.text}${last.text && m.text ? '\n\n' : ''}${m.text}`.slice(0, 3000); last.items = last.items || m.items; last.choices = last.choices || m.choices; continue; }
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

/** Commands that run tests, for a review's Testler (the worker's own runs). */
const TEST_CMD = /\b(test|tests|jest|vitest|mocha|pytest|phpunit|pest|rspec|go test|cargo test|npm (run )?test|yarn test|pnpm test|node test)\b/i;

/**
 * A work item operation's refusal in the user's words: the hub's service answers in English (its
 * words are for agents and Link), which the Turkish window showed as they were.
 */
const REFUSALS = [
  [/^these dependencies would make a cycle/, 'Bu bağlantı bir döngü kurar: öğeler birbirini bekler.'],
  [/^an item cannot wait for itself/, 'Bir öğe kendini bekleyemez.'],
  [/^an item cannot move under itself/, 'Bir öğe kendi altına taşınamaz.'],
  [/^the item is blocked/, 'Bu öğe bekliyor: önce beklediği öğeler bitmeli.'],
  [/^changed meanwhile/, 'Öğe bu arada değişti; yeniden dene.'],
  [/^a draft cannot be started/, 'Taslak başlatılamaz; önce planı onayla.'],
  [/^this folder already has a project/, 'Bu klasörde zaten bir proje var.'],
  [/^the folder does not exist/, 'Klasör bulunamadı.'],
  [/^no project /, 'Proje bulunamadı; listeden kaldırılmış olabilir.'],
  [/^no item /, 'Öğe bulunamadı; silinmiş olabilir.'],
  [/^it has \d+ items under it/, 'Altında öğeler var; önce onları taşı ya da sil.'],
  [/^not allowed/, 'Buna izin yok.'],
  [/^no Faustian window is open/, 'Açık bir Faustian penceresi yok.'],
];
function refusal(error) {
  const text = String(error || '').trim();
  const hit = REFUSALS.find(([re]) => re.test(text));
  return hit ? hit[1] : `Olmadı${text ? `: ${text.slice(0, 200)}` : '.'}`;
}

/** A branch's diff as files of numbered lines (workitems/git.js, which the phone's review uses too). */
const parseDiff = gitm.parseDiff;

/** "Kişisel hesabına devredildi (Uyanık Rıza)." as Faustian notes a handover in the old chat (i18n handoverDone). */
const HANDOVER = [/^(.+) hesabına devredildi \((.+)\)\./, /^Handed over to (.+) \((.+)\)\./];

/**
 * Kadro's history (4e, 4f): who took which item with which account (the chats bound to items, newest
 * first), and the last handover written in an item's chat (the account was full, the work went on).
 */
function staffingOut(p, sessions, toolName) {
  const numberOf = (it) => it.number || '';
  const changes = [];
  let handover = null;
  for (const it of p.items) {
    if (it.error || !it.runtime) { continue; }
    for (const c of it.runtime.chats || []) {
      changes.push({ at: c.started || 0, item: it.id, number: numberOf(it), title: clip(it.title, 120), nickname: clip(c.nickname, 60), account: clip(c.account, 200), role: c.role || 'worker' });
      const s = sessions.find((x) => x.sessionId === c.sessionId);
      if (!s) { continue; }
      for (const n of s.items) {
        if (n.kind !== 'notice') { continue; }
        const m = HANDOVER.map((r) => r.exec(String(n.text || ''))).find(Boolean);
        if (m && (!handover || (n.time || 0) > handover.at)) {
          handover = { at: n.time || 0, item: it.id, number: numberOf(it), title: clip(it.title, 120), from: clip(c.nickname, 60), fromAccount: clip(`${toolName(s.account.tool)} · ${s.account.label}`, 80), to: clip(m[1], 80), toNickname: clip(m[2], 60) };
        }
      }
    }
  }
  changes.sort((a, b) => b.at - a.at);
  return { changes: changes.slice(0, 10), handover };
}

/** The drafts under `id` as a version stores them: nested, in order, dependencies by title. */
function draftTree(p, id) {
  const byId = new Map(p.items.filter((i) => !i.error).map((i) => [i.id, i]));
  const walk = (pid) => p.items.filter((i) => !i.error && i.draft && i.parent === pid).sort(byOrder).map((i) => ({
    key: i.id, title: clip(i.title, 200), description: clip(i.description, 4000), size: i.size || '',
    criteria: (i.criteria || []).map((c) => clip(c.text, 1000)),
    after: (i.blockedBy || []).map((b) => byId.get(b)).filter(Boolean).map((b) => clip(b.title, 200)),
    children: walk(i.id),
  }));
  return walk(id);
}

/** A version's items flat, by their title (lowercase): `{ item, parent (title), index (among siblings) }`. */
function flatVersion(items) {
  const out = new Map();
  const walk = (list, parent) => list.forEach((x, index) => { out.set(x.title.trim().toLowerCase(), { item: x, parent, index }); walk(x.children || [], x.title.trim().toLowerCase()); });
  walk(items || [], '');
  return out;
}

/**
 * What changed from version `prev` to `cur` (4c): per title a mark, `new`, `moved`, `changed` or
 * `+N` (only criteria added), the criteria taken out, and the items taken out.
 */
function planDiff(prev, cur) {
  if (!prev) { return { marks: {}, dropped: {}, removed: [] }; }
  const a = flatVersion(prev);
  const b = flatVersion(cur);
  const marks = {};
  const dropped = {};
  // Among siblings kept under the same parent, the ones outside the longest run still in the old
  // order moved: an item put above another is the one marked, not both.
  const stayed = new Set();
  for (const parent of new Set([...b.values()].map((y) => y.parent))) {
    const kids = [...b].filter(([k, y]) => y.parent === parent && a.has(k) && a.get(k).parent === parent).map(([k]) => k);
    const seq = kids.map((k) => a.get(k).index);
    const tails = [];
    const prevOf = [];
    seq.forEach((v, i) => {
      let lo = 0, hi = tails.length;
      while (lo < hi) { const mid = (lo + hi) >> 1; if (seq[tails[mid]] < v) { lo = mid + 1; } else { hi = mid; } }
      prevOf[i] = lo ? tails[lo - 1] : -1;
      tails[lo] = i;
    });
    for (let i = tails.length ? tails[tails.length - 1] : -1; i >= 0; i = prevOf[i]) { stayed.add(kids[i]); }
  }
  for (const [t, x] of b) {
    const old = a.get(t);
    if (!old) { marks[t] = 'new'; continue; }
    const moved = old.parent !== x.parent || !stayed.has(t);
    const ca = old.item.criteria || [];
    const cb = x.item.criteria || [];
    const gone = ca.filter((c) => !cb.includes(c));
    const added = cb.filter((c) => !ca.includes(c));
    if (gone.length) { dropped[t] = gone; }
    const other = old.item.description !== x.item.description || (old.item.size || '') !== (x.item.size || '') || (old.item.after || []).join('\n') !== (x.item.after || []).join('\n');
    if (moved) { marks[t] = 'moved'; } else if (gone.length || other) { marks[t] = 'changed'; } else if (added.length) { marks[t] = `+${added.length}`; }
  }
  const removed = [...a].filter(([t]) => !b.has(t)).map(([, x]) => ({ title: x.item.title, parent: x.parent }));
  return { marks, dropped, removed };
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
   *   decide: (chatId: string, item: string, kind: string) => void, toolName: (tool: string) => string,
   *   setGroup?: (accountId: string) => Promise<void>, log: Function }} deps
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
    /** item id -> what its review page needs from the hub and git (claims, the reviewer's findings, the diff). */
    this.reviews = new Map();
    /** item id -> { key, add, del, files }: its worktree (or branch) against its base, for Pano's detail. */
    this.changes = new Map();
    /** planned item id -> { versions, key }: its draft versions (plan.versions). */
    this.plans = new Map();
  }

  projects() { return this.deps.workitems.projects; }

  /** Whether what is shown reads git on its own (Pano's changes, a review's diff), so it is drawn again on a timer. */
  ticks() { return this.shell.area === 'projeler' && !!this.shell.panel && (typeof this.shell.shown !== 'function' || this.shell.shown()) && ['pano', 'inceleme'].includes(this.sel.view); }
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
      return { id: clip(a.id, 200), label: clip(a.label, 60), tool: a.tool, toolName: clip(toolName(a.tool), 40), color: /^#[0-9a-f]{6}$/i.test(a.color || '') ? a.color : `var(${TOOL_TOKENS[a.tool] || '--a-violet'})`, used: u.used || 0, h5: u.h5 ?? null, week: u.week ?? null, opens: u.opens || null, plan: clip(u.plan, 30), group: groups.clean(a.group), noCredit: !!u.noCredit, balance: clip(u.balance, 80) };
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
    let plan = null;
    if (p && this.sel.view === 'planla') {
      const node = p.items.find((i) => i.id === this.sel.node && !i.error);
      if (node) { plan = this.planOut(p, node, planner && sessions.find((x) => x.sessionId === planner.sessionId)); }
    }
    const staffing = p && (this.sel.view === 'kadro' || this.sel.view === 'sohbet') ? staffingOut(p, sessions, toolName) : null;
    const shown = this.sel.item || (p && this.sel.view === 'pano' ? boardPick(p, this.sel.node) : '') || this.sel.node;
    if (p && shown && (this.sel.view === 'pano' || this.sel.view === 'sohbet')) { this.fetchLog(p, this.sel.view === 'sohbet' ? p.rootId : shown); }
    const logId = this.sel.view === 'sohbet' && p ? p.rootId : shown;
    const shownIt = p && this.sel.view === 'pano' && shown ? p.items.find((i) => i.id === shown && !i.error) : null;
    if (shownIt) { this.fetchChange(p, shownIt); }
    const change = shownIt && this.changes.get(shownIt.id);
    let review = null;
    if (p && this.sel.view === 'inceleme') {
      const it = p.items.find((i) => i.id === this.sel.item && !i.error) || reviewQueue(this.projects()).map((q) => q.p.id === p.id && q.it).find(Boolean);
      if (it) {
        if (this.sel.item !== it.id) { this.sel.item = it.id; }
        this.fetchReview(p, it);
        review = this.reviewOut(p, it, sessions);
      }
    }
    return {
      projects: [...this.projects().values()].map(projectOut),
      sel: { ...this.sel },
      chats,
      accounts,
      planner,
      log: logId && this.logs.has(logId) ? { item: logId, lines: this.logs.get(logId) } : null,
      tools: this.sel.view === 'sohbet' ? mcpTools() : [],
      review,
      plan,
      staffing,
      change: change && change.files !== null ? { item: shownIt.id, add: change.add, del: change.del, files: change.files } : null,
      queue: this.sel.view === 'inceleme' ? this.queueOut() : [],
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
        this.logs.set(id, (r.data.log || []).slice(-30).map((e) => ({ at: Date.parse(e.at || '') || e.at || 0, by: clip(e.by, 80), kind: clip(e.kind, 40), text: clip(e.kind === 'status' && e.to ? `${e.from || ''}→${e.to}` : e.text || e.summary || e.comment || e.note || e.title || (e.to ? `${e.from || ''}→${e.to}` : ''), 200) })));
        this.logs.set(`${id}#key`, key);
        this.shell.refresh();
      }
    } catch (err) {
      this.deps.log('shell projeler log failed', { error: String(err && err.message || err) });
    } finally {
      this.loading.delete(key);
    }
  }

  /**
   * Asks the hub for the item's log (the worker's claims, the reviewer's findings) and git for the
   * branch's diff; again when the item changed, and every 20 seconds while it is shown.
   */
  async fetchReview(p, it) {
    const key = `${it.id}:${it.updated}:${it.branch}:${Math.floor(Date.now() / 20000)}`;
    const had = this.reviews.get(it.id);
    if (this.loading.has(key) || (had && had.key === key)) { return; }
    this.loading.add(key);
    try {
      const out = { key, claims: [], review: null, reviews: 0, files: null, diffError: '' };
      const r = await this.deps.workitems.call('item.get', { project: p.id, item: it.id });
      const log = r && r.ok && r.data ? r.data.log || [] : [];
      const claims = log.filter((e) => e.kind === 'claims').pop();
      out.claims = claims && Array.isArray(claims.criteria) ? claims.criteria.slice(0, 50).map((c) => ({ met: !!c.met, evidence: clip(c.evidence, 300) })) : [];
      const reviews = log.filter((e) => e.kind === 'review');
      const last = reviews[reviews.length - 1];
      out.reviews = reviews.length;
      out.review = last ? {
        by: clip(last.by, 80), at: Date.parse(last.at || '') || 0, verdict: ['accept', 'reopen'].includes(last.verdict) ? last.verdict : '', comment: clip(last.comment, 2000), applied: !!last.applied,
        findings: (last.findings || []).slice(0, 30).map((x) => ({ severity: ['high', 'medium', 'low'].includes(x.severity) ? x.severity : 'medium', file: clip(x.file, 300), line: Number.isInteger(x.line) ? x.line : null, text: clip(x.text, 600) })),
        criteria: Array.isArray(last.criteria) ? last.criteria.slice(0, 50).map((c) => ({ met: !!c.met, evidence: clip(c.evidence, 300) })) : [],
      } : null;
      const base = (it.runtime && it.runtime.base) || (p.config && p.config.baseBranch) || 'main';
      if (it.branch && p.folder && fs.existsSync(p.folder)) {
        const diff = await gitm.branchDiff(p.folder, base, it.branch);
        out.files = parseDiff(diff);
      } else {
        out.diffError = it.branch ? 'Projenin klasörü bu bilgisayarda yok.' : 'Bu öğenin henüz dalı yok.';
      }
      this.reviews.set(it.id, out);
      if (this.shell.area === 'projeler') { this.shell.refresh(); }
    } catch (err) {
      this.deps.log('shell projeler review failed', { error: String(err && err.message || err) });
    } finally {
      this.loading.delete(key);
    }
  }

  /** The review queue with each item's criteria met (as the review page counts them) and its changed files. */
  queueOut() {
    return reviewQueue(this.projects()).slice(0, 30).map(({ p: qp, it }, n) => {
      if (n < 12) { this.fetchReview(qp, it); }
      const got = this.reviews.get(it.id);
      const crit = it.criteria || [];
      return { project: qp.id, projectTitle: clip(qp.title, 80), item: it.id, total: crit.length, met: metCount(crit, got), files: got && got.files ? got.files.length : null };
    });
  }

  /**
   * Planla's versions: read them once per item; keep the draft as a new version when it differs
   * from the last one and the planner is not in the middle of a turn. Marks compare the draft with
   * the version before it.
   */
  planOut(p, node, plannerSession) {
    const cur = draftTree(p, node.id);
    const got = this.plans.get(node.id);
    if (!got) { this.fetchVersions(p, node); return { versions: 0, marks: {}, dropped: {}, removed: [] }; }
    const versions = got.versions;
    const last = versions[versions.length - 1];
    const same = last && JSON.stringify(last.items) === JSON.stringify(cur);
    const busy = plannerSession && plannerSession.state !== 'idle';
    if (!same && cur.length && !busy && !got.saving) { this.saveVersion(p, node, cur); }
    const prev = same ? versions[versions.length - 2] : last;
    return { versions: same ? versions.length : versions.length + (cur.length ? 1 : 0), canUndo: !!prev, ...planDiff(prev && prev.items, cur) };
  }

  async fetchVersions(p, node) {
    const key = `v:${node.id}`;
    if (this.loading.has(key)) { return; }
    this.loading.add(key);
    try {
      const r = await this.deps.workitems.call('plan.versions', { project: p.id, item: node.id });
      this.plans.set(node.id, { versions: r && r.ok ? r.data.versions : [] });
      if (this.shell.area === 'projeler') { this.shell.refresh(); }
    } finally { this.loading.delete(key); }
  }

  async saveVersion(p, node, items) {
    const got = this.plans.get(node.id);
    got.saving = true;
    try {
      const r = await this.deps.workitems.call('plan.saveVersion', { project: p.id, item: node.id, items });
      if (r && r.ok) { got.versions = r.data.versions; }
    } finally { got.saving = false; }
    if (this.shell.area === 'projeler') { this.shell.refresh(); }
  }

  /** Geri al: the draft goes back to the version before the last, and the last is forgotten. */
  async undoPlan(p, node) {
    const got = this.plans.get(node.id);
    if (!got || got.saving) { return; }
    const cur = draftTree(p, node.id);
    const versions = got.versions;
    const last = versions[versions.length - 1];
    const same = last && JSON.stringify(last.items) === JSON.stringify(cur);
    const prev = same ? versions[versions.length - 2] : last;
    if (!prev) { return; }
    got.saving = true;
    const wi = this.deps.workitems;
    try {
      const spec = (list) => list.map((x) => ({ title: x.title, description: x.description || undefined, criteria: x.criteria, size: x.size || undefined, after: x.after.length ? x.after : undefined, children: x.children.length ? spec(x.children) : undefined }));
      let r = await wi.call('plan.discard', { project: p.id, item: node.id });
      if (r.ok && prev.items.length) { r = await wi.call('items.create', { project: p.id, parent: node.id, draft: true, items: spec(prev.items) }); }
      if (!r.ok) { vscode.window.showWarningMessage(refusal(r.error)); return; }
      if (same) { const d = await wi.call('plan.dropVersion', { project: p.id, item: node.id }); if (d.ok) { got.versions = d.data.versions; } }
    } finally { got.saving = false; }
    if (this.shell.area === 'projeler') { this.shell.refresh(); }
  }

  /**
   * What an item changed: its worktree (with what is not committed yet) against where it left its
   * base, or else its branch against the base. Read again when the item changes, and every 15 s.
   */
  async fetchChange(p, it) {
    const rt = it.runtime || {};
    const tree = rt.worktree && fs.existsSync(rt.worktree) ? rt.worktree : '';
    if (!tree && !(it.branch && p.folder && fs.existsSync(p.folder))) { return; }
    const key = `c:${it.id}:${it.updated}:${Math.floor(Date.now() / 15000)}`;
    const had = this.changes.get(it.id);
    if (this.loading.has(key) || (had && had.key === key)) { return; }
    this.loading.add(key);
    try {
      const base = rt.base || (p.config && p.config.baseBranch) || 'main';
      let r;
      if (tree) {
        const mb = (await gitm.git(tree, ['merge-base', base, 'HEAD'])).stdout.trim();
        r = mb ? await gitm.git(tree, ['diff', '--numstat', mb]) : { code: 1 };
      } else {
        r = await gitm.git(p.folder, ['diff', '--numstat', `${base}...${it.branch}`]);
      }
      const out = { key, ...numstat(r.code ? '' : r.stdout), files: r.code ? null : 0 };
      if (!r.code) { out.files = r.stdout.split('\n').filter(Boolean).length; }
      this.changes.set(it.id, out);
      if (this.shell.area === 'projeler') { this.shell.refresh(); }
    } catch (err) {
      this.deps.log('shell projeler change failed', { error: String(err && err.message || err) });
    } finally {
      this.loading.delete(key);
    }
  }

  /** The review page of a work item (9-inceleme): criteria with claims, the reviewer, tests and the diff. */
  reviewOut(p, it, sessions) {
    const got = this.reviews.get(it.id) || null;
    const chats = (it.runtime && it.runtime.chats) || [];
    const lastOf = (role) => [...chats].reverse().find((c) => c.role === role) || null;
    const worker = lastOf('worker');
    const reviewer = lastOf('reviewer');
    const ws = worker && sessions.find((x) => x.sessionId === worker.sessionId);
    const tests = ws ? ws.items.filter((i) => i.kind === 'tool' && i.toolKind === 'execute' && TEST_CMD.test(String(i.input || i.title || ''))).slice(-8).map((i) => ({ cmd: clip(String(i.input || i.title || '').split('\n')[0], 160), status: i.status || '' })) : [];
    const started = chats.length ? Math.min(...chats.map((c) => c.started || Date.now())) : 0;
    const waiting = p.items.filter((x) => !x.error && (x.blockedBy || []).includes(it.id)).map((x) => ({ id: x.id, number: x.number || '', title: clip(x.title, 120) })).slice(0, 4);
    const files = got && got.files;
    return {
      item: it.id, base: clip((it.runtime && it.runtime.base) || (p.config && p.config.baseBranch) || 'main', 200),
      loading: !got, claims: got ? got.claims : [], review: got ? got.review : null, reviews: got ? got.reviews : 0, diffError: got ? got.diffError : '',
      files: files || [], add: files ? files.reduce((n, f) => n + f.add, 0) : 0, del: files ? files.reduce((n, f) => n + f.del, 0) : 0,
      worker: worker ? { sessionId: worker.sessionId, nickname: clip(worker.nickname, 60), account: clip(worker.account, 200) } : null,
      reviewer: reviewer ? { sessionId: reviewer.sessionId, nickname: clip(reviewer.nickname, 60), account: clip(reviewer.account, 200), mayAccept: !!reviewer.mayAccept } : null,
      messages: ws ? messagesOut(ws).slice(-12) : [], tests, since: started, waiting,
    };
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
    // A planner's chat is drawn in Planla itself: starting or opening it keeps the window here
    // rather than taking it to Ajanlar.
    const here = (fn) => run(() => (typeof this.shell.quietly === 'function' ? this.shell.quietly(fn) : fn()));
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
        // "+ Öğe ekle" in Planla adds a draft, which Planla shows (it draws only drafts).
        if (m.name === 'addChild' && m.draft === true) { node.draft = true; }
        // Yeniden aç from the review page brings its comment; without one the window asks for it.
        if (m.name === 'reopen' && typeof m.text === 'string' && m.text.trim()) { node.comment = m.text.slice(0, 8000); }
        if (m.name === 'breakDown' && this.sel.view === 'planla') { here(() => wi.act(m.name, node)); return; }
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
        if (!drafts && !(tg.it.runtime && (tg.it.runtime.chats || []).some((c) => c.role === 'planner'))) { here(() => wi.act('breakDown', { p: tg.p, it: tg.it })); }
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
          if (!r.ok) { vscode.window.showWarningMessage(refusal(r.error)); return; }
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
        if (s) { s.send(m.text.slice(0, 20000)); } else if (chat) { here(async () => { const opened = await wi.openRoleChat(tg.p, tg.it, 'planner'); if (opened) { opened.send(m.text.slice(0, 20000)); } }); }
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
          if (!r.ok) { vscode.window.showWarningMessage(refusal(r.error)); return; }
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
          if (!r.ok) { vscode.window.showWarningMessage(refusal(r.error)); }
        });
        return;
      }
      case 'openPr': {
        const tg = this.target(m);
        if (tg && tg.it && /^https:\/\//.test(tg.it.pr || '')) { vscode.env.openExternal(vscode.Uri.parse(tg.it.pr)); }
        return;
      }
      case 'undoPlan': {
        const tg = this.target(m);
        if (tg && tg.it) { run(() => this.undoPlan(tg.p, tg.it)); }
        return;
      }
      case 'crit': {
        // A criterion's box ticked or cleared in Planla's criteria editor.
        const tg = this.target(m);
        const list = tg && tg.it ? tg.it.criteria || [] : [];
        if (!Number.isInteger(m.index) || m.index < 0 || m.index >= list.length) { return; }
        const criteria = list.map((c, n) => ({ text: c.text, done: n === m.index ? !c.done : !!c.done }));
        run(async () => { const r = await wi.call('item.edit', { project: tg.p.id, item: tg.it.id, criteria }); if (!r.ok) { vscode.window.showWarningMessage(refusal(r.error)); } });
        return;
      }
      case 'mergeUp': {
        // Üstüne birleştir: a draft goes into the draft above it (its text, criteria and children).
        const tg = this.target(m);
        if (!tg || !tg.it || !tg.it.draft) { return; }
        const sibs = siblings(tg.p, tg.it);
        const above = sibs[sibs.findIndex((x) => x.id === tg.it.id) - 1];
        if (!above || !above.draft) { return; }
        run(async () => {
          const desc = [above.description, tg.it.description].filter((x) => x && x.trim()).join('\n\n');
          let r = await wi.call('item.edit', { project: tg.p.id, item: above.id, description: desc, criteria: [...(above.criteria || []), ...(tg.it.criteria || [])] });
          for (const k of tg.p.items.filter((i) => !i.error && i.parent === tg.it.id).sort(byOrder)) { if (r.ok) { r = await wi.call('item.move', { project: tg.p.id, item: k.id, parent: above.id }); } }
          if (r.ok) { r = await wi.call('item.delete', { project: tg.p.id, item: tg.it.id }); }
          if (!r.ok) { vscode.window.showWarningMessage(refusal(r.error)); }
        });
        return;
      }
      case 'copy': {
        // Markdown olarak kopyala: the staff table as the page wrote it.
        if (typeof m.text === 'string' && m.text.length <= 20000) { vscode.env.clipboard.writeText(m.text); vscode.window.setStatusBarMessage('Kadro panoya kopyalandı', 2500); }
        return;
      }
      case 'group': {
        // Gruplar ve limitler: the account's group is set where Hesaplar sets it (the extension's picker).
        if (typeof m.account === 'string' && this.deps.setGroup && this.deps.accounts().some((a) => a.id === m.account)) { Promise.resolve(this.deps.setGroup(m.account)).then(() => { if (this.shell.area === 'projeler') { this.shell.refresh(); } }, () => {}); }
        return;
      }
      case 'tell': {
        // Testleri çalıştır / PR aç: a fixed message to the item's own agent (its chat opened if closed).
        const tg = this.target(m);
        if (!tg || !tg.it || !Object.prototype.hasOwnProperty.call(TELL, m.what)) { return; }
        const chat = [...((tg.it.runtime && tg.it.runtime.chats) || [])].reverse().find((c) => c.role === 'worker');
        if (!chat) { return; }
        const s = this.deps.sessions().find((x) => x.sessionId === chat.sessionId);
        if (s) { s.send(TELL[m.what]); } else { run(async () => { const opened = await wi.openRoleChat(tg.p, tg.it, 'worker'); if (opened) { opened.send(TELL[m.what]); } }); }
        return;
      }
      case 'newProject': run(() => wi.newProject()); return;
      case 'removeProject': {
        // Projeyi kaldır, after the page asked: off the list only; the item files too only when the
        // user ticked "dosyaları da sil" (exactly true). The code in the folder is never touched.
        const p = isId(m.project) ? this.project(m.project) : null;
        if (!p || typeof wi.removeProject !== 'function') { return; }
        const files = m.files === true;
        run(async () => {
          const r = await wi.removeProject(p.id, files);
          if (!r.ok) { vscode.window.showWarningMessage(refusal(r.error)); this.shell.refresh(); return; }
          if (this.sel.project === p.id) { this.sel = { ...this.sel, project: '', node: '', item: '' }; }
          this.shell.refresh();
          vscode.window.showInformationMessage(files
            ? `${clip(p.title, 80)} kaldırıldı ve iş dosyaları silindi. Klasördeki kod yerinde.`
            : `${clip(p.title, 80)} listeden kaldırıldı. Dosyaları yerinde; aynı klasörde yeni proje açarsan geri gelir.`);
        });
        return;
      }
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
      if (!r.ok) { vscode.window.showWarningMessage(refusal(r.error)); return; }
    }
  }
}

/** How often Pano and the review are drawn again while shown (their git reads keep their own pace). */
const REDRAW_MS = 10000;
const byOrder = (a, b) => (a.order < b.order ? -1 : a.order > b.order ? 1 : a.id < b.id ? -1 : 1);
/** Lines added and removed in `git diff --numstat` output (binary files count as files only). */
function numstat(text) {
  let add = 0, del = 0;
  for (const line of String(text || '').split('\n')) {
    const m = /^(\d+|-)\t(\d+|-)\t/.exec(line);
    if (m) { add += m[1] === '-' ? 0 : Number(m[1]); del += m[2] === '-' ? 0 : Number(m[2]); }
  }
  return { add, del };
}

/** What Pano's buttons ask the item's agent to do, in the user's words. */
const TELL = {
  tests: 'Testleri çalıştır ve sonucu kısaca yaz: kaç test geçti, hangileri kaldı.',
  pr: 'Bu dalı gönder ve bir PR aç. Açınca adresini öğeye ekle (attach_result, pr alanı).',
};

/** How many criteria count as met: the reviewer's word first, then the box, then the worker's claim. */
function metCount(crit, got) {
  const rv = got && got.review ? got.review.criteria : [];
  const claims = got ? got.claims : [];
  return crit.filter((c, n) => (rv[n] ? rv[n].met : c.done || !!(claims[n] && claims[n].met))).length;
}

/** Items waiting for a look (done or in review), in every project, the longest waiting first. */
function reviewQueue(projects) {
  const out = [];
  for (const p of projects.values()) { for (const it of p.items || []) { if (!it.error && ['done', 'toReview'].includes(it.status)) { out.push({ p, it }); } } }
  return out.sort((a, b) => String(a.it.updated || '').localeCompare(String(b.it.updated || '')));
}
const siblings = (p, it) => p.items.filter((i) => !i.error && i.id !== p.rootId && (i.parent || p.rootId) === (it.parent || p.rootId)).sort(byOrder);

/** Registers the area with the shell (extension.js refreshes the shell when a project changes). */
function register(shell, deps) {
  const area = new ProjelerArea(shell, deps);
  if (!shell.registerArea('projeler', { data: () => area.data(), onMessage: (m) => area.onMessage(m) })) { return null; }
  // Pano's change counts and the review's diff are read again every 15 and 20 s, but only when the
  // area is drawn: while one of them is shown, it is drawn again on a timer, so a branch that moved
  // shows without a click.
  area.timer = setInterval(() => { if (area.ticks()) { shell.refresh(); } }, REDRAW_MS);
  if (area.timer.unref) { area.timer.unref(); }
  return area;
}

module.exports = { register, ProjelerArea, itemOut, projectOut, chatOut, messagesOut, parseDiff, reviewQueue, numstat, choicesOf, draftTree, planDiff, refusal, TELL, ACTS, VIEWS };
