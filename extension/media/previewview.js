// The preview panel: the files the agent of the chat in front has produced. One file is shown in
// full; with several, a strip of small previews sits beside it and picks which one is shown.
// The same page runs in its own tab (preview.js) and inside the shell's Ajanlar column
// (media/shell/areas/ajanlar.js mounts it there with FaustianPreview.mount, see the end).
const STR = window.STR || {};
const { esc, markdown } = window.FaustianMarkdown;
const T = (key, ...args) => args.reduce((s, a, i) => s.split(`{${i}}`).join(String(a)), STR[key] ?? key);
/** Where the page draws (#head, #strip, #main inside `box`) and its way to the extension: set by mount(). */
let vscodeApi = { postMessage() {} };
let box = document.documentElement;
let head = null;
let strip = null;
let main = null;
let state = { chat: null, files: [], sub: null, sims: [], runs: [], docker: [], browsers: [] };
/** Docker's cards (logs, inspect): drawn by dockerview.js. */
const DK = window.FaustianDocker;
/** Browser cards: drawn by browsercard.js (the editor's preview only; not on the phone). */
const BC = window.FaustianBrowser;
let selected = null;
/** The newest picture of a device, drawn again when its view is rebuilt. */
let lastFrame = null;
let pdfjsReady = null;
/** Bumped whenever another file is shown, so a slow drawing of the previous one stops. */
let drawing = 0;

/** Loads pdf.js once, the first time a PDF is shown. */
function pdfjs() {
  if (!pdfjsReady) {
    pdfjsReady = (async () => {
      const lib = await import(window.PDFJS_URL);
      // A worker cannot be started straight from another origin, so it is started from a blob.
      try {
        const code = await (await fetch(window.PDFJS_WORKER_URL)).text();
        lib.GlobalWorkerOptions.workerPort = new Worker(URL.createObjectURL(new Blob([code], { type: 'text/javascript' })), { type: 'module' });
      } catch {
        lib.GlobalWorkerOptions.workerSrc = window.PDFJS_WORKER_URL;
      }
      return lib;
    })();
  }
  return pdfjsReady;
}

async function showPdf(src, token) {
  main.className = '';
  main.innerHTML = '<div class="pages"></div>';
  const pages = main.firstChild;
  try {
    const lib = await pdfjs();
    // In the shell a file comes as a data: address (its page may not fetch): read here.
    const bytes = String(src).startsWith('data:') ? Uint8Array.from(atob(String(src).slice(String(src).indexOf(',') + 1)), (ch) => ch.charCodeAt(0)) : new Uint8Array(await (await fetch(src)).arrayBuffer());
    const doc = await lib.getDocument({ data: bytes }).promise;
    for (let n = 1; n <= doc.numPages && token === drawing; n++) {
      const page = await doc.getPage(n);
      const fit = Math.min((main.clientWidth - 28) / page.getViewport({ scale: 1 }).width, 1.8);
      const viewport = page.getViewport({ scale: fit * (window.devicePixelRatio || 1) });
      const canvas = document.createElement('canvas');
      canvas.className = 'page';
      canvas.width = viewport.width;
      canvas.height = viewport.height;
      canvas.style.width = `${viewport.width / (window.devicePixelRatio || 1)}px`;
      pages.append(canvas);
      await page.render({ canvasContext: canvas.getContext('2d'), viewport }).promise;
    }
    return { pages: doc.numPages };
  } catch (err) {
    pages.innerHTML = `<div class="note">${esc(T('pdfFailed'))} ${esc(err && err.message || err)}</div>`;
    return { error: String(err && err.message || err) };
  }
}

/** Column number to letters: 0 → A, 26 → AA. */
function letters(n) {
  let s = '';
  for (n += 1; n > 0; n = Math.floor((n - 1) / 26)) { s = String.fromCharCode(65 + ((n - 1) % 26)) + s; }
  return s;
}

function showTable(table, sheetIndex) {
  main.className = '';
  const sheet = table.sheets[sheetIndex];
  const tabs = table.sheets.length > 1 ? `<div class="tabs">${table.sheets.map((s, i) => `<button class="${i === sheetIndex ? 'on' : ''}" data-sheet="${i}">${esc(s.name)}</button>`).join('')}</div>` : '';
  if (!sheet || !sheet.rows.length) { main.innerHTML = `${tabs}<div class="note">${esc(T('tableEmpty'))}</div>`; return; }
  const width = Math.max(...sheet.rows.map((r) => r.length));
  const top = `<tr><th></th>${Array.from({ length: width }, (_, i) => `<th>${letters(i)}</th>`).join('')}</tr>`;
  const rows = sheet.rows.map((row, r) => `<tr class="${r === 0 ? 'head' : ''}"><td class="rn">${r + 1}</td>${Array.from({ length: width }, (_, c) => {
    const v = row[c] ?? '';
    return `<td class="${v !== '' && !Number.isNaN(Number(String(v).replace(',', '.'))) ? 'num' : ''}">${esc(v)}</td>`;
  }).join('')}</tr>`).join('');
  const more = sheet.total > sheet.rows.length ? `<div class="note">${esc(T('tableMore', sheet.rows.length, sheet.total))}</div>` : '';
  main.innerHTML = `${tabs}<table class="grid">${top}${rows}</table>${more}`;
  main.onclick = (e) => { const b = e.target.closest('[data-sheet]'); if (b) { showTable(table, Number(b.dataset.sheet)); } };
}

