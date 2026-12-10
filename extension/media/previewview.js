// The preview panel: the files the agent of the chat in front has produced. One file is shown in
// full; with several, a strip of small previews sits beside it and picks which one is shown.
const vscodeApi = typeof acquireVsCodeApi === 'function' ? acquireVsCodeApi() : { postMessage() {} };
const STR = window.STR || {};
const { esc, markdown } = window.FaustianMarkdown;
const T = (key, ...args) => args.reduce((s, a, i) => s.split(`{${i}}`).join(String(a)), STR[key] ?? key);
const head = document.getElementById('head');
const strip = document.getElementById('strip');
const main = document.getElementById('main');
let state = { chat: null, files: [] };
let selected = null;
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
    const doc = await lib.getDocument({ data: new Uint8Array(await (await fetch(src)).arrayBuffer()) }).promise;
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
  const name = String(file).split('/').pop().toLowerCase();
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

/** Shows a file's content in the main area. */
async function showContent(c) {
  const token = ++drawing;
  main.onclick = null;
  let extra = {};
  if (c.kind === 'image') { main.className = 'center'; main.innerHTML = `<img class="full" src="${esc(c.src)}" alt="">`; }
  else if (c.kind === 'pdf') { extra = await showPdf(c.src, token); }
  else if (c.kind === 'table') { showTable(c.table, 0); extra = { sheets: c.table.sheets.length }; }
  else if (c.kind === 'markdown') { main.className = ''; main.innerHTML = `<div class="md">${markdown(c.text)}</div>`; highlightBlocks(main); }
  else if (c.kind === 'text') { main.className = ''; const view = codeView(c.text, c.file); main.innerHTML = view.html; extra = { language: view.language }; }
  else { main.className = 'center'; main.innerHTML = `<div class="empty">${esc(T('previewNone'))}</div>`; }
  if (token === drawing) { main.scrollTop = 0; vscodeApi.postMessage({ type: 'rendered', file: c.file, kind: c.kind, ...extra }); }
}

function thumb(f) {
  if (f.kind === 'image') { return `<img loading="lazy" src="${esc(f.src)}" alt="">`; }
  if (f.text) { return `<pre class="hljs">${f.kind === 'text' ? highlight(f.text, f.path).html : esc(f.text)}</pre>`; }
  return `<span class="type">${esc(f.ext.replace('.', '').toUpperCase() || 'FILE')}</span>`;
}

function select(file) {
  selected = file;
  for (const card of strip.children) { card.classList.toggle('on', card.dataset.file === file); }
  const f = state.files.find((x) => x.path === file);
  head.querySelector('small').textContent = f ? `${f.name} · ${f.where}` : '';
  vscodeApi.postMessage({ type: 'select', file });
}

function draw() {
  const chat = state.chat || {};
  document.documentElement.style.setProperty('--accent', chat.color || '');
  head.innerHTML = `<span class="dot"></span><b>${esc(chat.title || '')}</b><small></small>${state.files.length ? `<button data-act="open">${esc(T('previewOpen'))}</button>` : ''}`;
  strip.className = state.files.length > 1 ? '' : 'single';
  strip.innerHTML = state.files.map((f) => `<div class="card" data-file="${esc(f.path)}"><div class="thumb">${thumb(f)}</div><div class="cap">${esc(f.name)}</div></div>`).join('');
  if (!state.files.length) {
    drawing += 1;
    main.className = 'center';
    main.innerHTML = `<div class="empty">${esc(T('previewEmpty'))}</div>`;
    return;
  }
  select(state.select && state.files.some((f) => f.path === state.select) ? state.select : state.files[0].path);
}

strip.addEventListener('click', (e) => {
  const card = e.target.closest('[data-file]');
  if (card) { select(card.dataset.file); }
});
head.addEventListener('click', (e) => {
  if (e.target.closest('[data-act="open"]') && selected) { vscodeApi.postMessage({ type: 'open', file: selected }); }
});
window.addEventListener('message', (e) => {
  if (e.data.type === 'state') { state = e.data; draw(); }
  else if (e.data.type === 'content' && e.data.file === selected) { showContent(e.data); }
});
vscodeApi.postMessage({ type: 'ready' });
