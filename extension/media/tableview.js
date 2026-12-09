// Table viewer: the sheets of a workbook (or one delimited file) as scrollable grids.
(function () {
  const vscodeApi = typeof acquireVsCodeApi === 'function' ? acquireVsCodeApi() : { postMessage() {} };
  const STR = window.STR || {};
  const tabs = document.getElementById('tabs');
  const grid = document.getElementById('grid');
  const esc = (s) => String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');
  let data = { sheets: [] };
  let current = 0;

  /** Column number to letters: 0 → A, 26 → AA. */
  function letters(n) {
    let s = '';
    for (n += 1; n > 0; n = Math.floor((n - 1) / 26)) { s = String.fromCharCode(65 + ((n - 1) % 26)) + s; }
    return s;
  }

  function draw() {
    tabs.innerHTML = data.sheets.length > 1 ? data.sheets.map((s, i) => `<button class="${i === current ? 'on' : ''}" data-sheet="${i}">${esc(s.name)}</button>`).join('') : '';
    tabs.style.display = data.sheets.length > 1 ? '' : 'none';
    const sheet = data.sheets[current];
    if (!sheet || !sheet.rows.length) { grid.innerHTML = `<div class="note">${esc(STR.tableEmpty || 'This sheet is empty.')}</div>`; return; }
    const width = Math.max(...sheet.rows.map((r) => r.length));
    const head = `<tr><th class="corner"></th>${Array.from({ length: width }, (_, i) => `<th>${letters(i)}</th>`).join('')}</tr>`;
    const body = sheet.rows.map((row, r) => `<tr class="${r === 0 ? 'head' : ''}"><td class="rn">${r + 1}</td>${Array.from({ length: width }, (_, c) => {
      const v = row[c] ?? '';
      return `<td class="${v !== '' && !Number.isNaN(Number(String(v).replace(',', '.'))) ? 'num' : ''}">${esc(v)}</td>`;
    }).join('')}</tr>`).join('');
    const more = sheet.total > sheet.rows.length ? `<div class="note">${esc((STR.tableMore || 'Showing the first {0} of {1} rows.').replace('{0}', sheet.rows.length).replace('{1}', sheet.total))}</div>` : '';
    grid.innerHTML = `<table>${head}${body}</table>${more}`;
    grid.scrollTop = 0;
  }

  tabs.addEventListener('click', (e) => {
    const b = e.target.closest('[data-sheet]');
    if (b) { current = Number(b.dataset.sheet); draw(); }
  });
  window.addEventListener('message', (e) => {
    if (e.data.type === 'table') { data = e.data.table; current = 0; draw(); vscodeApi.postMessage({ type: 'rendered', sheets: data.sheets.length }); }
    if (e.data.type === 'failed') { grid.innerHTML = `<div class="note">${esc(e.data.message)}</div>`; }
  });
  vscodeApi.postMessage({ type: 'ready' });
})();