/** Languages for extensions and file names highlight.js does not know by themselves. */
const LANG_BY_EXT = {
  vue: 'xml', svelte: 'xml', htm: 'xml', html: 'xml', xhtml: 'xml', svg: 'xml', plist: 'xml', xsd: 'xml',
  tsx: 'typescript', mts: 'typescript', cts: 'typescript', jsx: 'javascript', mjs: 'javascript', cjs: 'javascript',
  jsonl: 'json', jsonc: 'json', json5: 'json', webmanifest: 'json', lock: 'json',
  toml: 'ini', cfg: 'ini', conf: 'ini', env: 'bash', zsh: 'bash', fish: 'bash', command: 'bash',
  h: 'c', hpp: 'cpp', cc: 'cpp', mm: 'objectivec', kts: 'kotlin', gql: 'graphql', proto: 'protobuf',
  ex: 'elixir', exs: 'elixir', ps1: 'powershell', psm1: 'powershell', txt: 'plaintext', log: 'plaintext',
};
const LANG_BY_NAME = { dockerfile: 'dockerfile', containerfile: 'dockerfile', makefile: 'makefile', gnumakefile: 'makefile', gemfile: 'ruby', rakefile: 'ruby', podfile: 'ruby', fastfile: 'ruby', jenkinsfile: 'groovy', 'nginx.conf': 'nginx', 'cmakelists.txt': 'cmake', '.htaccess': 'apache' };

/** The language a file is highlighted as: from its name or extension, `null` when unknown. */
function languageOf(file) {
  const hljs = window.hljs;
  const name = String(file).split(/[\\/]/).pop().toLowerCase();
  if (LANG_BY_NAME[name]) { return LANG_BY_NAME[name]; }
  if (name.endsWith('.blade.php')) { return 'php'; }
  if (name.startsWith('dockerfile')) { return 'dockerfile'; }
  if (name.startsWith('.env')) { return 'bash'; }
  const ext = name.includes('.') ? name.slice(name.lastIndexOf('.') + 1) : '';
  const lang = LANG_BY_EXT[ext] || ext;
  return lang && hljs && hljs.getLanguage(lang) ? lang : null;
}

/**
 * Highlighted HTML of a text: in the language its name says, otherwise the one highlight.js finds
 * most likely (only when it is fairly sure, so plain notes stay plain).
 * @returns {{html: string, language: string|null}}
 */
function highlight(text, file, lang = languageOf(file)) {
  const hljs = window.hljs;
  try {
    if (hljs && lang) { return { html: hljs.highlight(text, { language: lang, ignoreIllegals: true }).value, language: lang }; }
    if (hljs && text.length < 120 * 1024) {
      const found = hljs.highlightAuto(text);
      if (found.language && found.relevance >= 8) { return { html: found.value, language: found.language }; }
    }
  } catch { /* shown plain */ }
  return { html: esc(text), language: null };
}

/** A highlighted text with line numbers beside it. */
function codeView(text, file) {
  const { html, language } = highlight(text, file);
  const lines = text.endsWith('\n') ? text.split('\n').length - 1 : text.split('\n').length;
  const numbers = Array.from({ length: Math.max(lines, 1) }, (_, i) => i + 1).join('\n');
  return { html: `<div class="code"><pre class="ln" aria-hidden="true">${numbers}</pre><pre class="text hljs"><code>${html}</code></pre></div>`, language };
}

/** Colours the code blocks of a rendered Markdown text by the language their fence names. */
function highlightBlocks(root) {
  if (!window.hljs) { return; }
  for (const code of root.querySelectorAll('pre code[data-lang]')) {
    const lang = code.dataset.lang && window.hljs.getLanguage(LANG_BY_EXT[code.dataset.lang] || code.dataset.lang) ? (LANG_BY_EXT[code.dataset.lang] || code.dataset.lang) : null;
    const { html } = highlight(code.textContent, '', lang);
    code.innerHTML = html;
    code.classList.add('hljs');
  }
}

// ---- Subagent ----

