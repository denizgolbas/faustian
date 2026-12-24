// ⌘K, the command bar, as drawn in docs/plans/redesign/14-komut.html: one sentence is searched for
// and can be given to a new agent as its task. The extension (shell/panels/command.js) searches;
// this page draws, keeps what is typed and which row is picked, and sends back only row refs.
(function () {
  'use strict';
  const S = window.FaustianShell;
  const { el, svg } = S;
  const NAME = 'command';
  const post = (msg) => S.postPanel(NAME, msg);

  const foldChar = (ch) => { const l = ch.toLocaleLowerCase('tr'); const b = l.normalize('NFD')[0] || l; return b === 'ı' ? 'i' : b.length === 1 ? b : ch; };
  /** The text with the searched words marked (14-komut: <mark>), built with text nodes only. */
  function marked(text, marks, cls) {
    const box = el('span', cls);
    const chars = Array.from(String(text || ''));
    const folded = chars.map(foldChar).join('');
    const on = new Array(chars.length).fill(false);
    for (const m of marks || []) {
      if (!m) { continue; }
      let i = folded.indexOf(m);
      while (i >= 0) { for (let k = i; k < i + m.length && k < on.length; k++) { on[k] = true; } i = folded.indexOf(m, i + m.length); }
    }
    let run = '';
    let runOn = false;
    const flush = () => { if (!run) { return; } box.append(runOn ? el('mark', null, run) : document.createTextNode(run)); run = ''; };
    chars.forEach((ch, i) => { if (on[i] !== runOn) { flush(); runOn = on[i]; } run += ch; });
    flush();
    return box;
  }

  const ICON = {
    chat: () => [svg('path', { d: 'M21 12a8 8 0 0 1-11.6 7.1L4 20l1-4.6A8 8 0 1 1 21 12z' })],
    file: () => [svg('path', { d: 'M14 3H7a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V8z' }), svg('path', { d: 'M14 3v5h5' })],
    command: () => [svg('path', { d: 'M5 7l5 5-5 5M12 17h7' })],
    area: () => [svg('rect', { x: 3, y: 3, width: 7, height: 7, rx: 1.5 }), svg('rect', { x: 14, y: 3, width: 7, height: 7, rx: 1.5 }), svg('rect', { x: 3, y: 14, width: 7, height: 7, rx: 1.5 }), svg('rect', { x: 14, y: 14, width: 7, height: 7, rx: 1.5 })],
    project: () => [svg('rect', { x: 3, y: 3, width: 6, height: 5, rx: 1 }), svg('rect', { x: 13, y: 10, width: 8, height: 5, rx: 1 }), svg('rect', { x: 13, y: 17, width: 8, height: 5, rx: 1 }), svg('path', { d: 'M6 8v12h7M6 12h7' })],
    folder: () => [svg('path', { d: 'M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z' })],
    job: () => [svg('circle', { cx: 12, cy: 12, r: 9 }), svg('polyline', { points: '12 7 12 12 15 14' })],
  };
  const icon = (kind) => {
    const box = el('div', `k-ico k-ico-${kind}`);
    box.append(svg('svg', { viewBox: '0 0 24 24', fill: 'none', stroke: 'currentColor', 'stroke-width': 1.8, 'stroke-linecap': 'round', 'stroke-linejoin': 'round' }, (ICON[kind] || ICON.command)()));
    return box;
  };
  const kbd = (t) => el('span', 'kbd', t);

  // What is kept while the bar is open: the parts drawn once, what is typed, the results, the pick.
  let ui = null;
  let data = null;
  let results = { groups: [], marks: [] };
  let seq = 0;
  let pick = 0;
  let scope = '';
  let account = null;
  let folder = null;
  let timer = null;

  const text = () => (ui ? ui.input.value : '');
  const giving = () => { const q = text().trim(); return q.length >= 3 && !q.startsWith('>') && !q.startsWith('@'); };
  const usable = () => (data ? data.accounts.filter((a) => a.signedIn) : []);
  const chosen = () => usable().find((a) => a.id === account && !a.full) || null;

  /** The rows that can be picked, in order: the "give" row first when there is a sentence. */
  function rows() {
    const out = [];
    if (giving()) { out.push({ give: true }); }
    for (const g of shownGroups()) { for (const it of g.items) { out.push(it); } }
    return out;
  }
  const shownGroups = () => results.groups.filter((g) => !scope || g.key === scope);

  function search() {
    clearTimeout(timer);
    timer = setTimeout(() => { seq += 1; post({ op: 'search', q: text(), seq }); }, 60);
  }

  function build() {
    const root = el('div', 'k-root');
    const scrim = el('div', 'k-scrim');
    scrim.addEventListener('mousedown', () => S.closePanel());
    const pal = el('div', 'k-pal');
    pal.setAttribute('role', 'dialog');
    pal.setAttribute('aria-label', 'Komut ve arama');
    const top = el('div', 'k-in');
    const input = el('input', 'tx');
    input.type = 'text';
    input.placeholder = 'Bir ajana iş ver, bir sohbet, dosya ya da komut ara…';
    input.setAttribute('aria-label', 'Ara ya da iş ver');
    input.spellcheck = false;
    input.addEventListener('input', () => { pick = 0; search(); drawList(); drawPreview(); });
    input.addEventListener('keydown', onKey);
    top.append(el('span', 'sp', '✦'), input, kbd('esc'));
    const scopes = el('div', 'k-scope');
    const body = el('div', 'k-body');
    const list = el('div', 'k-list');
    list.setAttribute('role', 'listbox');
    const preview = el('div', 'k-pv');
    body.append(list, preview);
    const foot = el('div', 'k-foot');
    const mac = !data || data.mac !== false;
    const key = (k, t) => { const s = el('span'); for (const x of [].concat(k)) { s.append(kbd(x)); } s.append(document.createTextNode(` ${t}`)); return s; };
    foot.append(key(['↑', '↓'], 'gez'), key('↵', 'aç ya da ver'), key('⇥', 'hesap'), key(mac ? '⌘1–4' : 'Ctrl+1–4', 'bölüme atla'), key('>', 'yalnız komutlar'), key('@', 'yalnız ajanlar'), el('span', 'grow'), key('esc', 'kapat'));
    pal.append(top, scopes, body, foot);
    root.append(scrim, pal);
    ui = { root, input, scopes, list, preview };
    setTimeout(() => input.focus(), 0);
    return root;
  }

  function onKey(e) {
    const all = rows();
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      if (!all.length) { return; }
      pick = (pick + (e.key === 'ArrowDown' ? 1 : all.length - 1)) % all.length;
      drawList(); drawPreview();
      return;
    }
    if (e.key === 'Tab') {
      // ⇥ moves to the next account that has room.
      e.preventDefault();
      const ok = usable().filter((a) => !a.full);
      if (!ok.length) { return; }
      const i = ok.findIndex((a) => a.id === account);
      account = ok[(i + (e.shiftKey ? ok.length - 1 : 1)) % ok.length].id;
      drawList(); drawPreview();
      return;
    }
    if ((e.metaKey || e.ctrlKey) && /^[1-6]$/.test(e.key)) {
      e.preventDefault();
      const g = shownGroups()[Number(e.key) - 1];
      if (!g) { return; }
      const first = rows().findIndex((r) => r === g.items[0]);
      if (first >= 0) { pick = first; drawList(); drawPreview(); }
      return;
    }
    if (e.key === 'Enter') {
      e.preventDefault();
      act(all[pick]);
    }
  }

  function act(row) {
    if (!row) { return; }
    if (row.give) {
      const a = chosen();
      if (!a) { return; }
      post({ op: 'give', text: text().trim(), account: a.id });
      return;
    }
    post({ op: 'open', ref: row.ref });
  }

  function drawScopes() {
    const box = ui.scopes;
    box.replaceChildren();
    const tab = (key, label, n) => {
      const a = el('button', `k-tab${scope === key ? ' on' : ''}`);
      a.type = 'button';
      a.append(document.createTextNode(label));
      if (n) { a.append(el('em', null, n)); }
      a.addEventListener('click', () => { scope = scope === key ? '' : key; pick = 0; drawScopes(); drawList(); drawPreview(); ui.input.focus(); });
      return a;
    };
    box.append(tab('', 'Hepsi'));
    for (const g of results.groups) { box.append(tab(g.key, g.title, g.count)); }
    const hint = el('span', 'k-hint', 'yazdığın cümle hem aranıyor hem iş olarak verilebilir');
    box.append(el('span', 'grow'), hint);
  }

  function giveCard(on) {
    const card = el('div', `k-give${on ? ' on' : ''}`);
    const h = el('div', 'h');
    h.append(el('span', 'ic', '✦'), el('b', 'grow', 'Yeni bir ajana iş olarak ver'));
    const sw = el('span', 'k-key');
    sw.append(kbd('⇥'), document.createTextNode(' hesap değiştir'));
    h.append(sw, kbd('↵'));
    const where = [data.folder.name || 'serbest alan', `bu ${data.here}`];
    const q = el('div', 'q', `“${text().trim()}” · ${where.join(' · ')}`);
    const accs = el('div', 'k-accs');
    for (const a of usable()) {
      const chip = el('button', `k-acc${a.id === account && !a.full ? ' on' : ''}${a.full ? ' full' : ''}`);
      chip.type = 'button';
      if (a.color) { chip.style.setProperty('--c', a.color); }
      chip.disabled = a.full;
      chip.append(S.logo(a.tool), document.createTextNode(a.label === 'Varsayılan' || a.label === 'Default' ? a.toolName : `${shortTool(a)} · ${a.label}`), el('span', 'u', a.full ? 'dolu' : a.read === false ? '—' : `%${a.used}`));
      chip.addEventListener('click', (e) => { e.stopPropagation(); account = a.id; drawList(); drawPreview(); ui.input.focus(); });
      accs.append(chip);
    }
    if (!usable().length) { accs.append(el('span', 'faint', 'Oturumu açık hesap yok: Hesaplar’dan giriş yap.')); }
    card.append(h, q, accs);
    card.addEventListener('click', () => { pick = 0; act({ give: true }); });
    return card;
  }
  const shortTool = (a) => (a.tool === 'claude' ? 'Claude' : a.toolName);

  function drawList() {
    const list = ui.list;
    list.replaceChildren();
    const all = rows();
    if (pick >= all.length) { pick = Math.max(0, all.length - 1); }
    let index = 0;
    if (giving()) { list.append(giveCard(pick === 0)); index = 1; }
    const mac = data.mac !== false;
    shownGroups().forEach((g, gi) => {
      const head = el('div', 'k-grp');
      head.append(el('span', null, g.title), el('span', null, gi < 6 ? `${mac ? '⌘' : 'Ctrl+'}${gi + 1}` : ''));
      list.append(head);
      for (const it of g.items) {
        const i = index++;
        const row = el('div', `k-it${i === pick ? ' on' : ''}`);
        row.setAttribute('role', 'option');
        row.setAttribute('aria-selected', i === pick ? 'true' : 'false');
        row.append(it.av ? S.av({ ...it.av, name: it.av.name || it.title }) : icon(it.kind));
        if (it.av) { row.firstChild.classList.add('sm'); }
        const mid = el('div', 'k-mid');
        mid.append(marked(it.title, results.marks, `t${it.mono ? ' mono' : ''}`), marked(it.sub, results.marks, 's'));
        const right = el('div', 'r');
        if (it.tag) { right.append(el('span', `tag ${it.tag === 'HATA' ? 'err' : 'wait'}`, it.tag)); }
        if (it.right) { right.append(it.kbd ? kbd(it.right) : el('span', null, it.right)); }
        row.append(mid, right);
        row.addEventListener('mousemove', () => { if (pick !== i) { pick = i; for (const x of list.querySelectorAll('.k-it.on, .k-give.on')) { x.classList.remove('on'); } row.classList.add('on'); drawPreview(); } });
        row.addEventListener('click', () => act(it));
        list.append(row);
      }
    });
    if (!all.length) {
      list.append(el('div', 'k-empty', text().trim() ? 'Bir şey bulunamadı.' : 'Yaz: bir ajan, sohbet, dosya, komut, proje ya da iş. Bir cümle yazarsan yeni bir ajana iş olarak da verebilirsin.'));
    }
    const on = list.querySelector('.on');
    if (on && on.scrollIntoView) { on.scrollIntoView({ block: 'nearest' }); }
  }

  const ROW_STEP = {
    agent: ['Ajanın sohbeti açılır', 'Ajanlar alanında; izin bekliyorsa oradan verirsin'],
    chat: ['Sohbet kaldığı yerden sürer', 'Hesabıyla yeniden açılır, eski mesajlar gelir'],
    file: ['Dosya Kod’da açılır', 'Editörde, sekme olarak'],
    command: ['Komut çalışır', 'Faustian komutu, sorduğu bir şey olursa sorar'],
    area: ['Alana geçilir', 'Pencere o alanı gösterir'],
    project: ['Projeler açılır', 'Projenin ağacı ve seni bekleyen öğeler'],
    folder: ['İş bu klasörde verilir', 'Yeni ajan bu klasörde çalışır; cümleni yaz ve ↵'],
    job: ['İşler açılır', 'İşin ayarları ve çalışmaları'],
  };

  function step(n, title, sub, done) {
    const s = el('div', `k-step${done ? ' done' : ''}`);
    const box = el('div');
    box.append(el('div', 't', title));
    if (sub) { box.append(el('div', 's', sub)); }
    s.append(el('span', 'n', n), box);
    return s;
  }

  function drawPreview() {
    const pv = ui.preview;
    pv.replaceChildren();
    const row = rows()[pick];
    pv.append(el('h3', null, '↵ ile ne olacak'));
    const flow = el('div', 'k-flow');
    pv.append(flow);
    if (!row || !row.give) {
      if (!row) { flow.append(step(1, 'Bir şey seç ya da bir cümle yaz', 'Cümle yeni bir ajana iş olarak verilebilir', false)); return; }
      const [t, s] = ROW_STEP[row.kind] || ['Açılır', ''];
      flow.append(step(1, t, s, true), step(2, 'Pencere kapanır', 'Esc ile hiçbir şey yapmadan kapanır', false));
      return;
    }
    const a = chosen();
    flow.append(
      step(1, 'Cümle ajanın ilk mesajı olur', 'Yazdığın gibi gider', true),
      step(2, 'Seçili hesapla yeni ajan açılır', a ? `${a.name}${a.plan ? ` · ${a.plan}` : ''} · hesap şu an %${a.used} dolu` : 'Önce bir hesap seç', !!a),
      step(3, 'Bulunduğun projede çalışır', data.folder.name ? `${data.folder.name} · ${data.folder.shown}` : 'serbest alan · ev klasörün', false),
      step(4, 'Pencere kapanır, sen kaldığın yerdesin', 'Ajan Pano’da “çalışıyor” olarak görünür; izin isterse zil çalar', false),
    );
    if (a) {
      const nw = el('div', 'k-newav');
      const name = data.nextName || 'Yeni ajan';
      const info = el('div', 'grow');
      info.append(el('div', 'nm', name), el('div', 'faint sm', ['yeni ajan', a.name, data.folder.name].filter(Boolean).join(' · ')));
      nw.append(S.av({ name, tool: a.tool, color: a.color }), info, el('span', 'tag ember', 'YENİ'));
      pv.append(nw);
    }
    const kv = el('div', 'k-kv');
    const accLine = el('span', 'row');
    if (a) { const d = el('span', 'dot'); d.style.background = a.color || 'var(--ember)'; accLine.append(d, document.createTextNode(a.name), el('span', 'faint', ' · ⇥ ile değişir')); } else { accLine.textContent = '—'; }
    const proj = el('span');
    proj.append(document.createTextNode(data.folder.name || 'serbest alan'), el('span', 'faint', data.folder.name ? ' · bulunduğun yer' : ' · proje yok'));
    kv.append(el('span', null, 'Hesap'), accLine, el('span', null, 'Proje'), proj, el('span', null, 'Bilgisayar'), el('span', null, `Bu bilgisayar · ${data.here}`));
    pv.append(kv);
    pv.append(el('div', 'k-note', data.remembered ? 'Hesap seçimini hatırlar: bu projede yine bu hesap seçili geldi. Dolu hesaplar soluk görünür ve seçilemez.' : 'Hesap seçimini hatırlar: aynı projede bir dahaki sefere yine bu hesap seçili gelir. Dolu hesaplar soluk görünür ve seçilemez.'));
  }

  function fresh(d) {
    data = d;
    if (folder) { data = { ...data, folder }; }
    if (!account || !usable().some((a) => a.id === account && !a.full)) { account = d.chosen; }
  }

  S.registerPanel(NAME, {
    kind: 'overlay',
    draw(d) {
      // A new opening: everything from the start.
      results = { groups: [], marks: [] }; pick = 0; scope = ''; account = null; folder = null;
      fresh(d);
      const root = build();
      // ⌘⇧P or F1: the bar opens on its commands, as the editor's palette does.
      if (d && d.mode === 'commands') { ui.input.value = '>'; }
      drawScopes(); drawList(); drawPreview();
      search();
      return root;
    },
    update(d) {
      if (!ui || !ui.root.isConnected) { return false; }
      fresh(d);
      if (giving()) { drawList(); drawPreview(); }
      return true;
    },
    onMessage(m) {
      if (!m || !ui) { return; }
      if (m.op === 'ready') { search(); return; }
      if (m.op === 'folder' && m.folder) { folder = m.folder; data = { ...data, folder, remembered: !!m.remembered }; if (m.chosen) { account = m.chosen; } pick = 0; drawList(); drawPreview(); ui.input.focus(); return; }
      if (m.op === 'results' && m.seq === seq) {
        results = { groups: Array.isArray(m.groups) ? m.groups : [], marks: Array.isArray(m.marks) ? m.marks : [] };
        drawScopes(); drawList(); drawPreview();
      }
    },
  });
})();
