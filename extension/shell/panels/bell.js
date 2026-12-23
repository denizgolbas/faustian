// The bell: the notification centre of docs/plans/redesign/15-bildirimler.html. Faustian keeps no
// list of notifications, so this one is drawn from what is true now: agents waiting for a
// permission, jobs waiting for the user, work items waiting for review, failed chats, full
// accounts, and the turns finished today (the token log). "Okundu" and "sessize al" are kept here.
const os = require('os');
const c = require('./common');
const { itemTitle } = require('../notices');

const HOME = os.homedir();
const SEEN = 'faustian.shell.bellSeen';
const MUTED = 'faustian.shell.bellMuted';
const DONE_SHOWN = 4;

function register(shell, deps) {
  const context = deps.context;
  const store = context && context.globalState;
  const seen = () => (store ? store.get(SEEN, 0) : 0);
  const mutedUntil = () => { const m = store ? store.get(MUTED, 0) : 0; return m > Date.now() ? m : 0; };
  /** The buttons of the last data, by ref: only these can be pressed from the page. */
  let acts = new Map();
  let nextRef = 0;
  /** A full account's notice id → when it was first seen full. */
  const fullSince = new Map();

  /** Everything the bell shows now, newest first within each group (`withDone`: today's finished turns too). */
  function items(withDone = true) {
    const out = [];
    const sessions = deps.sessions ? deps.sessions() : [];
    const toolName = (t) => (deps.toolName ? deps.toolName(t) : t) || t;
    const av = (s) => ({ name: c.str(s.nickname, 40), tool: c.toolOf(s.account && s.account.tool), color: c.HEX.test((s.account && s.account.color) || '') ? s.account.color : (deps.toolColor && deps.toolColor(s.account && s.account.tool)) || '' });
    const who = (s) => [`${toolName(s.account && s.account.tool)} · ${c.str(s.account && s.account.label, 30)}`, c.folderName(s.cwd, HOME)].filter(Boolean).join(' · ');
    const lastTime = (s) => { const it = (s.items || [])[(s.items || []).length - 1]; return (it && it.time) || 0; };
    for (const s of sessions) {
      const ask = (s.items || []).find((i) => i.kind === 'permission' && !i.decision);
      if (ask) {
        const kinds = (ask.options || []).map((o) => o.kind);
        const btns = [['İzin ver', 'allow_once', true], ['Hep izin ver', 'allow_always'], ['Reddet', 'reject_once', false, true]]
          .filter(([, k]) => !kinds.length || kinds.includes(k))
          .map(([label, k, primary, ghost]) => ({ label, primary, ghost, run: () => deps.decide(s.id, ask.id, k) }));
        btns.push({ label: 'Sohbete git', ghost: true, run: () => { shell.closeLayer(); deps.openChat(s.id); } });
        out.push({ id: `perm:${s.id}:${ask.id}`, group: 'wait', kind: 'perm', time: ask.time || lastTime(s), av: av(s), title: c.str(s.nickname, 40), tag: 'İZİN', meta: who(s), what: c.str(ask.title || 'İzin istiyor', 160), box: c.str(ask.detail, 200), acts: btns });
      }
      if (s.state === 'failed') {
        out.push({ id: `err:${s.id}:${lastTime(s)}`, group: 'problem', kind: 'error', time: lastTime(s), av: av(s), title: c.str(s.nickname, 40), tag: 'HATA', meta: who(s), what: 'Oturum düştü; sohbet yeniden başlatılabilir', acts: [{ label: 'Sohbete git', run: () => { shell.closeLayer(); deps.openChat(s.id); } }] });
      }
    }
    for (const p of deps.workProjects ? deps.workProjects() : []) {
      for (const it of (p.items || []).filter((x) => x.status === 'toReview').slice(0, 10)) {
        out.push({ id: `rev:${p.id}:${it.id}:${it.updated || ''}`, group: 'wait', kind: 'review', time: it.updated || it.doneAt || 0, title: c.str(it.title, 80), tag: 'İNCELEME BEKLİYOR', what: [c.str(p.title || p.name, 60), it.by ? `${c.str(it.by, 40)} bitirdi` : 'bitti, kabulünü bekliyor'].filter(Boolean).join(' · '), acts: [{ label: 'Projeler’de aç', run: () => { shell.closeLayer(); shell.setArea('projeler'); } }] });
      }
    }
    for (const j of jobs) {
      if (!j.needsYou) { continue; }
      out.push({ id: `job:${c.str(j.id || j.name, 80)}`, group: 'wait', kind: 'job', time: j.lastRun || 0, title: c.str(j.name, 80), tag: 'İŞ', meta: c.str(j.account, 40), what: 'Bir çalışması seni bekliyor', acts: [{ label: 'İşler’e git', run: () => { shell.closeLayer(); shell.setArea('isler'); } }] });
    }
    for (const a of c.accountRows(deps)) {
      if (!a.full) { continue; }
      const waiting = sessions.filter((s) => s.account && s.account.id === a.id);
      const opens = a.opens ? `${c.DAYS[new Date(a.opens).getDay()]} ${c.hhmm(a.opens)}'de açılır.` : 'Açılış zamanı bilinmiyor.';
      // When it was first seen full stays its time: the usage is read again every few minutes.
      const id = `lim:${a.id}:${a.opens || ''}`;
      if (!fullSince.has(id)) { fullSince.set(id, a.statusAt || Date.now()); }
      out.push({
        id, group: 'problem', kind: 'limit', time: fullSince.get(id), title: `${a.name} doldu`, tag: 'LİMİT',
        what: waiting.length ? `${opens} Bu hesapta ${waiting.length} ajan var: ${waiting.slice(0, 3).map((s) => s.nickname).join(', ')}` : opens,
        bars: a.windows.slice(0, 2).map((w) => ({ name: w.name, percent: w.percent })),
        acts: [{ label: 'Hesaplar', run: () => shell.openLayer('accounts') }],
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
      const key = r.chat || r.tab || r.nickname || '';
      const e = byChat.get(key) || { nickname: r.nickname || '', turns: 0, last: 0, account: r.account, cwd: r.cwd, chat: r.chat };
      e.turns += 1;
      e.last = Math.max(e.last, at);
      byChat.set(key, e);
    }
    const accounts = new Map((deps.accounts() || []).map((a) => [a.id, a]));
    for (const e of byChat.values()) {
      const a = accounts.get(e.account);
      const s = sessions.find((x) => x.sessionId && x.sessionId === e.chat);
      out.push({
        id: `done:${e.chat}:${e.last}`, group: 'done', kind: 'done', time: e.last, title: c.str(e.nickname || 'Ajan', 40), meta: `${e.turns} tur`,
        what: [a ? `${toolName(a.tool)} · ${c.str(a.label, 30)}` : '', c.folderName(e.cwd, HOME)].filter(Boolean).join(' · '),
        av: { name: c.str(e.nickname || 'Ajan', 40), tool: a ? c.toolOf(a.tool) : '', color: a && c.HEX.test(a.color || '') ? a.color : '' },
        acts: s ? [{ label: 'Sohbete git', run: () => { shell.closeLayer(); deps.openChat(s.id); } }] : [],
      });
    }
    return out.sort((x, y) => (y.time || 0) - (x.time || 0));
  }

  /** The jobs, asked from the hub now and then (it answers asynchronously). */
  let jobs = [];
  let jobsAt = 0;
  function readJobs() {
    if (!deps.jobs || Date.now() - jobsAt < 30000) { return; }
    jobsAt = Date.now();
    deps.jobs().then((list) => { jobs = Array.isArray(list) ? list : []; }, () => {});
  }

  function data() {
    readJobs();
    const all = items();
    const last = seen();
    acts = new Map();
    const shown = all.map((it) => ({
      ...it,
      unread: (it.time || 0) > last,
      acts: (it.acts || []).slice(0, 4).map((a) => { const ref = `a${nextRef++}`; acts.set(ref, a.run); return { label: a.label, primary: !!a.primary, ghost: !!a.ghost, ref }; }),
    }));
    return { items: shown, muted: mutedUntil(), unread: shown.filter((x) => x.unread).length };
  }

  shell.registerPanel('bell', {
    data,
    opened() { if (deps.readUsage) { deps.readUsage(false); } jobsAt = 0; readJobs(); },
    // The bell's count: what came since "Hepsini okundu say", none while muted.
    badge() { if (mutedUntil()) { return 0; } readJobs(); const last = seen(); return items(false).filter((x) => x.group !== 'done' && (x.time || 0) > last).length; },
    onMessage(m) {
      if (!m || typeof m !== 'object') { return; }
      if (m.op === 'act' && typeof m.ref === 'string' && acts.has(m.ref)) { const run = acts.get(m.ref); acts.delete(m.ref); Promise.resolve(run()).catch((err) => deps.log('shell bell action failed', { error: String(err && err.message || err) })).finally(() => shell.refresh()); return; }
      if (m.op === 'read') { if (store) { store.update(SEEN, Date.now()).then(() => shell.refresh()); } return; }
      if (m.op === 'mute' && [0, 60, 'tomorrow'].includes(m.for)) {
        let until = 0;
        if (m.for === 60) { until = Date.now() + 3600000; }
        if (m.for === 'tomorrow') { const d = new Date(); d.setDate(d.getDate() + 1); d.setHours(8, 0, 0, 0); until = d.getTime(); }
        if (store) { store.update(MUTED, until).then(() => shell.refresh()); }
        return;
      }
      if (m.op === 'settings') { shell.openLayer('settings'); }
    },
  });
}

module.exports = { register };