/** Boxes the user expanded in the subagent view. */
const opened = new Set();
const steps = window.FaustianSteps({ T, esc, opened });
/** The subagent drawn in the main area, for redrawing it when a box is opened. */
let shownSub = null;

const subKey = (sub) => `sub:${sub.id}`;
const subState = (sub) => (sub.state === 'running' ? 'run' : sub.stopReason && sub.stopReason !== 'end_turn' ? 'bad' : 'ok');
const toolCount = (sub) => (sub.tools.length === 1 ? T('subTool1') : T('subTools', sub.tools.length));

/**
 * Draws a subagent: its task, every tool call with its diff or output, and its report. While it
 * runs the view stays at the bottom when it was there, so new steps come into sight.
 * @param {object} sub The subagent's transcript item.
 * @param {boolean} [fresh] First drawing (opened from the chat): starts at the latest step.
 */
function showSub(sub, fresh) {
  const token = fresh ? ++drawing : drawing;
  const atBottom = main.scrollHeight - main.scrollTop - main.clientHeight < 60;
  const top = main.scrollTop;
  shownSub = sub;
  const running = sub.state === 'running';
  const tools = sub.tools.map((tool) => { const th = steps.toolHtml(tool); return `<div class="step ${th.cls}">${th.html}</div>`; }).join('');
  main.className = '';
  main.innerHTML = `<div class="subview">
    <div class="sv-head"><span class="sdot ${subState(sub)}"></span><b>${esc(T('vSubagent'))}</b><span class="sum">${esc(sub.title || sub.agentType || '')}</span>${sub.title && sub.agentType ? `<span class="tag">${esc(sub.agentType)}</span>` : ''}${sub.tools.length ? `<span class="tag">${esc(toolCount(sub))}</span>` : ''}${subState(sub) === 'bad' ? `<span class="fail">${esc(T('subStopped'))}</span>` : ''}</div>
    ${sub.prompt ? `<section><h6>${esc(T('subTask'))}</h6><div class="md">${markdown(sub.prompt)}</div></section>` : ''}
    <section><h6>${esc(T('subSteps'))}</h6>${tools || `<div class="note">${esc(T('subNoSteps'))}</div>`}${running ? `<div class="working"><i>✳</i>${esc(T('subWorking'))}</div>` : ''}</section>
    ${sub.report ? `<section><h6>${esc(T('subResult'))}</h6><div class="md">${markdown(sub.report)}</div></section>` : ''}
  </div>`;
  highlightBlocks(main);
  main.onclick = (e) => {
    const el = e.target.closest('[data-act]');
    if (!el) { return; }
    const d = el.dataset;
    if (d.act === 'toggle') { if (opened.has(d.key)) { opened.delete(d.key); } else { opened.add(d.key); } showSub(shownSub); }
    else if (d.act === 'file' && d.path) { vscodeApi.postMessage({ type: 'openFile', path: d.path, line: Number(d.line) || null }); }
    else if (d.act === 'diff') { vscodeApi.postMessage({ type: 'openDiff', item: d.item, index: Number(d.index) }); }
  };
  main.scrollTop = (fresh ? running : running && atBottom) ? main.scrollHeight : fresh ? 0 : top;
  if (fresh && token === drawing) { vscodeApi.postMessage({ type: 'rendered', file: subKey(sub), kind: 'subagent', tools: sub.tools.length, running }); }
}

/** The strip card of the subagent: its state, kind and tool count. */
function subCard(sub) {
  return `<div class="card subcard" data-file="${esc(subKey(sub))}"><div class="thumb sub-thumb"><span class="sdot ${subState(sub)}"></span><b>${esc(T('vSubagent'))}</b><small>${esc([sub.agentType, toolCount(sub)].filter(Boolean).join(' · '))}</small></div><div class="cap">${esc(sub.title || sub.agentType || T('vSubagent'))}</div></div>`;
}

/** The strip card of a booted simulator or emulator. */
function simCard(s) {
  return `<div class="card simcard" data-file="${esc(s.key)}"><div class="thumb sub-thumb"><b>${esc(T(s.platform === 'android' ? 'devEmulator' : 'simCard'))}</b><small>${esc(s.runtime || '')}</small></div><div class="cap">${esc(s.name)}</div></div>`;
}

const runDot = (r) => (r.state === 'running' ? 'ok' : r.state === 'failed' ? 'bad' : r.state === 'stopped' ? '' : 'run');
/** A run's state in words: its step while it works ("Building · 0:42"). */
function runWords(r) {
  const secs = Math.max(0, Math.round(((r.endedAt || Date.now()) - r.startedAt) / 1000));
  const time = `${Math.floor(secs / 60)}:${String(secs % 60).padStart(2, '0')}`;
  return `${T(`runState.${r.state}`)}${['building', 'installing', 'launching', 'starting'].includes(r.state) ? ` · ${time}` : ''}`;
}

