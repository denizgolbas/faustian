// What Pano's states (docs/plans/redesign/13-durumlar.html) do with one click: hand an expired
// account's chats to a free account of the same group, start a chat whose agent died again where it
// left off or with another account, start a task when the first full account opens, do it this once
// with another group's account (only when the user confirms), try a computer that is not seen again.
// The page names accounts, chats and computers by the ids it was given; each is checked here.
const groups = require('../accountgroups');

/** How long after an account's window opens the queued task starts (its usage is read again first). */
const AFTER_OPEN_MS = 60 * 1000;
/** A full account's window that says nothing about when it opens is looked at again this often. */
const RECHECK_MS = 10 * 60 * 1000;
const MAX_LATER = 20;

class Fixes {
  /**
   * @param {{
   *   accounts: () => Array<{id: string, tool: string, label: string, group?: string}>,
   *   status: (id: string) => {auth?: string, windows?: Array<{percent?: number, resetsAt?: number|null, group?: string}>},
   *   sessions: () => Array<{id: string, state: string, sessionId?: string, cwd: string, account: {id: string}}>,
   *   name: (account: object) => string,
   *   handOver: (session: object, accountId: string) => boolean,
   *   resume: (session: object) => void,
   *   resumeWithOther: (session: object) => void,
   *   start: (account: object, cwd: string, prompt: string) => boolean,
   *   folder: () => string,
   *   ask: (prompt: string) => Promise<string|undefined>,
   *   confirm: (text: string, yes: string) => Promise<boolean>,
   *   retryMachine: (id: string) => void,
   *   machines: () => Array<{id: string}>,
   *   refresh: () => void,
   *   log: (what: string, data?: object) => void,
   *   now?: () => number,
   *   timers?: { set: (fn: () => void, ms: number) => any, clear: (t: any) => void },
   * }} deps
   */
  constructor(deps) {
    this.deps = deps;
    this.now = deps.now || Date.now;
    this.timers = deps.timers || { set: (fn, ms) => setTimeout(fn, ms), clear: (t) => clearTimeout(t) };
    /** Tasks to start when their account opens: { id, account, cwd, text, at, timer }. */
    this.queue = [];
    this.seq = 0;
  }

  account(id) { return typeof id === 'string' ? this.deps.accounts().find((a) => a.id === id) || null : null; }

  /** When a full account opens again (its full window's reset), or null when it is not full. */
  opensAt(account) {
    const st = this.deps.status(account.id) || {};
    const full = (st.windows || []).filter((w) => !w.group && (Number(w.percent) || 0) >= 100);
    if (!full.length) { return null; }
    const at = Math.max(...full.map((w) => Number(w.resetsAt) || 0));
    return at > 0 ? at : this.now() + RECHECK_MS;
  }

  /** Signed in and not full: an agent can start on it now. */
  free(account) { return (this.deps.status(account.id) || {}).auth === 'ok' && this.opensAt(account) === null; }

  /** The queued tasks, for Pano. */
  later() {
    return this.queue.map((q) => { const a = this.account(q.account); return { id: q.id, account: q.account, label: a ? this.deps.name(a) : '', group: a ? groups.clean(a.group) : '', text: q.text.slice(0, 120), at: q.at }; });
  }

  schedule(q) {
    this.timers.clear(q.timer);
    q.timer = this.timers.set(() => this.fire(q.id), Math.max(1000, q.at - this.now() + AFTER_OPEN_MS));
  }

  /** A queued task's time came: it starts if its account is free, else waits for the account's next opening. */
  fire(id) {
    const q = this.queue.find((x) => x.id === id);
    if (!q) { return; }
    const a = this.account(q.account);
    if (!a) { this.drop(id); return; }
    const opens = this.opensAt(a);
    if (opens !== null || (this.deps.status(a.id) || {}).auth !== 'ok') {
      q.at = opens !== null && opens > this.now() ? opens : this.now() + RECHECK_MS;
      this.schedule(q);
      this.deps.refresh();
      return;
    }
    this.drop(id);
    this.deps.log('shell queued task started', { account: a.id });
    this.deps.start(a, q.cwd, q.text);
  }

