// The shared chat screen: the same timeline and the same composer whatever the agent is.
(function () {
  const vscode = acquireVsCodeApi();
  const log = document.getElementById('log');
  const input = document.getElementById('input');
  const bar = document.getElementById('bar');
  const queue = document.getElementById('queue');
  const menu = document.getElementById('menu');

  const TOOL_COLORS = { claude: '#d97757', codex: '#10a37f', gemini: '#4f8cfa', antigravity: '#9a7bf7' };
  const STR = window.STR || {};
  /** Interface string for `key`, with `{0}`, `{1}`… replaced by `args`. */
  const T = (key, ...args) => args.reduce((s, a, i) => s.split(`{${i}}`).join(String(a)), STR[key] ?? key);
  const VERBS = { read: 'vRead', edit: 'vEdit', delete: 'vDelete', move: 'vMove', search: 'vSearch', execute: 'vExecute', think: 'vThink', fetch: 'vFetch' };
  const FILE_KINDS = ['read', 'edit', 'delete', 'move'];

  /** @type {Map<string, any>} */
  const items = new Map();
  /** Boxes the user expanded (kept across repaints). */
  const opened = new Set();
  let order = [];
  let meta = { state: 'starting', options: [], commands: [], queued: [], peers: [], nickname: '', account: { tool: 'claude', label: '' }, usage: null };

  const esc = (s) => String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
  const busy = () => ['starting', 'running', 'permission'].includes(meta.state);

  // ---- Markdown → HTML (small, tolerant of streamed text) ----

  /** Inline formats: code, bold, italic, link. */
  function inline(s) {
    return esc(s)
      .replace(/`([^`]+)`/g, '<code>$1</code>')
      .replace(/\*\*([^*]+)\*\*/g, '<b>$1</b>')
      .replace(/(^|[^*\w])\*([^*\s][^*]*)\*(?![*\w])/g, '$1<i>$2</i>')
      .replace(/\[([^\]]+)\]\((https?:[^)\s]+)\)/g, '<a href="$2">$1</a>')
      // Links to local files open in the editor instead of leaving it.
      .replace(/\[([^\]]+)\]\(file:\/\/(\/[^)\s]+)\)/g, (all, text, file) => `<a class="path" data-act="file" data-path="${decodeURIComponent(file)}">${text}</a>`);
  }

  /** Converts blocks: heading, list, code block, table, quote, paragraph. */
  function markdown(src) {
    const out = [];
    let para = [], list = null, code = null, table = [];
    const flushPara = () => { if (para.length) { out.push(`<p>${inline(para.join(' '))}</p>`); para = []; } };
    const closeList = () => { if (list) { out.push(`</${list}>`); list = null; } };
    const flushTable = () => {
      if (!table.length) { return; }
      const rows = table.filter((r) => !r.every((c) => /^[-: ]*$/.test(c)));
      out.push('<table>' + rows.map((r, i) => '<tr>' + r.map((c) => `<${i ? 'td' : 'th'}>${inline(c)}</${i ? 'td' : 'th'}>`).join('') + '</tr>').join('') + '</table>');
      table = [];
    };
    const closeAll = () => { flushPara(); closeList(); flushTable(); };
    for (const raw of src.split('\n')) {
      const line = raw.trim();
      if (line.startsWith('```')) {
        if (code) { out.push(`<pre><code>${esc(code.join('\n'))}</code></pre>`); code = null; } else { closeAll(); code = []; }
        continue;
      }
      if (code) { code.push(raw); continue; }
      let m;
      if (!line) { closeAll(); }
      else if ((m = line.match(/^(#{1,4})\s+(.*)$/))) { closeAll(); out.push(`<h${m[1].length}>${inline(m[2])}</h${m[1].length}>`); }
      else if (line.startsWith('|')) { flushPara(); closeList(); table.push(line.replace(/^\||\|$/g, '').split('|').map((c) => c.trim())); }
      else if ((m = line.match(/^[-*]\s+(.*)$/))) { flushPara(); flushTable(); if (list !== 'ul') { closeList(); out.push('<ul>'); list = 'ul'; } out.push(`<li>${inline(m[1])}</li>`); }
      else if ((m = line.match(/^\d+\.\s+(.*)$/))) { flushPara(); flushTable(); if (list !== 'ol') { closeList(); out.push('<ol>'); list = 'ol'; } out.push(`<li>${inline(m[1])}</li>`); }
      else if (line.startsWith('>')) { closeAll(); out.push(`<blockquote>${inline(line.replace(/^>\s?/, ''))}</blockquote>`); }
      else { closeList(); flushTable(); para.push(line); }
    }
    closeAll();
    if (code) { out.push(`<pre><code>${esc(code.join('\n'))}</code></pre>`); }
    return out.join('');
  }

  // ---- File diff ----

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
    const name = d.path.split('/').pop();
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

  // ---- Transcript items ----

  function ioBox(key, rows) {
    const shown = rows.filter((r) => r[1]);
    if (!shown.length) { return ''; }
    return `<div class="io ${opened.has(key) ? 'open' : ''}" data-act="toggle" data-key="${key}">${shown.map((r) => `<div class="row"><span class="lab">${r[0]}</span><pre>${esc(r[1].length > 20000 ? r[1].slice(0, 20000) + '\n…' : r[1])}</pre></div>`).join('')}</div>`;
  }

  function shortPath(p) {
    const parts = p.split('/').filter(Boolean);
    return parts.length > 3 ? '…/' + parts.slice(-2).join('/') : p;
  }

  function toolHtml(item) {
    const verb = T(VERBS[item.toolKind] || 'vOther');
    const isFile = FILE_KINDS.includes(item.toolKind);
    const loc = item.locations[0];
    const target = isFile ? (item.input || (loc && loc.path) || item.title) : item.toolKind === 'execute' ? (item.note || item.title) : (item.input || item.title);
    const sum = isFile
      ? `<span class="path" data-act="file" data-path="${esc(item.input || (loc && loc.path) || '')}" data-line="${loc && loc.line || ''}">${esc(shortPath(target))}</span>`
      : `<span class="sum">${esc(target)}</span>`;
    let body = '';
    if (item.toolKind === 'execute') { body = ioBox(item.id, [['IN', item.input], ['OUT', item.output]]); }
    else if (item.diffs.length) { body = item.diffs.map((_, i) => diffBox(item, i)).join(''); }
    else if (item.toolKind !== 'read' && item.output) { body = ioBox(item.id, [['OUT', item.output]]); }
    const cls = item.status === 'completed' ? 'ok' : item.status === 'failed' ? 'bad' : 'run';
    return { cls, html: `<div class="head"><b>${verb}</b>${sum}${item.status === 'failed' ? `<span class="fail">${esc(T('failed'))}</span>` : ''}</div>${body}` };
  }

  /**
   * A subagent: header with title and state, then the task, its tool calls and its report. While it
   * runs the latest tool calls are shown; when it is done it collapses to the header and the result.
   */
  function subagentHtml(item) {
    const open = opened.has(item.id);
    const running = item.state === 'running';
    const cls = running ? 'run' : item.stopReason && item.stopReason !== 'end_turn' ? 'bad' : 'ok';
    const shown = open ? item.tools : running ? item.tools.slice(-3) : [];
    const hidden = item.tools.length - shown.length;
    const tools = shown.map((tool) => {
      const th = toolHtml(tool);
      return `<div class="step ${th.cls}">${open ? th.html : th.html.split('</div>')[0] + '</div>'}</div>`;
    }).join('');
    const clamp = (label, text, md) => (text ? `<div class="sub-part ${open ? 'open' : ''}"><span class="lab">${esc(T(label))}</span><div class="txt">${md ? `<div class="md">${markdown(text)}</div>` : esc(text)}</div></div>` : '');
    const html = `<div class="head sub-head" data-act="toggle-sub" data-key="${item.id}"><b>${esc(T('vSubagent'))}</b><span class="sum">${esc(item.title || item.agentType)}</span>${item.title && item.agentType ? `<span class="tag">${esc(item.agentType)}</span>` : ''}<span class="tag">${esc(item.tools.length === 1 ? T('subTool1') : T('subTools', item.tools.length))}</span>${!running && cls === 'bad' ? `<span class="fail">${esc(T('subStopped'))}</span>` : ''}<span class="chev">${open ? '▾' : '▸'}</span></div>
      <div class="sub">${clamp('subTask', item.prompt, false)}${hidden > 0 && shown.length ? `<div class="sub-more">${esc(T('subMore', hidden))}</div>` : ''}${tools}${clamp('subResult', item.report, true)}</div>`;
    return { cls, html };
  }

  /** Paints an item into its DOM node. */
  function paint(node, item) {
    node.className = 'step';
    switch (item.kind) {
      case 'user':
        node.className = 'user';
        node.innerHTML = `<time>${item.label ? `<b>${esc(item.label)}</b> · ` : ''}${new Date(item.time).toLocaleTimeString(STR.lang === 'tr' ? 'tr-TR' : 'en-GB', { hour: '2-digit', minute: '2-digit' })}</time><div class="box">${esc(item.text)}</div>`;
        break;
      case 'agent':
        node.innerHTML = `<div class="md">${markdown(item.text)}</div>`;
        break;
      case 'thought':
        node.innerHTML = `<div class="thought ${opened.has(item.id) ? 'open' : ''}" data-act="toggle-thought" data-key="${item.id}">${esc(T('thought'))}<div class="body">${esc(item.text)}</div></div>`;
        break;
      case 'tool': {
        const t = toolHtml(item);
        node.classList.add(t.cls);
        node.innerHTML = t.html;
        break;
      }
      case 'subagent': {
        const sub = subagentHtml(item);
        node.classList.add(sub.cls);
        node.innerHTML = sub.html;
        break;
      }
      case 'plan':
        node.innerHTML = `<div class="plan"><b>${esc(T('plan'))}</b>${item.entries.map((e) => `<div class="${e.done ? 'done' : ''}">${e.done ? '✓' : '○'} ${esc(e.text)}</div>`).join('')}</div>`;
        break;
      case 'permission':
        if (!item.decision) { node.classList.add('run'); }
        node.innerHTML = `<div class="perm"><div class="head"><b>${esc(T('permission'))}</b><span class="sum">${esc(item.title)}</span></div>${ioBox(item.id, [['IN', item.detail]])}${item.decision
          ? `<div class="dec">${esc(T('decision', item.decision))}</div>`
          : `<div class="btns">${item.options.map((o) => `<button class="btn ${o.kind === 'allow_once' ? 'pri' : ''}" data-act="decide" data-item="${item.id}" data-option="${esc(o.id)}">${esc(o.label)}</button>`).join('')}</div>`}</div>`;
        break;
      default:
        node.className = 'notice';
        node.textContent = item.text || '';
    }
  }

  function renderLog(changed) {
    const stick = log.scrollHeight - log.scrollTop - log.clientHeight < 80;
    const keep = new Set(order);
    for (const node of [...log.children]) { if (node.dataset.id && !keep.has(node.dataset.id)) { node.remove(); } }
    let prev = null;
    for (const id of order) {
      let node = log.querySelector(`[data-id="${id}"]`);
      const fresh = !node;
      if (fresh) {
        node = document.createElement('div');
        node.dataset.id = id;
        if (prev) { prev.after(node); } else { log.prepend(node); }
      }
      if (fresh || changed.has(id)) { paint(node, items.get(id)); }
      prev = node;
    }
    let tail = log.querySelector('.tail');
    if (!tail) { tail = document.createElement('div'); tail.className = 'tail'; log.append(tail); } else { log.append(tail); }
    if (!order.length && !busy()) {
      tail.className = 'tail empty';
      tail.innerHTML = `<b>${esc(meta.nickname)}</b>${esc(T('ready', toolName(), meta.account.label))}`;
    } else if (busy()) {
      tail.className = 'tail working';
      const key = meta.state === 'starting' ? 'starting' : meta.state === 'permission' ? 'waiting' : 'working';
      const subs = order.filter((id) => items.get(id).kind === 'subagent' && items.get(id).state === 'running').length;
      tail.innerHTML = `<i>✱</i><span>${esc(T(key, meta.nickname))}${subs ? ' · ' + esc(subs === 1 ? T('subRunning1') : T('subRunning', subs)) : ''}</span>`;
    } else {
      tail.className = 'tail';
      tail.innerHTML = '';
    }
    if (stick) { log.scrollTop = log.scrollHeight; }
  }

  // ---- Composer ----

  const toolName = () => ({ claude: 'Claude Code', codex: 'Codex', gemini: 'Gemini CLI', antigravity: 'Antigravity' }[meta.account.tool] || meta.account.tool);

  /** This chat's subagents, in the order they were launched. */
  const subagents = () => order.map((id) => items.get(id)).filter((i) => i && i.kind === 'subagent');

  /** Scrolls to a subagent's box and opens it. */
  function revealSubagent(id) {
    const node = log.querySelector(`[data-id="${id}"]`);
    if (!node) { return; }
    opened.add(id);
    paint(node, items.get(id));
    node.scrollIntoView({ block: 'center', behavior: 'smooth' });
    node.classList.add('flash');
    setTimeout(() => node.classList.remove('flash'), 1200);
  }

  function renderBar() {
    const settings = meta.options.filter((o) => o.category !== 'mode');
    const mode = meta.options.find((o) => o.category === 'mode');
    const model = settings.find((o) => o.category === 'model') || settings[0];
    const effort = settings.find((o) => o.category === 'thought_level');
    const ctx = meta.usage && meta.usage.size ? `<span class="ctx">${esc(T('context', Math.round(meta.usage.used * 100 / meta.usage.size)))}</span>` : '';
    const running = meta.state === 'running' || meta.state === 'permission';
    // The chat's accent (composer border, working mark) is the account's colour, like its tab.
    document.documentElement.style.setProperty('--accent', meta.account.color || TOOL_COLORS[meta.account.tool] || '#d97757');
    const subsRunning = subagents().filter((i) => i.state === 'running').length;
    const linked = meta.peers.filter((p) => p.linked).map((p) => (p.title.length > 22 ? p.title.slice(0, 20) + '…' : p.title));
    bar.innerHTML = `
      <button class="ic" data-act="attach" aria-label="${esc(T('aAttach'))}">+</button>
      <button class="ic slash" data-act="commands" aria-label="${esc(T('aCommands'))}">/</button>
      <button class="pill" data-act="subs" aria-label="${esc(T('subList'))}"><span class="dot" style="background:${subsRunning ? 'var(--warn)' : 'var(--muted)'}"></span>${esc(subsRunning === 1 ? T('subPill1') : T('subPill', subsRunning))}</button>
      <button class="pill" data-act="links" aria-label=""${esc(T('lTalksWith'))}">⇄ ${esc(T('lTalksWith'))}${linked.length ? `<span class="dim">${esc(linked.join(', '))}</span>` : ''}</button>
      <span class="pill still place">${esc(meta.project || T('freeArea'))}</span>
      <span class="pill still"><span class="dot" style="background:${meta.account.color || TOOL_COLORS[meta.account.tool] || '#888'}"></span>${esc(meta.nickname)}<span class="dim">${esc(toolName())} · ${esc(meta.account.label)}</span></span>
      ${model ? `<button class="pill" data-act="settings">${esc(model.currentName)}${effort ? `<span class="dim">${esc(effort.currentName)}</span>` : ''}</button>` : ''}
      <span class="grow"></span>
      ${ctx}
      ${mode ? `<button class="mode" data-act="mode">⚡ ${esc(mode.currentName)}</button>` : ''}
      <button id="go" data-act="${running && !input.value.trim() ? 'cancel' : 'send'}" aria-label="${esc(T(running ? 'aStop' : 'aSend'))}">${running && !input.value.trim() ? '<span class="sq"></span>' : '↑'}</button>`;
    document.getElementById('go').toggleAttribute('disabled', !running && !input.value.trim());
    input.placeholder = busy() ? T('placeholderBusy') : T('placeholder', meta.nickname);
    queue.innerHTML = meta.queued.map((q, i) => `<div class="q">${esc(T('queued'))}<span>${esc(q)}</span><button data-act="unqueue" data-index="${i}" aria-label="${esc(T('aUnqueue'))}">✕</button></div>`).join('');
  }

  function send() {
    const text = input.value.trim();
    if (!text) { return; }
    input.value = '';
    grow();
    vscode.postMessage({ type: 'send', text });
    renderBar();
  }

  function grow() {
    input.style.height = 'auto';
    input.style.height = Math.min(input.scrollHeight, 220) + 'px';
  }

  // ---- Popup menu ----

  /**
   * Opens a menu above the anchor button.
   * @param {Element} anchor
   * @param {{title?: string, items: {label: string, hint?: string, checked?: boolean, pick: () => void}[]}[]} sections
   */
  function showMenu(anchor, sections) {
    const picks = [];
    menu.innerHTML = sections.map((s) => (s.title ? `<h6>${esc(s.title)}</h6>` : '') + s.items.map((it) => {
      picks.push(it.pick);
      return `<div class="it" data-pick="${picks.length - 1}"><span class="chk"${it.color ? ` style="color:${it.color}"` : ''}>${it.mark || (it.checked ? '✓' : '')}</span><span>${esc(it.label)}</span>${it.hint ? `<small>${esc(it.hint)}</small>` : ''}</div>`;
    }).join('')).join('') || `<h6>${esc(T('noOptions'))}</h6>`;
    menu.hidden = false;
    const r = anchor.getBoundingClientRect();
    menu.style.left = Math.max(8, Math.min(r.left, window.innerWidth - menu.offsetWidth - 8)) + 'px';
    menu.style.top = Math.max(8, r.top - menu.offsetHeight - 6) + 'px';
    menu.onclick = (e) => {
      const it = e.target.closest('[data-pick]');
      if (it) { picks[Number(it.dataset.pick)](); }
      menu.hidden = true;
    };
  }

  const optionSection = (o) => ({
    title: o.name,
    items: o.choices.map((c) => ({ label: c.name, checked: c.value === o.current, pick: () => vscode.postMessage({ type: 'option', id: o.id, value: c.value }) })),
  });

  // ---- Events ----

  document.addEventListener('click', (e) => {
    if (!menu.hidden && !e.target.closest('#menu')) { menu.hidden = true; }
    const link = e.target.closest('a[href]');
    if (link) { return; }
    const t = e.target.closest('[data-act]');
    if (!t) { return; }
    const d = t.dataset;
    switch (d.act) {
      case 'send': send(); break;
      case 'cancel': vscode.postMessage({ type: 'cancel' }); break;
      case 'attach': vscode.postMessage({ type: 'attach' }); break;
      case 'decide': vscode.postMessage({ type: 'decide', item: d.item, option: d.option }); break;
      case 'unqueue': vscode.postMessage({ type: 'unqueue', index: Number(d.index) }); break;
      case 'file': if (d.path) { vscode.postMessage({ type: 'openFile', path: d.path, line: Number(d.line) || null }); } break;
      case 'diff': vscode.postMessage({ type: 'openDiff', item: d.item, index: Number(d.index) }); break;
      case 'toggle-sub': {
        if (opened.has(d.key)) { opened.delete(d.key); } else { opened.add(d.key); }
        const node = log.querySelector(`[data-id="${d.key}"]`);
        if (node) { paint(node, items.get(d.key)); }
        break;
      }
      case 'toggle':
      case 'toggle-thought':
        if (window.getSelection().toString()) { break; }
        if (opened.has(d.key)) { opened.delete(d.key); } else { opened.add(d.key); }
        t.classList.toggle('open');
        break;
      case 'commands':
        e.stopPropagation();
        showMenu(t, [{ items: meta.commands.map((c) => ({ label: '/' + c.name, hint: c.description, pick: () => { input.value = `/${c.name} `; input.focus(); grow(); renderBar(); } })) }]);
        break;
      case 'subs': {
        e.stopPropagation();
        const entry = (i) => ({
          label: i.title || i.agentType || T('vSubagent'),
          hint: [i.agentType, i.tools.length === 1 ? T('subTool1') : T('subTools', i.tools.length)].filter(Boolean).join(' · '),
          mark: '●',
          color: i.state === 'running' ? 'var(--warn)' : i.stopReason && i.stopReason !== 'end_turn' ? 'var(--bad)' : 'var(--ok)',
          pick: () => revealSubagent(i.id),
        });
        const all = subagents();
        const running = all.filter((i) => i.state === 'running'), done = all.filter((i) => i.state !== 'running');
        showMenu(t, [
          ...(running.length ? [{ title: T('subListRunning'), items: running.map(entry) }] : []),
          ...(done.length ? [{ title: T('subListDone'), items: done.map(entry) }] : []),
          ...(all.length ? [] : [{ title: T('subNone'), items: [] }]),
        ]);
        break;
      }
      case 'links':
        e.stopPropagation();
        showMenu(t, [{ title: T(meta.peers.length ? 'lTalksWith' : 'noPeers'), items: meta.peers.map((p) => ({ label: p.title, hint: `${p.nickname} · ${p.label}`, checked: p.linked, pick: () => vscode.postMessage({ type: 'link', peer: p.id }) })) }]);
        break;
      case 'settings':
        e.stopPropagation();
        showMenu(t, meta.options.filter((o) => o.category !== 'mode').map(optionSection));
        break;
      case 'mode':
        e.stopPropagation();
        showMenu(t, meta.options.filter((o) => o.category === 'mode').map(optionSection));
        break;
      default:
    }
  });

  input.addEventListener('keydown', (e) => {
    if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) {
      e.preventDefault();
      send();
    } else if (e.key === 'Escape' && (meta.state === 'running' || meta.state === 'permission')) {
      vscode.postMessage({ type: 'cancel' });
    }
  });
  input.addEventListener('input', () => { grow(); renderBar(); });

  window.addEventListener('message', (e) => {
    const m = e.data;
    if (m.type === 'insert') {
      input.value += (input.value && !input.value.endsWith(' ') ? ' ' : '') + m.text;
      input.focus();
      grow();
      renderBar();
      return;
    }
    if (m.type !== 'update') { return; }
    meta = m.meta;
    order = m.order;
    const changed = new Set();
    for (const item of m.items) { items.set(item.id, item); changed.add(item.id); }
    renderLog(changed);
    renderBar();
  });

  renderBar();
  input.focus();
  vscode.postMessage({ type: 'ready' });
})();
