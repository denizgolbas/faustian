// The first start in the shell (docs/plans/redesign/11-ilk-acilis.html): what Faustian found on this
// computer, the accounts it will use, and the first task. A page of the shell (Shell.registerPage),
// shown once at the first start and again from ⌘K. It installs nothing and signs in nowhere by itself:
// every step is a button the user presses.
const fs = require('fs');
const os = require('os');
const path = require('path');

const HOME = os.homedir();
/** Where people keep their repositories, looked at one level down. */
const PROJECT_ROOTS = ['Projects', 'Developer', 'code', 'src', 'repos', 'git', 'workspace'];
/** The tools shown even when not installed, with where to get them. */
const GET = {
  claude: 'https://docs.anthropic.com/en/docs/claude-code/overview',
  codex: 'https://github.com/openai/codex',
  gemini: 'https://github.com/google-gemini/gemini-cli',
};
const SEEN_KEY = 'faustian.shell.welcomed';
const groupsOf = require('../accountgroups');
const rulesOf = require('./groups');

/** Git repositories right under the usual folders: { root: '~/Projects', repos: [{ name, dir, mtime }] }. */
function findRepos(home = HOME) {
  let best = { root: null, repos: [] };
  for (const name of PROJECT_ROOTS) {
    const root = path.join(home, name);
    let entries = [];
    try { entries = fs.readdirSync(root, { withFileTypes: true }); } catch { continue; }
    const repos = entries.filter((e) => e.isDirectory() && !e.name.startsWith('.')).map((e) => path.join(root, e.name))
      .filter((d) => { try { return fs.statSync(path.join(d, '.git')) != null; } catch { return false; } })
      .map((dir) => { let mtime = 0; try { mtime = fs.statSync(dir).mtimeMs; } catch { /* gone */ } return { name: path.basename(dir), dir, mtime }; })
      .sort((a, b) => b.mtime - a.mtime);
    if (repos.length > best.repos.length) { best = { root: `~/${name}`, repos }; }
  }
  return best;
}

class WelcomePage {
  /**
   * @param {{ state: { get: (k: string) => any, update: (k: string, v: any) => Thenable<void> }, tools: object, which: (bin: string) => string|null, binaryOf: (tool: string) => string, accounts: () => Array<{id: string, tool: string, label: string, color?: string}>, status: (id: string) => {auth?: string, plan?: string, email?: string}, machines: () => Array<{name: string, online: boolean}>, folders: () => string[], start: (accountId: string, cwd: string, prompt: string) => boolean, signIn: (accountId: string) => void, addAccount: () => void, pair: () => void, openExternal: (url: string) => void, close: () => void, refresh: () => void, log: (what: string, data?: object) => void, home?: string }} deps
   */
  constructor(deps) {
    this.deps = deps;
    this.step = 1;
    this.repos = null;
    /** The Gruplar step's plan: account id → group ('' for none), written when the step is left with Devam. */
    this.plan = null;
    /** Groups added on the step that no account is in yet. */
    this.extra = [];
  }

  /**
   * The Gruplar step (step 2): each account's group as planned (its own group, else the proposal
   * from its e-mail's domain), the groups, why they were proposed, and the switches.
   * The e-mails are read here only; the page gets none of them.
   */
  groupsData() {
    const accounts = this.deps.accounts();
    const proposal = rulesOf.propose(accounts, (id) => this.deps.status(id) || {});
    if (!this.plan) {
      this.plan = {};
      for (const a of accounts) { this.plan[a.id] = groupsOf.clean(a.group) || proposal.groups[a.id] || ''; }
    }
    for (const a of accounts) { if (!(a.id in this.plan)) { this.plan[a.id] = groupsOf.clean(a.group) || proposal.groups[a.id] || ''; } }
    const planned = accounts.map((a) => ({ group: this.plan[a.id] }));
    const names = groupsOf.names([...planned, ...this.extra.map((g) => ({ group: g }))]);
    // İş first, Kişisel second, the others after them.
    const rank = (g) => (groupsOf.same(g, rulesOf.WORK) ? 0 : groupsOf.same(g, rulesOf.PERSONAL) ? 1 : 2);
    names.sort((x, y) => rank(x) - rank(y) || x.localeCompare(y, 'tr'));
    const rules = rulesOf.read(this.deps.state);
    const grouped = accounts.filter((a) => groupsOf.clean(a.group)).length;
    const why = grouped === accounts.length && accounts.length
      ? 'hesapların zaten gruplarında. Sürükleyerek değiştir ya da yeni grup ekle.'
      : proposal.why ? `${grouped ? `${grouped} hesap zaten grubunda; ` : ''}${proposal.why}. Sürükleyerek değiştir ya da yeni grup ekle.` : 'e-postası okunan bir hesap yok, bir öneri yapamadım. Hesapları sürükleyerek gruplara koy.';
    return {
      names: names.slice(0, 8),
      planOf: Object.fromEntries(accounts.slice(0, 12).map((a) => [a.id, this.plan[a.id]])),
      why,
      switchOnFull: rules.switchOnFull,
      oneGroup: rules.oneGroup,
    };
  }