  drop(id) {
    const q = this.queue.find((x) => x.id === id);
    if (q) { this.timers.clear(q.timer); }
    this.queue = this.queue.filter((x) => x.id !== id);
    this.deps.refresh();
  }

  dispose() { for (const q of this.queue) { this.timers.clear(q.timer); } this.queue = []; }

  async onMessage(m) {
    if (!m || typeof m !== 'object') { return false; }
    const d = this.deps;
    switch (m.op) {
      // An expired account's chats, each to a new chat of a free account of the same group, from its transcript.
      case 'handOver': {
        const from = this.account(m.from);
        const to = this.account(m.to);
        if (!from || !to || from.id === to.id || !groups.same(from, to) || !this.free(to)) { return false; }
        const chats = d.sessions().filter((s) => s.account.id === from.id && s.state !== 'ended');
        if (!chats.length) { return false; }
        if (!(await d.confirm(`${chats.length} sohbet ${d.name(to)} hesabına devredilsin mi? Her biri yeni bir sohbette, eskisinin dökümüyle sürer; eskiler kapanmaz.`, 'Devret'))) { return false; }
        let n = 0;
        for (const s of chats) { if (d.handOver(s, to.id)) { n++; } }
        d.log('shell handed over', { from: from.id, to: to.id, chats: n });
        return n > 0;
      }
      case 'resume':
      case 'resumeOther': {
        const s = typeof m.chat === 'string' ? d.sessions().find((x) => x.id === m.chat) : null;
        if (!s || s.state !== 'failed' || !s.sessionId) { return false; }
        if (m.op === 'resume') { d.resume(s); } else { d.resumeWithOther(s); }
        return true;
      }
      // A task for when the account opens: what to do is asked; it starts in the folder in front.
      case 'whenOpen': {
        const a = this.account(m.account);
        if (!a || this.opensAt(a) === null || this.queue.length >= MAX_LATER) { return false; }
        const text = await d.ask(`Ne yapsın? ${d.name(a)} açılınca başlar.`);
        if (!text || !text.trim()) { return false; }
        const q = { id: `q${++this.seq}`, account: a.id, cwd: d.folder(), text: text.trim().slice(0, 8000), at: this.opensAt(a), timer: null };
        this.queue.push(q);
        this.schedule(q);
        d.log('shell task queued', { account: a.id });
        d.refresh();
        return true;
      }
      case 'cancelLater': {
        if (typeof m.id !== 'string' || !this.queue.some((q) => q.id === m.id)) { return false; }
        this.drop(m.id);
        return true;
      }
      // This once with a free account of another group: never on its own, the user confirms each time.
      case 'otherGroup': {
        const a = this.account(m.account);
        const full = this.account(m.from);
        if (!a || !full || groups.same(a, full) || !this.free(a)) { return false; }
        const said = (x) => groups.clean(x.group) || 'grupsuz';
        if (!(await d.confirm(`Bu iş bu seferlik ${said(a)} grubunun hesabıyla (${d.name(a)}) yapılsın mı? ${said(full)} grubunun işi kendiliğinden başka gruba geçmez; bunu yalnız sen onaylarsın.`, 'Onayla'))) { return false; }
        const text = await d.ask(`Ne yapsın? ${d.name(a)} ile şimdi başlar.`);
        if (!text || !text.trim()) { return false; }
        d.log('shell other group once', { account: a.id });
        return d.start(a, d.folder(), text.trim().slice(0, 8000));
      }
      case 'retryMachine': {
        if (typeof m.machine !== 'string' || !d.machines().some((x) => x.id === m.machine)) { return false; }
        d.retryMachine(m.machine);
        return true;
      }
      default: return false;
    }
  }
}

module.exports = { Fixes, AFTER_OPEN_MS, RECHECK_MS };
