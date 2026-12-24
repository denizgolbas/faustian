// İşler, as drawn in docs/plans/redesign/7-isler.html: the jobs, a week of every job's runs, the
// chosen job's runs and its settings. The extension (shell/areas/isler.js) shapes the data and does
// the actions; this page only draws, with textContent, and posts the user's clicks.
(function () {
  'use strict';
  const S = window.FaustianShell;
  if (!S) { return; }
  const { el, logo } = S;
  const post = (msg) => S.post('isler', msg);

  function btn(text, cls, onClick, title) {
    const b = el('button', `btn sm ${cls || ''}`.trim(), text);
    b.type = 'button';
    if (title) { b.title = title; }
    if (onClick) { b.addEventListener('click', (e) => { e.stopPropagation(); b.disabled = true; onClick(); }); }
    return b;
  }
  function icon(tool) {
    const ic = el('div', 'ic');
    if (tool) { ic.append(logo(tool)); }
    return ic;
  }
  function chip(pre, b, s, tool) {
    const c = el('span', 'chip');
    if (tool) { c.append(logo(tool)); } else if (pre) { const i = typeof pre === 'string' && window.FaustianStates ? window.FaustianStates.icon(pre, 12) : null; c.append(...(i ? [i, document.createTextNode(' ')] : [document.createTextNode(`${pre} `)])); }
    c.append(el('b', null, b));
    if (s) { c.append(document.createTextNode(` · ${s}`)); }
    return c;
  }

  // --- the list on the left --------------------------------------------------------------------
  function jobRow(j, selected) {
    const row = el('div', `jb${j.id === selected ? ' on' : ''}${j.paused || j.invalid ? ' paused' : ''}`);
    row.tabIndex = 0;
    row.setAttribute('role', 'button');
    const mid = el('div', 'grow');
    mid.append(el('div', 'n ell', j.name), el('div', 's ell', j.sub));
    const nx = el('div', 'nx');
    const side = j.side || {};
    if (side.dot) { nx.append(el('span', `dot ${side.dot}`), el('small', null, side.small)); }
    else if (side.run) { nx.append(btn('Çalıştır', '', () => post({ op: 'run', job: j.id }))); }
    else if (side.paused) {
      if (j.invalid) { nx.append(el('span', 'tag err', 'HATA')); } else { const r = btn('‖', 'ghost resume', () => post({ op: 'resume', job: j.id }), 'Sürdür'); nx.append(r); }
    } else { nx.append(document.createTextNode(side.big || '')); nx.append(el('small', null, side.small || '')); }
    row.append(icon(j.tool), mid, nx);
    const pick = () => post({ op: 'select', job: j.id });
    row.addEventListener('click', pick);
    row.addEventListener('keydown', (e) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); pick(); } });
    return row;
  }

  function list(d) {
    const a = el('aside', 'panel i-list');
    const head = el('div', 'row i-lhead');
    head.append(el('span', 'h-label grow', 'İşler'), btn('+ Yeni iş', 'primary', () => post({ op: 'new' })));
    a.append(head);
    const box = el('div', 'i-jobs');
    for (const g of d.groups || []) {
      const lh = el('div', 'lh');
      lh.append(el('span', 'h-label grow', g.label));
      if (g.id !== 'manual') { lh.append(el('span', 'faint', String(g.jobs.length))); }
      box.append(lh);
      for (const j of g.jobs) { box.append(jobRow(j, d.selected)); }
    }
    if (!(d.groups || []).length) { box.append(el('div', 'empty i-none', d.error ? `İşlere ulaşılamadı: ${d.error}` : d.ready ? 'Henüz iş yok. Zamanlanmış ya da elle çalışan bir iş kur.' : 'İşler okunuyor…')); }
    a.append(box);
    if (d.pausedAll) {
      const all = el('div', 'i-paused');
      all.append(el('span', 'grow', 'Bütün işler duraklatıldı.'), btn('Sürdür', '', () => post({ op: 'resumeAll' })));
      a.append(all);
    }
    if (d.note) { a.append(el('div', 'i-note', d.note)); }
    return a;
  }

  // --- the middle: the job, the week, its runs ---------------------------------------------------
  function legend() {
    const l = el('span', 'row i-legend');
    for (const [k, t] of [['ok', 'sorunsuz'], ['you', 'seni bekledi'], ['bad', 'hata'], ['skip', 'atlandı'], ['next', 'sıradaki']]) {
      const s = el('span', 'row');
      s.append(el('i', `rn ${k}`), document.createTextNode(t));
      l.append(s);
    }
    return l;
  }

  function week(d) {
    const w = el('div', 'week');
    const h = el('div', 'wk-h');
    h.append(el('span'));
    for (const day of d.days) { h.append(el('span', day.today ? 'today' : '', day.label)); }
    w.append(h);
    for (const r of d.rows) {
      const row = el('div', `wk-r${r.sel ? ' sel' : ''}`);
      const name = el('span', null, r.name);
      name.title = r.name;
      name.addEventListener('click', () => post({ op: 'select', job: r.id }));
      row.append(name);
      r.cells.forEach((c, i) => {
        const cell = el('span', d.days[i] && d.days[i].today ? 'today' : '');
        for (const m of c.marks) {
          const mark = el('i', `rn ${m.k}${m.run ? ' click' : ''}`);
          if (m.run) { mark.title = 'Sohbeti aç'; mark.addEventListener('click', (e) => { e.stopPropagation(); post({ op: 'openRun', run: m.run }); }); }
          cell.append(mark);
        }
        if (c.more) { cell.append(el('span', 'tm', `+${c.more}`)); }
        if (c.t) { cell.append(el('span', 'tm', c.t)); }
        row.append(cell);
      });
      w.append(row);
    }
    if (!d.rows.length) { const e = el('div', 'wk-r'); e.append(el('span', 'faint', 'Bu hafta iş yok.')); w.append(e); }
    return w;
  }

  // Failed runs whose words were opened: kept while the page is drawn anew.
  const opened = new Set();
  function result(r) {
    const line = el('div', 'row');
    line.append(el('span', `tag ${r.tag[0]}`, r.tag[1]), el('span', 'ell', r.text));
    line.lastChild.title = r.text;
    if (!r.raw) { return [line]; }
    const more = el('button', 'i-more', opened.has(r.run) ? 'gizle' : 'ayrıntı');
    more.type = 'button';
    more.setAttribute('aria-expanded', String(opened.has(r.run)));
    line.append(more);
    const raw = el('div', 'i-raw', r.raw);
    raw.hidden = !opened.has(r.run);
    more.addEventListener('click', (e) => {
      e.stopPropagation();
      if (opened.has(r.run)) { opened.delete(r.run); } else { opened.add(r.run); }
      raw.hidden = !opened.has(r.run);
      more.textContent = opened.has(r.run) ? 'gizle' : 'ayrıntı';
      more.setAttribute('aria-expanded', String(opened.has(r.run)));
    });
    return [line, raw];
  }

  function runs(job) {
    const box = el('div', 'i-runs');
    const head = el('div', 'thead');
    for (const t of ['Ne zaman', 'Sonuç', 'Süre', 'Token', 'Maliyet', '']) { head.append(el('span', null, t)); }
    box.append(head);
    for (const r of job.runs) {
      const row = el('div', `rw${r.you ? ' you' : ''}`);
      const w = el('div', 'w');
      w.append(...result(r));
      row.append(el('span', 't', r.when), w, el('span', 'num', r.took), el('span', 'num', r.tokens), el('span', 'num', r.cost));
      if (r.balance) {
        // Out of balance: the way on, in one click (the account is picked in the editor).
        const two = el('span', 'row i-two');
        two.append(btn('Ücretsiz modelle devam et', '', () => post({ op: 'runFree', job: job.id }), 'İşi bir kez ücretsiz bir modelle yeniden çalıştır'), btn('Başka hesap seç', 'ghost', () => post({ op: 'runOther', job: job.id }), 'İşi bir kez başka bir hesapla çalıştır'));
        row.append(two);
      } else if (r.canOpen) {
        const open = btn(r.live ? 'Sohbeti aç' : 'Sohbet', r.live ? '' : 'ghost', () => post({ op: 'openRun', run: r.run }));
        if (r.live) {
          // A run going on can be stopped from here, as from the old Jobs view.
          const two = el('span', 'row i-two');
          two.append(btn('Durdur', 'ghost', () => post({ op: 'cancel', run: r.run }), 'Çalışmayı durdur'), open);
          row.append(two);
        } else { row.append(open); }
      } else { row.append(el('span')); }
      box.append(row);
      const p = job.permission;
      if (p && p.run === r.run) {
        const ask = el('div', 'ask');
        const g = el('span', 'grow');
        g.append(document.createTextNode(`${p.wants}: `), el('code', null, p.title));
        ask.append(g);
        const reject = p.options.find((o) => o.kind === 'reject_once');
        const allow = p.options.find((o) => o.kind === 'allow_once');
        if (reject) { ask.append(btn('Reddet', 'ghost', () => post({ op: 'decide', run: r.run, option: reject.id }))); }
        if (allow) { ask.append(btn('Bu sefer izin ver', '', () => post({ op: 'decide', run: r.run, option: allow.id }))); }
        if (allow && p.always) { ask.append(btn('Hep izin ver', '', () => post({ op: 'always', run: r.run }), `Bu işe eklenir, sonraki çalışmalarda sormaz: ${p.always.words}`)); }
        box.append(ask);
      }
    }
    if (!job.runs.length) { box.append(el('div', 'i-empty faint', 'Bu iş henüz hiç çalışmadı.')); }
    return box;
  }

  function center(d) {
    const c = el('section', 'panel i-cen');
    const job = d.job;
    if (!job) {
      const e = el('div', 'i-blank');
      e.append(el('h1', null, 'İşler'), el('p', 'faint', 'Bir iş, bir ajana verilen ve zamanında ya da elle çalışan bir görevdir. Faustian kapalıyken de çalışır.'), btn('+ Yeni iş', 'primary', () => post({ op: 'new' })));
      c.append(e);
      return c;
    }
    const ph = el('div', 'ph');
    const top = el('div', 'row');
    top.append(el('h1', 'grow ell', job.name));
    if (!job.invalid) {
      top.append(job.paused ? btn('Sürdür', 'ghost', () => post({ op: 'resume', job: job.id })) : btn('Duraklat', 'ghost', () => post({ op: 'pause', job: job.id })));
    }
    top.append(btn('Düzenle', '', () => post({ op: 'edit', job: job.id })));
    // Sil asks before it deletes (the extension's question); a cancelled question leaves the button usable.
    const del = btn('Sil', 'ghost', () => { post({ op: 'delete', job: job.id }); setTimeout(() => { del.disabled = false; }, 1500); }, 'İşi sil; çalışmalarının geçmişi kalır');
    top.append(del);
    if (!job.invalid) { top.append(btn('▶ Şimdi çalıştır', 'primary', () => post({ op: 'run', job: job.id }))); }
    ph.append(top);
    const meta = el('div', 'meta');
    const ch = job.chips;
    meta.append(chip('timer', ch.when.b, ch.when.s), chip('', ch.account.b, ch.account.s, ch.account.tool));
    if (ch.folder.b) { const f = chip('folder', ch.folder.b, ch.folder.s); f.title = ch.folder.full; meta.append(f); }
    meta.append(chip('', ch.count.b, ch.count.s));
    ph.append(meta);
    if (job.invalid) { for (const p of job.problems) { ph.append(el('div', 'i-problem', p)); } }
    c.append(ph);

    const s1 = el('div', 'i-sec');
    s1.append(el('h2', null, 'Bu hafta, bütün işler'), el('span', 'faint i-hint', '· her kare bir çalışma; tıkla, sohbeti açılsın'), el('span', 'grow'), legend());
    c.append(s1, week(d));
    const s2 = el('div', 'i-sec i-sec2');
    s2.append(el('h2', null, 'Çalışmalar'), el('span', 'faint i-hint', `· ${job.name}`));
    c.append(s2, runs(job));
    return c;
  }

  // --- the right: what it does, when, with which rights and limits -------------------------------
  function blk(title, ...kids) {
    const b = el('div', 'blk');
    b.append(el('h3', null, title), ...kids);
    return b;
  }
  function kv(pairs) {
    const k = el('div', 'kv');
    for (const [a, b] of pairs) { k.append(el('span', null, a), el('span', null, b)); }
    return k;
  }
  function right(d) {
    const a = el('aside', 'panel rp i-rp');
    const job = d.job;
    if (!job) { return a; }
    a.append(blk('Ne yapacak', el('div', 'prompt', job.prompt || 'Görev yazılmamış.')));
    const when = el('div', 'when');
    const clock = el('span', 'ember'); if (window.FaustianStates) { clock.append(window.FaustianStates.icon('timer', 13)); }
    when.append(clock, el('b', 'grow', job.when.long), el('span', 'faint', job.when.zone));
    const nexts = el('div', 'nexts');
    for (const n of job.when.nexts) { nexts.append(el('span', null, n)); }
    const pairs = [];
    if (job.when.missed) { pairs.push(['Uykuda kaçırırsa', job.when.missed]); }
    if (job.when.closed) { pairs.push(['Faustian kapalıyken', job.when.closed]); }
    pairs.push(['Hangi bilgisayarda', job.when.machine]);
    const k = kv(pairs);
    k.style.marginTop = '12px';
    a.append(blk('Ne zaman', when, ...(job.when.nexts.length ? [nexts] : []), k));
    const allow = el('div', 'al');
    for (const r of job.allow) { allow.append(el('span', 'y', r)); }
    if (!job.allow.length) { allow.append(el('span', 'faint', 'hiçbir şey')); }
    const perms = [allow];
    if (job.deny.length) {
      perms.push(el('div', 'h-label i-sub', 'Asla'));
      const deny = el('div', 'al');
      for (const r of job.deny) { deny.append(el('span', 'x', r)); }
      perms.push(deny);
    }
    if (job.asks.length) {
      // What it asks about: the kinds its rules leave out, the commands its runs asked for.
      perms.push(el('div', 'h-label i-sub', 'Sorar'));
      const asks = el('div', 'al');
      for (const r of job.asks) { asks.append(el('span', 'n', r)); }
      perms.push(asks);
    } else {
      perms.push(el('div', 'h-label i-sub', 'Geri kalanında'));
      const other = el('div', 'al');
      other.append(el('span', job.auto || job.otherwise === 'sorar' ? 'n' : 'x', job.auto ? (job.autoConfirmed ? 'kendisi onaylar' : 'onay bekliyor') : job.otherwise));
      perms.push(other);
    }
    a.append(blk('Sormadan yapabilecekleri', ...perms));
    a.append(blk('Sınırlar', kv(job.limits)));
    const fb = el('div', 'fbk');
    job.fallbacks.forEach((f, i) => {
      if (i) { fb.append(el('span', 'faint', '→')); }
      if (f.tool) { fb.append(logo(f.tool)); }
      fb.append(document.createTextNode(f.label));
    });
    fb.append(el('span', 'faint', '→'), document.createTextNode('çalışma atlanır'));
    const last = blk('Hesap dolarsa', fb, el('div', 'faint i-fbnote', job.fallbacks.length > 1 ? 'Sıradaki hesap da doluysa çalışma o sefer atlanır.' : 'Yedek hesap yok: hesap dolarsa çalışma o sefer atlanır.'));
    last.style.borderBottom = '0';
    a.append(last);
    return a;
  }

  // The page is drawn anew with every state: the scrolled parts keep where they were.
  const SCROLLED = ['.i-jobs', '.i-cen', '.i-rp'];
  S.register('isler', (d) => {
    const kept = SCROLLED.map((q) => { const e = document.querySelector(q); return e ? e.scrollTop : 0; });
    const main = el('div', 'i-main isler');
    main.append(list(d), center(d), right(d));
    requestAnimationFrame(() => SCROLLED.forEach((q, i) => { const e = main.querySelector(q); if (e && kept[i]) { e.scrollTop = kept[i]; } }));
    return main;
  });
})();
