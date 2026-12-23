// The head of Kod's files (docs/plans/redesign/5-kod.html .fh): the project's name, its branch, and the
// switch between the files the agents changed and all files. The extension's side is shell/kod.js.
(function () {
  'use strict';
  const vscode = acquireVsCodeApi();
  const el = (tag, cls, text) => { const e = document.createElement(tag); if (cls) { e.className = cls; } if (text != null) { e.textContent = String(text); } return e; };
  const NS = 'http://www.w3.org/2000/svg';
  const branchIcon = () => {
    const s = document.createElementNS(NS, 'svg');
    for (const [k, v] of Object.entries({ width: 12, height: 12, viewBox: '0 0 24 24', fill: 'none', stroke: 'currentColor', 'stroke-width': 1.8, 'stroke-linecap': 'round' })) { s.setAttribute(k, v); }
    for (const [t, a] of [['line', { x1: 6, y1: 3, x2: 6, y2: 15 }], ['circle', { cx: 18, cy: 6, r: 3 }], ['circle', { cx: 6, cy: 18, r: 3 }], ['path', { d: 'M18 9a9 9 0 0 1-9 9' }]]) {
      const e = document.createElementNS(NS, t);
      for (const [k, v] of Object.entries(a)) { e.setAttribute(k, v); }
      s.append(e);
    }
    return s;
  };
  const root = document.getElementById('root');
  window.addEventListener('message', (e) => {
    const m = e.data;
    if (!m || m.op !== 'state') { return; }
    const top = el('div', 'row');
    top.append(el('b', 'k-proj ell', m.name || 'Klasör yok'));
    if (m.branch) { const chip = el('span', 'chip k-branch'); chip.append(branchIcon(), el('span', 'ell', m.branch)); chip.title = 'Dal'; top.append(chip); }
    const seg = el('div', 'seg');
    for (const [value, text] of [['agents', `Ajanların değiştirdikleri · ${Number(m.count) || 0}`], ['all', 'Tümü']]) {
      const a = el('button', value === m.filter ? 'on' : '', text);
      a.type = 'button';
      a.title = text;
      a.setAttribute('aria-pressed', String(value === m.filter));
      a.addEventListener('click', () => vscode.postMessage({ op: 'filter', value }));
      seg.append(a);
    }
    root.replaceChildren(top, seg);
  });
  vscode.postMessage({ op: 'ready' });
})();