/** The strip card of a run: its state and device. */
function runCard(r) {
  return `<div class="card runcard" data-file="${esc(r.key)}"><div class="thumb sub-thumb"><span class="sdot ${runDot(r)}"></span><b>${esc(runWords(r))}</b><small>${esc(r.device.name)}</small></div><div class="cap">${esc(r.name)}</div></div>`;
}

/** The bar above a run's screen: its state, its errors (links to their lines), and its buttons. */
function runBar(r) {
  const active = !['stopped', 'failed'].includes(r.state);
  const errors = (r.errors || []).slice(0, 8).map((e) => `<li>${e.file ? `<a data-file="${esc(e.file)}" data-line="${e.line}">${esc(e.file.split(/[\\/]/).pop())}:${e.line}</a> ` : ''}${esc(e.message)}</li>`).join('');
  return `<div class="runbar" data-run="${esc(r.id)}"><span class="sdot ${runDot(r)}"></span><b>${esc(r.name)}</b><span class="rstate">${esc(runWords(r))}${r.native === false && r.state === 'running' && r.kind === 'expo' ? ` · ${esc(T('runNoBuild'))}` : ''}</span>`
    + `<span class="grow"></span><button data-run-act="log">${esc(T('runLog'))}</button>${active ? `<button data-run-act="reload">${esc(T('runReload'))}</button><button data-run-act="stop">${esc(T('runStop'))}</button>` : `<button data-run-act="again">${esc(T('runAgain'))}</button>`}`
    + `${r.error && !errors ? `<div class="rerr">${esc(r.error)}</div>` : ''}${errors ? `<ul class="rerr">${errors}</ul>` : ''}</div>`;
}

/**
 * A simulator's screen, redrawn with each picture that arrives. With touch on, a click is a tap, a
 * drag is a swipe, and typing goes to the simulator while the screen has the focus.
 */
function showSim(c) {
  main.className = 'sim';
  main.dataset.device = c.run ? c.run.device.id : c.file.slice(4);
  // The device menu: the frequent actions, next to Home and Save; iOS only for those simctl has.
  const actions = [['appearance', 'devAppearance'], ['link', 'devOpenLink'], ['location', 'devLocation'], ['statusbar', 'devStatusBar'], ['push', 'devPush'], ['record', 'devRecord']].filter(([a]) => c.platform !== 'android' || ['appearance', 'link', 'location', 'record'].includes(a));
  const menu = `<select class="simmenu" title="${esc(T('devMenu'))}"><option value="">${esc(T('devMenu'))}</option>${actions.map(([a, k]) => `<option value="${a}">${esc(T(k))}</option>`).join('')}</select>`;
  main.innerHTML = `${c.run ? runBar(c.run) : ''}<div class="simbar">${c.touch ? `<button data-sim="home">${esc(T('simHome'))}</button>` : ''}<button data-sim="save">${esc(T('simSave'))}</button>${menu}<span>${esc(T(c.touch ? 'simTouchHint' : 'simWatchOnly'))}</span></div><div class="simwrap"><div class="simwait">${esc(T('simNoFrame'))}</div><img class="simimg${c.touch ? ' touch' : ''}" tabindex="0" draggable="false" alt="" hidden></div>`;
  const img = main.querySelector('.simimg');
  img.onload = () => { img.hidden = false; const w = main.querySelector('.simwait'); if (w) { w.remove(); } vscodeApi.postMessage({ type: 'frameShown' }); };
  img.onerror = () => vscodeApi.postMessage({ type: 'frameShown' });
  // Redrawing drops a picture that was still loading, and with it the "shown" answer the hub
  // waits for before it sends the next one: a still screen would stay blank. The newest picture
  // of the device is drawn again, so its load sends that answer.
  if (lastFrame && lastFrame.device === main.dataset.device) { img.src = lastFrame.src; }
  main.querySelector('.simbar').onclick = (e) => {
    const b = e.target.closest('[data-sim]');
    if (b) { vscodeApi.postMessage({ type: b.dataset.sim === 'home' ? 'simHome' : 'simSave', file: c.file }); }
  };
  const sel = main.querySelector('.simmenu');
  sel.onchange = () => { if (sel.value) { vscodeApi.postMessage({ type: 'simAction', action: sel.value }); } sel.value = ''; };
  bindRunBar();
  if (!c.touch) { return; }
  let down = null;
  const frac = (x, y) => { const r = img.getBoundingClientRect(); return [(x - r.left) / r.width, (y - r.top) / r.height]; };
  img.addEventListener('pointerdown', (e) => { down = { x: e.clientX, y: e.clientY }; img.focus(); e.preventDefault(); });
  img.addEventListener('pointerup', (e) => {
    if (!down) { return; }
    const moved = Math.hypot(e.clientX - down.x, e.clientY - down.y) > 8;
    const a = moved ? [...frac(down.x, down.y), ...frac(e.clientX, e.clientY)] : frac(e.clientX, e.clientY);
    vscodeApi.postMessage({ type: moved ? 'simSwipe' : 'simTap', file: c.file, a });
    down = null;
  });
  // Letters are sent in small batches; Enter, Backspace, Escape and Tab one by one.
  let typed = '';
  let timer = null;
  const flush = () => { clearTimeout(timer); if (typed) { vscodeApi.postMessage({ type: 'simText', file: c.file, text: typed }); typed = ''; } };
  const keys = { Enter: 'return', Backspace: 'delete', Escape: 'escape', Tab: 'tab' };
  img.addEventListener('keydown', (e) => {
    if (e.metaKey || e.ctrlKey || e.altKey) { return; }
    if (e.key.length === 1) { typed += e.key; clearTimeout(timer); timer = setTimeout(flush, 150); e.preventDefault(); }
    else if (keys[e.key]) { flush(); vscodeApi.postMessage({ type: 'simKey', file: c.file, key: keys[e.key] }); e.preventDefault(); }
  });
}

