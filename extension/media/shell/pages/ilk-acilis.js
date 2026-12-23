// The first start (docs/plans/redesign/11-ilk-acilis.html): what was found, the accounts, the first
// task, in three columns; the step in hand is lit, the next ones wait dimmed. Data from
// shell/welcome.js. The page keeps one element, so the task being typed survives redraws.
(function () {
  'use strict';
  const F = window.FaustianShell;
  const S = F.states;
  const { el, svg, logo } = F;
  const MAC = navigator.platform.startsWith('Mac');
  const post = (msg) => F.postPage('ilk-acilis', msg);

  let root = null;
  let cols = null;
  let data = null;
  let task = { text: '', account: null, folder: null, pair: false };
  /** The shell's state (for the logo's address). */
  let shellState = null;

  const ICONS = { tailscale: '⬡', projects: '▦' };
  function foundRow(r) {
    const row = el('div', 'w-fd');
    const ic = el('div', 'ic');
    if (r.kind === 'tool') { ic.append(logo(r.tool)); } else { ic.textContent = ICONS[r.kind] || '•'; ic.classList.add(r.kind); }
    const tx = el('div');
    tx.append(el('div', null, r.name), el('div', 's', r.sub));
    row.append(ic, tx);
    if (r.action) {
      const b = el('button', `btn sm${r.action.op === 'get' ? ' ghost' : ''}`, r.action.text);
      b.type = 'button';
      b.addEventListener('click', () => post({ op: r.action.op, account: r.action.account, tool: r.action.tool }));
      row.append(b);
    } else { row.append(el('span', r.ok ? 'ok' : 'faint', r.ok ? '✓' : '')); }
    return row;
  }

  function stepHead(n, title, sub, state) {
    const h = el('h2');
    h.append(el('span', `n ${state}`, state === 'done' ? '✓' : n), document.createTextNode(title));
    return [h, el('div', 'sub', sub)];
  }

  function foot(n) {
    const f = el('div', 'w-foot');
    if (data.step !== n) { return f; }
    if (n > 1) { const back = el('button', 'btn ghost', '‹ Geri'); back.type = 'button'; back.addEventListener('click', () => post({ op: 'step', step: n - 1 })); f.append(back); }
    f.append(el('span', 'grow'));
    const skip = el('button', 'btn ghost', 'Atla');
    skip.type = 'button';
    skip.addEventListener('click', () => post({ op: 'skip' }));
    f.append(skip);
    if (n < 3) {
      const next = el('button', 'btn primary', 'Devam');
      next.type = 'button';
      next.addEventListener('click', () => post({ op: 'step', step: n + 1 }));
      f.append(next);
    }
    return f;
  }

  function column(n, build) {
    const state = n < data.step ? 'done' : n === data.step ? 'on' : 'later';
    const c = el('section', `w-st ${state}`);
    c.addEventListener('click', () => { if (state === 'later' || state === 'done') { post({ op: 'step', step: n }); } }, true);
    build(c, state);
    return c;
  }

  function found(c, state) {
    c.append(...stepHead(1, 'Bu bilgisayarda bulduklarım', 'Hiçbir şey kurmadan, oturum açmadan baktım.', state));
    const list = el('div', 'w-list');
    for (const r of data.found) { list.append(foundRow(r)); }
    if (!data.found.length) { list.append(S.line('Bilinen bir ajan aracı bulamadım.')); }
    c.append(list);
    const f = foot(1);
    f.prepend(el('span', 'faint w-keys', 'Anahtarlar bu bilgisayardan çıkmaz.'));
    c.append(f);
  }

  function accounts(c, state) {
    c.append(...stepHead(2, 'Hesapların', 'Her ajan bir hesapla çalışır; hesabın rengi halkada ve grafiklerde görünür.', state));
    const signed = data.accounts.filter((a) => a.signedIn);
    const box = el('div', 'w-gb');
    const hd = el('div', 'row');
    hd.append(el('span', 'gt', 'BU BİLGİSAYAR'), el('b', 'grow', 'Bulunan hesaplar'), el('span', 'faint', `${signed.length} / ${data.accounts.length} oturum açık`));
    const acs = el('div', 'w-acs');
    for (const a of data.accounts) {
      const chip = el('span', `w-ac${a.signedIn ? '' : ' off'}`);
      const dot = el('i');
      if (a.color) { dot.style.background = a.color; } else { dot.style.background = 'var(--tx3)'; }
      chip.append(dot, logo(a.tool), document.createTextNode(`${a.toolName} ${a.label}`), el('small', null, a.signedIn ? a.plan : 'oturum yok'));
      if (!a.signedIn) { chip.title = 'Giriş yap'; chip.addEventListener('click', () => post({ op: 'signIn', account: a.id })); }
      acs.append(chip);
    }
    const add = el('button', 'w-ac add', '+ Hesap ekle');
    add.type = 'button';
    add.addEventListener('click', () => post({ op: 'add' }));
    acs.append(add);
    box.append(hd, acs);
    c.append(box);
    const why = el('div', 'w-why');
    why.append(el('b', null, 'Neden bunlar: '), document.createTextNode(signed.length ? 'oturumu açık hesaplar hemen kullanılır. Oturumu kapalı olana tıklayınca giriş yaparsın; bir hesabın işi başka hesaba kendiliğinden geçmez.' : 'henüz oturumu açık bir hesap yok. Bir hesaba tıklayıp giriş yap, ya da yeni hesap ekle.'));
    c.append(why, foot(2));
  }

  function first(c, state) {
    c.append(...stepHead(3, 'İlk ajanına iş ver', "Gerçek bir işle başla; Faustian'ı kullanırken öğrenirsin.", state));
    const signed = data.accounts.filter((a) => a.signedIn);
    if (!task.account || !signed.some((a) => a.id === task.account)) { task.account = signed.length ? signed[0].id : null; }
    if (!task.folder || !data.folders.some((f) => f.id === task.folder)) { task.folder = data.folders.length ? data.folders[0].id : null; }
    const cmp = el('div', 'w-cmp');
    const ta = el('textarea', 'tx');
    ta.placeholder = 'Ne yapsın?';
    ta.value = task.text;
    ta.rows = 2;
    ta.setAttribute('aria-label', 'İlk ajanın işi');
    const startBtn = el('button', 'btn primary');
    const can = () => !!(task.text.trim() && task.account);
    ta.addEventListener('input', () => { task.text = ta.value; startBtn.disabled = !can(); });
    ta.addEventListener('keydown', (e) => { if ((e.metaKey || e.ctrlKey) && e.key === 'Enter') { e.preventDefault(); start(); } });
    const ctl = el('div', 'ctl');
    const acc = data.accounts.find((a) => a.id === task.account);
    const accChip = el('button', 'chip');
    accChip.type = 'button';
    if (acc) { accChip.append(logo(acc.tool), el('b', null, `${acc.toolName.split(' ')[0]} ${acc.label}`)); } else { accChip.append(document.createTextNode('Hesap yok')); accChip.disabled = true; }
    accChip.title = 'Başka hesap';
    accChip.addEventListener('click', () => { const i = signed.findIndex((a) => a.id === task.account); if (signed.length) { task.account = signed[(i + 1) % signed.length].id; draw(data); } });
    const fold = data.folders.find((f) => f.id === task.folder);
    const foldChip = el('button', 'chip');
    foldChip.type = 'button';
    // A drawn folder: the emoji has no glyph in Linux's usual fonts.
    foldChip.append(svg('svg', { width: 12, height: 12, viewBox: '0 0 24 24', fill: 'none', stroke: 'currentColor', 'stroke-width': 1.8, 'stroke-linejoin': 'round' }, [svg('path', { d: 'M3 6.5A1.5 1.5 0 0 1 4.5 5h4.2l2 2.2h8.8A1.5 1.5 0 0 1 21 8.7v9.8a1.5 1.5 0 0 1-1.5 1.5h-15A1.5 1.5 0 0 1 3 18.5z' })]), el('b', null, fold ? fold.name : 'Ev klasörü'));
    foldChip.title = 'Başka klasör';
    foldChip.addEventListener('click', () => { const i = data.folders.findIndex((f) => f.id === task.folder); if (data.folders.length) { task.folder = data.folders[(i + 1) % data.folders.length].id; draw(data); } });
    ctl.append(accChip, foldChip);
    cmp.append(ta, ctl);
    c.append(cmp);
    const sug = el('div', 'w-sug');
    const name = fold ? fold.name : null;
    const ideas = name ? [[name, ' klasöründe testleri çalıştır, kırılanı düzelt'], [name, ' klasöründeki son değişiklikleri özetle'], [null, 'Bu klasörü bana anlat']] : [[null, 'Bu bilgisayardaki projelerimi bana anlat']];
    for (const [b, rest] of ideas) {
      const a = el('button', 'w-idea');
      a.type = 'button';
      const sp = el('span');
      if (b) { sp.append(el('b', null, b)); }
      sp.append(document.createTextNode(rest));
      a.append(document.createTextNode('✦ '), sp);
      a.addEventListener('click', () => { task.text = `${b || ''}${rest}`.trim(); ta.value = task.text; startBtn.disabled = !can(); ta.focus(); });
      sug.append(a);
    }
    c.append(sug);
    const opt = el('label', 'w-opt');
    const tog = el('input', 'w-tog');
    tog.type = 'checkbox';
    tog.checked = task.pair;
    tog.addEventListener('change', () => { task.pair = tog.checked; });
    const d = el('div');
    d.append(document.createTextNode('Telefonu eşleştir'), el('span', 'd', 'QR kodu · izinleri telefondan cevapla'));
    opt.append(tog, d);
    c.append(opt);
    const f = el('div', 'w-foot');
    f.append(el('span', 'grow'));
    if (data.step === 3) { const skip = el('button', 'btn ghost', 'Atla'); skip.type = 'button'; skip.addEventListener('click', () => post({ op: 'skip' })); f.append(skip); }
    startBtn.type = 'button';
    startBtn.append(document.createTextNode('Başlat '), el('span', 'kbd on-ember', MAC ? '⌘↵' : 'Ctrl+↵'));
    startBtn.disabled = !can();
    function start() { if (!can()) { return; } startBtn.disabled = true; post({ op: 'start', account: task.account, folder: task.folder, text: task.text, pair: task.pair }); }
    startBtn.addEventListener('click', start);
    f.append(startBtn);
    c.append(f);
  }

  function draw(d) {
    data = d;
    if (!root) {
      root = el('div', 'w-wrap');
      const hero = el('div', 'w-hero');
      const img = document.createElement('img');
      const base = (shellState && shellState.logoBase) || '';
      img.src = base.replace(/tools\/$/, 'shell/faustian.svg');
      img.alt = '';
      hero.append(img, el('h1', null, "Faustian'a hoş geldin"), el('p', null, 'Ajanlarını, hesaplarını ve bilgisayarlarını tek yerden yönet. Bir dakika sürer, hepsi sonra değişebilir.'));
      const steps = el('div', 'w-steps');
      cols = el('div', 'w-cols');
      root.append(hero, steps, cols);
      root.steps = steps;
      root.hero = hero;
    }
    root.steps.replaceChildren(...['Bulduklarım', 'Hesaplar', 'İlk iş'].map((t, i) => {
      const n = i + 1;
      const s = el('button', n < d.step ? 'done' : n === d.step ? 'on' : null);
      s.type = 'button';
      s.append(el('b', null, n < d.step ? '✓' : n), document.createTextNode(t));
      s.addEventListener('click', () => post({ op: 'step', step: n }));
      return s;
    }));
    // The column being typed in is kept while its step stays.
    const focused = document.activeElement && cols.contains(document.activeElement) && document.activeElement.tagName === 'TEXTAREA';
    const kids = [column(1, found), column(2, accounts), focused ? null : column(3, first)];
    kids.forEach((k, i) => { if (!k) { return; } if (cols.children[i]) { cols.replaceChild(k, cols.children[i]); } else { cols.append(k); } });
    return root;
  }

  F.registerPage('ilk-acilis', (d, s) => { shellState = s; return draw(d); });
})();