  /** Leaving the Gruplar step with Devam: the plan is written to the accounts (unless one group was chosen). */
  applyPlan() {
    if (!this.plan || !this.deps.putInGroup) { return; }
    if (rulesOf.read(this.deps.state).oneGroup) { return; }
    for (const a of this.deps.accounts()) {
      const g = this.plan[a.id];
      if (g !== undefined && g !== groupsOf.clean(a.group)) { this.deps.putInGroup(a.id, g); }
    }
  }

  /** Whether the first start was gone through (or skipped) already. */
  seen() { return !!this.deps.state.get(SEEN_KEY); }

  found() {
    const { tools, which, binaryOf } = this.deps;
    const accounts = this.deps.accounts();
    const rows = [];
    for (const [id, tool] of Object.entries(tools)) {
      const installed = !!which(binaryOf(id));
      const mine = accounts.filter((a) => a.tool === id);
      if (!installed && !mine.length && !GET[id]) { continue; }
      const signed = mine.filter((a) => (this.deps.status(a.id) || {}).auth === 'ok');
      const plans = [...new Set(signed.map((a) => (this.deps.status(a.id) || {}).plan).filter(Boolean))];
      let sub;
      let action = null;
      let ok = false;
      if (!installed && !mine.length) { sub = 'kurulu değil'; action = { op: 'get', tool: id, text: 'Kur' }; }
      else if (!mine.length) { sub = 'kurulu, hesap yok'; action = { op: 'add', text: 'Hesap ekle' }; }
      else if (!signed.length) {
        sub = mine.length > 1 ? `${mine.length} hesap, oturum yok` : 'kurulu, oturum yok';
        action = { op: 'signIn', account: mine[0].id, text: 'Giriş yap' };
      } else {
        ok = signed.length === mine.length;
        sub = mine.length === 1 ? `1 hesap${plans.length ? ` · ${plans[0]}` : ''}` : `${mine.length} hesap, ${signed.length === mine.length ? (mine.length === 2 ? 'ikisinde de' : 'hepsinde') : `${signed.length} tanesinde`} oturum açık`;
        if (!ok) { action = { op: 'signIn', account: mine.find((a) => !signed.includes(a)).id, text: 'Giriş yap' }; }
      }
      rows.push({ kind: 'tool', tool: id, name: tool.name, sub, ok, action, installed });
    }
    // Installed tools and those with accounts first.
    rows.sort((a, b) => (b.installed - a.installed));
    const tailscale = this.deps.which('tailscale');
    const others = this.deps.machines();
    if (tailscale || others.length) {
      const online = others.filter((m) => m.online);
      rows.push({ kind: 'tailscale', name: 'Tailscale', sub: [tailscale ? 'kurulu' : 'kurulu değil', online.length ? `${online.length} Faustian daha görünüyor: ${online.slice(0, 2).map((m) => m.name).join(', ')}` : ''].filter(Boolean).join(' · '), ok: !!tailscale, action: null });
    }
    if (!this.repos) { this.repos = findRepos(this.deps.home || HOME); }
    if (this.repos.root) { rows.push({ kind: 'projects', name: 'Projeler', sub: `${this.repos.root} altında ${this.repos.repos.length} git deposu`, ok: true, action: null }); }
    return rows;
  }