/** The run bar's buttons and error links. */
function bindRunBar() {
  const bar = main.querySelector('.runbar');
  if (!bar) { return; }
  bar.onclick = (e) => {
    const b = e.target.closest('[data-run-act]');
    if (b) { vscodeApi.postMessage({ type: 'runAction', run: bar.dataset.run, action: b.dataset.runAct }); return; }
    const a = e.target.closest('a[data-file]');
    if (a) { vscodeApi.postMessage({ type: 'runAction', run: bar.dataset.run, action: 'openError', file: a.dataset.file, line: Number(a.dataset.line) || 1 }); }
  };
}

/** A run changed: its card, and its bar when it is the one shown. */
function updateRun(r) {
  const i = (state.runs || []).findIndex((x) => x.id === r.id);
  if (i >= 0) { state.runs[i] = r; }
  const card = strip.querySelector(`.runcard[data-file="${CSS.escape(r.key)}"]`);
  if (card) { card.outerHTML = runCard(r); strip.querySelector(`.runcard[data-file="${CSS.escape(r.key)}"]`).classList.toggle('on', selected === r.key); }
  const bar = main.querySelector(`.runbar[data-run="${CSS.escape(r.id)}"]`);
  if (bar && selected === r.key) { bar.outerHTML = runBar(r); bindRunBar(); }
  if (selected === r.key) { head.querySelector('small').textContent = `${r.device.name} · ${runWords(r)}`; }
}
// Building runs show their time going up.
setInterval(() => { for (const r of state.runs || []) { if (['building', 'installing', 'launching', 'starting'].includes(r.state)) { updateRun(r); } } }, 1000);

/**
 * A change in full, line by line, with the old and new line numbers (the phone's "Show diff"; the
 * editor opens its own diff view instead).
 */
function showDiff(c) {
  main.className = '';
  const all = steps.diffLines(c.oldText || '', c.newText || '');
  if (!all) { main.innerHTML = `<div class="note">${esc(T('diffTooLong'))}</div>${codeView(c.newText || '', c.name).html}`; return; }
  let a = 0, b = 0;
  const rows = all.map((l) => {
    const left = l.mark === '+' ? '' : ++a;
    const right = l.mark === '-' ? '' : ++b;
    return `<tr class="${l.mark === '+' ? 'a' : l.mark === '-' ? 'd' : ''}"><td class="n">${left}</td><td class="n">${right}</td><td class="m">${l.mark === ' ' ? '' : l.mark === '-' ? '−' : '+'}</td><td class="t">${esc(l.text)}</td></tr>`;
  }).join('');
  const added = all.filter((l) => l.mark === '+').length;
  const removed = all.filter((l) => l.mark === '-').length;
  main.innerHTML = `<div class="fdiff-head"><b>${esc(c.name || '')}</b><span class="add">+${added}</span><span class="del">−${removed}</span></div><table class="fdiff">${rows}</table>`;
}

/**
 * An HTML file, drawn as a page in a frame that runs no scripts, has no origin of its own and
 * loads nothing from the network: only pictures already inside the file (data:) show.
 */
function showHtml(c) {
  main.className = 'web';
  main.innerHTML = `<div class="webnote">${esc(T('previewHtmlNote'))}</div><iframe sandbox="" referrerpolicy="no-referrer"></iframe>`;
  const csp = "default-src 'none'; img-src data: blob:; style-src 'unsafe-inline'; font-src data:; media-src data: blob:; form-action 'none'";
  main.querySelector('iframe').srcdoc = `<meta http-equiv="Content-Security-Policy" content="${csp}">${c.text || ''}`;
}

