// The shell page: draws Pano and keeps the top bar in the workbench (build/frame/) told.
// Messages from the frame come only from window.top with the key faustianFrame; only navigation
// intents and the plain text of toasts hidden over a drawn area (for the bell) are passed on.
(function () {
  'use strict';
  const T0 = performance.now();
  const vscode = acquireVsCodeApi();
  const AREAS = ['pano', 'ajanlar', 'projeler', 'isler', 'kod'];
  const TOP_ORIGIN = 'vscode-file://vscode-app';
  const root = document.getElementById('root');
  let state = null;
  let frameSeen = false;
  let painted = 0;

  const el = (tag, cls, text) => { const e = document.createElement(tag); if (cls) { e.className = cls; } if (text != null) { e.textContent = String(text); } return e; };
  const toTop = (msg) => { try { window.top.postMessage(msg, TOP_ORIGIN); } catch { /* no top */ } };

  function tellFrame() {
    if (!state) { return; }
    const bar = { faustianShell: 'state', area: state.area, drawn: state.drawn, badges: state.badges, accounts: state.accounts.map((a) => ({ label: a.label, used: a.used, color: a.color, tool: a.tool, h5: a.h5 == null ? null : a.h5, week: a.week == null ? null : a.week, read: a.h5 != null || a.week != null, out: !a.signedIn })) };
    // The bar's button of the panel open over the area, and the bell's count (shell/panels).
    const part = { command: 'command', bell: 'bell', accounts: 'accounts', computers: 'computers', pair: 'phone', settings: 'settings' }[state.panel];
    if (part) { bar.panel = part; }
    if (state.panelBadges && Number.isInteger(state.panelBadges.bell)) { bar.bell = state.panelBadges.bell; }
    toTop(bar);
  }

  // --- Pano, as drawn in docs/plans/redesign/1-pano.html ---------------------------------------
  const SVG = 'http://www.w3.org/2000/svg';
  const svg = (tag, attrs, kids = []) => { const e = document.createElementNS(SVG, tag); for (const [k, v] of Object.entries(attrs)) { if (k === 'style') { e.style.cssText = String(v); } else { e.setAttribute(k, String(v)); } } e.append(...kids); return e; };
  const MAC = navigator.platform.startsWith('Mac');
  const DAYS = ['Pazar', 'Pazartesi', 'Salı', 'Çarşamba', 'Perşembe', 'Cuma', 'Cumartesi'];
  const MONTHS = ['Ocak', 'Şubat', 'Mart', 'Nisan', 'Mayıs', 'Haziran', 'Temmuz', 'Ağustos', 'Eylül', 'Ekim', 'Kasım', 'Aralık'];
  const TOOLS = ['claude', 'codex', 'gemini', 'antigravity', 'grok', 'opencode', 'deepseek'];
  /** Logos drawn in the text colour (currentColor), which an <img> shows black: lightened in dark themes (shell.css). */
  const MONO = ['grok', 'opencode'];
  const logo = (tool) => { const i = document.createElement('img'); if (TOOLS.includes(tool) && state.logoBase) { i.src = `${state.logoBase}${tool}.svg`; } if (MONO.includes(tool)) { i.className = 'mono'; } i.alt = ''; return i; };
  const initials = (name) => String(name).split(/\s+/).filter(Boolean).map((w) => w[0]).join('').slice(0, 2).toLocaleUpperCase('tr');
  const hhmm = (ms) => { const d = new Date(ms); return `${String(d.getHours()).padStart(2, '0')}:${String(d.getMinutes()).padStart(2, '0')}`; };
  const since = (ms) => { if (!ms) { return ''; } const m = Math.floor(Math.max(0, Date.now() - ms) / 60000); return m < 1 ? 'şimdi' : m < 60 ? `${m} dk` : `${Math.floor(m / 60)} sa ${m % 60} dk`; };
  const tokensText = (n) => n >= 1e6 ? `${(n / 1e6).toFixed(1).replace('.', ',')} M` : n >= 1e3 ? `${Math.round(n / 1e3)} B` : String(n);
  const gb = (b) => (b / 1073741824).toFixed(1).replace('.', ',');
  /** The shared states (media/shell/states.js): empty, error, offline, limit, loading. */
  const S = window.FaustianStates;
  /** A time as Pano says it: "14:20" today, "dün 14:20", else the day and the time. */
  const when = (ms) => {
    if (!ms) { return ''; }
    const d = new Date(ms); const today = new Date(); today.setHours(0, 0, 0, 0);
    const day = Math.floor((d.getTime() - today.getTime()) / 86400000);
    return day === 0 ? hhmm(ms) : day === -1 ? `dün ${hhmm(ms)}` : day === 1 ? `yarın ${hhmm(ms)}` : `${DAYS[d.getDay()].slice(0, 3)} ${hhmm(ms)}`;
  };
  const openPart = (what) => vscode.postMessage({ type: 'openPart', what });

  function av(c) {
    const a = el('div', 'av', initials(c.name));
    a.style.setProperty('--c', c.color);
    const t = el('span', 'tool');
    t.append(logo(c.logo || c.tool));
    a.append(t);
    return a;
  }
  /** A line from 0 (the bottom) to the highest value; a series of zeros lies flat at the bottom. */
  function line(values, color) {
    const max = Math.max(1, ...values);
    const pts = values.map((v, i) => `${Math.round((i * 84) / Math.max(1, values.length - 1))},${Math.round(27 - (v / max) * 22)}`).join(' ');
    return svg('svg', { class: 'spark', viewBox: '0 0 84 30' }, [svg('polyline', { fill: 'none', style: `stroke:var(${color})`, 'stroke-width': 1.6, points: pts })]);
  }
  function columns(values) {
    const max = Math.max(1, ...values);
    const n = values.length;
    return svg('svg', { class: 'spark', viewBox: '0 0 84 30' }, values.map((v, i) => {
      const h = Math.max(3, Math.round((v / max) * 28));
      return svg('rect', { x: Math.round(i * (84 / n)), y: 30 - h, width: 8, height: h, rx: 2, style: `fill:var(${i === n - 1 ? '--ember' : '--chart-track'})` });
    }));
  }
  function stat(value, label, dot, chart) {
    const c = el('div', 'card stat');
    const left = el('div');
    const l = el('div', 'l');
    if (dot) { l.append(el('span', `dot ${dot}`)); }
    l.append(document.createTextNode(label));
    left.append(el('div', 'v', value), l);
    c.append(left, chart);
    return c;
  }
  function sec(title, count, dot, right) {
    const h = el('div', 'sec');
    const h2 = el('h2');
    if (dot) { h2.append(el('span', `dot ${dot}`)); }
    h2.append(document.createTextNode(title), document.createTextNode(' '), el('span', 'cnt', count));
    h.append(h2);
    if (right) { h.append(right); }
    return h;
  }
  function btn(text, cls, onClick) {
    const b = el('button', `btn sm ${cls || ''}`.trim(), text);
    b.type = 'button';
    if (onClick) { b.addEventListener('click', () => { b.disabled = true; onClick(); }); }
    return b;
  }
  const who = (c) => [c.toolName, c.account, c.project].filter(Boolean).join(' · ');
  const decide = (c, kind) => vscode.postMessage({ type: 'decide', chat: c.id, item: c.ask.item, kind });

  function waitCard(c) {
    const card = el('div', 'card waitcard');
    const head = el('div', 'who');
    const g = el('div', 'grow');
    g.append(el('div', null, c.name), el('div', 'faint', who(c)));
    g.firstChild.style.fontWeight = '600';
    g.lastChild.style.fontSize = '11.5px';
    head.append(av(c), g, el('span', 'tag wait', 'İZİN'));
    // The card's line is what the agent is after; the command itself is in the box under it.
    card.append(head, el('div', 'what', c.ask.title && c.ask.title !== c.ask.detail ? c.ask.title : c.title || c.ask.title));
    if (c.ask.detail) { const box = el('div', 'cmdbox mono'); box.append(el('span', 'p', '$'), el('span', 'ell', c.ask.detail)); card.append(box); }
    const acts = el('div', 'acts');
    acts.append(btn('Bir kez izin ver', 'primary', () => decide(c, 'allow_once')), btn('Hep izin ver', '', () => decide(c, 'allow_always')), btn('Reddet', 'ghost', () => decide(c, 'reject_once')), el('span', 'grow'));
    const go = btn('Sohbete git →', 'ghost'); go.addEventListener('click', () => vscode.postMessage({ type: 'openChat', chat: c.id }));
    acts.append(go);
    card.append(acts);
    return card;
  }

  /** An agent's question on a work item: quick answers, or one written in place. */
  function questionCard(q) {
    const card = el('div', 'card waitcard');
    const head = el('div', 'who');
    const g = el('div', 'grow');
    g.append(el('div', null, q.name || q.title), el('div', 'faint', [q.toolName, q.account, q.projectTitle].filter(Boolean).join(' · ')));
    g.firstChild.style.fontWeight = '600';
    g.lastChild.style.fontSize = '11.5px';
    head.append(av({ name: q.name || q.title, color: q.color, tool: q.tool }), g, el('span', 'tag wait', 'SORU'));
    card.append(head, el('div', 'what', q.text), el('div', 'faint item-of', q.title));
    const answer = (text) => vscode.postMessage({ type: 'answer', project: q.project, item: q.item, text });
    const acts = el('div', 'acts');
    const write = el('div', 'answer');
    write.hidden = true;
    const input = el('input');
    input.type = 'text';
    input.placeholder = 'Cevabın…';
    input.maxLength = 4000;
    input.addEventListener('keydown', (e) => { if (e.key === 'Enter' && input.value.trim()) { answer(input.value.trim()); input.disabled = true; } if (e.key === 'Escape') { write.hidden = true; } });
    write.append(input);
    acts.append(btn('Evet', 'primary', () => answer('Evet')), btn('Hayır', '', () => answer('Hayır')));
    const own = el('button', 'btn sm ghost', 'Cevap yaz…');
    own.type = 'button';
    own.addEventListener('click', () => { write.hidden = false; input.focus(); });
    acts.append(own, el('span', 'grow'));
    if (q.chat) { const go = btn('Sohbete git →', 'ghost'); go.addEventListener('click', () => vscode.postMessage({ type: 'openChat', chat: q.chat })); acts.append(go); }
    card.append(acts, write);
    return card;
  }

  /** Where a chat's work stands once its turn is over (chatoutcome.js), when it is not finished. */
  const OUTCOME_TAG = { children: ['run', 'ALT İŞLER'], interrupted: ['wait', 'YARIM KALDI'], limit: ['err', 'LİMİT DOLDU'], not_started: ['err', 'BAŞLAMADI'] };
  const STATE_TAG = { permission: ['wait', 'BEKLİYOR'], running: ['run', 'ÇALIŞIYOR'], starting: ['run', 'BAŞLIYOR'], idle: ['idle', 'BOŞTA'], sleeping: ['idle', 'UYUYOR'], ended: ['idle', 'BİTTİ'], failed: ['idle', 'HATA'] };
  function agentCard(c) {
    const card = el('div', `card ag${c.state === 'ended' ? ' done' : ''}`);
    const hd = el('div', 'hd');
    const g = el('div', 'grow');
    g.append(el('div', 'nm', c.name), el('div', 'sub', [(c.under || c.orphan) && c.starter ? `↳ ${c.starter}` : '', c.model, c.account].filter(Boolean).join(' · ')));
    const [tone, text] = c.asking && c.state !== 'permission' ? ['wait', 'SORUYOR'] : c.done ? ['idle', 'BİTTİ'] : OUTCOME_TAG[c.outcome] || STATE_TAG[c.state] || ['idle', String(c.state).toLocaleUpperCase('tr')];
    hd.append(av(c), g, el('span', `tag ${tone}`, text));
    const t = c.title ? el('div', 't', c.title) : S.none('Henüz mesaj yok', 'div');
    t.classList.add('t');
    card.append(hd, t);
    const live = el('div', 'live');
    const busy = c.state === 'running' || c.state === 'permission';
    live.append(el('span', `dot ${c.state === 'permission' || c.asking ? 'wait' : busy ? 'run' : c.done ? 'run' : 'idle'}`));
    const lt = el('span', 'grow ell');
    if (c.live) { lt.append(document.createTextNode(`${c.live.verb} `), el('span', 'v mono', c.live.what)); } else if (OUTCOME_TAG[c.outcome]) { lt.textContent = c.outcomeText || ''; } else if (c.done) { lt.classList.add('ok'); lt.textContent = `✓ ${c.summary || 'Bitti'}`; } else { lt.textContent = c.asking ? 'Cevabını bekliyor' : busy ? 'Düşünüyor' : 'Mesajını bekliyor'; }
    live.append(lt);
    card.append(live);
    if (c.trail.length) {
      const trail = el('div', 'trail');
      for (let i = 0; i < 14; i++) { trail.append(el('i', c.trail[i] || '')); }
      card.append(trail);
    }
    const ft = el('div', 'ft');
    if (c.done) {
      // A finished turn: read its summary (the chat), or put the card away until the agent works again.
      const read = btn('Özeti oku', '', () => vscode.postMessage({ type: 'openChat', chat: c.id }));
      const put = btn('Arşivle', 'ghost', () => archive(c));
      ft.append(read, put, el('span', 'grow'), el('span', 'faint', c.last ? hhmm(c.last) : ''));
    } else {
      if (c.project) { const ch = el('span', 'chip'); ch.append(svg('svg', { width: 12, height: 12, viewBox: '0 0 24 24', fill: 'none', stroke: 'currentColor', 'stroke-width': 1.8, 'stroke-linecap': 'round' }, [svg('line', { x1: 6, y1: 3, x2: 6, y2: 15 }), svg('circle', { cx: 18, cy: 6, r: 3 }), svg('circle', { cx: 6, cy: 18, r: 3 }), svg('path', { d: 'M18 9a9 9 0 0 1-9 9' })]), document.createTextNode(c.branch ? `${c.project} · ${c.branch}` : c.project)); ft.append(ch); }
      if (c.subagents) { ft.append(el('span', 'chip', `${c.subagents} alt ajan`)); }
      if (c.helpers) { ft.append(el('span', 'chip', `${c.helpers} ajan açtı`)); }
      ft.append(el('span', 'grow'), el('span', 'faint', since(c.since)));
    }
    card.append(ft);
    // A click on the card opens its chat (a working card has no button for it); not one on its buttons, nor a selection.
    card.addEventListener('click', (e) => {
      if (e.target.closest('button') || String(window.getSelection() || '')) { return; }
      vscode.postMessage({ type: 'openChat', chat: c.id });
    });
    return card;
  }

  /** An idle agent, one line: who, which model and account, and the way to its chat. */
  function idleRow(c) {
    const row = el('div', 'idle-row');
    const av1 = av(c);
    av1.classList.add('sm');
    const who = el('div', 'grow ell');
    who.append(el('b', null, c.name), el('span', 'sub', [c.model, c.account].filter(Boolean).join(' · ')));
    row.append(av1, who, btn('Sohbete git', 'sm', () => vscode.postMessage({ type: 'openChat', chat: c.id })));
    row.addEventListener('dblclick', () => vscode.postMessage({ type: 'openChat', chat: c.id }));
    return row;
  }

  /** Done cards put away: chat id -> the time of the turn put away (a new turn shows the card again). */
  const archived = (vscode.getState() || {}).archived || {};
  function archive(c) {
    archived[c.id] = c.last;
    for (const id of Object.keys(archived)) { if (!state.chats.some((x) => x.id === id)) { delete archived[id]; } }
    vscode.setState({ ...(vscode.getState() || {}), archived });
    draw();
  }

  /** A small avatar for a state's list. */
  const avXs = (c) => { const a = av(c); a.classList.add('xs'); return a; };

  /**
   * What Pano says of the accounts when no agent is at work, in plain words (its old line read as
   * "your accounts are empty", when it meant they had room):
   * - no account: "Henüz hesap yok — ekle", with the way to Hesaplar;
   * - none signed in: say so, with the same way;
   * - accounts with room: each with how much of it is used (when its usage could be read);
   * - a zero balance (noCredit): no alarm, free models still run; it comes after those with credit.
   * Accounts at their limit are said by their own state above (troubles).
   * @returns {{ text: string, add: string }} `add`: the button to Hesaplar ('' for none).
   */
  function accountsLine(accounts) {
    if (!accounts.length) { return { text: 'Henüz hesap yok — ekle. Bir ajan başlatmak için önce bir hesap gerekir.', add: 'Hesap ekle' }; }
    if (!accounts.some((a) => a.signedIn)) { return { text: 'Hiçbir hesapta oturum açık değil — Hesaplar’dan giriş yap.', add: 'Hesaplar' }; }
    const free = accounts.filter((a) => a.signedIn && !a.opens).sort((x, y) => Number(!!x.noCredit) - Number(!!y.noCredit));
    if (!free.length) { return { text: '', add: '' }; }
    const credit = free.filter((a) => !a.noCredit);
    const zero = free.filter((a) => a.noCredit);
    const parts = [];
    if (credit.length) { parts.push(`Kullanılabilir hesaplar: ${credit.slice(0, 3).map((a) => (a.h5 == null && a.week == null ? a.label : `${a.label} (%${a.used} dolu)`)).join(', ')}.`); }
    if (zero.length) { parts.push(`${zero.slice(0, 2).map((a) => a.label).join(', ')}: ${zero[0].balance || 'bakiye 0 · ücretsiz modeller kullanılabilir'}.`); }
    return { text: parts.join(' '), add: '' };
  }

  /**
   * Pano with no agent at work (13-durumlar, "Boş · Pano"): what the accounts allow, a box to give
   * an agent work, and where to go on: the chats that stopped last and the next job.
   */
  function nobodyWorking(s) {
    const acc = accountsLine(s.accounts);
    const text = [acc.text, 'Bir iş ver, ya da kaldığın yerden sürdür.'].filter(Boolean).join(' ');
    const list = [];
    const stopped = s.chats.filter((c) => c.title && c.state !== 'running' && c.state !== 'permission').sort((a, b) => (b.last || 0) - (a.last || 0)).slice(0, 2);
    for (const c of stopped) { list.push({ lead: 'redo', text: c.title, faint: c.name, right: when(c.last), onClick: () => vscode.postMessage({ type: 'openChat', chat: c.id }) }); }
    const job = s.jobs.find((j) => j.next);
    if (job) { list.push({ lead: 'timer', text: `Sıradaki iş: ${job.name}`, right: when(job.next) }); }
    return S.tile({ tone: 'n', icon: 'spark', title: 'Şu an çalışan ajan yok', text, input: { text: 'Bir ajana iş ver…', kbd: MAC ? '⌘J' : 'Ctrl+J', onClick: () => vscode.postMessage({ type: 'newChat' }) }, list, actions: acc.add ? [{ text: acc.add, icon: acc.add === 'Hesap ekle' ? 'plus' : null, primary: true, once: false, onClick: () => openPart('accounts') }] : [] });
  }

  /** A state's one-click way on, checked by the extension (shell/fixes.js). */
  const fix = (msg) => vscode.postMessage({ type: 'fix', fix: msg });
  /** The vowel a Turkish suffix follows: the last vowel of the word. */
  const lastVowel = (w) => { const m = String(w).toLocaleLowerCase('tr').match(/[aıoueiöü](?=[^aıoueiöü]*$)/); return m ? m[0] : 'e'; };
  /** "Codex İş" → "Codex İş'e", "Claude Kişisel" → "Claude Kişisel'e", "Ofis" → "Ofis'e", "Proxima" → "Proxima'ya". */
  const dative = (w) => { const back = 'aıou'.includes(lastVowel(w)); const vowelEnd = /[aıoueiöü]$/i.test(w); return `${w}'${vowelEnd ? 'y' : ''}${back ? 'a' : 'e'}`; };
  /** "Kişisel" → "Kişisel'den", "İş" → "İş'ten". */
  const ablative = (w) => { const back = 'aıou'.includes(lastVowel(w)); const hard = /[fstkçşhp]$/i.test(w); return `${w}'${hard ? 't' : 'd'}${back ? 'an' : 'en'}`; };
  /** "Codex · İş" → "Codex İş", as the buttons say an account. */
  const plain = (label) => String(label).replace(' · ', ' ');
  /** Computers whose "Neden görünmüyor?" is open. */
  const whyOpen = new Set();

  /**
   * What went wrong, each as its state (13-durumlar): an account signed out, an agent whose process
   * ended, a computer not seen, every account of a group full. Only what Faustian knows is said; each
   * way on is done by the extension (shell/fixes.js), which checks it again.
   */
  function troubles(s) {
    const out = [];
    const free = (a) => a.signedIn && !a.opens && !a.expired;
    for (const a of s.accounts.filter((x) => x.expired)) {
      const users = s.chats.filter((c) => c.accountId && c.accountId === a.id);
      // A free account of the same group takes its chats over (from their transcripts).
      const heir = users.length ? s.accounts.find((x) => x.id !== a.id && free(x) && x.groupKey === a.groupKey) : null;
      out.push(S.tile({
        tone: 'e', icon: 'bang', title: `${a.label} oturumu sona erdi`,
        text: users.length ? `${users.length} ajan bu hesapla çalışıyor. Sohbetleri ve sıradaki mesajları saklı; giriş yapınca aynı yerden sürer.` : 'Bu hesapla yeni ajan başlamaz. Giriş yapınca yeniden kullanılır.',
        list: users.slice(0, 3).map((c) => ({ lead: avXs(c), text: c.name, right: (STATE_TAG[c.state] || ['', ''])[1].toLocaleLowerCase('tr') })),
        actions: [{ text: 'Yeniden giriş yap', primary: true, onClick: () => openPart('accounts') }, ...(heir ? [{ text: `${dative(plain(heir.label))} devret`, once: false, onClick: () => fix({ op: 'handOver', from: a.id, to: heir.id }) }] : [])],
        note: heir ? 'aynı grup' : '',
      }));
    }
    for (const c of s.chats.filter((x) => x.state === 'failed')) {
      const go = { text: 'Sohbete git', ghost: c.resumable, primary: !c.resumable, onClick: () => vscode.postMessage({ type: 'openChat', chat: c.id }) };
      out.push(S.tile({
        tone: 'e', icon: 'x', title: `${c.name} beklenmedik şekilde kapandı`,
        text: c.resumable ? 'Sohbet geçmişi tam; yazdığı dosyalar duruyor. Kaldığı yerden yeniden açılabilir.' : 'Sohbet başlamadan kapandı; yazdığı bir şey yok.',
        log: c.failure ? [[c.failure.split(':')[0], c.failure.includes(':') ? `· ${c.failure.slice(c.failure.indexOf(':') + 1).trim()}` : '']] : null,
        actions: c.resumable ? [
          { text: 'Kaldığı yerden yeniden başlat', primary: true, onClick: () => fix({ op: 'resume', chat: c.id }) },
          { text: 'Başka hesapla sürdür', once: false, onClick: () => fix({ op: 'resumeOther', chat: c.id }) },
          go,
        ] : [go],
        note: [c.toolName, c.account, c.project].filter(Boolean).join(' · '),
      }));
    }
    for (const m of s.machines.others.filter((x) => !x.online)) {
      const gone = m.lastSeen ? since(m.lastSeen) : '';
      const list = [];
      if (m.last) { list.push({ lead: 'desk', text: m.last.name, faint: m.last.title ? `son görülen: ${m.last.title}` : '' }); }
      if (m.outbox) { list.push({ lead: 'mail', text: 'Sohbetlere yazabilirsin;', bold: `${m.outbox} mesaj sırada`, after: ', bağlanınca gider' }); }
      const tile = S.tile({
        tone: 'v', icon: 'swap', title: `${m.name} ${gone && gone !== 'şimdi' ? `${gone}'dır ` : ''}görünmüyor`, ghosted: true,
        text: m.chats ? `Son görüldüğünde orada ${m.chats} ajan vardı; büyük ihtimalle çalışmayı sürdürüyorlar.` : 'Bağlanınca kendiliğinden yeniden görünür.',
        list,
        actions: [
          { text: 'Şimdi yeniden dene', onClick: () => fix({ op: 'retryMachine', machine: m.id }) },
          { text: whyOpen.has(m.id) ? 'Açıklamayı kapat' : 'Neden görünmüyor?', ghost: true, once: false, onClick: () => { if (whyOpen.has(m.id)) { whyOpen.delete(m.id); } else { whyOpen.add(m.id); } draw(); } },
        ],
        note: 'sohbetler salt okunur olmaz', noteRight: true,
      });
      if (whyOpen.has(m.id)) {
        const why = el('div', 'st-why');
        if (m.error) { const e = el('div'); e.append(el('b', null, 'Son hata: '), document.createTextNode(m.error)); why.append(e); }
        why.append(el('div', null, `Faustian ${m.name} ile ${m.address ? `${m.address} adresinden ` : ''}doğrudan, ya da Tailscale ağı üzerinden konuşur. Bilgisayar kapalıysa, uykudaysa, ağdan çıktıysa ya da orada Faustian kapalıysa görünmez.`));
        why.append(el('div', null, m.lastSeen ? `En son ${when(m.lastSeen)} görüldü. Açılınca kendiliğinden bağlanır; beklemeden denemek için "Şimdi yeniden dene".` : 'Açılınca kendiliğinden bağlanır; beklemeden denemek için "Şimdi yeniden dene".'));
        tile.insertBefore(why, tile.querySelector('.st-acts'));
      }
      out.push(tile);
    }
    // A group whose signed-in accounts are all full (accounts with no group are one group).
    const signed = s.accounts.filter((a) => a.signedIn);
    const byGroup = new Map();
    for (const a of signed) { if (!byGroup.has(a.groupKey)) { byGroup.set(a.groupKey, []); } byGroup.get(a.groupKey).push(a); }
    for (const [key, accs] of byGroup) {
      if (!accs.every((a) => a.opens)) { continue; }
      const first = accs.slice().sort((a, b) => a.opens - b.opens)[0];
      const other = signed.find((a) => a.groupKey !== key && free(a));
      const queued = (s.later || []).filter((q) => accs.some((a) => a.id === q.account));
      const name = accs[0].group;
      out.push(S.tile({
        tone: 'w', icon: 'clock',
        title: `${name ? `${name} grubunda boş hesap kalmadı` : 'Boş hesap kalmadı'}${queued.length ? ` · ${queued.length} iş bekliyor` : ''}`,
        text: other ? `${other.group ? `${other.group} gruba` : dative(plain(other.label))} kendiliğinden geçmem. İlk açılan: ${first.label}, ${when(first.opens)}; açılınca sırayla başlatırım.` : `Bütün hesapların dolu. İlk açılan: ${first.label}, ${when(first.opens)}.`,
        bars: accs.map((a) => ({ logo: logo(a.tool), label: a.label, pct: 100, right: when(a.opens) })),
        // Asked in the page: a webview's window.confirm answers false without showing anything.
        list: queued.map((q) => ({ lead: 'timer', text: q.text, faint: q.label, right: when(q.at), onClick: async () => { if (await S.confirm({ title: 'Bu iş sıradan çıkarılsın mı?', text: q.text, yes: { text: 'Sıradan çıkar', danger: true }, no: 'Vazgeç' })) { fix({ op: 'cancelLater', id: q.id }); } } })),
        actions: [
          { text: 'Açılınca başlat', primary: true, once: false, onClick: () => fix({ op: 'whenOpen', account: first.id }) },
          ...(other ? [{ text: `Bu sefer ${ablative(other.group || plain(other.label))} yap`, once: false, onClick: () => fix({ op: 'otherGroup', account: other.id, from: first.id }) }] : []),
          { text: 'Hesaplar', ghost: true, onClick: () => openPart('accounts') },
        ],
        note: other ? 'yalnız sen onaylarsın' : '',
      }));
    }
    return out;
  }

  let projectFilter = '';
  let idleOpen = false;
  function pano(s) {
    const main = el('div', 'main');
    const left = el('div', 'left');
    const now = new Date();
    // At work: running, asking for a permission or an answer, or done with a turn of work in the last half hour.
    // "Bitti" only for work that finished (chatoutcome.js): not while its sub-tasks run, not half way, not on the limit.
    const finished = (c) => (c.outcome ? c.outcome === 'done' : true);
    for (const c of s.chats) { c.done = c.state === 'idle' && !c.asking && finished(c) && c.trail.length > 0 && c.last && Date.now() - c.last < 30 * 60000 && archived[c.id] !== c.last; }
    // An agent's chat (chattree.js) folds into the card of the owner's chat that started it while
    // that one is on the board too; otherwise it has its own card, saying who started it.
    const isBusy = (c) => c.state === 'running' || c.state === 'permission' || c.asking || c.done || ['children', 'interrupted', 'limit', 'not_started'].includes(c.outcome);
    const byId = new Map(s.chats.map((c) => [c.id, c]));
    const folded = (c) => !!(c.under && byId.has(c.under) && isBusy(byId.get(c.under)));
    const busy = s.chats.filter((c) => isBusy(c) && !folded(c));
    for (const c of busy) { c.helpers = s.chats.filter((k) => k.under === c.id && isBusy(k) && !k.done).length; }
    // Every agent at work counts, folded ones too.
    const working = s.chats.filter((c) => isBusy(c) && !c.done);
    const waiting = s.chats.filter((c) => c.ask);
    const questions = s.questions || [];
    const projects = [...new Set(s.chats.map((c) => c.project).filter(Boolean))];
    const hello = el('div', 'hello');
    const hi = el('div');
    const lineText = working.length ? `${working.length} ajan ${Math.max(1, new Set(working.map((c) => c.project || '~')).size)} projede çalışıyor.${waiting.length + questions.length ? ` ${waiting.length + questions.length} tanesi seni bekliyor.` : ''}` : 'Şu an çalışan ajan yok.';
    hi.append(el('h1', null, `${DAYS[now.getDay()]}, ${now.getDate()} ${MONTHS[now.getMonth()]}`), el('p', null, lineText));
    const add = el('button', 'btn primary');
    add.type = 'button';
    const k = el('span', 'kbd', MAC ? '⌘J' : 'Ctrl+J');
    k.className = 'kbd on-ember';
    add.append(S.icon('plus', 13), document.createTextNode('Yeni ajan '), k);
    add.addEventListener('click', () => vscode.postMessage({ type: 'newChat' }));
    hello.append(hi, add);
    left.append(hello);

    const st = s.stats;
    const stats = el('div', 'stats');
    stats.append(
      stat(working.length, 'çalışıyor', 'run', line(st.busyHours || [0, 0, 0, 0, 0, 0, 0, working.length], '--ok')),
      stat(waiting.length + questions.length, 'seni bekliyor', 'wait', line(st.waitHours || [0, 0, 0, 0, 0, 0, 0, waiting.length + questions.length], '--wait')),
      stat(st.turns, 'tur bitti bugün', null, columns(st.hours)),
      stat(tokensText(st.tokens), `token · ${st.accountsUsed} hesapta`, null, line(st.tokenHours || st.hours, '--a-violet')),
    );
    left.append(stats);
    const alerts = troubles(s);
    if (alerts.length) { const box = el('div', 'st-grid'); if (alerts.length === 1) { box.style.gridTemplateColumns = '1fr'; } box.append(...alerts); left.append(box); }

    const w = el('div');
    w.append(sec('Seni bekliyor', waiting.length + questions.length, 'wait', el('span', 'faint', s.phones ? 'Telefona da gönderildi' : '')));
    const waits = el('div', 'waits');
    if (!waiting.length && !questions.length) { waits.classList.add('one'); waits.append(S.line('Şu an seni bekleyen bir ajan yok.')); }
    for (const c of waiting) { waits.append(waitCard(c)); }
    for (const q of questions) { waits.append(questionCard(q)); }
    w.append(waits);
    left.append(w);

    const r = el('div');
    const filters = el('div', 'row');
    for (const p of ['', ...projects]) {
      const ch = el('span', 'chip');
      if (p === projectFilter) { ch.append(el('b', null, p || 'Tümü')); } else { ch.textContent = p || 'Tümü'; }
      ch.addEventListener('click', () => { projectFilter = p; draw(); });
      filters.append(ch);
    }
    const shown = busy.filter((c) => !projectFilter || c.project === projectFilter);
    // The heading counts the agents at work, as the box above does; the finished ones are counted apart.
    const doneCount = shown.filter((c) => c.done).length;
    r.append(sec('Çalışıyor', doneCount ? `${shown.length - doneCount} · ${doneCount} bitti` : shown.length - doneCount, 'run', projects.length ? filters : null));
    // Only the agents at work here; the idle ones wait folded in their own group below.
    const inProject = (c) => !projectFilter || c.project === projectFilter;
    const grid = el('div', 'grid');
    if (!shown.length) { grid.style.gridTemplateColumns = '1fr'; grid.append(projectFilter ? S.line('Bu projede şu an çalışan ajan yok.') : nobodyWorking(s)); }
    for (const c of shown) { grid.append(agentCard(c)); }
    r.append(grid);
    left.append(r);
    // The agents' idle chats stay under their starter, in Ajanlar.
    const idle = s.chats.filter((c) => !busy.includes(c) && !isBusy(c) && !c.under && !c.orphan && inProject(c));
    if (idle.length) {
      const box = el('div', `idle-group${idleOpen ? ' open' : ''}`);
      const head = el('button', 'idle-head');
      head.type = 'button';
      head.setAttribute('aria-expanded', idleOpen ? 'true' : 'false');
      head.append(el('span', 'chev', idleOpen ? '▾' : '▸'), el('span', 'dot idle'), el('b', null, 'Boşta'), el('span', 'cnt', idle.length));
      head.addEventListener('click', () => { idleOpen = !idleOpen; draw(); });
      box.append(head);
      if (idleOpen) { const list = el('div', 'idle-list'); for (const c of idle) { list.append(idleRow(c)); } box.append(list); }
      left.append(box);
    }

    const right = el('aside', 'right');
    // Hesaplar
    const ap = el('div', 'panel rp');
    ap.append(sec('Hesaplar', '', null, el('span', 'faint', '5 saat · hafta')));
    ap.firstChild.lastChild.style.fontSize = '11.5px';
    ap.firstChild.querySelector('.cnt').remove();
    for (const a of s.accounts) {
      const row = el('div', `acc${a.opens ? ' out' : ''}`);
      const info = el('div');
      const n = el('div', 'n');
      const b = el('b', null, a.label); b.style.fontWeight = '500';
      // A use never said (no `rateLimit` from its agents) is not a fault: its bars say "—".
      const side = el('span', null, a.opens ? `${DAYS[new Date(a.opens).getDay()]} ${hhmm(a.opens)}'de açılır` : !a.signedIn ? 'Oturum yok' : a.plan);
      if (a.opens) { side.style.color = 'var(--err)'; }
      n.append(b, side);
      // Each bar with its percentage beside it; "—" where it cannot be read.
      const bars = el('div', 'bars');
      for (const v of [a.h5, a.week]) {
        const w = el('div', 'bw');
        const bar = el('div', 'bar'); const i = el('i'); i.style.width = `${v || 0}%`; i.style.background = a.opens ? 'var(--err)' : a.color; bar.append(i);
        w.append(bar, el('span', `pc${v == null ? ' none' : v >= 100 ? ' full' : ''}`, v == null ? '—' : `%${v}`));
        bars.append(w);
      }
      info.append(n, bars);
      row.append(logo(a.tool), info);
      ap.append(row);
    }
    if (!s.accounts.length) { const add = el('button', 'linkbtn faint', 'Henüz hesap yok — ekle'); add.type = 'button'; add.addEventListener('click', () => openPart('accounts')); ap.append(add); }
    // Sıradaki işler
    const jp = el('div', 'panel rp');
    // "Tümü →" goes to İşler, where every job is.
    const allJobs = el('button', 'linkbtn faint', 'Tümü →');
    allJobs.type = 'button';
    allJobs.addEventListener('click', () => vscode.postMessage({ type: 'area', area: 'isler' }));
    jp.append(sec('Sıradaki işler', '', null, allJobs));
    jp.firstChild.querySelector('.cnt').remove();
    jp.firstChild.lastChild.style.fontSize = '11.5px';
    for (const j of s.jobs) {
      const row = el('div', 'job');
      const tm = el('span', 'tm', j.needsYou ? '!' : j.next ? hhmm(j.next) : '–');
      if (j.needsYou) { tm.style.color = 'var(--wait)'; }
      const g = el('div', 'grow');
      g.append(el('div', null, j.name), el('div', 'faint', [j.account, j.folder, j.schedule].filter(Boolean).join(' · ')));
      g.lastChild.style.fontSize = '11.5px';
      row.append(tm, g, j.needsYou ? el('span', 'tag wait', 'SENİ') : el('span', `dot ${j.running ? 'run' : 'idle'}`));
      jp.append(row);
    }
    if (!s.jobs.length) { jp.append(el('div', 'faint', 'Zamanlanmış iş yok.')); }
    // Bilgisayarlar ve telefon
    const mp = el('div', 'panel rp');
    mp.append(sec('Bilgisayarlar ve telefon', ''));
    mp.firstChild.querySelector('.cnt').remove();
    const machine = (name, sub, on, here) => {
      const row = el('div', 'mach');
      const ic = el('div', 'ic');
      ic.append(svg('svg', { viewBox: '0 0 24 24', fill: 'none', stroke: 'currentColor', 'stroke-width': 1.7, 'stroke-linecap': 'round' }, [svg('rect', { x: 2, y: 3, width: 20, height: 14, rx: 2 }), svg('line', { x1: 8, y1: 21, x2: 16, y2: 21 }), svg('line', { x1: 12, y1: 17, x2: 12, y2: 21 })]));
      const g = el('div', 'grow');
      const top = el('div', null, name);
      if (here) { top.append(el('span', 'faint', ' · bu')); }
      g.append(top, el('div', 'faint', sub));
      g.lastChild.style.fontSize = '11.5px';
      row.append(ic, g, el('span', `dot ${on ? 'run' : 'idle'}`));
      return row;
    };
    mp.append(machine(s.machines.here, `${s.chats.length} ajan`, true, true));
    for (const m of s.machines.others) { mp.append(machine(m.name, `${m.chats} ajan${m.can === 'manage' ? ' · yönetebilirsin' : ''}`, m.online)); }
    // Bellek
    const memp = el('div', 'panel rp');
    const used = s.memory.total - s.memory.free;
    memp.append(sec('Bellek', '', null, el('span', 'muted mono', `${gb(used)} / ${gb(s.memory.total)} GB`)));
    memp.firstChild.querySelector('.cnt').remove();
    const mem = el('div', 'mem');
    const legend = el('div', 'legend');
    // As drawn: agents, Docker and simulators (from the memory gauge), then the rest of what is used.
    const p = s.memory.parts;
    const parts = p ? [['Ajanlar', p.agents, '--ember'], ['Docker', p.docker, '--a-blue'], ['Simülatör', p.simulators, '--a-teal'], ['Diğer', p.other, '--tx3']] : [['Kullanılan', used, '--ember']];
    for (const [label, bytes, color] of parts) {
      if (!bytes) { continue; }
      const seg = el('i'); seg.style.width = `${((bytes / s.memory.total) * 100).toFixed(1)}%`; seg.style.background = `var(${color})`;
      mem.append(seg);
      const lg = el('span'); const sw = el('i'); sw.style.background = `var(${color})`; lg.append(sw, document.createTextNode(`${label} ${gb(bytes)}`)); legend.append(lg);
    }
    const rest = el('i'); rest.style.flex = '1'; rest.style.background = 'var(--bg4)';
    mem.append(rest);
    memp.append(mem, legend);
    right.append(ap, jp, mp, memp);
    main.append(left, right);
    return main;
  }

  // --- panels over the areas (media/shell/panels/<name>.js): the top bar's buttons and ⌘K --------
  const PANELS = ['command', 'bell', 'accounts', 'computers', 'pair', 'settings'];
  /** name -> { kind: 'page'|'overlay', draw(data, state): Element, update?(data, state): boolean, onMessage?(msg) } */
  const panels = {};
  const layer = el('div', 'layer');
  layer.hidden = true;
  document.body.append(layer);
  /** The panel drawn in the layer now, and its element. */
  let shown = { name: null, page: null };
  function drawLayer(s) {
    const p = s.panel && panels[s.panel];
    if (!p) {
      if (shown.name) { layer.replaceChildren(); layer.hidden = true; root.hidden = false; shown = { name: null, page: null }; }
      return;
    }
    // A panel that keeps its own parts (what is typed, the focus) is told the new data instead of drawn again.
    if (shown.name === s.panel && p.update) { try { if (p.update(s.panelData || {}, s) !== false) { return; } } catch (err) { console.error(err); } }
    let page = null;
    try { page = p.draw(s.panelData || {}, s); } catch (err) { console.error(err); }
    if (!page) { return; }
    layer.className = `layer ${p.kind === 'page' ? 'page' : 'overlay'} layer-${s.panel}`;
    layer.replaceChildren(page);
    layer.hidden = false;
    // A page takes the area's place; an overlay lies over it.
    root.hidden = p.kind === 'page';
    shown = { name: s.panel, page };
  }
  const closePanel = () => vscode.postMessage({ type: 'closePanel' });
  document.addEventListener('keydown', (e) => {
    if (e.key !== 'Escape' || !shown.name || e.defaultPrevented) { return; }
    e.preventDefault();
    closePanel();
  });

  // --- areas drawn by their own files (media/shell/areas/<area>.js) ------------------------------
  /** area -> draw(areaData, state): Element */
  const areas = {};
  /** area -> fn(msg): the extension's messages for an area (Shell.postArea). */
  const listeners = {};
  /** fn(event): messages from frames inside this page (an area's own frames); never taken as the extension's. */
  const frameListeners = [];
  /** page -> draw(pageData, state): Element (shell/window.js registerPage) */
  const pages = {};
  window.FaustianShell = {
    /** An area's page code: `draw(data, state)` returns the area's page; data is the extension's provider data(). */
    register(area, drawArea) {
      if (!AREAS.includes(area) || area === 'pano' || area === 'kod' || areas[area] || typeof drawArea !== 'function') { return; }
      areas[area] = drawArea;
      if (state && state.area === area) { draw(); }
    },
    /** A page drawn over the areas (notes, first start); `draw` may return the same element each time to keep it as it is. */
    registerPage(page, drawPage) {
      if (!/^[a-z][a-z-]{1,19}$/.test(page) || pages[page] || typeof drawPage !== 'function') { return; }
      pages[page] = drawPage;
      if (state && state.page === page) { draw(); }
    },
    /** A message to the page's provider in the extension. */
    postPage(page, msg) { if (pages[page]) { vscode.postMessage({ type: 'pageMsg', page, msg }); } },
    /** Opens a page (e.g. 'notlar' from a project). */
    openPage(page) { if (typeof page === 'string') { vscode.postMessage({ type: 'openPage', page }); } },
    /** Leaves the page, back to the area under it. */
    closePage() { vscode.postMessage({ type: 'closePage' }); },
    /** A message to the area's provider in the extension (onMessage). */
    post(area, msg) { if (AREAS.includes(area)) { vscode.postMessage({ type: 'areaMsg', area, msg }); } },
    /** A panel's page code: `{ kind: 'page'|'overlay', draw(data, state), update?(data, state), onMessage?(msg) }`. */
    registerPanel(name, panel) {
      if (!PANELS.includes(name) || panels[name] || !panel || typeof panel.draw !== 'function') { return; }
      panels[name] = panel;
      if (state && state.panel === name) { drawLayer(state); }
    },
    /** A message to the panel's provider in the extension (onMessage). */
    postPanel(name, msg) { if (PANELS.includes(name)) { vscode.postMessage({ type: 'panelMsg', panel: name, msg }); } },
    openPanel(name, arg) { if (PANELS.includes(name)) { vscode.postMessage({ type: 'openPanel', panel: name, ...(typeof arg === 'string' ? { arg } : {}) }); } },
    closePanel,
    /** Picks an area (as the top bar does); closes the panel. */
    area(area) { if (AREAS.includes(area)) { vscode.postMessage({ type: 'area', area }); } },
    /** ⌘K, as the top bar's (for keys pressed where the editor does not see them: a chat's frame). */
    commandBar(mode) { vscode.postMessage(mode === 'commands' ? { type: 'commandBar', mode } : { type: 'commandBar' }); },
    /** The extension's messages for the area (Shell.postArea in shell/window.js). */
    listen(area, fn) { if (AREAS.includes(area) && typeof fn === 'function') { listeners[area] = fn; } },
    /** Messages from frames the area made in this page: `fn(event)` checks event.source itself. */
    onFrameMessage(fn) { if (typeof fn === 'function') { frameListeners.push(fn); } },
    /** Draws the area shown again with the last state (after a change only the page knows of). */
    redraw() { if (state) { draw(); } },
    el, svg, logo, initials, hhmm, since, tokensText, av, MAC, when,
    /** The shared states: tile, line, none, loading, failed (media/shell/states.js). */
    states: S,
  };

  function draw() {
    const s = state;
    // Pano, or an area drawn by its own file; the last shell area stays drawn while the editor's views are shown.
    const drawArea = areas[s.area] && (s.drawn || []).includes(s.area) ? areas[s.area] : null;
    let page = null;
    const drawPage = s.page && pages[s.page];
    if (drawPage) {
      try { page = drawPage(s.pageData || {}, s); } catch (err) { console.error(err); page = S.failed({ title: 'Bu sayfa çizilemedi', actions: [{ text: 'Geri dön', onClick: () => window.FaustianShell.closePage() }] }); }
    } else if (drawArea) { try { page = drawArea(s.areaData || {}, s); } catch (err) { console.error(err); } }
    if (!page && drawArea && !drawPage && root.firstChild) { drawLayer(s); return; }
    if (!page) { page = pano(s); }
    // A page that keeps its element (an editor with the cursor in it) is not put in again.
    if (root.firstChild !== page || root.childNodes.length !== 1) { root.replaceChildren(page); }
    drawLayer(s);
    if (!painted) { painted = performance.now() - T0; vscode.postMessage({ type: 'timing', painted: Math.round(painted) }); }
  }

  window.addEventListener('message', (e) => {
    const d = e.data;
    if (!d || typeof d !== 'object') { return; }
    if ('faustianFrame' in d) {
      // The top bar: only the workbench page itself; navigation, and toasts for the bell.
      if (e.source !== window.top) { return; }
      if (d.faustianFrame === 'hello') { frameSeen = true; if (typeof d.mountedAt === 'number') { vscode.postMessage({ type: 'timing', mounted: d.mountedAt }); } tellFrame(); return; }
      if (d.faustianFrame === 'area' && AREAS.includes(d.area)) { vscode.postMessage({ type: 'area', area: d.area, t: Number.isInteger(d.t) ? d.t : 0 }); }
      if (d.faustianFrame === 'commandBar') { vscode.postMessage({ type: 'commandBar' }); }
      if (d.faustianFrame === 'open' && ['accounts', 'computers', 'phone', 'bell', 'settings'].includes(d.what)) { vscode.postMessage({ type: 'openPart', what: d.what }); }
      // An editor toast hidden over a drawn area: its plain text goes on to the bell (the extension checks it again).
      if (d.faustianFrame === 'toast' && typeof d.text === 'string' && typeof d.source === 'string' && ['info', 'warning', 'error'].includes(d.level)) {
        vscode.postMessage({ type: 'toast', text: d.text.slice(0, 300), source: d.source.slice(0, 80), level: d.level });
      }
      return;
    }
    // A frame of this page (a chat): only to the area that made it, never taken as the extension.
    if (e.source && [...document.querySelectorAll('iframe')].some((f) => f.contentWindow === e.source)) { for (const fn of frameListeners) { try { fn(e); } catch (err) { console.error(err); } } return; }
    // The extension (through the webview's host page, of this page's own origin; never a frame's frame).
    if (e.source === window.top || e.origin !== location.origin) { return; }
    if (d.type === 'state') { state = d; draw(); tellFrame(); }
    if (d.type === 'panelMsg' && typeof d.panel === 'string' && panels[d.panel] && panels[d.panel].onMessage && shown.name === d.panel) { try { panels[d.panel].onMessage(d.msg); } catch (err) { console.error(err); } }
    if (d.type === 'areaMsg' && listeners[d.area]) { try { listeners[d.area](d.msg || {}); } catch (err) { console.error(err); } }
  });

  // Until the first state comes: grey blocks in Pano's shape.
  if (!root.firstChild) { root.replaceChildren(S.loading()); }

  // The frame may not be listening yet: say hello until it answers (a few seconds at most).
  let tries = 0;
  const hello = () => { if (frameSeen || tries++ > 20) { return; } toTop({ faustianShell: 'hello' }); setTimeout(hello, 250); };
  hello();
  vscode.postMessage({ type: 'ready' });
})();