  data() {
    const accounts = this.deps.accounts().map((a) => {
      const st = this.deps.status(a.id) || {};
      return { id: a.id, tool: a.tool, label: a.label, toolName: (this.deps.tools[a.tool] || {}).name || a.tool, color: /^#[0-9a-f]{6}$/i.test(a.color || '') ? a.color : null, plan: String(st.plan || '').slice(0, 30), signedIn: st.auth === 'ok' };
    }).slice(0, 12);
    if (!this.repos) { this.repos = findRepos(this.deps.home || HOME); }
    const open = this.deps.folders();
    const folders = [...open.map((dir) => ({ name: path.basename(dir), dir })), ...this.repos.repos.filter((r) => !open.includes(r.dir)).slice(0, 6)].slice(0, 8)
      .map((f, i) => ({ id: `f${i}`, name: f.name }));
    return { step: this.step, found: this.found(), accounts, folders, others: this.deps.machines().length, groups: this.groupsData() };
  }

  folderDir(id) {
    const open = this.deps.folders();
    const all = [...open, ...this.repos.repos.map((r) => r.dir).filter((d) => !open.includes(d))].slice(0, 8);
    const i = /^f(\d)$/.exec(String(id));
    return i ? all[Number(i[1])] || null : null;
  }

  async finish() {
    await this.deps.state.update(SEEN_KEY, true);
    this.deps.close();
  }

  async onMessage(m) {
    if (!m || typeof m !== 'object') { return; }
    const known = (id) => this.deps.accounts().some((a) => a.id === id);
    if (m.op === 'step' && [1, 2, 3].includes(m.step)) {
      // Devam from Gruplar puts the accounts in their groups.
      if (this.step === 2 && m.step === 3 && m.apply === true) { this.applyPlan(); }
      this.step = m.step;
      this.deps.refresh();
      return;
    }
    if (m.op === 'group' && typeof m.account === 'string' && known(m.account) && typeof m.group === 'string') {
      const g = this.groupsData();
      if (m.group === '' || g.names.includes(m.group)) { this.plan[m.account] = m.group; this.deps.refresh(); }
      return;
    }
    if (m.op === 'newGroup' && typeof m.account === 'string' && known(m.account) && this.deps.ask) {
      const name = groupsOf.clean(await this.deps.ask('Yeni grubun adı', 'Örneğin İş, Kişisel, bir müşterinin adı'));
      if (name) { this.extra.push(name); this.groupsData(); this.plan[m.account] = groupsOf.names([...this.extra.map((x) => ({ group: x })), ...Object.values(this.plan).map((x) => ({ group: x }))]).find((x) => groupsOf.same(x, name)) || name; this.deps.refresh(); }
      return;
    }
    if ((m.op === 'switchOnFull' || m.op === 'oneGroup') && typeof m.on === 'boolean') {
      const r = rulesOf.read(this.deps.state);
      await rulesOf.write(this.deps.state, { ...r, [m.op]: m.on });
      this.deps.refresh();
      return;
    }
    if (m.op === 'skip') { await this.finish(); return; }
    if (m.op === 'signIn' && typeof m.account === 'string' && known(m.account)) { this.deps.signIn(m.account); return; }
    if (m.op === 'add') { this.deps.addAccount(); return; }
    if (m.op === 'get' && GET[m.tool]) { this.deps.openExternal(GET[m.tool]); return; }
    if (m.op === 'rescan') { this.repos = null; this.deps.refresh(); return; }
    if (m.op === 'start' && typeof m.account === 'string' && known(m.account) && typeof m.text === 'string' && m.text.trim() && m.text.length <= 8000) {
      const cwd = this.folderDir(m.folder) || HOME;
      if (!this.deps.start(m.account, cwd, m.text.trim())) { return; }
      if (m.pair === true) { this.deps.pair(); }
      await this.finish();
    }
  }
}

module.exports = { WelcomePage, findRepos, SEEN_KEY };