/** Where a line of the code shown starts, a few lines above it so it is not at the very top. */
function lineTop(line) {
  const ln = main.querySelector('pre.ln');
  const count = ln ? ln.textContent.split('\n').length : 0;
  return ln && count ? Math.max(0, (line - 4) * (ln.scrollHeight / count)) : 0;
}

/** A note under a text that was cut. */
const cutNote = (c) => (c.cut ? `<div class="note">${esc(T('previewCut', Math.round(c.cut.shown / 1024), Math.round(c.cut.total / 1024)))}</div>` : '');

/** The HTML files the user asked to see as pages. */
const pagesShown = new Set();

/** Shows a file's content in the main area. */
async function showContent(c) {
  const token = ++drawing;
  main.onclick = null;
  let extra = {};
  // A browser card's page is hidden while anything else is shown (and kept, with its state).
  if (BC && c.kind !== 'browser') { BC.leave(); }
  if (c.kind === 'browser') {
    if (!BC) { return; }
    BC.show(c, main, vscodeApi);
    vscodeApi.postMessage({ type: 'rendered', file: c.file, kind: 'browser', bridge: BC.ready() });
    return;
  }
  if (c.kind === 'subagent') { showSub(c.sub, true); return; }
  shownSub = null;
  if (c.kind === 'sim') { showSim(c); vscodeApi.postMessage({ type: 'rendered', file: c.file, kind: 'sim', touch: c.touch }); return; }
  if (DK && DK.owns(c.kind)) { DK.show(c, main, vscodeApi); vscodeApi.postMessage({ type: 'rendered', file: c.file, kind: c.kind }); return; }
  if (c.kind === 'web') {
    main.className = 'web';
    main.innerHTML = `<div class="webnote">${esc(T('previewWebNote'))}</div><iframe src="${esc(c.url)}" sandbox="allow-scripts allow-same-origin allow-forms allow-popups allow-modals allow-downloads" referrerpolicy="no-referrer"></iframe>`;
  }
  else if (c.kind === 'image') { main.className = 'center'; main.innerHTML = `<img class="full" src="${esc(c.src)}" alt="">`; }
  else if (c.kind === 'pdf') { extra = await showPdf(c.src, token); }
  else if (c.kind === 'table') { showTable(c.table, 0); extra = { sheets: c.table.sheets.length }; }
  else if (c.kind === 'markdown') { main.className = ''; main.innerHTML = `<div class="md">${markdown(c.text)}</div>${cutNote(c)}`; highlightBlocks(main); }
  else if (c.kind === 'text' && c.page) {
    // An HTML file: its source, with a button that shows it as a page beside the chat.
    const view = codeView(c.text, c.file);
    main.className = 'paged';
    main.innerHTML = `<div class="pagebar"><span>${esc(T('previewHtmlSourceNote'))}</span><button data-page="show" class="pri">${esc(T('previewHtmlShow'))}</button></div><div class="scroll">${view.html}${cutNote(c)}</div>`;
    main.querySelector('[data-page]').onclick = () => { pagesShown.add(c.file); vscodeApi.postMessage({ type: 'htmlPage', file: c.file }); };
    extra = { language: view.language };
    // Once shown as a page, a file opens as one again (also after the agent rewrote it).
    if (pagesShown.has(c.file)) { vscodeApi.postMessage({ type: 'htmlPage', file: c.file }); }
  }
  else if (c.kind === 'page') {
    main.className = 'web paged';
    main.innerHTML = `<div class="pagebar"><span>${esc(T('previewHtmlPageNote'))}</span><button data-page="reload">${esc(T('previewHtmlReload'))}</button><button data-page="source">${esc(T('previewHtmlSource'))}</button></div><iframe src="${esc(c.url)}" sandbox="allow-scripts allow-same-origin allow-forms allow-modals allow-popups" referrerpolicy="no-referrer"></iframe>`;
    main.querySelector('[data-page="source"]').onclick = () => { pagesShown.delete(c.file); vscodeApi.postMessage({ type: 'select', file: c.file }); };
    main.querySelector('[data-page="reload"]').onclick = () => vscodeApi.postMessage({ type: 'htmlPage', file: c.file });
  }
  else if (c.kind === 'text') { main.className = ''; const view = codeView(c.text, c.file); main.innerHTML = view.html + cutNote(c); extra = { language: view.language }; }
  else if (c.kind === 'html') { showHtml(c); }
  else if (c.kind === 'diff') { showDiff(c); }
  // A word instead of the file: loading, refused, too large.
  else if (c.kind === 'message') { main.className = 'center'; main.innerHTML = `<div class="empty${c.wait ? ' wait' : ''}">${esc(c.text)}</div>`; }
  else { main.className = 'center'; main.innerHTML = `<div class="empty">${esc(T('previewNone'))}</div>`; }
  if (token === drawing) { main.scrollTop = c.line > 1 ? lineTop(c.line) : 0; vscodeApi.postMessage({ type: 'rendered', file: c.file, kind: c.kind, ...extra }); }
}

