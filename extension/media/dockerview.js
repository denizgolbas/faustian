// Docker's cards in the preview panel: a container's or a project's logs (followed, searchable,
// filtered by service and stream), a compose command's output, and a container's inspect view with
// environment values hidden until Show Values. previewview.js hands these cards to this file.
(function () {
  const STR = window.STR || {};
  const T = (key, ...args) => args.reduce((s, a, i) => s.split(`{${i}}`).join(String(a)), STR[key] ?? key);
  const esc = (s) => String(s ?? '').replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
  const COLORS = ['#4fc1ff', '#c586c0', '#dcdcaa', '#4ec9b0', '#ce9178', '#9cdcfe', '#e5c07b', '#b5cea8', '#f48771', '#d7ba7d'];
  const KEEP = 5000;

  // The stylesheet sits beside this script.
  const me = document.currentScript && document.currentScript.src;
  if (me) { const link = document.createElement('link'); link.rel = 'stylesheet'; link.href = me.replace(/dockerview\.js(\?.*)?$/, 'dockerview.css'); document.head.append(link); }

  /** The card shown: its lines and the choices made in it. */
  let v = null;
  let api = null;

  const owns = (kind) => kind === 'dockerLog' || kind === 'dockerInspect';

  function card(d) {
    const label = d.kind === 'inspect' ? T('dkInspect') : d.kind === 'task' ? T('dkTask') : T('dkLogs');
    const dot = d.state === 'running' ? 'run' : d.state === 'failed' ? 'bad' : 'ok';
    return `<div class="card dkcard" data-file="${esc(d.key)}"><button class="dkx" data-dkclose="${esc(d.key)}" title="${esc(T('sClose'))}">×</button><div class="thumb sub-thumb"><span class="sdot ${dot}"></span><b>${esc(label)}</b><small>${esc(d.sub || '')}</small></div><div class="cap">${esc(d.title)}</div></div>`;
  }

  // ---- ANSI colours: SGR codes become spans; other escape codes are dropped.
  const ANSI = { 30: '#5c5c5c', 31: '#f14c4c', 32: '#23d18b', 33: '#f5f543', 34: '#3b8eea', 35: '#d670d6', 36: '#29b8db', 37: '#e5e5e5', 90: '#767676', 91: '#f14c4c', 92: '#23d18b', 93: '#f5f543', 94: '#3b8eea', 95: '#d670d6', 96: '#29b8db', 97: '#ffffff' };
  function segments(text) {
    const out = [];
    let color = '';
    let bold = false;
    let at = 0;
    const re = /\x1b\[([\d;]*)([A-Za-z])/g;
    let m;
    while ((m = re.exec(text))) {
      if (m.index > at) { out.push({ text: text.slice(at, m.index), color, bold }); }
      at = re.lastIndex;
      if (m[2] !== 'm') { continue; }
      for (const code of (m[1] || '0').split(';').map(Number)) {
        if (code === 0) { color = ''; bold = false; }
        else if (code === 1) { bold = true; }
        else if (code === 22) { bold = false; }
        else if (code === 39) { color = ''; }
        else if (ANSI[code]) { color = ANSI[code]; }
      }
    }
    if (at < text.length) { out.push({ text: text.slice(at), color, bold }); }
    return out;
  }
  const plain = (text) => String(text).replace(/\x1b\[[\d;]*[A-Za-z]/g, '');

  /** A test for the search box: plain text (case ignored) or /a regular expression/. */
  function searcher(q) {
    if (!q) { return null; }
    const m = /^\/(.+)\/([imsu]*)$/.exec(q);
    if (m) { try { return new RegExp(m[1], `${m[2]}g`); } catch { /* as text */ } }
    return new RegExp(q.replace(/[.*+?^${}()|[\]\\]/g, '\\$&'), 'gi');
  }
  const matches = (rx, text) => { rx.lastIndex = 0; return rx.test(text); };

  /** Text with the search's matches marked; the pieces are escaped one by one. */
  function marked(text, rx) {
    if (!rx) { return esc(text); }
    let out = '';
    let at = 0;
    let m;
    rx.lastIndex = 0;
    while ((m = rx.exec(text))) {
      if (!m[0].length) { rx.lastIndex += 1; continue; }
      out += `${esc(text.slice(at, m.index))}<mark>${esc(m[0])}</mark>`;
      at = m.index + m[0].length;
    }
    return out + esc(text.slice(at));
  }

  function textHtml(text, rx) {
    return segments(text).map((s) => {
      const h = marked(s.text, rx);
      return s.color || s.bold ? `<span style="${s.color ? `color:${s.color};` : ''}${s.bold ? 'font-weight:600' : ''}">${h}</span>` : h;
    }).join('');
  }

  const clock = (t) => { if (!t) { return ''; } const d = new Date(t); return `${String(d.getHours()).padStart(2, '0')}:${String(d.getMinutes()).padStart(2, '0')}:${String(d.getSeconds()).padStart(2, '0')}.${String(d.getMilliseconds()).padStart(3, '0')}`; };

  /** Lines arrive as [time, 'e' for stderr, service index, text]. */
  function shown(l) {
    if (v.err && l[1] !== 'e') { return false; }
    if (v.hidden.size && v.hidden.has(l[2])) { return false; }
    if (v.filter && v.rx && !matches(v.rx, plain(l[3]))) { return false; }
    return true;
  }

  function lineHtml(l) {
    const svc = v.services.length > 1 ? `<span class="sv" style="color:${COLORS[l[2] % COLORS.length]}">${esc(v.services[l[2]] || '')}</span>` : '';
    return `<div class="ln${l[1] === 'e' ? ' err' : ''}"><span class="tm">${clock(l[0])}</span>${svc}<span class="tx">${textHtml(l[3], v.rx)}</span></div>`;
  }

  function lineText(l) { return `${clock(l[0])} ${v.services.length > 1 ? (v.services[l[2]] || '') + ' ' : ''}${l[1] === 'e' ? '[stderr] ' : ''}${plain(l[3])}`; }

  function redraw() {
    const box = v.root.querySelector('.dklines');
    const list = v.lines.filter(shown);
    box.innerHTML = list.length ? list.map(lineHtml).join('') : `<div class="dkempty">${esc(T(v.lines.length ? 'dkNoMatch' : 'dkNoLines'))}</div>`;
    v.count.textContent = v.rx ? T('dkMatches', v.lines.filter((l) => matches(v.rx, plain(l[3]))).length) : T('dkLineCount', v.lines.length);
    box.scrollTop = box.scrollHeight;
    v.fresh = 0;
    v.root.querySelector('.dknew').hidden = true;
  }

  function append(lines) {
    if (!lines.length) { return; }
    v.lines.push(...lines);
    const dropped = Math.max(0, v.lines.length - KEEP);
    if (dropped) { v.lines.splice(0, dropped); }
    const box = v.root.querySelector('.dklines');
    const atBottom = box.scrollHeight - box.scrollTop - box.clientHeight < 40;
    const empty = box.querySelector('.dkempty');
    const add = lines.filter(shown);
    if (add.length) {
      if (empty) { empty.remove(); }
      box.insertAdjacentHTML('beforeend', add.map(lineHtml).join(''));
      while (box.childElementCount > KEEP) { box.firstElementChild.remove(); }
    }
    v.count.textContent = v.rx ? T('dkMatches', v.lines.filter((l) => matches(v.rx, plain(l[3]))).length) : T('dkLineCount', v.lines.length);
    // Following: new lines come into sight unless the user scrolled up to read.
    if (atBottom) { box.scrollTop = box.scrollHeight; }
    else if (add.length) { v.fresh += add.length; const b = v.root.querySelector('.dknew'); b.hidden = false; b.textContent = T('dkNewLines', v.fresh); }
  }

  function stateText(c) {
    if (c.task) { return c.state === 'running' ? T('dkTaskRunning') : c.exitCode === 0 ? T('dkTaskDone') : T('dkTaskFailed', c.exitCode); }
    return c.state === 'ended' ? T('dkStreamEnded') : '';
  }

  function showLog(c, main) {
    v = { file: c.file, lines: [], services: c.services || [], hidden: new Set(), err: false, wrap: true, filter: true, q: '', rx: null, fresh: 0, task: !!c.task };
    main.className = 'dkmain';
    const chips = v.services.length > 1 ? `<div class="dkchips">${v.services.map((s, i) => `<button class="chip on" data-svc="${i}" style="--c:${COLORS[i % COLORS.length]}"><i style="background:${COLORS[i % COLORS.length]}"></i>${esc(s)}</button>`).join('')}</div>` : '';
    main.innerHTML = `<div class="dk">
      <div class="dkbar">
        <input class="dkq" type="search" placeholder="${esc(T('dkSearch'))}" spellcheck="false">
        <button data-dk="mode" title="${esc(T('dkModeTip'))}">${esc(T('dkFilter'))}</button>
        ${v.task ? '' : `<button data-dk="err" class="tog">${esc(T('dkStderr'))}</button>`}
        <button data-dk="wrap" class="tog on">${esc(T('dkWrap'))}</button>
        <span class="grow"></span>
        ${v.task ? '' : `<button data-dk="earlier">${esc(T('dkEarlier'))}</button>`}
        <button data-dk="copy">${esc(T('dkCopy'))}</button>
        <button data-dk="save">${esc(T('dkSave'))}</button>
        <button data-dk="chat" class="pri" title="${esc(T('dkToChatTip'))}">${esc(T('dkToChat'))}</button>
      </div>
      ${chips}
      <div class="dkinfo"><span class="dkstate">${esc(stateText(c))}</span><span class="grow"></span><span class="dkcount"></span></div>
      <div class="dklines wrap"></div>
      <button class="dknew" hidden></button>
    </div>`;
    v.root = main.querySelector('.dk');
    v.count = main.querySelector('.dkcount');
    const input = main.querySelector('.dkq');
    let typing = null;
    input.addEventListener('input', () => {
      clearTimeout(typing);
      typing = setTimeout(() => { v.q = input.value; v.rx = searcher(v.q); redraw(); }, 120);
    });
    main.querySelector('.dknew').onclick = () => { const box = v.root.querySelector('.dklines'); box.scrollTop = box.scrollHeight; v.fresh = 0; main.querySelector('.dknew').hidden = true; };
    main.querySelector('.dklines').addEventListener('scroll', (e) => { const b = e.target; if (b.scrollHeight - b.scrollTop - b.clientHeight < 40 && v.fresh) { v.fresh = 0; main.querySelector('.dknew').hidden = true; } });
    main.onclick = (e) => {
      const chip = e.target.closest('[data-svc]');
      if (chip) { const i = Number(chip.dataset.svc); if (v.hidden.has(i)) { v.hidden.delete(i); } else { v.hidden.add(i); } chip.classList.toggle('on', !v.hidden.has(i)); redraw(); return; }
      const b = e.target.closest('[data-dk]');
      if (!b) { return; }
      const act = b.dataset.dk;
      if (act === 'mode') { v.filter = !v.filter; b.textContent = T(v.filter ? 'dkFilter' : 'dkHighlight'); redraw(); }
      else if (act === 'err') { v.err = !v.err; b.classList.toggle('on', v.err); redraw(); }
      else if (act === 'wrap') { v.wrap = !v.wrap; b.classList.toggle('on', v.wrap); v.root.querySelector('.dklines').classList.toggle('wrap', v.wrap); }
      else if (act === 'earlier') { api.postMessage({ type: 'dockerEarlier', file: v.file, before: v.lines.length ? v.lines[0][0] : Date.now() }); b.disabled = true; setTimeout(() => { b.disabled = false; }, 1500); }
      else if (act === 'copy') { api.postMessage({ type: 'dockerCopy', file: v.file, text: chosenText(0) }); }
      else if (act === 'save') { api.postMessage({ type: 'dockerSaveLog', file: v.file, text: v.lines.filter(shown).map(lineText).join('\n') + '\n' }); }
      else if (act === 'chat') { api.postMessage({ type: 'dockerToChat', file: v.file, text: chosenText(100) }); }
    };
    append((c.lines || []));
    if (!v.lines.length) { redraw(); }
  }

  /** The selected text of the log, else its last `last` lines shown (all when 0). */
  function chosenText(last) {
    const sel = window.getSelection();
    const box = v.root.querySelector('.dklines');
    if (sel && !sel.isCollapsed && box.contains(sel.anchorNode)) { return sel.toString(); }
    const list = v.lines.filter(shown);
    return (last ? list.slice(-last) : list).map(lineText).join('\n');
  }

  // ---- Inspect

  function showInspect(c, main) {
    v = { file: c.file, inspect: c };
    main.className = 'dkmain';
    const s = c.summary;
    const row = (k, val) => (val === undefined || val === null || val === '' || (Array.isArray(val) && !val.length) ? '' : `<span>${esc(T(k))}</span><span>${Array.isArray(val) ? val.map(esc).join('<br>') : esc(val)}</span>`);
    const top = s ? `<div class="kv dksum">
      ${row('dkImage', s.image)}${row('dkCommand', s.command)}${row('dkState', s.state + (s.exitCode ? ` (${s.exitCode})` : '') + (s.oomKilled ? ' · OOM' : ''))}
      ${row('dkRestart', s.restart + (s.restarts ? ` · ${T('dkRestarts', s.restarts)}` : ''))}${row('dkPorts', s.ports)}${row('dkMounts', s.mounts)}${row('dkNetworks', s.networks)}
      ${row('dkHealthcheck', s.healthcheck)}${row('dkHealth', s.health + (s.lastCheck && s.lastCheck.exitCode ? ` · ${s.lastCheck.output}` : ''))}${row('dkMemLimit', s.memoryLimit ? `${(s.memoryLimit / 1024 ** 2).toFixed(0)} MB` : '')}
    </div>` : '';
    const bar = `<div class="dkbar">${c.revealed ? `<b class="warnc">${esc(T('dkRevealed'))}</b><button data-dk="hide">${esc(T('dkHideValues'))}</button>` : c.hidden ? `<span>${esc(T('dkHiddenNote', c.hidden))}</span><button data-dk="reveal">${esc(T('dkShowValues'))}</button>` : ''}<span class="grow"></span><button data-dk="copyJson">${esc(T('dkCopy'))}</button></div>`;
    const hl = window.hljs ? (() => { try { return window.hljs.highlight(c.json, { language: 'json', ignoreIllegals: true }).value; } catch { return esc(c.json); } })() : esc(c.json);
    main.innerHTML = `<div class="dk dkins">${bar}${top}<pre class="hljs dkjson"><code>${hl}</code></pre></div>`;
    main.onclick = (e) => {
      const b = e.target.closest('[data-dk]');
      if (!b) { return; }
      if (b.dataset.dk === 'reveal') { api.postMessage({ type: 'dockerReveal', file: v.file, on: true }); }
      else if (b.dataset.dk === 'hide') { api.postMessage({ type: 'dockerReveal', file: v.file, on: false }); }
      else if (b.dataset.dk === 'copyJson') { api.postMessage({ type: 'dockerCopy', file: v.file, text: c.json }); }
    };
  }

  function show(c, main, vscodeApi) {
    api = vscodeApi;
    if (c.kind === 'dockerInspect') { showInspect(c, main); } else { showLog(c, main); }
  }

  /** Messages for the card shown: new lines, earlier lines, a state, revealed values. */
  function message(m) {
    if (!v || m.file !== v.file) { return; }
    if (m.type === 'dockerLines' && v.lines) { append(m.lines); }
    else if (m.type === 'dockerEarlierLines' && v.lines) {
      const first = v.lines.length ? v.lines[0][0] : Infinity;
      const older = m.lines.filter((l) => l[0] < first);
      if (!older.length) { return; }
      v.lines = [...older, ...v.lines].slice(-KEEP);
      const box = v.root.querySelector('.dklines');
      const from = box.scrollHeight - box.scrollTop;
      redraw();
      box.scrollTop = box.scrollHeight - from;
    }
    else if (m.type === 'dockerState' && v.root) { const el = v.root.querySelector('.dkstate'); if (el) { el.textContent = stateText(m); } }
    else if (m.type === 'dockerInspectData' && v.inspect) { const main = v.root ? v.root.parentNode : document.getElementById('main'); showInspect({ ...v.inspect, json: m.json, revealed: m.revealed }, main); }
  }

  window.FaustianDocker = { owns, card, show, message };
})();
