// The bell: the notification centre of docs/plans/redesign/15-bildirimler.html. Faustian keeps no
// list of notifications, so this one is drawn from what is true now: agents waiting for a
// permission, jobs waiting for the user, work items waiting for review, failed chats, full
// accounts, and the turns finished today (the token log). "Okundu", "sessize al" and the rows' menus
// (a chat, a project for an hour, no finished turns, only errors) are kept here; a full account's
// row offers the next account of its group (shell/groups.js) and going on by itself when it opens.
const os = require('os');
const c = require('./common');
const { itemTitle } = require('../notices');
const groups = require('../groups');
const types = require('./notifytypes');
const outcome = require('../../chatoutcome');
const { fixSuffix } = require('../../voice/phrases');
const update = require('../../updateprogress');

const HOME = os.homedir();
const SEEN = 'faustian.shell.bellSeen';
const MUTED = 'faustian.shell.bellMuted';
/** What the row menus quieted: { chats: {id: true}, projects: {name: until}, noDone, errorsOnly }. */
const QUIET = 'faustian.shell.bellQuiet';
/** What a chat waiting on a full account is told when the account opens again. */
const RESUME = 'Hesabın limiti açıldı. Kaldığın yerden devam et.';
const DONE_SHOWN = 4;
/** A time as milliseconds: work items keep ISO strings, chats keep numbers. */
const when = (v) => (typeof v === 'number' ? v : (Date.parse(v) || 0));