function thumb(f) {
  if (f.kind === 'web') { return `<span class="type web">${esc(f.host || 'WEB')}</span>`; }
  // Phones get pictures only when one is opened: until then the card shows its type.
  if (f.kind === 'image' && f.src) { return `<img loading="lazy" src="${esc(f.src)}" alt="">`; }
  if (f.text) { return `<pre class="hljs">${f.kind === 'text' ? highlight(f.text, f.path).html : esc(f.text)}</pre>`; }
  return `<span class="type">${esc(f.ext.replace('.', '').toUpperCase() || 'FILE')}</span>`;
}

const hostOf = (u) => { try { return new URL(u).host; } catch { return ''; } };

function select(file) {
  selected = file;
  for (const card of strip.children) { card.classList.toggle('on', card.dataset.file === file); }
  const f = state.files.find((x) => x.path === file);
  const sub = state.sub && subKey(state.sub) === file ? state.sub : null;
  const sim = (state.sims || []).find((s) => s.key === file);
  const run = (state.runs || []).find((r) => r.key === file);
  const dk = (state.docker || []).find((d) => d.key === file);
  const web = (state.browsers || []).find((b) => b.key === file);
  // A browser card's page goes at once when another card is picked (its content comes later).
  if (BC && !web) { BC.leave(); }
  const openButton = head.querySelector('[data-act="open"]');
  // A browser card has its own buttons in its bar.
  if (openButton) { openButton.style.display = sub || dk || web || (sim && sim.platform === 'android') ? 'none' : ''; openButton.textContent = T(run ? 'runLog' : sim ? 'simFront' : f && f.kind === 'web' ? 'previewBrowser' : 'previewOpen'); }
  head.querySelector('small').textContent = f ? `${f.name} · ${f.where}` : sub ? `${T('vSubagent')} · ${sub.title || sub.agentType || ''}` : sim ? `${sim.name} · ${sim.runtime || ''}` : run ? `${run.device.name} · ${runWords(run)}` : dk ? `${dk.title} · ${dk.sub || ''}` : web ? `${T('browserTitle')} · ${hostOf(BC.urlOf(web.key) || web.url) || T('browserBlank')}` : '';
  vscodeApi.postMessage({ type: 'select', file });
}

function draw() {
  const chat = state.chat || {};
  box.style.setProperty('--accent', chat.color || '');
  const sims = state.sims || [];
  const runs = state.runs || [];
  const docker = DK ? state.docker || [] : [];
  const browsers = BC ? state.browsers || [] : [];
  head.innerHTML = `<span class="dot"></span><b>${esc(chat.title || '')}</b><small></small>${state.files.length || sims.length || runs.length ? `<button data-act="open">${esc(T('previewOpen'))}</button>` : ''}${BC ? `<button data-act="newBrowser" title="${esc(T('browserNewTip'))}">+ ${esc(T('browserTitle'))}</button>` : ''}`;
  // With a browser card the strip stays, for its "+".
  strip.className = state.files.length + (state.sub ? 1 : 0) + sims.length + runs.length + docker.length + browsers.length > 1 || browsers.length ? '' : 'single';
  strip.innerHTML = (state.sub ? subCard(state.sub) : '') + runs.map(runCard).join('') + browsers.map((b) => BC.card(b)).join('') + state.files.map((f) => `<div class="card" data-file="${esc(f.path)}"><div class="thumb">${thumb(f)}</div><div class="cap">${esc(f.name)}</div></div>`).join('') + sims.map(simCard).join('') + docker.map((d) => DK.card(d)).join('') + (BC ? BC.plus() : '');
  if (!state.files.length && !state.sub && !sims.length && !runs.length && !docker.length && !browsers.length) {
    if (BC) { BC.leave(); }
    drawing += 1;
    main.className = 'center';
    main.innerHTML = `<div class="empty">${esc(T(state.chat ? 'previewEmpty' : 'previewNoChat'))}</div>`;
    return;
  }
  const keys = [...(state.sub ? [subKey(state.sub)] : []), ...runs.map((r) => r.key), ...browsers.map((b) => b.key), ...state.files.map((f) => f.path), ...sims.map((s) => s.key), ...docker.map((d) => d.key)];
  // A simulator is shown only when picked: its card is in every chat's list, and a chat with
  // nothing of its own to show must not fall back to it.
  const pick = keys.includes(state.select) ? state.select : state.files.length ? state.files[0].path : state.sub ? subKey(state.sub) : browsers.length ? browsers[0].key : null;
  if (pick) { select(pick); return; }
  if (BC) { BC.leave(); }
  drawing += 1;
  selected = null;
  strip.querySelectorAll('.card').forEach((c) => c.classList.remove('on'));
  main.className = 'center';
  main.innerHTML = `<div class="empty">${esc(T(state.chat ? 'previewEmptySims' : 'previewNoChatSims'))}</div>`;
  // Nothing is shown: a simulator another chat was watching stops streaming.
  vscodeApi.postMessage({ type: 'select', file: null });
}

