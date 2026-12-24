// Side panels: accounts, chats, recent previews and MCP servers. One script draws them all; `window.KIND` says which.
(function () {
  const vscode = acquireVsCodeApi();
  const STR = window.STR || {};
  const T = (key, ...args) => args.reduce((s, a, i) => s.split(`{${i}}`).join(String(a)), STR[key] ?? key);
  const TOOLS = { claude: { name: 'Claude Code', color: '#d97757', mark: 'Cl' }, codex: { name: 'Codex', color: '#10a37f', mark: 'Cx' }, gemini: { name: 'Gemini CLI', color: '#4f8cfa', mark: 'Gm' }, antigravity: { name: 'Antigravity', color: '#9a7bf7', mark: 'Ag' }, grok: { name: 'Grok', color: '#c2c8d0', mark: 'Gk' }, opencode: { name: 'OpenCode', color: '#fab283', mark: 'Oc' }, deepseek: { name: 'DeepSeek', color: '#4d6bfe', mark: 'Ds' } };

  /** The tool's badge on a card: the user's own logo file, else the tool's logo, else a monogram in the account colour. */
  const badge = (a) => (a.logo ? `<img class="logo" src="${esc(a.logo)}" alt="">` : a.logoSvg ? `<span class="logo svg">${a.logoSvg}</span>` : `<span class="logo" style="background:${a.color || TOOLS[a.tool].color}">${TOOLS[a.tool].mark}</span>`);
  const esc = (s) => String(s ?? '').replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
  const root = document.getElementById('root');
  const locale = STR.lang === 'tr' ? 'tr-TR' : 'en-GB';

  /** "today 14:30", "tomorrow 09:00" or "Friday 09:00". */
  function resetText(ms) {
    const d = new Date(ms), now = new Date();
    const time = d.toLocaleTimeString(locale, { hour: '2-digit', minute: '2-digit' });
    const days = Math.round((new Date(d.getFullYear(), d.getMonth(), d.getDate()) - new Date(now.getFullYear(), now.getMonth(), now.getDate())) / 86400000);
    const day = days === 0 ? T('sToday') : days === 1 ? T('sTomorrow') : d.toLocaleDateString(locale, { weekday: 'long' });
    return `${day} ${time}`;
  }

  /** The last state drawn, kept so the panel can be redrawn while a colour is being chosen. */
  let last = null;
  /** The account whose colour is being chosen and the colour picked so far; nothing is saved until Save. */
  let picking = null;
  /** True while the system colour picker is open: a redraw would close it. */
  let pickerOpen = false;
  const colorOf = (a) => (picking && picking.id === a.id ? picking.color : a.color || TOOLS[a.tool].color);

  /** The colour choices under a card: the ready colours, one of the user's own, then Save and Cancel. */
  function palette(state) {
    const own = !state.palette.includes(picking.color);
    const swatches = state.palette.map((c) => `<button class="swatch${c === picking.color ? ' on' : ''}" data-act="swatch" data-color="${esc(c)}" style="background:${esc(c)}" aria-label="${esc(c)}"></button>`).join('');
    return `<div class="pal">
      <div class="sws">${swatches}<label class="swatch own${own ? ' on' : ''}"${own ? ` style="background:${esc(picking.color)}"` : ''} aria-label="${esc(T('sOwnColor'))}"><input type="color" value="${esc(picking.color)}"></label></div>
      <div class="foot"><button class="pri" data-act="colorSave">${esc(T('sSave'))}</button><button data-act="colorCancel">${esc(T('sCancel'))}</button></div>
    </div>`;
  }

  /** 1234567 → "1.2M" / "1,2 Mn". */
  const compact = (v) => new Intl.NumberFormat(locale, { notation: 'compact', maximumFractionDigits: 1 }).format(v);

  /** A zero balance as the language writes it: "0.00 USD", or "0,00 USD" in Turkish (balance.js amountText). */
  const money = (s) => {
    const parts = String(s.balance || s.plan || '').split('·').map((p) => p.trim()).filter((p) => /^-?\d+(?:\.\d+)?\s+[A-Z]{3}$/.test(p));
    return (parts.length ? parts : ['0.00 USD']).map((p) => (STR.lang === 'tr' ? p.replace('.', ',') : p)).join(' · ');
  };

  const level = (p) => (p >= 80 ? 'var(--bad)' : p >= 60 ? 'var(--warn)' : 'var(--ok)');

  function accounts(state) {
    const list = state.accounts.map((a) => {
      const s = a.status;
      const windows = s ? s.windows.map((w) => `<div class="urow"><span>${w.group ? `${esc(w.group)} · ${esc(T(w.name + 'Short'))}` : esc(T(w.name))}</span><span>${Math.round(w.percent)}%${w.resetsAt ? ' · ' + esc(T('sResets', resetText(w.resetsAt))) : ''}</span></div><div class="bar"><i style="width:${Math.min(w.percent, 100)}%;background:${level(w.percent)}"></i></div>`).join('') : '';
      const peak = s ? Math.max(0, ...s.windows.map((w) => w.percent)) : 0;
      const alert = peak >= 100 ? `<span class="badge bad">${esc(T('sLimit'))}</span>` : peak >= 80 ? `<span class="badge wait">${esc(T('sOver80'))}</span>` : '';
      const main = !s || s.auth === 'ok'
        ? `<button class="pri" data-act="start" data-id="${esc(a.id)}">${esc(T('sStart'))}</button>`
        : a.isDefault && !a.single && s.auth !== 'missing' ? '' : `<button class="pri" data-act="login" data-id="${esc(a.id)}">${esc(T('sSignIn'))}</button>`;
      // Secondary actions are plain links, kept apart from the main button.
      const links = [
        // A tool that works without a sign-in keeps one per provider: the first is a sign-in, later ones add a provider.
        (!a.isDefault || a.single || (s && s.empty)) && s && s.auth === 'ok' ? ['login', s.empty ? 'sSignIn' : a.open ? 'sAddProvider' : 'sSignInAgain'] : null,
        ['rename', 'sRename'],
        ['color', 'sColor'],
        ['group', 'sGroup'],
        ['remove', 'sRemove'],
      ].filter(Boolean).map(([act, key]) => `<button class="link" data-act="${act}" data-id="${esc(a.id)}">${act === 'color' ? `<i class="dot" style="background:${esc(colorOf(a))}"></i>` : ''}${esc(T(key))}</button>`).join('');
      // The account's group, on the card: agents start agents only within it.
      const group = a.group ? `<span class="badge" title="${esc(T('sGroupTip'))}">${esc(a.group)}</span>` : '';
      const read = s && s.windows.length && s.updatedAt ? `<span class="read">${esc(T('sUpdated', new Date(s.updatedAt).toLocaleTimeString(locale, { hour: '2-digit', minute: '2-digit' })))}</span>` : '';
      return `<div class="card" data-card="${esc(a.id)}" style="border-left-color:${esc(colorOf(a))}">
        <div class="row">${badge(a)}<b class="grow">${esc(TOOLS[a.tool].name)} · ${esc(a.label)}</b>${group}${alert}</div>
        <div class="row sub"><small class="grow">${esc(s && s.email || '')}</small>${s && s.plan ? `<span class="badge">${esc(s.plan)}</span>` : ''}</div>
        ${s ? windows : `<small>${esc(T('sLoading'))}</small>`}
        ${a.mine ? `<div class="mine">${esc(T('sMine', compact(a.mine.h5), compact(a.mine.d7)))}</div>` : ''}
        ${s && s.balanceEmpty ? `<small class="wrap balance" style="margin-top:5px"><b>${esc(T('balanceZeroFree', money(s)))}</b></small>` : ''}
        ${s && s.note ? `<small class="wrap" style="margin-top:5px">${esc(T(s.note))}</small>` : ''}
        ${a.sameAs ? `<small class="wrap warn" style="margin-top:5px">${esc(T('sameAs', a.sameAs))}</small>` : ''}
        <div class="foot">${main}${read}</div>
        <div class="acts">${links}</div>
        ${picking && picking.id === a.id ? palette(state) : ''}
      </div>`;
    }).join('');
    return (list || `<div class="empty">${esc(T('sNoAccounts'))}</div>`) + `<button class="wide" data-act="add">${esc(T('sAddAccount'))}</button>`;
  }

  /* ---------- Chats ---------- */
  /** What the Chats panel keeps between redraws: search text, chosen accounts, the open row, first messages read. */
  const view = { q: '', accs: new Set(), sel: null, limit: 80, firsts: new Map(), machine: '' };
  const dayDiff = (ms) => { const d = new Date(ms), n = new Date(); return Math.round((new Date(n.getFullYear(), n.getMonth(), n.getDate()) - new Date(d.getFullYear(), d.getMonth(), d.getDate())) / 86400000); };
  const shortWhen = (ms) => { const n = dayDiff(ms), d = new Date(ms); return n <= 0 ? d.toLocaleTimeString(locale, { hour: '2-digit', minute: '2-digit' }) : n === 1 ? T('yesterday') : d.toLocaleDateString(locale, { day: 'numeric', month: 'short' }); };
  const longWhen = (ms) => { const d = new Date(ms); return `${d.toLocaleDateString(locale, { day: 'numeric', month: 'long', year: 'numeric' })} ${d.toLocaleTimeString(locale, { hour: '2-digit', minute: '2-digit' })}`; };
  const groupOf = (ms) => { const n = dayDiff(ms); return n <= 0 ? T('chToday') : n === 1 ? T('chYesterday') : n < 7 ? T('chThisWeek') : T('chEarlier'); };
  const folder = (c) => (c.home ? T('freeArea') : c.cwd.split(/[\\/]/).filter(Boolean).pop() || c.cwd);

  function chatRow(c, acc, kids) {
    const sel = view.sel === c.sessionId;
    const first = view.firsts.get(c.sessionId);
    const detail = sel ? `<div class="hov">
        ${first === undefined ? `<p class="dim">${esc(T('chFirstLoading'))}</p>` : first ? `<p>${esc(first)}</p>` : ''}
        <div class="kv"><span>${esc(T('chAccount'))}</span><span>${esc(acc.name)}</span><span>${esc(T('chProject'))}</span><span>${esc(c.cwdShown)}</span>
        ${c.mine && c.mine.model ? `<span>${esc(T('chModel'))}</span><span>${esc(c.mine.model)}</span>` : ''}
        ${c.mine ? `<span>${esc(T('chMine'))}</span><span>${esc(T('chMineVal', c.mine.turns, c.mine.counted ? compact(c.mine.total) : '—'))}</span>` : ''}
        <span>${esc(T('chLast'))}</span><span>${esc(longWhen(c.updatedAt))}</span></div>
        <div class="btns"><button class="pri" data-act="resume" data-id="${esc(c.sessionId)}">${esc(T(c.open ? 'chFocus' : 'chResume'))}</button>${state.accounts.length > 1 ? `<button data-act="resumeOther" data-id="${esc(c.sessionId)}">${esc(T('chResumeOther'))}</button>` : ''}</div>
      </div>` : '';
    // The chats its agent started (chattree.js): counted here, listed under it while it or one of them is picked.
    const kidRows = kids && kids.length && (sel || kids.some((k) => view.sel === k.c.sessionId)) ? `<div class="ckids">${kids.map((k) => chatRow(k.c, k.acc)).join('')}</div>` : '';
    const kidMark = kids && kids.length ? `<span class="badge kids">${esc(T('chKids', kids.length))}</span>` : '';
    const byMark = c.starter && c.parentShown ? `<span class="by">${esc(T('chKid', c.starter))}</span>` : '';
    return `<div class="crow${sel ? ' sel' : ''}" data-row="${esc(c.sessionId)}" style="--c:${esc(acc.color)}">
      <i class="cbar"></i><span class="t">${esc(c.title || T('untitledChat'))}</span><span class="tm">${esc(shortWhen(c.updatedAt))}</span>
      <span class="m">${acc.logoSvg ? `<span class="mlogo">${acc.logoSvg}</span>` : `<i class="dot" style="background:${esc(acc.color)}"></i>`}<span class="proj">${esc(folder(c))}</span>${here ? ` ${mchip(here, true)}` : ''}${c.open ? `<span class="badge${c.sleeping ? '' : ' run'}" title="${c.sleeping ? esc(T('sleepingTip')) : ''}">${esc(T(c.sleeping ? 'sleepingMark' : 'chOpen'))}</span>` : ''}${kidMark}${byMark}</span>
      ${detail}</div>${kidRows}`;
  }

  // ---- other computers' chats (Faustian across computers, machinesui.js)

  /** This computer's name while another computer is linked: every row says where it runs. */
  let here = '';
  const mchip = (name, online) => `<span class="mchip${online ? '' : ' off'}" title="${esc(`${name} · ${T(online ? 'mcOnline' : 'mcOffline')}`)}"><i class="dot" style="background:${online ? 'var(--ok)' : 'var(--muted)'}"></i>${esc(name)}</span>`;

  /** The filter by computer: every computer, this one, or one of the others. */
  function machineChips(m) {
    const chip = (id, label, online) => `<button class="chip${view.machine === id ? ' on' : ''}" data-mchip="${esc(id)}">${online === undefined ? '' : `<i class="dot" style="background:${online ? 'var(--ok)' : 'var(--muted)'}"></i>`}${esc(label)}</button>`;
    return `<div class="chips">${chip('', T('mcFilter'))}${chip('here', T('mcThisComputer'), true)}${m.list.map((x) => chip(x.id, x.name, x.online)).join('')}</div>`;
  }

  /** One other computer's open chats, under its name with its online dot. */
  function machineGroup(x, q) {
    // Laid out like a chat of this computer (machinesui.chatRow): the title, then the computer, who and the project.
    const rows = x.chats.filter((c) => !q || `${c.title} ${c.who} ${c.project}`.toLocaleLowerCase(locale).includes(q)).map((c) => `<div class="crow" data-remote="${esc(c.key)}" style="--c:${esc(c.color || 'var(--muted)')}">
      <i class="cbar"></i><span class="t">${esc(c.title || T('untitledChat'))}</span><span class="tm">${c.badge !== null && c.badge !== undefined ? `<span class="badge${c.badge ? ` ${esc(c.badge)}` : ''}">${esc(T(`mcSt${c.state}`))}</span>` : ''}</span>
      <span class="m">${mchip(x.name, x.online)}${c.who ? `<span class="who">${esc(c.who)}</span>` : ''}${c.project ? `<span class="proj">${esc(c.project)}</span>` : ''}</span></div>`).join('');
    const status = x.online ? '' : ` · ${T('mcOfflineSince', x.since || x.lastSeen ? new Date(x.since || x.lastSeen).toLocaleString(locale, { hour: '2-digit', minute: '2-digit', day: 'numeric', month: 'short' }) : '')}`;
    return `<div class="mgroup">${mchip(x.name, x.online)}<small>${esc(T('mcChatsOf', x.name) + status)}</small></div>${rows || `<div class="empty">${esc(T('mcNoChatsThere'))}</div>`}`;
  }

  let state = null;
  function chats(s) {
    state = s;
    here = s.machines ? s.machines.here : '';
    if (!s.machines) { return search() + localChats(s); }
    // Grouped by computer, this one first; the filter shows one computer, or every one.
    const q = view.q.toLocaleLowerCase(locale);
    const top = search() + machineChips(s.machines);
    if (view.machine && view.machine !== 'here') {
      const x = s.machines.list.find((m) => m.id === view.machine);
      return top + (x ? machineGroup(x, q) : '');
    }
    const head = (note) => `<div class="mgroup">${mchip(here, true)}<small>${esc(note)}</small></div>`;
    // No chat here: one short line, or nothing while another computer has chats to show.
    const noneHere = !s.chats.length && !s.loading;
    const othersHave = s.machines.list.some((x) => x.chats.length);
    const mine = !noneHere ? head(T('mcThisComputer')) + localChats(s)
      : othersHave && !view.machine ? ''
      : head(`${T('mcThisComputer')} · ${T('mcNoChatsHere')}`);
    const others = !view.machine ? s.machines.list.map((x) => machineGroup(x, q)).join('') : '';
    return top + mine + others;
  }

  const search = () => `<div class="csearch"><input id="cq" placeholder="${esc(T('chSearch'))}" value="${esc(view.q)}"></div>`;

  function localChats(s) {
    const accs = new Map(s.accounts.map((a) => [a.id, a]));
    const q = view.q.toLocaleLowerCase(locale);
    const list = s.chats.filter((c) => accs.has(c.account) && (!view.accs.size || view.accs.has(c.account))
      && (!q || `${c.title} ${c.cwdShown} ${accs.get(c.account).name}`.toLocaleLowerCase(locale).includes(q)));
    const present = s.accounts.filter((a) => s.chats.some((c) => c.account === a.id));
    const chips = present.length > 1 ? `<div class="chips"><button class="chip${view.accs.size ? '' : ' on'}" data-chip="">${esc(T('chAll'))}</button>${present.map((a) => `<button class="chip${view.accs.has(a.id) ? ' on' : ''}" data-chip="${esc(a.id)}" style="--c:${esc(a.color)}"><i class="dot" style="background:${esc(a.color)}"></i>${esc(a.short)}</button>`).join('')}</div>` : '';
    // A chat an agent started folds under the chat that started it, when that one is listed (not
    // while searching, nor with faustian.chats.flatList); the top of a chain of starts holds them all.
    const bySid = new Map(list.map((c) => [c.sessionId, c]));
    const topOf = (c) => { const seen = new Set(); let at = c; while (at.parent && bySid.has(at.parent) && !seen.has(at.sessionId)) { seen.add(at.sessionId); at = bySid.get(at.parent); } return at; };
    const fold = !s.flat && !q;
    const kidsOf = new Map();
    const tops = [];
    for (const c of list) {
      const top = fold ? topOf(c) : c;
      if (top === c) { tops.push(c); continue; }
      if (!kidsOf.has(top.sessionId)) { kidsOf.set(top.sessionId, []); }
      kidsOf.get(top.sessionId).push({ c: { ...c, parentShown: true }, acc: accs.get(c.account) });
    }
    let group = '';
    const rows = tops.slice(0, view.limit).map((c) => {
      const g = groupOf(c.updatedAt);
      const head = g !== group ? `<div class="day">${esc(g)}</div>` : '';
      group = g;
      return head + chatRow({ ...c, parentShown: !!(c.parent && bySid.has(c.parent)) }, accs.get(c.account), kidsOf.get(c.sessionId));
    }).join('');
    const empty = !s.chats.length ? (s.loading ? '' : `<div class="empty">${esc(T('chEmpty'))}</div>`) : !list.length ? `<div class="empty">${esc(T('chNone'))}</div>` : '';
    return `${chips}
      ${s.loading ? `<small class="loading">${esc(T('chLoading'))}</small>` : ''}${rows}${empty}
      ${tops.length > view.limit ? `<button class="link more" data-more="1">${esc(T('chMore'))}</button>` : ''}`;
  }

  function previews(state) {
    if (!state.files.length) { return `<div class="empty">${esc(T('pEmpty'))}</div>`; }
    const now = Date.now();
    return `<div class="thumbs">${state.files.map((f) => `<div class="thumb" data-act="preview" data-id="${esc(f.id)}">
      <div class="pic">${f.src ? `<img loading="lazy" src="${esc(f.src)}" alt="">` : `<span class="${f.kind}">${f.kind === 'pdf' ? 'PDF' : 'XLS'}</span>`}</div>
      <div class="cap"><b>${esc(f.name)}</b>${now - f.mtime < 3600000 ? ` <span class="badge run">${esc(T('pNew'))}</span>` : ''}<small>${esc(f.source)} · ${esc(resetText(f.mtime))}</small></div>
    </div>`).join('')}</div>`;
  }

  // ---- MCP ----

  const SOURCE_NAMES = { builtin: 'mcpSrcBuiltin', faustian: 'mcpSrcFaustian', mcpjson: 'mcpSrcProject', claude: 'mcpSrcClaude', codex: 'mcpSrcCodex', gemini: 'mcpSrcGemini' };
  /** The server opened in the list, and the add form while it is open. */
  const mcpView = { open: null, adding: false, form: { name: '', type: 'stdio', command: '', url: '', pairs: '', scope: '' } };

  /** A few names, then how many more. */
  const listed = (names) => (names.length > 4 ? `${names.slice(0, 4).join(', ')} +${names.length - 4}` : names.join(', '));

  /** True in the editor tab: a server opens in a dialog over the list instead of under its row. */
  const wide = () => document.body.classList.contains('wide');

  /** Each Claude account's sign-in to the server, with what can be done about it. */
  function mcpSignIns(s, st) {
    if (!s.signIns || !s.signIns.length) { return ''; }
    const key = esc(s.key);
    const rows = s.signIns.map((x) => {
      const a = st.accounts.find((y) => y.id === x.account);
      if (!a) { return ''; }
      const btn = (act, label, pri) => `<button class="${pri ? 'pri' : ''}" data-mcp="${act}" data-key="${key}" data-account="${esc(a.id)}">${esc(T(label))}</button>`;
      const acts = x.state === 'busy' ? btn('signInCancel', 'sCancel')
        : x.state === 'in' ? btn('signInAgain', 'mcpSignInAgain') + btn('signOut', 'mcpSignOut')
        : btn('signIn', 'mcpSignInDo', true) + (x.state === 'expired' ? btn('signOut', 'mcpSignOut') : '');
      return `<div class="auth"><i class="dot" style="background:${esc(a.color)}"></i><span class="who">${esc(a.short)}</span><span class="st ${esc(x.state)}">${esc(T('mcpAuth_' + x.state))}</span><span class="acts">${acts}</span></div>`;
    }).join('');
    return `<div class="lab">${esc(T('mcpSignIns'))}</div><div class="auths">${rows}</div><small class="wrap">${esc(T('mcpAuthNote'))}</small>`;
  }

  /** "2 of 3 signed in", for the row. */
  function signedCount(s) {
    if (!s.signIns || !s.signIns.length) { return ''; }
    const n = s.signIns.filter((x) => x.state === 'in').length;
    return ` · <span class="${n === s.signIns.length ? 'okc' : 'miss'}">${esc(T('mcpSignedCount', n, s.signIns.length))}</span>`;
  }

  function mcpDetail(s, st) {
    const gets = (id) => s.native.includes(id) || s.allowed.includes(id);
    const nativeNames = st.accounts.filter((a) => s.native.includes(a.id)).map((a) => a.name).join(', ');
    const key = esc(s.key);
    return `<div class="hov">
        <div class="kv"><span>${esc(T('mcpSource'))}</span><span>${esc(s.file)}</span><span>${esc(T('mcpWhere'))}</span><span>${esc(s.scopeShown || T('mcpEverywhere'))}</span>
        ${s.envKeys.length ? `<span>${esc(T('mcpEnv'))}</span><span>${esc(listed(s.envKeys))}</span>` : ''}${s.headerKeys.length ? `<span>${esc(T('mcpHeaders'))}</span><span>${esc(listed(s.headerKeys))}</span>` : ''}</div>
        <div class="lab">${esc(T('mcpAccounts'))}</div>
        <div class="chips">${st.accounts.map((a) => `<button class="chip${gets(a.id) ? ' on' : ''}${s.native.includes(a.id) ? ' nat' : ''}" data-mcp="account" data-key="${key}" data-account="${esc(a.id)}" style="--c:${esc(a.color)}"><i class="dot" style="background:${esc(a.color)}"></i>${esc(a.short)}</button>`).join('')}</div>
        ${nativeNames ? `<small class="wrap">${esc(T('mcpNative', nativeNames))}</small>` : ''}
        ${mcpSignIns(s, st)}
        <div class="btns"><button data-mcp="toggle" data-key="${key}">${esc(T(s.enabled ? 'mcpTurnOff' : 'mcpTurnOn'))}</button><button data-mcp="file" data-key="${key}">${esc(T('mcpOpenFile'))}</button>${s.source === 'faustian' ? `<button data-mcp="remove" data-key="${key}">${esc(T('mcpRemove'))}</button>` : ''}</div>
      </div>`;
  }

  function mcpRow(s, st) {
    const sel = mcpView.open === s.key;
    const gets = (id) => s.native.includes(id) || s.allowed.includes(id);
    const count = st.accounts.filter((a) => gets(a.id)).length;
    const who = !s.enabled ? T('mcpOff') : count === st.accounts.length ? T('mcpAllAccounts') : T('mcpSomeAccounts', count, st.accounts.length);
    const key = esc(s.key);
    return `<div class="mrow${sel ? ' sel' : ''}${s.enabled ? '' : ' off'}" data-mrow="${key}">
      <i class="dot" style="background:${s.enabled ? 'var(--ok)' : 'var(--muted)'}"></i><span class="t">${esc(s.name)}</span><span class="badge">${esc(T(s.type === 'stdio' ? 'mcpCommand' : 'mcpAddress'))}</span>
      <span class="m">${esc(T(SOURCE_NAMES[s.source]))} · ${esc(who)}${signedCount(s)}${s.missing ? ` · <span class="miss">${esc(T('mcpMissing'))}</span>` : ''}</span><span class="m tgt">${esc(s.target)}</span>
      ${sel && !wide() ? mcpDetail(s, st) : ''}</div>`;
  }

  /** The server opened in the tab, as a dialog over the list. */
  function mcpModal(st) {
    const s = wide() && st.servers.find((x) => x.key === mcpView.open);
    if (!s) { return ''; }
    return `<div class="mback" data-mclose="1"><div class="modal" role="dialog" aria-label="${esc(s.name)}">
      <div class="mhead"><i class="dot" style="background:${s.enabled ? 'var(--ok)' : 'var(--muted)'}"></i><b>${esc(s.name)}</b><span class="badge">${esc(T(s.type === 'stdio' ? 'mcpCommand' : 'mcpAddress'))}</span><button class="x" data-mclose="1" title="${esc(T('sClose'))}">×</button></div>
      <div class="tgt">${esc(s.target)}</div>
      ${mcpDetail(s, st)}
    </div></div>`;
  }

  function mcpForm(st) {
    const f = mcpView.form;
    const stdio = f.type === 'stdio';
    return `<div class="card mform">
      <input id="mf-name" placeholder="${esc(T('mcpName'))}" value="${esc(f.name)}">
      <div class="seg"><button class="${stdio ? 'on' : ''}" data-mf="stdio">${esc(T('mcpCommand'))}</button><button class="${stdio ? '' : 'on'}" data-mf="http">${esc(T('mcpAddress'))}</button></div>
      ${stdio ? `<input id="mf-command" placeholder="${esc(T('mcpCommandHint'))}" value="${esc(f.command)}">` : `<input id="mf-url" placeholder="${esc(T('mcpUrlHint'))}" value="${esc(f.url)}">`}
      <textarea id="mf-pairs" rows="2" placeholder="${esc(T(stdio ? 'mcpEnvHint' : 'mcpHeadersHint'))}">${esc(f.pairs)}</textarea>
      <select id="mf-scope"><option value="">${esc(T('mcpEverywhere'))}</option>${st.folders.map((d) => `<option value="${esc(d.path)}"${f.scope === d.path ? ' selected' : ''}>${esc(T('mcpInProject', d.name))}</option>`).join('')}</select>
      <div class="btns"><button class="pri" data-mf="save">${esc(T('sSave'))}</button><button data-mf="cancel">${esc(T('sCancel'))}</button></div>
    </div>`;
  }

  function mcp(st) {
    const groups = new Map([['', []]]);
    for (const s of st.servers) {
      const g = s.scope || '';
      if (!groups.has(g)) { groups.set(g, []); }
      groups.get(g).push(s);
    }
    const body = [...groups].filter(([, list]) => list.length).map(([scope, list]) => `<div class="day">${esc(scope ? T('mcpInProject', list[0].scopeName) : T('mcpEverywhere'))}</div>${list.map((s) => mcpRow(s, st)).join('')}`).join('');
    return `<div class="mtop">${mcpView.adding ? '' : `<button class="pri" data-mf="add">${esc(T('mcpAdd'))}</button>`}<small class="wrap">${esc(T('mcpNote'))}</small></div>
      ${mcpView.adding ? mcpForm(st) : ''}${body || `<div class="empty">${esc(T('mcpEmpty'))}</div>`}${mcpModal(st)}`;
  }

  /** A typed command split into its words; quoted parts stay whole. */
  const words = (text) => (text.match(/"[^"]*"|'[^']*'|\S+/g) || []).map((w) => w.replace(/^(["'])(.*)\1$/, '$2'));

  /** "NAME=value" (or "Header: value") lines as a map. */
  const pairsOf = (text) => Object.fromEntries(text.split('\n').map((l) => l.match(/^\s*([^=:\s]+)\s*[=:]\s*(.*)$/)).filter(Boolean).map((m) => [m[1], m[2].trim()]));

  /** Clicks inside the MCP panel: the form and opening rows stay here; changes go to the editor. */
  function mcpClick(e) {
    // The dialog closes from its × or a click beside it.
    const close = e.target.closest('[data-mclose]');
    if (close && (e.target === close || close.classList.contains('x'))) { mcpView.open = null; draw(); return; }
    const f = e.target.closest('[data-mf]');
    if (f) {
      const act = f.dataset.mf;
      if (act === 'add') { mcpView.adding = true; }
      else if (act === 'cancel') { mcpView.adding = false; }
      else if (act === 'stdio' || act === 'http') { mcpView.form.type = act; mcpView.form.pairs = ''; }
      else if (act === 'save') {
        const form = mcpView.form;
        const [command, ...args] = words(form.command);
        const pairs = pairsOf(form.pairs);
        vscode.postMessage({ type: 'mcpAdd', server: { name: form.name.trim(), type: form.type, command, args, env: form.type === 'stdio' ? pairs : {}, url: form.url.trim(), headers: form.type === 'stdio' ? {} : pairs, scope: form.scope || null } });
        return;
      }
      draw();
      return;
    }
    const b = e.target.closest('[data-mcp]');
    if (b) {
      if (b.classList.contains('nat')) { return; }
      vscode.postMessage({ type: { toggle: 'mcpToggle', account: 'mcpAccount', file: 'mcpFile', remove: 'mcpRemove', signIn: 'mcpSignIn', signInAgain: 'mcpSignInAgain', signOut: 'mcpSignOut', signInCancel: 'mcpSignInCancel' }[b.dataset.mcp], key: b.dataset.key, account: b.dataset.account });
      return;
    }
    const row = e.target.closest('[data-mrow]');
    if (row && !e.target.closest('.hov') && !e.target.closest('.modal')) { mcpView.open = mcpView.open === row.dataset.mrow ? null : row.dataset.mrow; draw(); }
  }

  const draw = () => {
    if (!last) { return; }
    // Typing in the search box redraws the list; the box keeps its focus and caret.
    const active = document.activeElement && document.activeElement.id && /^(INPUT|TEXTAREA)$/.test(document.activeElement.tagName) ? document.activeElement : null;
    const typing = active ? { id: active.id, at: active.selectionStart } : null;
    root.innerHTML = { accounts, chats, previews, mcp }[window.KIND](last);
    const box = typing && document.getElementById(typing.id);
    if (box) { box.focus(); if (typing.at !== null) { box.setSelectionRange(typing.at, typing.at); } }
  };

  /** Choosing a colour happens here in the panel; the editor hears of it only on Save. */
  function pickColor(t) {
    const act = t.dataset.act;
    if (act === 'color') {
      const a = last.accounts.find((x) => x.id === t.dataset.id);
      picking = picking && picking.id === a.id ? null : { id: a.id, color: (a.color || TOOLS[a.tool].color).toLowerCase() };
    } else if (act === 'swatch') {
      picking.color = t.dataset.color;
    } else {
      if (act === 'colorSave') { vscode.postMessage({ type: 'color', id: picking.id, color: picking.color }); }
      picking = null;
    }
    draw();
  }

  /** Clicks inside the Chats panel: filters and opening a row stay here; continuing goes to the editor. */
  function chatsClick(e) {
    const mc = e.target.closest('[data-mchip]');
    if (mc) { view.machine = mc.dataset.mchip; draw(); return true; }
    const remote = e.target.closest('[data-remote]');
    if (remote) { vscode.postMessage({ type: 'openRemote', key: remote.dataset.remote }); return true; }
    const chip = e.target.closest('[data-chip]');
    if (chip) { const id = chip.dataset.chip; if (!id) { view.accs.clear(); } else if (view.accs.has(id)) { view.accs.delete(id); } else { view.accs.add(id); } draw(); return true; }
    if (e.target.closest('[data-more]')) { view.limit += 80; draw(); return true; }
    const act = e.target.closest('[data-act]');
    if (act) {
      const c = state.chats.find((x) => x.sessionId === act.dataset.id);
      if (c) { vscode.postMessage({ type: act.dataset.act, id: c.sessionId, account: c.account, cwd: c.cwd }); }
      return true;
    }
    const row = e.target.closest('[data-row]');
    if (row && !e.target.closest('.hov') && !e.target.closest('.modal')) {
      const id = row.dataset.row;
      view.sel = view.sel === id ? null : id;
      const c = state.chats.find((x) => x.sessionId === id);
      if (view.sel && c && !view.firsts.has(id)) { vscode.postMessage({ type: 'detail', id, account: c.account }); }
      draw();
      return true;
    }
    return false;
  }

  document.addEventListener('click', (e) => {
    if (window.KIND === 'chats') { chatsClick(e); return; }
    if (window.KIND === 'mcp') { mcpClick(e); return; }
    if (e.target.closest('input[type=color]')) { pickerOpen = true; return; }
    // A picker closed without a new colour says nothing: the next click anywhere ends the wait.
    const waited = pickerOpen;
    pickerOpen = false;
    const t = e.target.closest('[data-act]');
    if (!t) { if (waited) { draw(); } return; }
    e.stopPropagation();
    if (['color', 'swatch', 'colorSave', 'colorCancel'].includes(t.dataset.act)) { pickColor(t); return; }
    vscode.postMessage({ type: t.dataset.act, id: t.dataset.id, peer: t.dataset.peer });
  });

  // The user's own colour: the card follows the picker as it moves, and is redrawn once it closes.
  document.addEventListener('input', (e) => {
    if (e.target.id === 'cq') { view.q = e.target.value; view.limit = 80; draw(); return; }
    if (e.target.id && e.target.id.startsWith('mf-')) { mcpView.form[e.target.id.slice(3)] = e.target.value; return; }
    if (!picking || !e.target.matches('input[type=color]')) { return; }
    picking.color = e.target.value.toLowerCase();
    const card = e.target.closest('.card');
    card.style.borderLeftColor = picking.color;
    for (const sw of card.querySelectorAll('.swatch')) { sw.classList.toggle('on', sw.classList.contains('own')); }
    e.target.parentElement.style.background = picking.color;
  });
  document.addEventListener('change', (e) => {
    if (e.target.matches('input[type=color]')) { pickerOpen = false; draw(); }
  });

  window.addEventListener('message', (e) => {
    if (e.data.type === 'detail') { view.firsts.set(e.data.id, e.data.first || ''); draw(); return; }
    if (e.data.type === 'mcpAdded') { mcpView.adding = false; mcpView.form = { name: '', type: 'stdio', command: '', url: '', pairs: '', scope: '' }; draw(); return; }
    if (e.data.type !== 'state') { return; }
    last = e.data;
    // The account being coloured may be gone by now.
    if (picking && !(last.accounts || []).some((a) => a.id === picking.id)) { picking = null; }
    if (!pickerOpen) { draw(); }
  });

  document.addEventListener('keydown', (e) => {
    if (e.key === 'Escape' && window.KIND === 'mcp' && wide() && mcpView.open) { mcpView.open = null; draw(); }
  });

  vscode.postMessage({ type: 'ready' });
})();