function register(shell, deps) {
  const context = deps.context;
  const store = context && context.globalState;
  const seen = () => (store ? store.get(SEEN, 0) : 0);
  const mutedUntil = () => { const m = store ? store.get(MUTED, 0) : 0; return m > Date.now() ? m : 0; };
  /** The buttons of the last data, by ref: only these can be pressed from the page. */
  let acts = new Map();
  /** The refs of the actions at work now. */
  const running = new Set();
  let nextRef = 0;
  /** A full account's notice id → when it was first seen full. */
  const fullSince = new Map();
  /** Accounts whose waiting chats go on by themselves when they open again ("Açılınca kendisi sürsün"). */
  const resumeOnOpen = new Set();
  /** The accounts that were full at the last look, to see one open. */
  let wasFull = new Set();
  const quiet = () => {
    const q = (store && store.get(QUIET)) || {};
    const now = Date.now();
    const projects = {};
    for (const [k, v] of Object.entries(q.projects || {})) { if (typeof v === 'number' && v > now) { projects[k] = v; } }
    return { chats: q.chats && typeof q.chats === 'object' ? q.chats : {}, projects, noDone: q.noDone === true, errorsOnly: q.errorsOnly === true };
  };

  /**
   * The accounts that opened again since the last look: their chats left waiting by the limit are
   * told to go on, when that was asked for.
   */
  function opened(rows, sessions) {
    const full = new Set(rows.filter((a) => a.full).map((a) => a.id));
    for (const id of wasFull) {
      if (full.has(id) || !resumeOnOpen.has(id)) { continue; }
      resumeOnOpen.delete(id);
      for (const s of sessions) {
        if (s.account && s.account.id === id && s.state === 'idle' && typeof s.send === 'function') {
          s.send(RESUME);
          deps.log('shell bell: chat goes on after the limit', { account: id });
        }
      }
    }
    wasFull = full;
  }

  /** Opens Projeler at a work item (the row's project and item), not at whichever was shown last. */
  function inProjects(project, item) {
    shell.closeLayer();
    const area = shell.areas && shell.areas.get('projeler');
    if (area && area.onMessage) { area.onMessage({ op: 'ui', project, item }); }
    shell.setArea('projeler');
  }

  /** Everything the bell shows now, newest first within each group (`withDone`: today's finished turns too). */
  function items(withDone = true) {
    const out = [];
    const sessions = deps.sessions ? deps.sessions() : [];
    const toolName = (t) => (deps.toolName ? deps.toolName(t) : t) || t;
    const av = (s) => ({ name: c.str(s.nickname, 40), tool: c.toolOf(s.account && s.account.tool), color: c.HEX.test((s.account && s.account.color) || '') ? s.account.color : (deps.toolColor && deps.toolColor(s.account && s.account.tool)) || '' });
    // An agent's chat (chattree.js) says who started it: it is folded in Ajanlar's list.
    const startedBy = (s) => { const by = deps.starterOf ? deps.starterOf(s) : null; return by && by.agent && by.name ? `↳ ${c.str(by.name, 40)} başlattı` : ''; };
    const who = (s) => [startedBy(s), `${toolName(s.account && s.account.tool)} · ${c.str(s.account && s.account.label, 30)}`, c.folderName(s.cwd, HOME)].filter(Boolean).join(' · ');
    const lastTime = (s) => { const it = (s.items || [])[(s.items || []).length - 1]; return (it && it.time) || 0; };
    const proj = (cwd) => c.folderName(cwd, HOME);
    for (const s of sessions) {
      const ask = (s.items || []).find((i) => i.kind === 'permission' && !i.decision);
      if (ask) {
        const kinds = (ask.options || []).map((o) => o.kind);
        const btns = [['İzin ver', 'allow_once', true], ['Hep izin ver', 'allow_always'], ['Reddet', 'reject_once', false, true]]
          .filter(([, k]) => !kinds.length || kinds.includes(k))
          .map(([label, k, primary, ghost]) => ({ label, primary, ghost, run: () => deps.decide(s.id, ask.id, k) }));
        btns.push({ label: 'Sohbete git', ghost: true, run: () => { shell.closeLayer(); deps.openChat(s.id); } });
        out.push({ id: `perm:${s.id}:${ask.id}`, chat: s.sessionId || s.id, project: proj(s.cwd), group: 'wait', kind: 'perm', time: ask.time || lastTime(s), av: av(s), title: c.str(s.nickname, 40), tag: 'İZİN', meta: who(s), what: c.str(ask.title || 'İzin istiyor', 160), box: c.str(ask.detail, 200), acts: btns });
      }
      // Work that did not finish (chatoutcome.js): "X yarım kaldı", "X'in limiti doldu, 07:00'de açılır".
      const o = deps.outcomeOf ? deps.outcomeOf(s) : null;
      const go = { label: 'Sohbete git', run: () => { shell.closeLayer(); deps.openChat(s.id); } };
      if (o && o.key === 'limit') {
        const at = o.resetsAt ? outcome.opensAt(o.resetsAt) : '';
        const what = fixSuffix(at ? `${c.str(s.nickname, 40)}'in limiti doldu, ${at}'de açılır` : `${c.str(s.nickname, 40)}'in limiti doldu`);
        out.push({ id: `lim-chat:${s.id}:${lastTime(s)}`, chat: s.sessionId || s.id, project: proj(s.cwd), group: 'problem', kind: 'error', time: lastTime(s), av: av(s), title: c.str(s.nickname, 40), tag: 'LİMİT', meta: who(s), what, acts: [...(deps.pickHandOver ? [{ label: 'Başka hesapla devam et', primary: true, run: () => { shell.closeLayer(); deps.pickHandOver(s); } }] : []), go] });
      } else if (o && o.key === 'interrupted') {
        out.push({ id: `cut:${s.id}:${lastTime(s)}`, chat: s.sessionId || s.id, project: proj(s.cwd), group: 'problem', kind: 'error', time: lastTime(s), av: av(s), title: c.str(s.nickname, 40), tag: 'YARIM KALDI', meta: who(s), what: `${c.str(s.nickname, 40)} yarım kaldı${s.state === 'failed' ? '; sohbet yeniden başlatılabilir' : ''}`, acts: [...(deps.continueChat ? [{ label: 'Devam et', primary: true, run: () => deps.continueChat(s) }] : []), go] });
      } else if (s.state === 'failed') {
        out.push({ id: `err:${s.id}:${lastTime(s)}`, chat: s.sessionId || s.id, project: proj(s.cwd), group: 'problem', kind: 'error', time: lastTime(s), av: av(s), title: c.str(s.nickname, 40), tag: 'HATA', meta: who(s), what: 'Oturum düştü; sohbet yeniden başlatılabilir', acts: [go] });
      }
    }
    for (const p of deps.workProjects ? deps.workProjects() : []) {
      // A work item's agent asked the user something (ITEM: ask, item.ask).
      for (const it of (p.items || []).filter((x) => x.runtime && x.runtime.question && x.runtime.question.text).slice(0, 10)) {
        const q = it.runtime.question;
        out.push({ id: `ask:${p.id}:${it.id}:${q.at || ''}`, project: c.str(p.title || p.name, 60), group: 'wait', kind: 'question', time: when(q.at), title: c.str(it.title, 80), tag: 'SORU', meta: c.str(p.title || p.name, 60), what: c.str(q.text, 200), acts: [{ label: 'Projeler’de cevapla', primary: true, run: () => inProjects(p.id, it.id) }] });
      }
      for (const it of (p.items || []).filter((x) => x.status === 'toReview').slice(0, 10)) {
        out.push({ id: `rev:${p.id}:${it.id}:${it.updated || ''}`, project: c.str(p.title || p.name, 60), group: 'wait', kind: 'review', time: when(it.updated || it.doneAt), title: c.str(it.title, 80), tag: 'İNCELEME BEKLİYOR', what: [c.str(p.title || p.name, 60), it.by ? `${c.str(it.by, 40)} bitirdi` : 'bitti, kabulünü bekliyor'].filter(Boolean).join(' · '), acts: [{ label: 'Projeler’de aç', run: () => inProjects(p.id, it.id) }] });
      }
    }
    for (const j of jobs) {
      if (!j.needsYou) { continue; }
      out.push({ id: `job:${c.str(j.id || j.name, 80)}`, group: 'wait', kind: 'job', time: j.lastRun || 0, title: c.str(j.name, 80), tag: 'İŞ', meta: c.str(j.account, 40), what: 'Bir çalışması seni bekliyor', acts: [{ label: 'İşler’e git', run: () => { shell.closeLayer(); shell.setArea('isler'); } }] });
    }
    const usage = c.accountRows(deps);
    opened(usage, sessions);
    const stored = deps.loadAccounts ? deps.loadAccounts() : [];
    const rules = groups.read(store);
    for (const a of usage) {
      if (!a.full) { continue; }
      const waiting = sessions.filter((s) => s.account && s.account.id === a.id);
      const idle = waiting.filter((s) => s.state === 'idle' || s.state === 'failed');
      const opens = a.opens ? `${c.DAYS[new Date(a.opens).getDay()]} ${c.hhmm(a.opens)}'de açılır.` : 'Açılış zamanı bilinmiyor.';
      // When it was first seen full stays its time: the usage is read again every few minutes.
      const id = `lim:${a.id}:${a.opens || ''}`;
      if (!fullSince.has(id)) { fullSince.set(id, a.statusAt || Date.now()); }
      const acts = [];
      // The next account of its group in the order kept on Hesaplar, signed in and not full.
      const next = idle.length ? groups.next(stored.find((x) => x.id === a.id), stored, usage, rules) : null;
      if (next && deps.handOver) {
        const nextRow = usage.find((r) => r.id === next.id);
        acts.push({ label: `${nextRow ? nextRow.name : next.label} ile sürdür`, run: async () => { shell.closeLayer(); for (const s of idle) { await deps.handOver(s.id, next.id); } } });
      }
      if (idle.length) {
        acts.push(resumeOnOpen.has(a.id)
          ? { label: 'Açılınca sürecek · vazgeç', ghost: true, run: () => { resumeOnOpen.delete(a.id); } }
          : { label: 'Açılınca kendisi sürsün', ghost: true, run: () => { resumeOnOpen.add(a.id); } });
      }
      acts.push({ label: 'Hesaplar', ghost: true, run: () => shell.openLayer('accounts') });
      out.push({
        id, group: 'problem', kind: 'limit', time: fullSince.get(id), title: `${a.name} doldu`, tag: 'LİMİT',
        what: waiting.length ? `${opens} Bu hesapta ${waiting.length} ajan var: ${waiting.slice(0, 3).map((s) => s.nickname).join(', ')}` : opens,
        bars: a.windows.slice(0, 2).map((w) => ({ name: w.name, percent: w.percent })),
        acts,
      });
    }
    // An update being downloaded and put in place (updateprogress.js): where it stands, kept up to date.
    const up = update.get();
    if (update.active(up) || (up.phase === 'failed' && Date.now() - up.at < 10 * 60000)) {
      const p = update.percent(up);
      const failedNow = up.phase === 'failed';
      const acts = [];
      if (up.phase === 'downloading' || up.phase === 'retrying') { acts.push({ label: 'Durdur', ghost: true, run: () => { update.cancel(); } }); }
      if (failedNow) { acts.push({ label: 'Yeniden dene', primary: true, run: () => require('vscode').commands.executeCommand('faustian.showUpdate') }); }
      acts.push({ label: 'Ayarlar’da gör', ghost: true, run: () => shell.openLayer('settings', 'update') });
      out.push({
        id: `upd:${up.version}:${up.startedAt}`, group: failedNow ? 'problem' : 'wait', kind: 'update', level: failedNow ? 'error' : 'info', time: up.startedAt || up.at,
        title: c.str(update.title(up, 'tr'), 80), tag: failedNow ? 'HATA' : 'GÜNCELLEME', what: c.str(update.detail(up, 'tr'), 200),
        bars: p == null || failedNow ? [] : [{ name: `%${p}`, percent: p }], acts,
      });
    }
    // Notices that would have been toasts over a drawn area (shell/notices.js).
    for (const n of deps.notices ? deps.notices.list : []) {
      const acts = n.own
        ? n.items.map((item, i) => ({ label: itemTitle(item), primary: i === 0, run: () => deps.notices.answer(n.id, i) }))
        : [
          { label: 'Bildirim merkezini aç', run: () => { deps.notices.dismiss(n.id); shell.closeLayer(); return require('vscode').commands.executeCommand('notifications.showList'); } },
          { label: 'Kod’a geç', ghost: true, run: () => { deps.notices.dismiss(n.id); shell.closeLayer(); shell.setArea('kod'); } },
        ];
      acts.push({ label: 'Kapat', ghost: true, run: () => deps.notices.dismiss(n.id) });
      out.push({
        id: `note:${n.id}`, group: n.level === 'error' ? 'problem' : 'wait', kind: 'notice', level: n.level, time: n.time,
        title: n.source.replace(/^[^:]{1,20}:\s*/, '') || 'Düzenleyici', tag: n.level === 'error' ? 'HATA' : n.level === 'warning' ? 'UYARI' : 'BİLDİRİM',
        meta: n.own ? '' : 'düzenleyiciden', what: [n.text, n.detail].filter(Boolean).join(' — '), acts,
      });
    }
    // Finished today: the turns in the token log, one row per chat.
    const dayStart = new Date(); dayStart.setHours(0, 0, 0, 0);
    const byChat = new Map();
    let rows = [];
    try { rows = withDone && deps.tokens ? deps.tokens() : []; } catch { rows = []; }
    for (const r of rows) {
      const at = Date.parse(r.at);
      if (!(at >= dayStart.getTime())) { continue; }
      // Only turns that finished: a cancelled or cut-off one is not "done" (chatoutcome.js).
      if (r.stop && outcome.stopKind({ reason: r.stop }) !== 'done') { continue; }
      const key = r.chat || r.tab || r.nickname || '';
      const e = byChat.get(key) || { nickname: r.nickname || '', turns: 0, last: 0, account: r.account, cwd: r.cwd, chat: r.chat || key };
      e.turns += 1;
      e.last = Math.max(e.last, at);
      byChat.set(key, e);
    }
    const accounts = new Map((deps.accounts() || []).map((a) => [a.id, a]));
    for (const e of byChat.values()) {
      const a = accounts.get(e.account);
      const s = sessions.find((x) => x.sessionId && x.sessionId === e.chat);
      out.push({
        id: `done:${e.chat}:${e.last}`, chat: e.chat, project: c.folderName(e.cwd, HOME), count: e.turns, group: 'done', kind: 'done', time: e.last, title: c.str(e.nickname || 'Ajan', 40), meta: `${e.turns} tur`,
        what: [a ? `${toolName(a.tool)} · ${c.str(a.label, 30)}` : '', c.folderName(e.cwd, HOME)].filter(Boolean).join(' · '),
        av: { name: c.str(e.nickname || 'Ajan', 40), tool: a ? c.toolOf(a.tool) : '', color: a && c.HEX.test(a.color || '') ? a.color : '' },
        acts: s ? [{ label: 'Sohbete git', run: () => { shell.closeLayer(); deps.openChat(s.id); } }] : [],
      });
    }
    return out.sort((x, y) => (y.time || 0) - (x.time || 0));
  }

  /** What the bell shows of `all`: the desktop column of Bildirim türleri and the row menus' rules. */
  function visible(all) {
    const t = types.read(store);
    const q = quiet();
    const shown = [];
    const hidden = [];
    for (const it of all) {
      const kind = it.kind;
      const isError = kind === 'error' || ((kind === 'notice' || kind === 'update') && it.level === 'error');
      const off = (t[kind] && !t[kind].desktop)
        || (it.chat && q.chats[it.chat])
        || (it.project && q.projects[it.project])
        || (q.noDone && kind === 'done')
        || (q.errorsOnly && !isError);
      (off ? hidden : shown).push(it);
    }
    return { shown, hidden, quiet: q };
  }

  /** The jobs, asked from the hub now and then (it answers asynchronously). */
  let jobs = [];
  let jobsAt = 0;
  function readJobs() {
    if (!deps.jobs || Date.now() - jobsAt < 30000) { return; }
    jobsAt = Date.now();
    deps.jobs().then((list) => { jobs = Array.isArray(list) ? list : []; }, () => {});
  }

  /** The rows' menus of the last data, by ref: what each row can quiet. */
  let menus = new Map();

  function data() {
    readJobs();
    const { shown: all, hidden, quiet: q } = visible(items());
    const last = seen();
    acts = new Map();
    menus = new Map();
    // Refs come from the item's own id and the action's label, so they stay the same from one list to
    // the next: a click on a row drawn from the list before this one still finds its action, and an
    // open row menu stays open. Never the action's place in the row: a row's actions change (a full
    // account gains "… ile sürdür"), and a click must not run whatever now sits in the same place.
    const used = new Set();
    const stable = (base) => { let ref = base; while (used.has(ref)) { ref = `${base}~${nextRef++}`; } used.add(ref); return ref; };
    const shown = all.map((it) => {
      const mref = stable(`m:${it.id}`);
      menus.set(mref, { chat: it.chat || '', project: it.project || '' });
      return {
        ...it,
        chat: undefined,
        menu: mref,
        unread: (it.time || 0) > last,
        acts: (it.acts || []).slice(0, 4).map((a) => { const ref = stable(`a:${it.id}:${a.label}`); acts.set(ref, a.run); return { label: a.label, primary: !!a.primary, ghost: !!a.ghost, ref }; }),
      };
    });
    const rules = [];
    if (Object.keys(q.chats).length) { rules.push(`${Object.keys(q.chats).length} ajan sessizde`); }
    for (const [p, until] of Object.entries(q.projects)) { rules.push(`${p} ${c.hhmm(until)}'e kadar sessizde`); }
    if (q.noDone) { rules.push('bitti bildirimleri kapalı'); }
    if (q.errorsOnly) { rules.push('yalnız hatalar'); }
    return { items: shown, muted: mutedUntil(), unread: shown.filter((x) => x.unread).length, hidden: hidden.length, rules, phone: types.phoneOn(types.read(store)) };
  }

  shell.registerPanel('bell', {
    data,
    opened() { if (deps.readUsage) { deps.readUsage(false); } jobsAt = 0; readJobs(); },
    // The bell's count: what came since "Hepsini okundu say", none while muted.
    badge() { if (mutedUntil()) { return 0; } readJobs(); const last = seen(); return visible(items(false)).shown.filter((x) => x.group !== 'done' && (x.time || 0) > last).length; },
    onMessage(m) {
      if (!m || typeof m !== 'object') { return; }
      if (m.op === 'act' && typeof m.ref === 'string') {
        // An action that is no longer there (its row went away) still answers with a fresh list, so
        // the page never keeps a pressed button; one already at work is not started twice.
        if (!acts.has(m.ref) || running.has(m.ref)) { shell.refresh(); return; }
        const run = acts.get(m.ref);
        // Used up until the next list offers it again (a decided permission never comes back).
        acts.delete(m.ref);
        running.add(m.ref);
        Promise.resolve().then(run).catch((err) => deps.log('shell bell action failed', { error: String(err && err.message || err) })).finally(() => { running.delete(m.ref); shell.refresh(); });
        return;
      }
      if (m.op === 'read') { if (store) { store.update(SEEN, Date.now()).then(() => shell.refresh()); } return; }
      if (m.op === 'mute' && [0, 60, 'tomorrow'].includes(m.for)) {
        let until = 0;
        if (m.for === 60) { until = Date.now() + 3600000; }
        if (m.for === 'tomorrow') { const d = new Date(); d.setDate(d.getDate() + 1); d.setHours(8, 0, 0, 0); until = d.getTime(); }
        if (store) { store.update(MUTED, until).then(() => shell.refresh()); }
        return;
      }
      if (m.op === 'quiet' && typeof m.ref === 'string' && menus.has(m.ref) && ['chat', 'project', 'done', 'errors'].includes(m.what)) {
        const target = menus.get(m.ref);
        const q = (store && store.get(QUIET)) || {};
        const next = { chats: { ...(q.chats || {}) }, projects: { ...(q.projects || {}) }, noDone: q.noDone === true, errorsOnly: q.errorsOnly === true };
        if (m.what === 'chat' && target.chat) { next.chats[target.chat] = true; }
        if (m.what === 'project' && target.project) { next.projects[target.project] = Date.now() + 3600000; }
        if (m.what === 'done') { next.noDone = true; }
        if (m.what === 'errors') { next.errorsOnly = true; }
        if (store) { store.update(QUIET, next).then(() => shell.refresh()); }
        return;
      }
      if (m.op === 'unquiet') { if (store) { store.update(QUIET, undefined).then(() => shell.refresh()); } return; }
      if (m.op === 'phone' && typeof m.on === 'boolean') { types.setPhone(store, m.on); shell.refresh(); return; }
      if (m.op === 'settings') { shell.openLayer('settings', 'notify'); }
    },
  });
}

module.exports = { register };