/** Clicks in the strip: a card, its close button, the "+". */
function onStrip(e) {
  const close = e.target.closest('[data-dkclose]');
  if (close) { vscodeApi.postMessage({ type: 'dockerCloseCard', file: close.dataset.dkclose }); return; }
  const bclose = e.target.closest('[data-bclose]');
  if (bclose && BC) { BC.close(bclose.dataset.bclose); vscodeApi.postMessage({ type: 'browserClose', key: bclose.dataset.bclose }); return; }
  if (e.target.closest('[data-act="newBrowser"]')) { vscodeApi.postMessage({ type: 'browserNew' }); return; }
  const card = e.target.closest('[data-file]');
  if (card) { select(card.dataset.file); }
}
function onHead(e) {
  if (e.target.closest('[data-act="newBrowser"]')) { vscodeApi.postMessage({ type: 'browserNew' }); return; }
  if (e.target.closest('[data-act="open"]') && selected && !selected.startsWith('sub:')) { vscodeApi.postMessage({ type: 'open', file: selected }); }
}

/**
 * A message from the extension. `e` is the page's message event in its own tab, checked here; in the
 * shell the shell page has checked already that the extension sent it (FaustianShell.listen).
 */
function receive(data, e) {
  if (!data || typeof data !== 'object') { return; }
  e = e || { data, origin: location.origin, source: null };
  if (e.data.type === 'state') { state = e.data; draw(); }
  else if (e.data.type === 'content' && e.data.file === selected) { showContent(e.data); }
  else if (e.data.type === 'frame') {
    // Frames are of a device; the view shown may be its card or a run on it.
    lastFrame = { device: e.data.device, src: e.data.src };
    const img = main.className === 'sim' && main.dataset.device === e.data.device ? main.querySelector('.simimg') : null;
    if (img) { img.src = e.data.src; } else { vscodeApi.postMessage({ type: 'frameShown' }); }
  }
  else if (e.data.type === 'run') { updateRun(e.data.run); }
  else if (e.data.type === 'browserNav' && BC) { BC.nav(e.data.key, e.data.url); }
  else if (e.data.type === 'browserDrop' && BC) { BC.drop(e.data.id); }
  // An agent's step comes from the extension only (through the webview's host, of this page's own
  // origin), never from a frame shown here (other origins, or one of this page's frames).
  else if (e.data.type === 'browserAgent' && BC) { if (e.origin === location.origin && ![...document.querySelectorAll('iframe')].some((f) => f.contentWindow === e.source)) { BC.agent(e.data); } }
  else if (DK && /^docker[A-Z]/.test(e.data.type)) { if (e.data.file === selected) { DK.message(e.data); } }
  else if (e.data.type === 'sub') {
    // A subagent changed: its card is redrawn, and the view when it is the one shown.
    state.sub = e.data.sub;
    const card = strip.querySelector('.subcard');
    if (card) { card.outerHTML = subCard(e.data.sub); strip.querySelector('.subcard').classList.toggle('on', selected === subKey(e.data.sub)); }
    else { draw(); }
    if (selected === subKey(e.data.sub) && shownSub) { showSub(e.data.sub); }
  }
}

/**
 * Starts the page in `root` (which holds #head, #strip and #main), talking to the extension
 * through `api.postMessage`. Once per page.
 */
function mount(root, api) {
  if (head) { return { receive }; }
  vscodeApi = api;
  box = root === document ? document.documentElement : root;
  const find = (id) => (root === document ? document.getElementById(id) : root.querySelector(`#${id}`));
  head = find('head');
  strip = find('strip');
  main = find('main');
  strip.addEventListener('click', onStrip);
  head.addEventListener('click', onHead);
  // Agents' steps (agentbrowser.js) pass through the cards to the editor's browser, from the start.
  if (BC && BC.init) { BC.init(vscodeApi, root); }
  vscodeApi.postMessage({ type: 'ready' });
  return { receive };
}

if (window.FaustianShell) {
  // Inside the shell's page: Ajanlar mounts it in its column and hands it the extension's messages.
  window.FaustianPreview = { mount };
} else {
  mount(document, typeof acquireVsCodeApi === 'function' ? acquireVsCodeApi() : { postMessage() {} });
  window.addEventListener('message', (e) => receive(e.data, e));
}
