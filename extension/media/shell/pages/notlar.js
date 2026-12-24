// Notes and memory (docs/plans/redesign/16-notlar.html): the list on the left, the open file in the
// middle (edit, preview, history), who reads it on the right. Data from shell/notes.js; files are
// named by ids only. The page keeps one element, so an edit in progress survives every redraw.
(function () {
  'use strict';
  const F = window.FaustianShell;
  const S = F.states;
  const { el, svg, logo, initials, since, hhmm } = F;
  const MAC = navigator.platform.startsWith('Mac');
  const post = (msg) => F.postPage('notlar', msg);
  const TYPE_TEXT = { rf: 'KAYNAK', pj: 'PROJE', fb: 'GERİ BİLDİRİM', us: 'KULLANICI' };
  const STATE = { old: ['old', 'ESKİ SÜRÜM'], ok: ['ok', 'GÜNCEL'], via: ['via', 'DOLAYLI'], no: ['no', 'OKUMAZ'] };

  /**
   * Unsaved changes would go: asked in the page (a webview's window.confirm answers false at once,
   * without showing anything, so the file never opened and Geri al never ran).
   */
  const loseEdits = (title) => S.confirm({ title, text: 'Kaydedilmemiş değişiklikler gidecek.', yes: { text: 'Değişiklikler gitsin', danger: true }, no: 'Vazgeç' });

  let root = null;
  let parts = null;
  let data = null;
  /** The file in the editor, as the user left it. */
  let doc = { id: null, mtime: 0, base: '', text: '' };
  let mode = 'edit';
  let query = '';
  /** The text sent to be saved, until the saved file comes back. */
  let saving = null;

  const dirty = () => doc.id && doc.text !== doc.base;
  const plural = (n, w) => `${n} ${w}`;
  const thousands = (n) => n >= 1000 ? `${(n / 1000).toFixed(1).replace('.', ',')} bin` : String(n);
  /** When, as a line's note says it: "3 dk önce", "dün", or the day. */
  const ago = (ms) => {
    if (!ms) { return ''; }
    const today = new Date(); today.setHours(0, 0, 0, 0);
    if (ms >= today.getTime()) { const s = since(ms); return s === 'şimdi' ? s : `${s} önce`; }
    if (ms >= today.getTime() - 86400000) { return 'dün'; }
    return new Date(ms).toLocaleDateString('tr', { day: 'numeric', month: 'short' });
  };

  function icon(item) {
    const i = el('span', `m-fi ${item.kind === 'claude' ? 'cl' : item.kind === 'agents' ? 'cx' : item.kind === 'gemini' ? 'gm' : item.kind === 'skill' ? 'sk' : item.kind === 'command' ? 'cm' : 'md'}`);
    if (item.kind === 'claude') { i.append(logo('claude')); } else if (item.kind === 'agents') { i.append(logo('codex')); } else if (item.kind === 'gemini') { i.append(logo('gemini')); } else if (item.kind === 'skill' || item.index) { i.append(S.icon(item.kind === 'skill' ? 'spark' : 'lines', 11)); } else { i.textContent = item.kind === 'command' ? '/' : 'md'; }
    return i;
  }

  function fileRow(item) {
    const r = el('button', `m-f${data.selected === item.id ? ' on' : ''}`);
    r.type = 'button';
    const nm = el('span', 'nm');
    nm.append(el('span', item.kind === 'skill' ? null : 'mono', item.name));
    if (item.index) { nm.append(el('span', 'faint', ' · dizin')); }
    r.append(icon(item), nm);
    if (item.type) { r.append(el('span', `m-ty ty-${item.type}`, TYPE_TEXT[item.type])); } else { r.append(el('span', 'x', data.selected === item.id && dirty() ? 'düzenleniyor' : item.kind === 'memory' ? '' : item.x || '')); }
    r.title = item.description || item.x || item.name;
    r.addEventListener('click', async () => {
      if (dirty() && doc.id !== item.id && !(await loseEdits('Bu dosya yine de açılsın mı?'))) { return; }
      post({ op: 'open', id: item.id });
    });
    return r;
  }

  function nav() {
    const box = el('aside', 'panel m-nav');
    const hd = el('div', 'row m-top');
    hd.append(el('span', 'h-label grow', 'Notlar ve hafıza'));
    box.append(hd);
    const scope = el('div', 'm-scope');
    for (const [id, text] of [['project', data.home || data.project || 'Proje'], ['general', 'Genel · bütün projeler']]) {
      const a = el('button', data.scope === id ? 'on' : null, text);
      a.type = 'button';
      if (id === 'project' && !data.home && !data.project) { a.disabled = true; a.title = 'Açık bir klasör yok'; }
      a.addEventListener('click', () => { if (data.scope !== id) { post({ op: 'scope', scope: id }); } });
      scope.append(a);
    }
    box.append(scope);
    const search = el('label', 'm-search');
    search.append(svg('svg', { width: 13, height: 13, viewBox: '0 0 24 24', fill: 'none', stroke: 'currentColor', 'stroke-width': 1.9, 'stroke-linecap': 'round' }, [svg('circle', { cx: 11, cy: 11, r: 7 }), svg('path', { d: 'M20 20l-4-4' })]));
    const input = el('input');
    input.placeholder = 'Notlarda ara…';
    input.value = query;
    input.setAttribute('aria-label', 'Notlarda ara');
    input.addEventListener('input', () => { query = input.value; drawList(); });
    search.append(input);
    box.append(search);
    const list = el('div', 'm-list');
    box.append(list);
    const nw = el('div', 'm-new');
    for (const [kind, text] of [['note', 'Not'], ['skill', 'Skill'], ['command', 'Komut']]) {
      const b = el('button', 'btn sm');
      b.type = 'button';
      b.append(S.icon('plus', 12), document.createTextNode(text));
      if (kind === 'note' && data.scope !== 'project') { b.disabled = true; b.title = 'Hafıza notu bir projenin'; }
      b.addEventListener('click', () => post({ op: 'new', kind }));
      nw.append(b);
    }
    box.append(nw);
    return { box, list };
  }

  function drawList() {
    const q = query.trim().toLocaleLowerCase('tr');
    const groups = data.groups.map((g) => ({ ...g, items: g.items.filter((i) => !q || `${i.name} ${i.description || ''} ${i.x || ''}`.toLocaleLowerCase('tr').includes(q)) }));
    const kids = [];
    for (const g of groups) {
      if (!g.items.length && (q || g.id !== 'instructions')) { continue; }
      const h = el('div', 'm-h', g.label);
      h.append(el('span', 'grow', g.note || ''));
      kids.push(h);
      if (!g.items.length) { kids.push(el('div', 'm-empty', data.scope === 'project' ? 'Bu projede talimat dosyası yok.' : 'Genel talimat dosyası yok.')); }
      for (const i of g.items) { kids.push(fileRow(i)); }
    }
    if (q && !kids.length) { kids.push(el('div', 'm-empty', 'Aranan bulunamadı.')); }
    parts.list.replaceChildren(...kids);
  }

  // --- the file ------------------------------------------------------------------------------
  /** Markdown, as drawn: headings, @imports, comments and `code`. */
  function highlight(line) {
    const out = [];
    if (/^#{1,6}\s/.test(line)) { out.push(el('span', 'hh', line)); return out; }
    const re = /(`[^`]*`|@[^\s]+|<!--.*?-->)/g;
    let at = 0;
    for (const m of line.matchAll(re)) {
      if (m.index > at) { out.push(document.createTextNode(line.slice(at, m.index))); }
      out.push(el('span', m[0][0] === '`' ? 'bt' : m[0][0] === '@' ? 'im' : 'cm2', m[0]));
      at = m.index + m[0].length;
    }
    if (at < line.length) { out.push(document.createTextNode(line.slice(at))); }
    return out;
  }

  function paintCode() {
    const lines = doc.text.split('\n');
    // The lines an open agent added, named at their end while they read as saved.
    const marks = new Map(data.file ? (data.file.marks || []).map((m) => [m.line, m]) : []);
    const saved = doc.base.split('\n');
    const rows = lines.map((line, i) => {
      const r = el('div');
      r.append(el('span', 'no', i + 1), ...highlight(line));
      if (line === '') { r.append(document.createTextNode('​')); }
      const m = marks.get(i + 1);
      if (m && line === saved[i]) { r.classList.add('ins'); r.append(el('span', 'm-by', `${m.name} · ${ago(m.time)}`)); }
      return r;
    });
    parts.hl.replaceChildren(...rows);
    parts.ta.style.height = `${lines.length * 22.5 + 16}px`;
    parts.lineInfo.textContent = `satır ${lines.length}`;
  }

  function preview() {
    const box = el('div', 'm-prev');
    let list = null;
    // A note's front matter (name, description, type) is shown as its fields, not as paragraphs.
    const fm = /^---\n([\s\S]*?)\n---\n?/.exec(doc.text);
    if (fm) {
      const dl = el('div', 'm-fm');
      for (const l of fm[1].split('\n')) { const m = /^(\w+):\s*(.*)$/.exec(l); if (m && m[2].trim()) { dl.append(el('div', null, `${m[1]}: ${m[2].trim()}`)); } }
      if (dl.children.length) { box.append(dl); }
    }
    for (const line of (fm ? doc.text.slice(fm[0].length) : doc.text).split('\n')) {
      const h = /^(#{1,6})\s+(.*)$/.exec(line);
      const li = /^\s*[-*]\s+(.*)$/.exec(line);
      if (!li) { list = null; }
      if (h) { box.append(el(`h${Math.min(4, h[1].length)}`, null, h[2])); continue; }
      if (li) { if (!list) { list = el('ul'); box.append(list); } const item = el('li'); item.append(...inline(li[1])); list.append(item); continue; }
      if (line.trim()) { const p = el('p'); p.append(...inline(line)); box.append(p); }
    }
    if (!box.children.length) { box.append(S.none('Boş dosya', 'p')); }
    return box;
  }
  function inline(text) {
    const out = [];
    let at = 0;
    for (const m of text.matchAll(/`([^`]*)`/g)) {
      if (m.index > at) { out.push(document.createTextNode(text.slice(at, m.index))); }
      out.push(el('code', null, m[1]));
      at = m.index + m[0].length;
    }
    if (at < text.length) { out.push(document.createTextNode(text.slice(at))); }
    return out;
  }

  function history() {
    const f = data.file;
    const box = el('div', 'm-hist');
    if (!f.tracked) { box.append(S.line('Bu dosya git\'te değil; geçmişi tutulmuyor.')); return box; }
    if (!f.history.length) { box.append(S.line('Henüz kaydedilmiş bir değişiklik yok.')); return box; }
    for (const h of f.history) {
      const r = el('div', 'm-hrow');
      r.append(el('span', 'mono faint', h.hash), el('span', 'grow ell', h.subject), el('span', 'faint', h.author), el('span', 'mono faint', `${new Date(h.time).toLocaleDateString('tr')} ${hhmm(h.time)}`));
      box.append(r);
    }
    return box;
  }

  function save(force) {
    if (!dirty() || !data.file || data.file.tooBig) { return; }
    saving = doc.text;
    post({ op: 'save', id: doc.id, text: doc.text, mtime: doc.mtime, ...(force === true ? { force: true } : {}) });
  }

  /** A save refused because the file changed on disk meanwhile: said, with both ways out. */
  function refusedStrip(f) {
    const strip = el('div', 'm-refused');
    if (!f.refused || !dirty()) { strip.hidden = true; return strip; }
    const anyway = el('button', 'btn sm', 'Yine de kaydet');
    anyway.type = 'button';
    anyway.addEventListener('click', () => { anyway.disabled = true; save(true); });
    const disk = el('button', 'btn sm ghost', 'Diskteki sürümü aç');
    disk.type = 'button';
    disk.addEventListener('click', () => { doc = { ...doc, mtime: f.mtime, base: f.text, text: f.text }; parts.ta.value = doc.text; post({ op: 'dropRefused' }); drawDoc(); });
    strip.append(el('span', 'grow', 'Kaydedilmedi: dosya sen düzenlerken diskte değişti.'), anyway, disk);
    return strip;
  }

  function docPanel() {
    const sec = el('section', 'panel m-doc');
    const dh = el('div', 'm-dh');
    const crumb = el('div', 'crumb');
    const row = el('div', 'row');
    const h1 = el('h1', 'grow');
    const title = el('span', 'ell');
    const unsaved = el('span', 'tag ember', 'KAYDEDİLMEDİ');
    h1.append(title, unsaved);
    const tabs = el('div', 'm-tabs');
    const tabBtns = {};
    for (const [id, text] of [['preview', 'Önizleme'], ['edit', 'Düzenle'], ['history', 'Geçmiş']]) {
      const b = el('button', null, text);
      b.type = 'button';
      b.addEventListener('click', () => { mode = id; drawDoc(); });
      tabBtns[id] = b;
      tabs.append(b);
    }
    const saveBtn = el('button', 'btn sm primary');
    saveBtn.type = 'button';
    saveBtn.append(document.createTextNode('Kaydet '), el('span', 'kbd-s', MAC ? '⌘S' : 'Ctrl+S'));
    saveBtn.addEventListener('click', () => save());
    row.append(h1, tabs, saveBtn);
    const meta = el('div', 'm-meta');
    dh.append(crumb, row, meta);
    const agent = el('div', 'm-agent');
    const ed = el('div', 'm-ed');
    const bar2 = el('div', 'bar2');
    const lineInfo = el('span', null, '');
    bar2.append(el('span', 'grow', 'Markdown · @ ile başka dosya içeri alınır'), lineInfo);
    const code = el('div', 'm-code');
    const hl = el('div', 'm-src');
    hl.setAttribute('aria-hidden', 'true');
    const ta = el('textarea', 'm-ta');
    ta.spellcheck = false;
    ta.setAttribute('wrap', 'off');
    ta.setAttribute('aria-label', 'Dosyanın içeriği');
    ta.addEventListener('input', () => { doc.text = ta.value; paintCode(); markDirty(); });
    ta.addEventListener('keydown', (e) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 's') { e.preventDefault(); save(); }
      if (e.key === 'Tab' && !e.shiftKey) { e.preventDefault(); ta.setRangeText('  ', ta.selectionStart, ta.selectionEnd, 'end'); ta.dispatchEvent(new Event('input')); }
    });
    code.append(hl, ta);
    const body = el('div', 'm-body');
    ed.append(bar2, code, body);
    sec.append(dh, agent, ed);
    return { sec, crumb, title, unsaved, tabBtns, saveBtn, meta, agent, ed, code, hl, ta, body, lineInfo };
  }

  function markDirty() {
    parts.d.unsaved.hidden = !dirty();
    parts.d.saveBtn.disabled = !dirty();
    const on = parts.list.querySelector('.m-f.on .x');
    if (on) { on.textContent = dirty() ? 'düzenleniyor' : ''; }
  }

  function drawDoc() {
    const d = parts.d;
    const f = data.file;
    if (!f) {
      d.crumb.replaceChildren(); d.title.textContent = ''; d.meta.replaceChildren(); d.agent.hidden = true;
      d.code.hidden = true; d.saveBtn.hidden = true;
      d.body.replaceChildren(S.tile({ tone: 'n', icon: 'lines', title: data.scope === 'project' ? 'Bu projede not yok' : 'Genel not yok', text: 'Ajanların her oturumda okuduğu talimatlar, Claude\'un hafızası, skill\'ler ve komutlar burada görünür.', actions: [{ icon: 'plus', text: 'Skill', onClick: () => post({ op: 'new', kind: 'skill' }) }, { icon: 'plus', text: 'Komut', ghost: true, onClick: () => post({ op: 'new', kind: 'command' }) }] }));
      return;
    }
    d.saveBtn.hidden = false;
    d.crumb.replaceChildren(...f.crumb.flatMap((c, i) => (i ? [el('span', null, '›'), el('span', null, c)] : [el('span', null, c)])));
    d.title.textContent = f.name;
    for (const [id, b] of Object.entries(d.tabBtns)) { b.classList.toggle('on', id === mode); }
    d.tabBtns.history.textContent = f.tracked && f.history.length ? `Geçmiş · ${f.history.length}` : 'Geçmiş';
    const chips = [el('span', 'chip', f.tracked ? 'git\'te · herkesle paylaşılır' : 'yalnız bu bilgisayarda')];
    for (const imp of f.imports.slice(0, 2)) { const c = el('span', 'chip'); const s = el('span'); s.append(el('b', null, imp), document.createTextNode("'yi içeri alıyor")); c.append(s); chips.push(c); }
    chips.push(el('span', 'chip', `${plural(f.lines, 'satır')} · ${thousands(f.tokens)} token`));
    d.meta.replaceChildren(...chips);
    // The last change an open agent made to this file.
    d.agent.hidden = !f.editedBy;
    if (f.editedBy) {
      const e = f.editedBy;
      const a = el('div', 'av sm', initials(e.name));
      a.style.setProperty('--c', e.color);
      const t = el('span', 'tool'); t.append(logo(e.logo || e.tool)); a.append(t);
      const g = el('div', 'grow');
      const who = el('button', 'm-who', e.name);
      who.type = 'button';
      who.title = 'Sohbete git';
      who.addEventListener('click', () => post({ op: 'openChat', chat: e.chat }));
      g.append(who, document.createTextNode(` ${ago(e.time)} bu dosyaya ${e.added > 0 ? `${e.added} satır ekledi` : 'dokundu'}`));
      if (e.said) { g.append(el('span', 'faint', ` · “${e.said}” dedikten sonra`)); }
      const keep = el('button', 'btn sm', 'Tut');
      keep.type = 'button';
      keep.title = 'Değişiklik kalsın; bu şerit kapanır';
      keep.addEventListener('click', () => { keep.disabled = true; post({ op: 'keep', chat: e.chat, call: e.call }); });
      const undo = el('button', 'btn sm ghost', 'Geri al');
      undo.type = 'button';
      undo.disabled = !e.undoable;
      undo.title = e.undoable ? 'Ajanın bu değişikliğini dosyadan geri al' : 'Dosya o değişiklikten sonra değişti; geri alınamaz';
      undo.addEventListener('click', async () => {
        if (dirty() && !(await loseEdits('Yine de geri alınsın mı?'))) { return; }
        undo.disabled = true;
        doc = { ...doc, text: doc.base };
        parts.ta.value = doc.text;
        post({ op: 'undo', id: f.id, chat: e.chat, call: e.call });
      });
      d.agent.replaceChildren(a, g, keep, undo);
    }
    const strip = refusedStrip(f);
    if (d.refused) { d.refused.replaceWith(strip); } else { d.agent.after(strip); }
    d.refused = strip;
    d.code.hidden = mode !== 'edit';
    d.ta.readOnly = !!f.tooBig;
    if (mode === 'edit') { d.body.replaceChildren(); paintCode(); }
    else if (mode === 'preview') { d.body.replaceChildren(preview()); }
    else { d.body.replaceChildren(history()); }
    d.ed.classList.toggle('code', mode === 'edit');
    markDirty();
  }

  // --- who reads it ----------------------------------------------------------------------------
  function readersPanel() {
    const f = data.file;
    const box = el('aside', 'panel m-rp');
    if (!f) { return box; }
    const tools = el('div', 'm-blk');
    tools.append(el('h3', null, 'Hangi araçlar okur'));
    const via = f.tools.some((t) => t.how === 'AGENTS.md');
    tools.append(el('div', 'd', via ? `${f.name}, AGENTS.md'yi içeri aldığı için kurallar iki yoldan da gider.` : f.kind === 'skill' ? 'Skill\'in adı ve tanımı her oturuma girer; içi gerektiğinde okunur.' : 'Oturum başında okunur.'));
    const grid = el('div', 'm-tools');
    for (const t of f.tools) {
      const c = el('div', `m-tool ${t.how === 'doğrudan' ? 'y' : t.how === 'okumaz' ? 'n' : 'v'}`);
      c.append(logo(t.tool), document.createTextNode(t.name), el('span', 'r', t.how));
      grid.append(c);
    }
    if (!f.tools.length) { grid.append(S.none('Hesap yok')); }
    tools.append(grid);
    const ag = el('div', 'm-blk');
    const h = el('h3', 'row');
    h.append(el('span', 'grow', 'Hangi ajanlar bunu okuyor'), el('span', 'faint m-cnt', `${data.project || 'genel'} · ${f.agents.length}`));
    ag.append(h, el('div', 'd m-gap', 'Oturum başında okunur. Çalışan ajan değişikliği kendiliğinden görmez.'));
    for (const a of f.agents) {
      const r = el('button', 'm-rd');
      r.type = 'button';
      const av = el('div', 'av sm', initials(a.name));
      av.style.setProperty('--c', a.color);
      const tl = el('span', 'tool'); tl.append(logo(a.tool)); av.append(tl);
      const g = el('div');
      g.append(el('div', 'n', a.name), el('div', 's', [a.sub, a.state === 'via' ? 'AGENTS.md üzerinden' : a.state === 'no' ? 'bu dosyayı bilmiyor' : a.startedAt ? `${since(a.startedAt)} önce okudu` : ''].filter(Boolean).join(' · ')));
      const [cls, text] = STATE[a.state];
      r.append(av, g, el('span', `m-st ${cls}`, text));
      r.addEventListener('click', () => post({ op: 'openChat', chat: a.id }));
      ag.append(r);
    }
    if (!f.agents.length) { ag.append(S.line('Bu projede açık ajan yok.')); }
    const cost = el('div', 'm-blk');
    cost.append(el('h3', null, 'Bağlam payı'));
    const total = f.cost.reduce((n, c) => n + c.tokens, 0);
    const row = el('div', 'm-cost');
    row.append(el('span', 'muted', 'Her oturumda giren talimat ve hafıza'), el('span', 'mono', `${thousands(total)} token`));
    const bar = el('div', 'm-ru');
    const scale = Math.max(total, 10000);
    for (const c of f.cost) { if (!c.tokens) { continue; } const i = el('i'); i.style.flex = String(c.tokens / scale); i.style.background = `var(${c.color})`; bar.append(i); }
    const rest = el('i'); rest.style.flex = String(Math.max(0, scale - total) / scale); rest.style.background = 'var(--bg4)'; bar.append(rest);
    const legend = el('div', 'm-leg');
    for (const c of f.cost) { const s = el('span'); const dot = el('i', 'dot'); dot.style.background = `var(${c.color})`; s.append(dot, document.createTextNode(c.label)); legend.append(s); }
    cost.append(row, bar, legend, el('div', 'd m-gap2', 'Skill\'in yalnız adı ve tek satırlık tanımı girer; içi gerektiğinde okunur.'));
    box.append(tools, ag, cost);
    return box;
  }

  function draw(d) {
    data = d;
    if (!root) {
      root = el('div', 'm-main');
      const n = nav();
      const dp = docPanel();
      parts = { nav: n.box, list: n.list, d: dp, hl: dp.hl, ta: dp.ta, lineInfo: dp.lineInfo, right: el('aside') };
      root.append(n.box, dp.sec, parts.right);
      parts.navKey = `${d.scope}:${d.project}:${d.home}`;
    } else if (parts.navKey !== `${d.scope}:${d.project}:${d.home}`) {
      // The search box keeps its focus across redraws; the list is drawn again below.
      const n = nav();
      root.replaceChild(n.box, parts.nav);
      parts.nav = n.box; parts.list = n.list; parts.navKey = `${d.scope}:${d.project}:${d.home}`;
    }
    // The file in the editor changes only when another file is opened, or it changed on disk and
    // was not being edited.
    const f = d.file;
    const next = f ? { id: f.id, mtime: f.mtime } : { id: null, mtime: 0 };
    if (next.id !== doc.id) {
      saving = null;
      doc = { id: next.id, mtime: next.mtime, base: f ? f.text : '', text: f ? f.text : '' };
      parts.ta.value = doc.text;
    } else if (f && saving !== null && f.refused) {
      saving = null;
    } else if (f && saving !== null && f.text === saving) {
      // Saved: the copy on disk is what was sent; typing since then stays unsaved.
      saving = null;
      doc = { ...doc, mtime: f.mtime, base: f.text };
    } else if (f && !dirty() && next.mtime !== doc.mtime) {
      doc = { id: next.id, mtime: next.mtime, base: f.text, text: f.text };
      parts.ta.value = doc.text;
    }
    drawList();
    drawDoc();
    const right = readersPanel();
    root.replaceChild(right, parts.right);
    parts.right = right;
    return root;
  }

  F.registerPage('notlar', draw);
})();
