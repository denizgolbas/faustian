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
const VSCODE_KEY = 'faustian.shell.vscodeImported';
const { findVsCode, importInto } = require('./vscode-import');
/** The morning job of the first start's switch: open pull requests summed up on weekdays at 09:00. */
const PR_JOB = {
  cron: '0 9 * * 1-5',
  prompt: "Bu depodaki açık pull request'leri özetle: her biri için başlığı, kimin açtığını, ne durumda olduğunu (inceleme, çakışma, testler) ve benden ne beklendiğini yaz. `gh pr list` ve `gh pr view` ile bak; hiçbir şeyi değiştirme. Kısa tut.",
  allow: ['read', 'execute:gh pr list*', 'execute:gh pr view*', 'execute:gh pr status*', 'execute:gh pr checks*', 'execute:git log*', 'execute:git status*'],
};
const groupsOf = require('../accountgroups');
const rulesOf = require('./groups');

/** How deep under a root repositories are looked for, and for how long at most, in all. */
const REPO_DEPTH = 2;
const REPO_MS = 400;
const REPO_MAX = 500;
const SKIP_DIRS = new Set(['node_modules', 'vendor', 'Library', 'dist', 'build', 'target', '.git']);

/**
 * Git repositories under the usual folders (~/Projects, ~/Developer…), up to two levels down, a
 * repository's own sub-folders not searched; the root with the most wins. Shallow and fast: it stops
 * after REPO_MS or REPO_MAX folders, and then says the count is at least what it found (`partial`).
 * @returns {{ root: string|null, repos: Array<{name: string, dir: string, mtime: number}>, partial: boolean }}
 */
function findRepos(home = HOME, now = () => Date.now()) {
  let best = { root: null, repos: [], partial: false };
  const until = now() + REPO_MS;
  let seen = 0;
  let partial = false;
  const isRepo = (d) => { try { return fs.statSync(path.join(d, '.git')) != null; } catch { return false; } };
  for (const name of PROJECT_ROOTS) {
    const root = path.join(home, name);
    const repos = [];
    const walk = (dir, level) => {
      let entries = [];
      try { entries = fs.readdirSync(dir, { withFileTypes: true }); } catch { return; }
      for (const e of entries) {
        if (!e.isDirectory() || e.name.startsWith('.') || SKIP_DIRS.has(e.name)) { continue; }
        if (++seen > REPO_MAX || now() > until) { partial = true; return; }
        const d = path.join(dir, e.name);
        if (isRepo(d)) { let mtime = 0; try { mtime = fs.statSync(d).mtimeMs; } catch { /* gone */ } repos.push({ name: e.name, dir: d, mtime }); }
        else if (level < REPO_DEPTH) { walk(d, level + 1); }
      }
    };
    walk(root, 1);
    repos.sort((a, b) => b.mtime - a.mtime);
    if (repos.length > best.repos.length) { best = { root: `~/${name}`, repos }; }
    if (partial) { break; }
  }
  best.partial = partial;
  return best;
}

