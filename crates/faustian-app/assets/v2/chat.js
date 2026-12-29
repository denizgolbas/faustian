// The shared chat screen: the same timeline and the same composer whatever the agent is.
(function () {
  const vscode = acquireVsCodeApi();
  const log = document.getElementById('log');
  const input = document.getElementById('input');
  const bar = document.getElementById('bar');
  const queue = document.getElementById('queue');
  const menu = document.getElementById('menu');

  const TOOL_COLORS = { claude: '#d97757', codex: '#10a37f', gemini: '#4f8cfa', antigravity: '#9a7bf7', grok: '#c2c8d0', opencode: '#fab283', deepseek: '#4d6bfe' };
  const STR = window.STR || {};
  /** Interface string for `key`, with `{0}`, `{1}`… replaced by `args`. */
  const T = (key, ...args) => args.reduce((s, a, i) => s.split(`{${i}}`).join(String(a)), STR[key] ?? key);
  // A text the window wrote in its own language, with the key it took it from: this screen's own
  // string for the key when it has one, since a phone may be in another language than the computer.
  const said = (key, text) => (key && typeof STR[key] === 'string' ? STR[key] : text);

  /** @type {Map<string, any>} */
  const items = new Map();
  /** Boxes the user expanded (kept across repaints, and by the extension while the tab is hidden). */
  const opened = new Set();
  let order = [];
  /** Each drawn item's node, by item id. */
  const nodes = new Map();
  /**
   * A long chat is drawn from its last PAGE items; older ones are drawn when the user scrolls up
   * to them. `first` is the index of the first item drawn.
   */
  const PAGE = window.CHAT_PAGE || 200;
  let first = 0;
  /**
   * On a phone a long chat comes as its end only (remote/pages.js): the order names every item,
   * but the ones before `floor()` are not here yet. Scrolling up to them asks the page around this
   * screen for the next page (`earlier`), and the row above the items says that one is coming.
   * In the editor every item is here, and none is asked for.
   */
  const EARLIER = 100;
  let asking = false;
  /** After a page that did not come, the next is asked for no sooner than this. */
  let askAgainAt = 0;
  /** Index of the first item that is here: the ones before it are still on the computer. */
  function floor() {
    let i = 0;
    while (i < order.length && !items.has(order[i])) { i++; }
    return i;
  }
  /** True once the first whole chat came: until then the page has no view worth keeping. */
  let gotChat = false;
  let meta = { state: 'starting', options: [], commands: [], queued: [], peers: [], accounts: [], nickname: '', account: { tool: 'claude', label: '' }, usage: null };

  // The Markdown renderer is shared with the preview panel (media/md.js).
  const { esc, linkify, markdown, blocks } = window.FaustianMarkdown;
  const busy = () => ['starting', 'running', 'permission'].includes(meta.state);
  /** True in the phone page's frame (remote/frame.js): a narrow screen, fingers, no panel beside the chat. */
  const PHONE = !!window.FAUSTIAN_PHONE;

  // Tool calls, diffs and input/output boxes are drawn by the code shared with the preview panel (media/steps.js).
  const { ioBox, toolHtml } = window.FaustianSteps({ T, esc, opened });

  // ---- Transcript items ----

  /**
   * A subagent: header with title and state, then the task, its latest tool calls while it runs and
   * its report. Clicking it shows the whole subagent, live, in the preview panel beside the chat.
   */
  function subagentHtml(item) {
    const running = item.state === 'running';
    const cls = running ? 'run' : item.stopReason && item.stopReason !== 'end_turn' ? 'bad' : 'ok';
    const shown = running ? item.tools.slice(-3) : [];
    const hidden = item.tools.length - shown.length;
    const tools = shown.map((tool) => {
      const th = toolHtml(tool);
      return `<div class="step ${th.cls}">${th.html.split('</div>')[0]}</div></div>`;
    }).join('');
    const clamp = (label, text, md) => (text ? `<div class="sub-part"><span class="lab">${esc(T(label))}</span><div class="txt">${md ? `<div class="md">${markdown(text)}</div>` : esc(text)}</div></div>` : '');
    const html = `<div class="head sub-head" data-act="show-sub" data-key="${item.id}"><b>${esc(T('vSubagent'))}</b><span class="sum">${esc(item.title || item.agentType)}</span>${item.title && item.agentType ? `<span class="tag">${esc(item.agentType)}</span>` : ''}${item.tools.length ? `<span class="tag">${esc(item.tools.length === 1 ? T('subTool1') : T('subTools', item.tools.length))}</span>` : ''}${!running && cls === 'bad' ? `<span class="fail">${esc(T('subStopped'))}</span>` : ''}<span class="chev">${esc(T('subShow'))} ›</span></div>
      <div class="sub" data-act="show-sub" data-key="${item.id}">${clamp('subTask', item.prompt, false)}${hidden > 0 && shown.length ? `<div class="sub-more">${esc(T('subMore', hidden))}</div>` : ''}${tools}${clamp('subResult', item.report, true)}</div>`;
    return { cls: `${cls}${item.id === shownSub ? ' shown' : ''}`, html };
  }

  /** What a permission request wants, by its tool's kind, as design/'s card heads it ("Komut çalıştırmak istiyor"). */
  const inTr = () => STR.lang === 'tr';
  function permAsk(item) {
    // A question that says what it wants in words of its own (b3's reach question: "Sohbet 1 bu sohbetin mesajlarını okumak istiyor.").
    if (item.ask) { return item.ask; }
    const k = item.toolKind || '';
    const writes = k === 'edit' && /^Write\b/.test(item.title || '');
    const [tr, en] = k === 'execute' ? ['Komut çalıştırmak istiyor', 'Wants to run a command']
      : writes ? ['Dosya yazmak istiyor', 'Wants to write a file']
      : k === 'edit' ? ['Dosya düzenlemek istiyor', 'Wants to edit a file']
      : k === 'read' ? ['Dosya okumak istiyor', 'Wants to read a file']
      : k === 'delete' ? ['Dosya silmek istiyor', 'Wants to delete a file']
      : k === 'move' ? ['Dosya taşımak istiyor', 'Wants to move a file']
      : k === 'search' ? ['Arama yapmak istiyor', 'Wants to search']
      : k === 'fetch' ? ['İnternetten bir şey almak istiyor', 'Wants to fetch from the web']
      : ['İzin istiyor', 'Asks for permission'];
    return inTr() ? tr : en;
  }
  /** A permission option's words and its letter (design/: "Bir kez izin ver Y · Bu komuta hep A · Reddet N"). */
  function permOption(item, o) {
    const words = o.kind === 'allow_always' && item.toolKind === 'execute' ? (inTr() ? 'Bu komuta hep' : 'Always for this command') : said(o.key, o.label);
    const letter = { allow_once: 'Y', allow_always: 'A', reject_once: 'N' }[o.kind] || '';
    return `${esc(words)}${letter ? `<kbd class="fa-key" aria-hidden="true">${letter}</kbd>` : ''}`;
  }

  /** A permission request: what it wants (the hub's title under it when it says more than what is asked), what is asked, then its buttons, or the decision once it is made. */
  function permissionHtml(item) {
    const why = item.title && !(item.detail && item.title.includes(item.detail)) ? `<div class="why">${esc(item.title)}</div>` : '';
    return `<div class="perm" data-kind="${esc(item.toolKind || '')}"><div class="head"><b>${esc(T('permission'))}</b><span class="sum" title="${esc(item.title || '')}">${esc(permAsk(item))}</span>${item.openFrom ? ` <button class="btn" data-act="openFrom" data-item="${esc(item.id)}"${item.args && item.args.fromName ? ` aria-label="${esc(T('handedFromOpen') + ': ' + item.args.fromName)}"` : ''}>${esc(T('handedFromOpen'))}</button>` : ''}</div>${why}${ioBox(item.id, [['IN', item.detail]])}${item.decision
      ? `<div class="dec">${esc(T('decision', said(item.decisionKey, item.decision)))}</div>`
      : `<div class="btns">${item.options.map((o) => `<button class="btn ${o.kind === 'allow_once' ? 'pri' : ''}" data-act="decide" data-item="${item.id}" data-option="${esc(o.id)}" data-kind="${esc(o.kind || '')}">${permOption(item, o)}</button>`).join('')}</div>`}</div>`;
  }

  /** Each code block gets its own copy button. */
  function copyButtons(pres) { pres.forEach((pre) => { const b = document.createElement('button'); b.className = 'copy'; b.dataset.act = 'copyCode'; b.textContent = T('copy'); pre.prepend(b); }); }

  /** The ends of the blocks that grow as an answer streams, and where in their element what they get goes. */
  const GROWS = { P: ['</p>', (el) => el], UL: ['</ul>', (el) => el], OL: ['</ol>', (el) => el], PRE: ['</code></pre>', (el) => el.querySelector('code')] };

  /** When block `now` is block `was` with more before its end, adds that to `el` (the element drawn
   * from `was`) and says so; else leaves it. A streaming paragraph was built again whole, every
   * line and break of it, at each update: by tens of thousands of nodes a turn. */
  function grewAtEnd(el, was, now) {
    const g = GROWS[el && el.tagName];
    if (!g) { return false; }
    const [end, into] = g;
    if (!was.endsWith(end) || !now.endsWith(end)) { return false; }
    const head = was.slice(0, -end.length);
    if (!now.startsWith(head)) { return false; }
    const more = now.slice(head.length, -end.length);
    const target = into(el);
    if (!more || !target || more.toLowerCase().includes(end.slice(0, end.indexOf('>')))) { return false; }
    target.insertAdjacentHTML('beforeend', more);
    return true;
  }

  /** An answer's text into its node: drawn whole the first time; after that only from its first block
   * that changed, as a streaming answer changes only its last (the web view's memory grew with every
   * drawing of the whole answer, and was not given back). */
  function paintMd(node, item) {
    const now = blocks(item.text);
    const md = node.faMd;
    if (!md || md.parentNode !== node) {
      node.innerHTML = `<button class="copy" data-act="copy" data-key="${item.id}">${esc(T('copy'))}</button><div class="md">${now.join('')}</div>`;
      node.faMd = node.querySelector(':scope > .md');
      node.faBlocks = now;
      copyButtons(node.querySelectorAll('.md pre'));
      return;
    }
    const was = node.faBlocks;
    let same = 0;
    while (same < was.length && same < now.length && was[same] === now[same]) { same++; }
    // The first changed block only grew at its end (a paragraph's next line, a list's next item, a
    // code block's next line): what it got is added to its element, the rest of it kept.
    if (same < was.length && same < now.length && md.children.length === was.length && grewAtEnd(md.children[same], was[same], now[same])) { same++; }
    while (md.children.length > same) { md.lastElementChild.remove(); }
    md.insertAdjacentHTML('beforeend', now.slice(same).join(''));
    copyButtons([...md.children].slice(same).filter((n) => n.tagName === 'PRE'));
    node.faBlocks = now;
  }

  /** Paints an item into its DOM node. */
  function paint(node, item) {
    if (item.kind !== 'agent') { node.faMd = null; }
    node.className = 'step';
    switch (item.kind) {
      case 'user':
        node.className = 'user';
        node.innerHTML = `<button class="copy" data-act="copy" data-key="${item.id}">${esc(T('copy'))}</button><time>${item.label ? `<b>${esc(item.label)}</b> · ` : ''}${new Date(item.time).toLocaleTimeString(STR.lang === 'tr' ? 'tr-TR' : 'en-GB', { hour: '2-digit', minute: '2-digit' })}</time><div class="box">${linkify(esc(item.text))}</div>`;
        break;
      case 'agent':
        paintMd(node, item);
        break;
      case 'thought':
        node.innerHTML = `<div class="thought ${opened.has(item.id) ? 'open' : ''}" data-act="toggle-thought" data-key="${item.id}">${esc(T('thought'))}<div class="body">${esc(item.text)}</div></div>`;
        break;
      case 'tool': {
        const t = toolHtml(item);
        node.classList.add(t.cls);
        node.innerHTML = t.html;
        // On a phone two or three open steps fill the screen: a step is its one line, and its diff or
        // its input and output open on a tap of that line. What was opened is kept by item id, as
        // the step is painted anew at every update of a running turn.
        if (PHONE && node.children.length > 1) { node.classList.add('fold'); node.classList.toggle('open', opened.has(STEP + item.id)); }
        break;
      }
      case 'subagent': {
        const sub = subagentHtml(item);
        node.classList.add(...sub.cls.split(' '));
        node.innerHTML = sub.html;
        break;
      }
      case 'mcp': {
        // MCP servers that did not start: one line, the reasons when opened.
        const all = [...item.failed.map((x) => ({ ...x, auth: false })), ...item.auth.map((x) => ({ ...x, auth: true }))];
        node.className = 'notice mcpline';
        node.innerHTML = `<div class="thought ${opened.has(item.id) ? 'open' : ''}" data-act="toggle-thought" data-key="${item.id}">${esc(all.length === 1 ? T('mcpLine1', all[0].name) : T('mcpLine', all.length, all.map((x) => x.name).join(', ')))}<div class="body">${all.map((x) => `<div><b>${esc(x.name)}</b>: ${esc(x.auth ? T('mcpNeedsSignIn') : x.why || T('mcpNoStart'))}</div>`).join('')}</div></div>`;
        break;
      }
      case 'signin': {
        const states = { waiting: T('mcpSignInWaiting'), done: T('mcpSignInDone'), skipped: T('mcpSignInSkipped') };
        if (item.state === 'ask' || item.state === 'waiting') { node.classList.add('run'); } else if (item.state === 'done') { node.classList.add('ok'); }
        node.innerHTML = `<div class="perm"><div class="head"><b>${esc(T('mcpSignInTitle'))}</b><span class="sum">${esc(item.server)}</span></div><div class="dec">${esc(T('mcpSignInText', item.server))}</div>${item.state === 'ask'
          ? `<div class="btns"><button class="btn pri" data-act="signin" data-item="${item.id}" data-accept="1">${esc(T('mcpSignInDo'))}</button><button class="btn" data-act="signin" data-item="${item.id}">${esc(T('mcpSignInSkip'))}</button></div>`
          : `<div class="dec">${esc(states[item.state] || '')}</div>`}</div>`;
        break;
      }
      case 'balance': {
        // A turn that failed for want of balance or credit: what happened in plain words, the
        // provider's own words under it, and the way on (a free model, another account).
        const done = { free: T('balanceDoneFree'), other: T('balanceDoneOther'), switching: T('balanceContinueFree') + '…' };
        if (item.state === 'ask') { node.classList.add('run'); }
        const btns = item.state === 'ask'
          ? `<div class="btns">${item.free ? `<button class="btn pri" data-act="balanceFree" data-item="${item.id}">${esc(T('balanceContinueFree'))}</button>` : ''}${(meta.accounts || []).length ? `<button class="btn${item.free ? '' : ' pri'}" data-act="balanceOther" data-item="${item.id}">${esc(T('balancePickOther'))}</button>` : ''}</div>`
          : `<div class="dec">${esc(done[item.state] || '')}</div>`;
        node.innerHTML = `<div class="perm balance"><div class="head"><b>${esc(T('balanceTitle'))}</b><span class="sum">${esc(item.free ? item.free.name : '')}</span></div><div class="dec">${esc(item.text || '')}</div>${item.reason ? `<div class="dec dim">${esc(item.reason)}</div>` : ''}${btns}</div>`;
        break;
      }
      case 'compaction': {
        // While it runs it looks like the working row, as the agent is at work even when no turn of
        // ours is; once done the summary it kept opens on a click.
        if (item.status === 'in_progress') {
          node.className = 'working compaction';
          node.innerHTML = `<i>✱</i><span>${esc(T('compacting'))}</span>`;
          break;
        }
        node.className = 'notice compaction';
        const label = item.status === 'completed' ? T('compacted') : item.status === 'failed' ? T('compactFailed', item.error || '') : T('compactCancelled');
        node.innerHTML = item.summary
          ? `<div class="thought ${opened.has(item.id) ? 'open' : ''}" data-act="toggle-thought" data-key="${item.id}">${esc(label)}<div class="body">${esc(item.summary)}</div></div>`
          : esc(label);
        break;
      }
      case 'plan':
        node.innerHTML = `<div class="plan"><b>${esc(T('plan'))}</b>${item.entries.map((e) => `<div class="${e.done ? 'done' : ''}">${e.done ? '✓' : '○'} ${esc(e.text)}</div>`).join('')}</div>`;
        break;
      case 'permission':
        if (!item.decision) { node.classList.add('run'); }
        // On a phone a question that waits is shown above the composer (pinAsks), not here.
        if (PHONE && !item.decision) { node.classList.add('asked'); }
        node.innerHTML = permissionHtml(item);
        break;
      default:
        node.className = 'notice';
        node.textContent = item.text || '';
        // Its hub code (`setup_needed`, …), for what v3's style does with a kind of notice.
        if (item.code) { node.dataset.code = item.code; }
        // A set-up step the hub says is past (`resolved`): the agent started, or a later step says what holds now.
        if (item.resolved) { node.dataset.resolved = ''; } else { delete node.dataset.resolved; }
        // The command it asks to run in a terminal, on its own with "Kopyala" (fa-chat-pane's notice.rs).
        if (item.command) {
          const pre = document.createElement('pre');
          pre.className = 'cmd';
          const code = document.createElement('code');
          code.textContent = item.command;
          const copy = document.createElement('button');
          copy.className = 'copy';
          copy.dataset.act = 'copyCode';
          copy.textContent = T('copy');
          pre.append(code, copy);
          node.append(pre);
        }
        // The agent's own words under the line, closed ("Ayrıntı", fa-chat-pane's notice.rs).
        if (item.detail) {
          const more = document.createElement('div');
          more.className = `thought${opened.has(item.id) ? ' open' : ''}`;
          more.dataset.act = 'toggle-thought';
          more.dataset.key = item.id;
          more.textContent = item.detailLabel || '';
          const body = document.createElement('div');
          body.className = 'body';
          body.textContent = item.detail;
          more.append(body);
          node.append(more);
        }
        // The chat this one took the work over from (handover.js): it is closed, and opens again from here.
        if (item.handedFrom) {
          const open = document.createElement('button');
          open.className = 'btn';
          open.dataset.act = 'openHandedFrom';
          open.textContent = T('handedFromOpen');
          node.append(' ', open);
        }
    }
  }

  // ---- On a phone: steps of one line, and the questions that wait kept above the composer ----

  /** The key under which `opened` keeps a step opened on a phone; the bare id is its input/output box. */
  const STEP = 'step:';

  /** A tap on a step's line opens the step or closes it. */
  function toggleStep(target) {
    const head = target.closest('#log > .step.fold > .head');
    if (!head || window.getSelection().toString()) { return; }
    const node = head.parentElement;
    const key = STEP + node.dataset.id;
    if (opened.has(key)) { opened.delete(key); } else { opened.add(key); }
    node.classList.toggle('open', opened.has(key));
    // The last step opens downwards, out of sight: it is brought into view.
    if (opened.has(key)) { node.scrollIntoView({ block: 'nearest' }); }
  }

  let asks = null;
  let asksHtml = '';
  /**
   * The permission requests still waiting, in a card above the composer: the agent stands still
   * until they are answered, and in the log they would have to be scrolled to. The card is drawn
   * by the code that draws them in the log, so its buttons answer the same way.
   */
  function pinAsks() {
    const html = order.map((id) => items.get(id)).filter((i) => i && i.kind === 'permission' && !i.decision).map((i) => `<div class="ask">${permissionHtml(i)}</div>`).join('');
    if (html === asksHtml) { return; }
    if (!asks) { asks = document.createElement('div'); asks.id = 'asks'; queue.before(asks); }
    asksHtml = html;
    asks.innerHTML = html;
  }

  /** Messages whose redraw waits until the user's selection inside them is gone. */
  const deferred = new Set();

  /** True when the user has text selected inside `node`. */
  function holdsSelection(node) {
    const sel = window.getSelection();
    return !!sel && !sel.isCollapsed && sel.rangeCount > 0 && (node.contains(sel.anchorNode) || node.contains(sel.focusNode));
  }

  document.addEventListener('selectionchange', () => {
    if (!deferred.size || !window.getSelection().isCollapsed) { return; }
    for (const id of deferred) { const node = nodes.get(id); if (node && items.get(id)) { paint(node, items.get(id)); } }
    deferred.clear();
  });

  /** Puts text on the clipboard through the editor, which works whatever the page may do. */
  const copyText = (text) => { if (text) { vscode.postMessage({ type: 'copy', text }); } };

  // Cmd+C / Ctrl+C on selected text in the chat copies it (the composer keeps its own copy).
  document.addEventListener('keydown', (e) => {
    const inComposer = document.activeElement === input && input.selectionStart !== input.selectionEnd;
    if ((e.metaKey || e.ctrlKey) && !e.shiftKey && !e.altKey && e.key.toLowerCase() === 'c' && !inComposer) {
      const text = window.getSelection().toString();
      if (text) { e.preventDefault(); copyText(text); }
    }
  });

  function renderLog(changed) {
    const stick = log.scrollHeight - log.scrollTop - log.clientHeight < 80;
    if (first > Math.max(0, order.length - 1)) { first = Math.max(0, order.length - PAGE); }
    first = Math.max(first, floor());
    const shown = first ? order.slice(first) : order;
    const keep = new Set(shown);
    for (const [id, node] of nodes) { if (!keep.has(id)) { node.remove(); nodes.delete(id); } }
    // Above the items drawn: how many earlier ones there are; scrolling up draws them.
    let more = log.querySelector('.more');
    if (first > 0) {
      if (!more) { more = document.createElement('div'); more.className = 'notice more'; more.dataset.act = 'earlier'; }
      log.prepend(more);
      // While a page of them comes from the computer, a small row says so.
      more.classList.toggle('loading', asking);
      more.textContent = asking && STR.earlierLoading ? T('earlierLoading') : T('earlierItems', first);
    } else if (more) { more.remove(); more = null; }
    let prev = more;
    for (const id of shown) {
      if (!items.has(id)) { continue; }
      let node = nodes.get(id);
      const fresh = !node;
      if (fresh) {
        node = document.createElement('div');
        node.dataset.id = id;
        nodes.set(id, node);
        if (prev) { prev.after(node); } else { log.prepend(node); }
      }
      // A message holding the user's selection is not redrawn under it; it is once the selection is gone.
      if (!fresh && changed.has(id) && holdsSelection(node)) { deferred.add(id); }
      else if (fresh || changed.has(id)) { paint(node, items.get(id)); }
      prev = node;
    }
    let tail = log.querySelector('.tail');
    // Put at the end only when it is not there: moved, its working mark's animations would start
    // anew at every update of a turn, and each one cancelled is kept until the page draws again.
    if (!tail) { tail = document.createElement('div'); tail.className = 'tail'; log.append(tail); } else if (log.lastElementChild !== tail) { log.append(tail); }
    // The tail is built again only when it says something else (it was at every update of a turn).
    let cls, html;
    if (!order.length && !busy()) {
      cls = 'tail empty';
      html = `<b>${esc(meta.nickname)}</b>${esc(T('ready', toolName(), meta.account.label))}`;
    } else if (busy()) {
      cls = 'tail working';
      const key = meta.waking ? 'waking' : meta.state === 'starting' ? 'starting' : meta.state === 'permission' ? 'waiting' : 'working';
      const subs = order.filter((id) => { const i = items.get(id); return i && i.kind === 'subagent' && i.state === 'running'; }).length;
      html = `<i>✱</i><span>${esc(T(key, meta.nickname))}${subs ? ' · ' + esc(subs === 1 ? T('subRunning1') : T('subRunning', subs)) : ''}</span>`;
    } else if (meta.outcome && ['children', 'interrupted', 'limit'].includes(meta.outcome.key)) {
      // Its turn is over but the work is not (chatoutcome.js): sub-tasks still run, it stopped half
      // way ("Devam et"), or on the account's limit (another account takes it over).
      const o = meta.outcome;
      cls = `tail outcome ${o.key === 'children' ? 'working' : o.key}`;
      const act = o.key === 'interrupted' ? `<button class="btn" data-act="continueTurn">${esc(T('outcomeContinue'))}</button>`
        : o.key === 'limit' && (meta.accounts || []).length ? `<button class="btn" data-act="balanceOtherAccount">${esc(T('outcomeOtherAccount'))}</button>` : '';
      html = `<i>${o.key === 'children' ? '✱' : '⏸'}</i><span>${esc(o.text || '')}</span>${act}`;
    } else {
      cls = 'tail';
      html = '';
    }
    if (tail.className !== cls) { tail.className = cls; }
    if (tail.faHtml !== html) { tail.innerHTML = html; tail.faHtml = html; }
    // Before the scroll below: the card makes the log shorter.
    if (PHONE) { pinAsks(); }
    if (stick) { log.scrollTop = log.scrollHeight; }
  }

  /** Draws the next PAGE earlier items above, keeping what is on screen where it is. */
  function showEarlier(upTo) {
    if (first <= 0) { return; }
    const low = floor();
    if (first <= low) { askEarlier(); return; }
    const height = log.scrollHeight;
    const top = log.scrollTop;
    first = Math.max(low, Math.min(first - PAGE, upTo === undefined ? first : upTo));
    renderLog(new Set());
    log.scrollTop = top + (log.scrollHeight - height);
  }

  /** Asks for the page of items before the earliest one here (a phone's long chat); one at a time. */
  function askEarlier() {
    const low = floor();
    if (asking || Date.now() < askAgainAt || low <= 0 || low >= order.length) { return; }
    asking = true;
    renderLog(new Set());
    vscode.postMessage({ type: 'earlier', before: order[low], n: EARLIER });
  }

  /** A page of earlier items came (or did not): drawn above what is on screen, which stays where it is. */
  function gotEarlier(m) {
    asking = false;
    const list = Array.isArray(m.items) ? m.items : [];
    if (!m.ok || !list.length) { askAgainAt = Date.now() + 3000; }
    for (const item of list) { if (item && item.id !== undefined) { items.set(item.id, item); } }
    const height = log.scrollHeight;
    const top = log.scrollTop;
    first = Math.min(first, floor());
    renderLog(new Set());
    log.scrollTop = top + (log.scrollHeight - height);
    if (m.ok) { fillScreen(); }
  }

  /** Items that do not fill the screen cannot be scrolled up to the ones before them: those are asked for now. */
  function fillScreen() {
    if (first > 0 && first <= floor() && log.scrollHeight <= log.clientHeight + 300) { askEarlier(); }
  }

  // ---- The view the extension keeps while the tab is hidden ----

  /** Where the chat is scrolled to (the first item in sight and how far it is scrolled past), the draft and the opened boxes. */
  function currentView() {
    const top = log.getBoundingClientRect().top;
    let anchor = '';
    let offset = 0;
    for (const id of order.slice(first)) {
      const node = nodes.get(id);
      const r = node && node.getBoundingClientRect();
      if (r && r.bottom > top) { anchor = id; offset = r.top - top; break; }
    }
    return { draft: input.value, scrollTop: log.scrollTop, atBottom: log.scrollHeight - log.scrollTop - log.clientHeight < 80, anchor, offset, opened: [...opened], first };
  }

  /** What the editor keeps of this tab to bring it back after a restart, the draft with it. */
  function keepState() {
    if (!meta || !meta.sessionId) { return; }
    vscode.setState({ accountId: meta.account.id, sessionId: meta.sessionId, cwd: meta.cwd, nickname: meta.nickname, draft: input.value.slice(0, 100000) });
  }

  let viewTimer = null;
  function saveView(now) {
    keepState();
    if (!gotChat) { return; }
    clearTimeout(viewTimer);
    const post = () => vscode.postMessage({ type: 'view', ...currentView() });
    if (now) { post(); } else { viewTimer = setTimeout(post, 250); }
  }

  /** Puts the page back as the extension kept it: before the chat is drawn, the draft, the boxes and how far back it is drawn. */
  function takeView(view) {
    if (typeof view.draft === 'string' && !input.value) { input.value = view.draft; grow(); }
    for (const id of view.opened || []) { opened.add(id); }
    if (view.sub) { shownSub = view.sub; }
    const at = view.anchor ? order.indexOf(view.anchor) : -1;
    first = Math.max(0, order.length - PAGE);
    if (!view.atBottom && at >= 0 && at < first) { first = Math.max(0, at - 20); }
  }

  /** After the chat is drawn: the scroll position it had. */
  function scrollToView(view) {
    if (view.atBottom) { log.scrollTop = log.scrollHeight; return; }
    const node = view.anchor && nodes.get(view.anchor);
    if (node) { log.scrollTop += node.getBoundingClientRect().top - log.getBoundingClientRect().top - (view.offset || 0); }
    else { log.scrollTop = view.scrollTop || 0; }
  }

  log.addEventListener('scroll', () => {
    if (log.scrollTop < 300 && first > 0) { showEarlier(); }
    saveView(false);
  });

  // ---- Composer ----

  const toolName = () => ({ claude: 'Claude Code', codex: 'Codex', gemini: 'Gemini CLI', antigravity: 'Antigravity', grok: 'Grok', opencode: 'OpenCode', deepseek: 'DeepSeek' }[meta.account.tool] || meta.account.tool);

  /** This chat's subagents, in the order they were launched. */
  const subagents = () => order.map((id) => items.get(id)).filter((i) => i && i.kind === 'subagent');

  /** The subagent shown in the preview panel, marked in the transcript. */
  let shownSub = null;

  /** Shows a subagent, live, in the preview panel beside the chat, and marks its box here. */
  function showSubagent(id) {
    const before = shownSub;
    shownSub = id;
    for (const key of [before, id]) {
      const node = key && nodes.get(key);
      if (node && items.get(key)) { paint(node, items.get(key)); }
    }
    vscode.postMessage({ type: 'showSubagent', item: id });
  }

  /** Scrolls to a subagent's box and shows it in the preview panel. */
  function revealSubagent(id) {
    const at = order.indexOf(id);
    if (at >= 0 && at < first) { showEarlier(at); }
    const node = nodes.get(id);
    if (!node) { return; }
    showSubagent(id);
    node.scrollIntoView({ block: 'center', behavior: 'smooth' });
    node.classList.add('flash');
    setTimeout(() => node.classList.remove('flash'), 1200);
  }

  // MCP servers can be reconnected, which also fetches their tools again, in agents whose adapter
  // has the /mcp command for it (Claude Code and Codex).
  const canRefreshMcp = () => ['claude', 'codex'].includes(meta.account.tool) && meta.commands.some((c) => c.name === 'mcp');

  /**
   * The subagents pill, only in a chat that has subagents: how many, with a live dot and how many
   * still run while one does, and "finished" once none does (a dot there read as still working).
   */
  function subsPill(subs) {
    if (!subs.length) { return ''; }
    const running = subs.filter((i) => i.state === 'running').length;
    const count = esc(subs.length === 1 ? T('subPill1') : T('subPill', subs.length));
    const tail = running ? `<span class="dim live">${esc(T('subPillRunning', running))}</span>` : `<span class="dim">${esc(T('subPillDone'))}</span>`;
    return `<button class="pill" data-act="subs" aria-label="${esc(T('subList'))}">${running ? '<span class="dot live"></span>' : ''}${count}${tail}</button>`;
  }

  // An update draws the bar again only when what it shows changed (v3): each piece of a streamed answer
  // drew it anew, and the web view's memory grew with every drawing.
  let barKey = '';
  const barNow = () => JSON.stringify([meta, !!input.value.trim(), subagents().map((i) => [i.id, i.state])]);
  function barIfChanged() { if (barNow() !== barKey) { renderBar(); } }
  function renderBar() {
    barKey = barNow();
    const settings = meta.options.filter((o) => o.category !== 'mode');
    const mode = meta.options.find((o) => o.category === 'mode');
    const model = settings.find((o) => o.category === 'model') || settings[0];
    const effort = settings.find((o) => o.category === 'thought_level');
    const ctx = meta.usage && meta.usage.size ? `<span class="ctx">${esc(T('context', Math.round(meta.usage.used * 100 / meta.usage.size)))}</span>` : '';
    const running = meta.state === 'running' || meta.state === 'permission';
    // The chat's accent (composer border, working mark) is the account's colour, like its tab.
    document.documentElement.style.setProperty('--accent', meta.account.color || TOOL_COLORS[meta.account.tool] || '#d97757');
    const linked = meta.peers.filter((p) => p.linked).map((p) => (p.title.length > 22 ? p.title.slice(0, 20) + '…' : p.title));
    const others = (meta.accounts || []).length;
    bar.innerHTML = `
      <div class="left">
        <button class="ic" data-act="attach" aria-label="${esc(T('aAttach'))}">+</button>
        <button class="ic slash" data-act="commands" aria-label="${esc(T('aCommands'))}">/</button>
        ${canRefreshMcp() ? `<button class="ic" data-act="mcpRefresh" aria-label="${esc(T('aMcpRefresh'))}" title="${esc(T('aMcpRefresh'))}">↻</button>` : ''}
        ${subsPill(subagents())}
        <button class="pill shrink" data-act="links" aria-label="${esc(T('lTalksWith'))}">⇄ ${esc(T('lTalksWith'))}${linked.length ? `<span class="dim">${esc(linked.join(', '))}</span>` : ''}</button>
        ${machineChip()}<span class="pill still shrink">${esc(meta.project || T('freeArea'))}</span>
        <button class="pill shrink" data-act="account" aria-label="${esc(T('moveChat'))}" ${others ? '' : 'disabled'}>${meta.account.logoSvg ? `<span class="tool">${meta.account.logoSvg}</span>` : `<span class="dot" data-fa-bg="${esc(meta.account.color || TOOL_COLORS[meta.account.tool] || '#888')}"></span>`}${esc(meta.nickname)}<span class="dim">${esc(toolName())} · ${esc(meta.account.label)}</span></button>
        ${meta.sleeping ? `<span class="pill still sleep" title="${esc(T('sleepingTip'))}">☾ ${esc(T('sleepingMark'))}</span>` : ''}
        ${meta.restartable ? `<button class="pill restart" data-act="restart" title="${esc(T('startAgainTip'))}">↻ ${esc(T('startAgain'))}</button>` : ''}
        ${model ? `<button class="pill" data-act="settings"><span class="fa-model">${esc(model.currentName)}</span>${effort ? `<span class="dim fa-effort">${esc(T('effortWord'))} <b>${esc(effort.currentName)}</b></span>` : ''}</button>` : ''}
      </div>
      <div class="right">
        ${ctx}
        <button class="mode${meta.autoApprove ? ' auto' : ''}" data-act="mode">⚡ ${esc(mode ? mode.currentName : T('modeMenu'))}${meta.autoApprove ? `<span class="autotag">${esc(T('autoApproveTag'))}</span>` : ''}</button>
        <button id="go" data-act="${running && !input.value.trim() ? 'cancel' : 'send'}" aria-label="${esc(T(running ? 'aStop' : 'aSend'))}">${running && !input.value.trim() ? '<span class="sq"></span>' : '↑'}</button>
      </div>`;
    // Colours through the CSSOM: the island CSP stops a style attribute (no 'unsafe-inline').
    for (const d of bar.querySelectorAll('[data-fa-bg]')) { d.style.background = d.dataset.faBg; }
    document.getElementById('go').toggleAttribute('disabled', !running && !input.value.trim());
    // A chat of another computer (machinesui.js): its banner, and no composer while it may only be seen.
    remoteBanner();
    if (meta.remote && meta.remote.readOnly) { input.disabled = true; input.placeholder = meta.remote.banner || ''; document.getElementById('go').disabled = true; queue.innerHTML = ''; return; }
    input.disabled = false;
    input.placeholder = busy() ? T(meta.canSteer && (meta.state === 'running' || meta.state === 'permission') ? 'placeholderSteer' : 'placeholderBusy') : T('placeholder', meta.nickname);
    queue.innerHTML = meta.queued.map((q, i) => `<div class="q">${esc(T('queued'))}${((meta.queuedFrom || [])[i] || {}).name ? ` · <b class="from">${esc(meta.queuedFrom[i].name)}</b>` : ''}<span>${esc(q)}</span>${(meta.steerable || [])[i] ? `<button data-act="steerQueued" data-index="${i}" aria-label="${esc(T('aSteerQueued'))}" title="${esc(T('aSteerQueued'))}">↑</button>` : ''}<button data-act="unqueue" data-index="${i}" aria-label="${esc(T('aUnqueue'))}">✕</button></div>`).join('');
  }

  /** The computer the chat runs on, with its online dot: shown once another computer is linked. */
  function machineChip() {
    const m = meta.machine;
    if (!m) { return ''; }
    const state = m.online ? T('mcOnline') : T('mcOffline');
    return `<span class="pill still mchip" title="${esc(`${m.name} · ${state}`)}"><span class="dot${m.online ? ' on' : ' off'}"></span>${esc(m.name)}</span>`;
  }

  function remoteBanner() {
    let el = document.getElementById('mbanner');
    const text = meta.remote && meta.remote.banner;
    if (!text) { if (el) { el.remove(); } return; }
    if (!el) { el = document.createElement('div'); el.id = 'mbanner'; document.getElementById('dock').prepend(el); }
    el.textContent = text;
  }

  function send() {
    const text = input.value.trim();
    if (!text) { return; }
    input.value = '';
    grow();
    vscode.postMessage({ type: 'send', text });
    saveView(true);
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
      return `<div class="it${it.toggle ? ' tg' : ''}" data-pick="${picks.length - 1}"><span class="chk"${it.color ? ` data-fa-color="${esc(it.color)}"` : ''}>${it.mark || (it.checked ? '✓' : '')}</span><span>${esc(it.label)}</span>${it.hint ? `<small>${esc(it.hint)}</small>` : ''}</div>`;
    }).join('')).join('') || `<h6>${esc(T('noOptions'))}</h6>`;
    for (const c of menu.querySelectorAll('[data-fa-color]')) { c.style.color = c.dataset.faColor; }
    menu.hidden = false;
    const r = anchor.getBoundingClientRect();
    menu.style.left = Math.max(8, Math.min(r.left, window.innerWidth - menu.offsetWidth - 8)) + 'px';
    menu.style.top = Math.max(8, r.top - menu.offsetHeight - 6) + 'px';
    // A toggle (such as an agent to talk with) keeps the menu open, so several can be ticked in a row.
    menu.onclick = (e) => {
      const it = e.target.closest('[data-pick]');
      if (it) { picks[Number(it.dataset.pick)](); }
      if (it && it.classList.contains('tg')) {
        const mark = it.querySelector('.chk');
        mark.textContent = mark.textContent ? '' : '✓';
        return;
      }
      menu.hidden = true;
    };
  }

  const optionSection = (o) => ({
    title: o.name,
    items: o.choices.map((c) => ({ label: c.name, checked: c.value === o.current, pick: () => vscode.postMessage({ type: 'option', id: o.id, value: c.value }) })),
  });

  // ---- Events ----

  // A web link asks where it opens: the browser, the preview beside the chat, or the clipboard.
  // Caught before the editor's own handler, which would open it in the browser straight away.
  window.addEventListener('click', (e) => {
    const link = e.target.closest && e.target.closest('a[href]');
    if (!link || !/^https?:\/\//i.test(link.getAttribute('href') || '')) { return; }
    e.preventDefault();
    e.stopPropagation();
    const url = link.getAttribute('href');
    const go = (how) => () => vscode.postMessage({ type: 'openLink', url, how });
    showMenu(link, [{ title: url.length > 60 ? url.slice(0, 58) + '…' : url, items: [
      { label: T('linkBrowser'), pick: go('browser') },
      { label: T('linkCopy'), pick: go('copy') },
    ] }]);
  }, true);

  document.addEventListener('click', (e) => {
    if (!menu.hidden && !e.target.closest('#menu')) { menu.hidden = true; }
    const link = e.target.closest('a[href]');
    if (link) { return; }
    const t = e.target.closest('[data-act]');
    if (!t) { if (PHONE) { toggleStep(e.target); } return; }
    const d = t.dataset;
    switch (d.act) {
      case 'send': send(); break;
      case 'cancel': vscode.postMessage({ type: 'cancel' }); break;
      case 'attach': vscode.postMessage({ type: 'attach' }); break;
      case 'mcpRefresh': vscode.postMessage({ type: 'mcpRefresh' }); break;
      case 'decide': vscode.postMessage({ type: 'decide', item: d.item, option: d.option }); break;
      case 'unqueue': vscode.postMessage({ type: 'unqueue', index: Number(d.index) }); break;
      case 'restart': vscode.postMessage({ type: 'restart' }); break;
      case 'steerQueued': vscode.postMessage({ type: 'steerQueued', index: Number(d.index) }); break;
      case 'file': if (d.path) { vscode.postMessage({ type: 'openFile', path: d.path, line: Number(d.line) || null }); } break;
      case 'diff': vscode.postMessage({ type: 'openDiff', item: d.item, index: Number(d.index) }); break;
      case 'openFrom': vscode.postMessage({ type: 'openFrom', item: d.item }); break;
      case 'show-sub': showSubagent(d.key); break;
      case 'copy': { const item = items.get(d.key); copyText(item && item.text); t.textContent = T('copied'); setTimeout(() => { t.textContent = T('copy'); }, 1200); break; }
      case 'copyCode': { const code = t.parentElement.querySelector('code'); copyText(code ? code.textContent : t.parentElement.textContent.replace(t.textContent, '')); t.textContent = T('copied'); setTimeout(() => { t.textContent = T('copy'); }, 1200); break; }
      case 'signin': vscode.postMessage({ type: 'signin', item: d.item, accept: d.accept === '1' }); break;
      case 'balanceFree': vscode.postMessage({ type: 'balanceFree', item: d.item }); break;
      case 'openHandedFrom': vscode.postMessage({ type: 'openHandedFrom' }); break;
      case 'continueTurn': vscode.postMessage({ type: 'continueTurn' }); break;
      case 'balanceOtherAccount':
        e.stopPropagation();
        showMenu(t, [{ title: T('balanceOtherAsk'), items: (meta.accounts || []).map((a) => ({ label: a.name, mark: '●', color: a.color, hint: a.noCredit ? T('balanceOtherEmpty') : '', pick: () => vscode.postMessage({ type: 'handover', account: a.id, transcript: true }) })) }]);
        break;
      case 'balanceOther':
        e.stopPropagation();
        // Accounts with credit first; one with a zero balance stays on the list, marked.
        showMenu(t, [{ title: T('balanceOtherAsk'), items: (meta.accounts || []).map((a) => ({ label: a.name, mark: '●', color: a.color, hint: a.noCredit ? T('balanceOtherEmpty') : '', pick: () => vscode.postMessage({ type: 'balanceOther', item: d.item, account: a.id }) })) }]);
        break;
      case 'toggle':
      case 'toggle-thought':
        if (window.getSelection().toString()) { break; }
        if (opened.has(d.key)) { opened.delete(d.key); } else { opened.add(d.key); }
        t.classList.toggle('open');
        saveView(false);
        break;
      case 'earlier': showEarlier(); break;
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
          // Green while it works; once done, grey, or red when it stopped early.
          color: i.state === 'running' ? 'var(--ok)' : i.stopReason && i.stopReason !== 'end_turn' ? 'var(--bad)' : 'var(--muted)',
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
      case 'account':
        e.stopPropagation();
        // The chat can be handed to another account: it gets a handover and carries on in a new tab.
        showMenu(t, [{ title: T('moveChat'), items: (meta.accounts || []).map((a) => ({ label: a.name, mark: '●', color: a.color, hint: a.noCredit ? T('balanceOtherEmpty') : '', pick: () => vscode.postMessage({ type: 'handover', account: a.id }) })) }]);
        break;
      case 'links':
        e.stopPropagation();
        showMenu(t, [{ title: T(meta.peers.length ? 'lTalksWith' : 'noPeers'), items: meta.peers.map((p) => ({ label: p.title, hint: `${p.nickname} · ${p.label}`, checked: p.linked, toggle: true, pick: () => vscode.postMessage({ type: 'link', peer: p.id }) })) }]);
        break;
      case 'settings':
        e.stopPropagation();
        showMenu(t, meta.options.filter((o) => o.category !== 'mode').map(optionSection));
        break;
      case 'mode':
        e.stopPropagation();
        // The agent's own modes, then Faustian's: approving every permission request by itself.
        showMenu(t, [...meta.options.filter((o) => o.category === 'mode').map(optionSection),
          { title: 'Faustian', items: [{ label: T('autoApproveItem'), hint: T('autoApproveHint'), checked: !!meta.autoApprove, pick: () => vscode.postMessage({ type: 'autoApprove' }) }] }]);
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
  // The draft is kept by the extension at every change, so a hidden tab gets it back.
  input.addEventListener('input', () => { grow(); renderBar(); saveView(true); });
  // A tab going to the back loses its page: the draft and where it was are handed over at once.
  document.addEventListener('visibilitychange', () => { if (document.hidden) { saveView(true); } });
  window.addEventListener('pagehide', () => saveView(true));

  // ---- Files dropped or pasted into the chat ----
  // A dragged file reaches a webview as its content, never as a path; so does a macOS screenshot's
  // floating thumbnail dragged before it has been saved. The extension keeps a copy in the chat's
  // folder and the message gets its path. Taking the drag here also stops the editor from opening
  // the file in a tab instead.
  const hasFiles = (e) => !!e.dataTransfer && Array.prototype.some.call(e.dataTransfer.items || [], (i) => i.kind === 'file');
  let dragDepth = 0;
  const dragDone = () => { dragDepth = 0; document.body.classList.remove('dropping'); };
  document.addEventListener('dragenter', (e) => {
    if (!hasFiles(e)) { return; }
    e.preventDefault();
    dragDepth++;
    document.body.classList.add('dropping');
  });
  document.addEventListener('dragover', (e) => {
    if (!hasFiles(e)) { return; }
    e.preventDefault();
    e.dataTransfer.dropEffect = 'copy';
  });
  document.addEventListener('dragleave', (e) => { if (hasFiles(e) && --dragDepth <= 0) { dragDone(); } });
  document.addEventListener('drop', (e) => {
    dragDone();
    const files = e.dataTransfer && e.dataTransfer.files;
    if (!files || !files.length) { return; }
    e.preventDefault();
    takeFiles(files);
  });
  input.addEventListener('paste', (e) => {
    const files = e.clipboardData && e.clipboardData.files;
    if (!files || !files.length) { return; }
    e.preventDefault();
    takeFiles(files);
  });

  const MAX_DROP = 50 * 1024 * 1024;
  async function takeFiles(list) {
    for (const f of Array.from(list)) {
      if (f.size > MAX_DROP) { vscode.postMessage({ type: 'dropFailed', name: f.name, why: 'size' }); continue; }
      try {
        const bytes = new Uint8Array(await f.arrayBuffer());
        let bin = '';
        for (let i = 0; i < bytes.length; i += 0x8000) { bin += String.fromCharCode.apply(null, bytes.subarray(i, i + 0x8000)); }
        vscode.postMessage({ type: 'dropFile', name: f.name || '', mime: f.type || '', data: btoa(bin) });
      } catch {
        // A folder, or a file that could not be read.
        vscode.postMessage({ type: 'dropFailed', name: f.name, why: 'read' });
      }
    }
  }

  window.addEventListener('message', (e) => {
    const m = e.data;
    if (m.type === 'insert') {
      input.value += (input.value && !input.value.endsWith(' ') ? ' ' : '') + m.text;
      input.focus();
      grow();
      renderBar();
      saveView(true);
      return;
    }
    // A draft kept by the extension (after a restart), or messages that could not be sent: back in the box.
    if (m.type === 'draft' && typeof m.text === 'string') {
      if (m.prepend) { input.value = m.text + (input.value ? `\n\n${input.value}` : ''); } else if (!input.value) { input.value = m.text; }
      grow();
      renderBar();
      saveView(true);
      return;
    }
    if (m.type === 'earlier') { gotEarlier(m); return; }
    if (m.type !== 'update') { return; }
    meta = m.meta;
    // What the editor needs to bring this chat back after a restart.
    if (meta.sessionId) { keepState(); }
    order = m.order;
    const changed = new Set();
    for (const item of m.items) { items.set(item.id, item); changed.add(item.id); }
    // The items before the ones a phone got first (remote/hub.js): they go above what is drawn,
    // which stays where it is; scrolling up draws them.
    if (!m.full && m.earlier > 0) { first += m.earlier; }
    if (!m.full) { renderLog(changed); barIfChanged(); return; }
    // The whole chat, when the page is new (or made again after its tab was hidden): drawn from its
    // last items, then put back where it was. How long that took goes to the log.
    const view = !gotChat && m.view ? m.view : null;
    const started = performance.now();
    if (view) { takeView(view); } else if (!gotChat) { first = Math.max(0, order.length - PAGE); }
    renderLog(changed);
    renderBar();
    if (view) { scrollToView(view); }
    void log.scrollHeight;
    if (!gotChat) { vscode.postMessage({ type: 'rendered', items: order.length, drawn: order.length - first, ms: Math.round(performance.now() - started) }); }
    gotChat = true;
    fillScreen();
  });

  renderBar();
  // On a phone the keyboard would cover half of a chat that was only opened to be read (remote/frame.js).
  if (!window.FAUSTIAN_PHONE) { input.focus(); }
  vscode.postMessage({ type: 'ready' });
})();
