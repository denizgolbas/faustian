// Timeline steps shared by the chat screen and the preview panel: a tool call with its file diff
// or its input/output box. `window.FaustianSteps({ T, esc, opened })` returns the drawing functions;
// `opened` holds the boxes the user expanded, so each page keeps its own.
(function () {
  window.FaustianSteps = function ({ T, esc, opened }) {
    const VERBS = { read: 'vRead', edit: 'vEdit', delete: 'vDelete', move: 'vMove', search: 'vSearch', execute: 'vExecute', think: 'vThink', fetch: 'vFetch' };
    const FILE_KINDS = ['read', 'edit', 'delete', 'move'];

    /**
     * Line diff of two texts (longest common subsequence). Returns `null` for very long files.
     * @returns {{mark: string, text: string}[] | null}
     */
    function diffLines(oldText, newText) {
      const a = oldText ? oldText.split('\n') : [], b = newText.split('\n');
      if (a.length * b.length > 400000) { return null; }
      const n = a.length, m = b.length;
      const t = Array.from({ length: n + 1 }, () => new Uint16Array(m + 1));
      for (let i = n - 1; i >= 0; i--) { for (let j = m - 1; j >= 0; j--) { t[i][j] = a[i] === b[j] ? t[i + 1][j + 1] + 1 : Math.max(t[i + 1][j], t[i][j + 1]); } }
      const all = [];
      let i = 0, j = 0;
      while (i < n && j < m) {
        if (a[i] === b[j]) { all.push({ mark: ' ', text: a[i] }); i++; j++; }
        else if (t[i + 1][j] >= t[i][j + 1]) { all.push({ mark: '-', text: a[i++] }); }
        else { all.push({ mark: '+', text: b[j++] }); }
      }
      while (i < n) { all.push({ mark: '-', text: a[i++] }); }
      while (j < m) { all.push({ mark: '+', text: b[j++] }); }
      return all;
    }

    /** Diff box: file name, counts, changed lines and two lines of context. */
    function diffBox(item, index) {
      const d = item.diffs[index];
      const all = diffLines(d.oldText, d.newText);
      const name = d.path.split(/[\\/]/).pop();
      let body = `<div class="gap">${esc(T('diffTooLong'))}</div>`, added = '', removed = '';
      if (all) {
        added = all.filter((l) => l.mark === '+').length;
        removed = all.filter((l) => l.mark === '-').length;
        const keep = new Set();
        all.forEach((l, k) => { if (l.mark !== ' ') { for (let x = k - 2; x <= k + 2; x++) { keep.add(x); } } });
        let prev = -1;
        body = all.map((l, k) => {
          if (!keep.has(k)) { return ''; }
          const gap = prev >= 0 && k > prev + 1 ? '<div class="gap">⋯</div>' : '';
          prev = k;
          return `${gap}<div class="l ${l.mark === '+' ? 'a' : l.mark === '-' ? 'd' : ''}">${esc(l.mark + ' ' + l.text)}</div>`;
        }).join('');
      }
      return `<div class="diff"><div class="dh"><span>${esc(name)}</span><span class="add">+${added}</span><span class="del">−${removed}</span><span class="grow"></span><a data-act="diff" data-item="${item.id}" data-index="${index}">${esc(T('openDiff'))}</a></div><div class="lines">${body}</div></div>`;
    }


    function ioBox(key, rows) {
      const shown = rows.filter((r) => r[1]);
      if (!shown.length) { return ''; }
      return `<div class="io ${opened.has(key) ? 'open' : ''}" data-act="toggle" data-key="${key}">${shown.map((r) => `<div class="row"><span class="lab">${r[0]}</span><pre>${esc(r[1].length > 20000 ? r[1].slice(0, 20000) + '\n…' : r[1])}</pre></div>`).join('')}</div>`;
    }

    function shortPath(p) {
      const parts = p.split(/[\\/]/).filter(Boolean);
      return parts.length > 3 ? '…/' + parts.slice(-2).join('/') : p;
    }

    /** Claude Code's tool that starts a subagent ("Task", "Agent"): its own verb, not "Thought". */
    const SUB_TOOLS = ['Task', 'Agent'];
    const startsSub = (item) => SUB_TOOLS.includes(item.name) || (item.toolKind === 'think' && SUB_TOOLS.includes(item.title));

    /** How long a tool took (the hub's `endedAt` less when it came, `time`), as design/ says it ("0,3 sn", "12 sn", "2 dk 5 sn"; "<0,1 sn" for less); none while it runs. */
    function tookText(item) {
      if (!(item.endedAt > 0 && item.time > 0) || item.endedAt < item.time) { return ''; }
      const s = (item.endedAt - item.time) / 1000;
      if (s >= 60) { return T('tookMin', Math.floor(s / 60), Math.floor(s % 60)); }
      const n = s < 0.05 ? '<0.1' : s < 10 ? (Math.round(s * 10) / 10).toFixed(1) : String(Math.round(s));
      return T('tookSec', T('lang') === 'tr' ? n.replace('.', ',') : n);
    }

    function toolHtml(item) {
      const sub = startsSub(item);
      const verb = T(sub ? 'vSubagentStart' : VERBS[item.toolKind] || 'vOther');
      const isFile = FILE_KINDS.includes(item.toolKind);
      const loc = item.locations[0];
      const target = sub ? (item.note || (SUB_TOOLS.includes(item.title) ? '' : item.title))
        : isFile ? (item.input || (loc && loc.path) || item.title) : item.toolKind === 'execute' ? (item.note || item.title) : (item.input || item.title);
      const sum = isFile
        ? `<span class="path" data-act="file" data-path="${esc(item.input || (loc && loc.path) || '')}" data-line="${loc && loc.line || ''}">${esc(shortPath(target))}</span>`
        : `<span class="sum">${esc(target)}</span>`;
      let body = '';
      if (item.toolKind === 'execute') { body = ioBox(item.id, [['IN', item.input], ['OUT', item.output]]); }
      else if (item.diffs.length) { body = item.diffs.map((_, i) => diffBox(item, i)).join(''); }
      else if (item.toolKind !== 'read' && item.output) { body = ioBox(item.id, [['OUT', item.output]]); }
      const cls = item.status === 'completed' ? 'ok' : item.status === 'failed' ? 'bad' : 'run';
      const took = tookText(item);
      return { cls, html: `<div class="head"><b>${verb}</b>${sum}${item.status === 'failed' ? `<span class="fail">${esc(T('failed'))}</span>` : ''}${took ? `<span class="t">${esc(took)}</span>` : ''}</div>${body}` };
    }

    return { diffLines, diffBox, ioBox, shortPath, toolHtml };
  };
})();