class WelcomePage {
  /**
   * @param {{ state: { get: (k: string) => any, update: (k: string, v: any) => Thenable<void> }, tools: object, which: (bin: string) => string|null, binaryOf: (tool: string) => string, accounts: () => Array<{id: string, tool: string, label: string, color?: string}>, status: (id: string) => {auth?: string, plan?: string, email?: string}, machines: () => Array<{name: string, online: boolean}>, folders: () => string[], start: (accountId: string, cwd: string, prompt: string) => boolean, signIn: (accountId: string) => void, addAccount: () => void, pair: () => void, openExternal: (url: string) => void, close: () => void, refresh: () => void, log: (what: string, data?: object) => void, home?: string, userDir?: string, confirm: (text: string, yes: string) => Promise<boolean>, notify: (text: string) => void, createJob?: (job: object) => Promise<{ok: boolean, error?: string}> }} deps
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
    // Tailscale: whether it is here and the other Faustians seen; nothing is set up from here yet.
    const tailscale = this.deps.which('tailscale');
    const others = this.deps.machines();
    const online = others.filter((m) => m.online);
    rows.push({ kind: 'tailscale', name: 'Tailscale', sub: [tailscale ? 'kurulu' : 'kurulu değil', online.length ? `${online.length} Faustian daha görünüyor: ${online.slice(0, 2).map((m) => m.name).join(', ')}` : 'bilgisayarlarını bağlamak için'].join(' · '), ok: !!tailscale && online.length > 0, action: null });
    if (!this.repos) { this.repos = findRepos(this.deps.home || HOME); }
    if (this.repos.root) { rows.push({ kind: 'projects', name: 'Projeler', sub: `${this.repos.root} altında ${this.repos.partial ? 'en az ' : ''}${this.repos.repos.length} git deposu`, ok: true, action: null }); }
    // VS Code: its shortcuts and settings can be taken over (İçe al asks first).
    if (this.vscode === undefined) { this.vscode = findVsCode(this.deps.home || HOME); }
    const vs = this.vscode;
    if (vs && (vs.keys || vs.settings || vs.extensions)) {
      const what = [vs.keys ? `${vs.keys} kısayol` : '', vs.settings ? `${vs.settings} ayar` : ''].filter(Boolean).join(', ');
      const done = !!this.deps.state.get(VSCODE_KEY);
      rows.push({ kind: 'vscode', name: 'VS Code', sub: done ? 'kısayolların ve ayarların alındı' : [what, vs.extensions ? `${vs.extensions} eklenti (alınmaz)` : ''].filter(Boolean).join(' · '), ok: done, action: done || !what ? null : { op: 'importVsCode', text: 'İçe al' } });
    }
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
    return { step: this.step, found: this.found(), accounts, folders, others: this.deps.machines().length, groups: this.groupsData(), jobs: !!this.deps.createJob };
  }

  folderDir(id) {
    const open = this.deps.folders();
    const all = [...open, ...this.repos.repos.map((r) => r.dir).filter((d) => !open.includes(d))].slice(0, 8);
    const i = /^f(\d)$/.exec(String(id));
    return i ? all[Number(i[1])] || null : null;
  }

  /** VS Code's shortcuts and settings into Faustian's user folder, after the user agrees. */
  async importVsCode() {
    const vs = this.vscode === undefined ? findVsCode(this.deps.home || HOME) : this.vscode;
    if (!vs || !this.deps.userDir) { return; }
    const r = await importInto(vs.dir, this.deps.userDir, (keys, settings) => this.deps.confirm(
      `VS Code'dan ${[keys ? `${keys} kısayol` : '', settings ? `${settings} ayar` : ''].filter(Boolean).join(' ve ')} Faustian'a alınsın mı? Yalnız Faustian'da olmayanlar eklenir; Faustian'ın kendi ayarları ve görünüşü değişmez, eski dosyalar .yedek olarak kalır. Eklentiler alınmaz.`, 'İçe al'));
    if (r.ok) {
      await this.deps.state.update(VSCODE_KEY, true);
      this.deps.log('vscode imported', { keys: r.addedKeys, settings: r.addedSettings });
      this.deps.notify(r.addedKeys || r.addedSettings ? `VS Code'dan ${r.addedKeys} kısayol ve ${r.addedSettings} ayar alındı.` : "VS Code'daki her şey Faustian'da zaten var.");
    } else if (r.why === 'unreadable') {
      this.deps.notify("VS Code'un ya da Faustian'ın ayar dosyası okunamadı; hiçbir şey değişmedi.");
    }
    this.deps.refresh();
  }

  /** The switch "Her sabah PR özeti işi kur": a job of the jobs system, on weekdays at 09:00, read only. */
  async makePrJob(accountId, cwd) {
    if (!this.deps.createJob || cwd === HOME) { return false; }
    const job = { name: `PR özeti · ${path.basename(cwd)}`.slice(0, 80), account: accountId, folder: cwd, prompt: PR_JOB.prompt, schedule: { cron: PR_JOB.cron }, permissions: { allow: PR_JOB.allow, otherwise: 'reject' }, limits: { runsPerDay: 1 } };
    const r = await this.deps.createJob(job);
    this.deps.log('first start pr job', { ok: !!(r && r.ok) });
    if (!r || !r.ok) { this.deps.notify(`PR özeti işi kurulamadı: ${(r && r.error) || 'bilinmeyen hata'}`); return false; }
    return true;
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
    if (m.op === 'rescan') { this.repos = null; this.vscode = undefined; this.deps.refresh(); return; }
    if (m.op === 'importVsCode') { await this.importVsCode(); return; }
    if (m.op === 'start' && typeof m.account === 'string' && known(m.account) && typeof m.text === 'string' && m.text.trim() && m.text.length <= 8000) {
      const cwd = this.folderDir(m.folder) || HOME;
      if (!this.deps.start(m.account, cwd, m.text.trim())) { return; }
      if (m.pair === true) { this.deps.pair(); }
      if (m.prJob === true) { await this.makePrJob(m.account, cwd); }
      await this.finish();
    }
  }
}

module.exports = { WelcomePage, findRepos, SEEN_KEY, VSCODE_KEY, PR_JOB };
