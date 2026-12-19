// The Docker panel: the engine in use, compose projects first (their services with state, health,
// ports, CPU and memory), containers without a project, then images, volumes and networks.
// Buttons only ask; dockerui.js does the work and asks the user before anything destructive.
(function () {
  const vscode = acquireVsCodeApi();
  const STR = window.STR || {};
  const T = (key, ...args) => args.reduce((s, a, i) => s.split(`{${i}}`).join(String(a)), STR[key] ?? key);
  const esc = (s) => String(s ?? '').replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
  const root = document.getElementById('root');
  const wide = document.body.classList.contains('wide');
  const me = document.currentScript && document.currentScript.src;
  if (me) { const link = document.createElement('link'); link.rel = 'stylesheet'; link.href = me.replace(/docker\.js(\?.*)?$/, 'docker.css'); document.head.append(link); }

  let state = null;
  /** Projects open in the view; null until the first state says which start open. */
  let open = null;
  /** A container whose row is expanded to show all its actions. */
  let picked = null;

  const size = (b) => (b === null || b === undefined || b < 0 ? '—' : b >= 1024 ** 3 ? `${(b / 1024 ** 3).toFixed(1)} GB` : b >= 1024 ** 2 ? `${Math.round(b / 1024 ** 2)} MB` : `${Math.max(1, Math.round(b / 1024))} KB`);
  const pct = (v) => (v === null || v === undefined ? '—' : `${v < 10 ? v.toFixed(1) : Math.round(v)}%`);
  const ago = (sec) => {
    const s = Math.max(0, Date.now() / 1000 - sec);
    if (s < 3600) { return T('dkMinAgo', Math.max(1, Math.round(s / 60))); }
    if (s < 86400) { return T('dkHoursAgo', Math.round(s / 3600)); }
    return T('dkDaysAgo', Math.round(s / 86400));
  };
  const stateColor = (c) => (c.state === 'running' ? (c.health === 'unhealthy' ? 'var(--bad)' : c.health === 'starting' ? 'var(--warn)' : 'var(--ok)') : c.state === 'paused' ? 'var(--warn)' : c.state === 'restarting' || (c.state === 'exited' && c.exitCode) || c.state === 'dead' ? 'var(--bad)' : 'var(--muted)');

  function healthBadge(h) {
    if (!h || h === 'none') { return ''; }
    const cls = h === 'healthy' ? 'run' : h === 'starting' ? 'wait' : 'bad';
    return `<span class="badge ${cls}">${esc(T('dkHealth_' + h))}</span>`;
  }

  /** What a container is doing, short: running, exited (1) 5 min ago, restarting ×3. */
  function stateBadge(c) {
    if (c.busy) { return `<span class="badge wait">${esc(T('dkBusy_' + c.busy))}</span>`; }
    if (c.state === 'running') { return c.crashes >= 3 ? `<span class="badge bad">${esc(T('dkCrashLoop', c.crashes))}</span>` : ''; }
    if (c.state === 'exited') { return `<span class="badge${c.exitCode ? ' bad' : ''}">${esc(T('dkExited', c.exitCode ?? 0))}</span>`; }
    if (c.state === 'restarting') { return `<span class="badge bad">${esc(T('dkRestarting'))}</span>`; }
    return `<span class="badge${c.state === 'paused' ? ' wait' : ''}">${esc(T('dkState_' + c.state))}</span>`;
  }

  function memBar(c) {
    if (c.mem === null || c.mem === undefined) { return ''; }
    const limit = c.limit || (state && state.vmMemory) || 0;
    const p = limit ? Math.min(100, (c.mem / limit) * 100) : 0;
    const color = p > 90 ? 'var(--bad)' : p > 70 ? 'var(--warn)' : 'var(--ok)';
    return `<div class="res"><span>${esc(T('dkCpu'))} ${pct(c.cpu)}</span><span>${size(c.mem)}${limit ? ` / ${size(limit)}` : ''}</span></div><div class="bar"><i style="width:${p}%;background:${color};color:${color}"></i></div>`;
  }

  function ports(c) {
    if (!c.ports.length) { return ''; }
    return `<div class="ports">${c.ports.map((p) => `<span class="port"><button class="link" data-c="port" data-id="${esc(c.id)}" data-port="${p.public}" data-how="preview" title="${esc(T('dkOpenPreview'))}">:${p.public}${p.private !== p.public ? `→${p.private}` : ''}</button><button class="link ic" data-c="port" data-id="${esc(c.id)}" data-port="${p.public}" data-how="browser" title="${esc(T('dkOpenBrowser'))}">↗</button><button class="link ic" data-c="port" data-id="${esc(c.id)}" data-port="${p.public}" data-how="copy" title="${esc(T('dkCopyAddress'))}">⧉</button></span>`).join('')}</div>`;
  }

  function containerRow(c, inProject) {
    const sel = picked === c.id;
    const running = c.state === 'running';
    const name = inProject && c.service ? `${c.service}${c.number > 1 ? ` #${c.number}` : ''}` : c.name;
    const act = (a, key, cls = 'link') => `<button class="${cls}" data-c="${a}" data-id="${esc(c.id)}"${c.busy ? ' disabled' : ''}>${esc(T(key))}</button>`;
    const main = [
      running ? act('stop', 'dkStop') : c.state === 'paused' ? act('unpause', 'dkUnpause') : act('start', 'dkStart'),
      running || c.state === 'restarting' ? act('restart', 'dkRestart') : '',
      act('logs', 'dkLogs'),
      running ? act('terminal', 'dkTerminal') : '',
    ].join('');
    const more = sel ? [running ? act('pause', 'dkPause') : '', act('inspect', 'dkInspect'), act('remove', 'dkRemove', 'link danger')].join('') : '';
    return `<div class="svc${sel ? ' sel' : ''}" data-row="${esc(c.id)}">
      <div class="row"><i class="dot" style="background:${stateColor(c)}"></i><b class="grow" title="${esc(c.name)}">${esc(name)}</b>${stateBadge(c)}${healthBadge(running ? c.health : 'none')}</div>
      <small title="${esc(c.status)}">${esc(c.image)} · ${esc(c.status)}</small>
      ${ports(c)}
      ${running ? memBar(c) : ''}
      <div class="acts">${main}${more}<button class="link more" data-pick="${esc(c.id)}">${esc(T(sel ? 'dkLess' : 'dkMore'))}</button></div>
    </div>`;
  }

  function projectCard(p) {
    const isOpen = open.has(p.name);
    const sub = p.shared || p.worktree ? `${esc(p.repo)}${p.worktree ? ` <span class="wt">⎇ ${esc(p.worktree)}</span>` : ''}` : esc(p.folder);
    const count = p.notStarted ? `<span class="badge">${esc(T('dkNotStarted'))}</span>` : `<span class="badge${p.running === p.total ? ' run' : p.running ? ' wait' : ''}">${p.running}/${p.total}</span>`;
    const figures = p.mem !== null ? `<span class="fig">${pct(p.cpu)} · ${size(p.mem)}</span>` : '';
    const btn = (a, key, pri) => `<button class="${pri ? 'pri' : ''}" data-p="${a}" data-name="${esc(p.name)}"${!p.canCompose && a !== 'logs' ? ` disabled title="${esc(T('dkNoFilesShort'))}"` : ''}>${esc(T(key))}</button>`;
    const actions = [
      p.running < p.total || p.notStarted ? btn('up', 'dkUp', true) : '',
      p.running ? btn('restart', 'dkRestart') : '',
      btn('rebuild', 'dkRebuild'),
      p.total ? btn('logs', 'dkLogs') : '',
      p.total ? btn('down', 'dkDown') : '',
    ].join('');
    const extra = `<div class="acts"><button class="link" data-p="pull" data-name="${esc(p.name)}"${p.canCompose ? '' : ' disabled'}>${esc(T('dkPull'))}</button>${p.total ? `<button class="link danger" data-p="downVolumes" data-name="${esc(p.name)}"${p.canCompose ? '' : ' disabled'}>${esc(T('dkDownVol'))}</button>` : ''}</div>`;
    return `<div class="card proj${p.inFolder ? ' mine' : ''}">
      <div class="row click" data-toggle="${esc(p.name)}"><span class="chev">${isOpen ? '▾' : '▸'}</span><b class="grow" title="${esc(p.folder)}">${esc(p.name)}</b>${figures}${count}${healthBadge(p.health)}${p.problems ? `<span class="badge bad">${esc(T('dkProblems', p.problems))}</span>` : ''}</div>
      <small class="psub" title="${esc(p.folder)}">${sub}</small>
      <div class="btns">${actions}</div>
      ${isOpen ? `${extra}<div class="svcs">${p.services.length ? p.services.map((c) => containerRow(c, true)).join('') : `<div class="empty">${esc(T('dkNothingRuns'))}</div>`}</div>` : ''}
    </div>`;
  }

  function engineBar(s) {
    const e = s.engine;
    const color = !e ? 'var(--muted)' : e.state === 'running' ? 'var(--ok)' : 'var(--bad)';
    const label = e ? e.label : T('dkNoEngine');
    return `<div class="ebar"><button class="eng" data-a="engine" title="${esc(T('dkChooseEngine'))}"><i class="dot" style="background:${color}"></i><span>${esc(label)}</span>${e && e.context ? `<small>${esc(e.context)}</small>` : ''}<span class="caret">▾</span></button>${wide ? '' : `<button class="link" data-a="openTab" title="${esc(T('dkOpenTab'))}">⤢</button>`}</div>`;
  }

  function tabs(s) {
    const list = ['projects', 'images', 'volumes', 'networks'];
    return `<div class="seg">${list.map((x) => `<button class="${s.tab === x ? 'on' : ''}" data-tab="${x}">${esc(T('dkTab_' + x))}</button>`).join('')}</div>`;
  }

  function projectsTab(s) {
    if (!open) { open = new Set(s.projects.filter((p) => p.open).map((p) => p.name)); }
    const mine = s.projects.filter((p) => p.inFolder);
    const others = s.projects.filter((p) => !p.inFolder);
    const parts = [];
    if (mine.length) { parts.push(`<div class="day">${esc(T('dkThisFolder'))}</div>${mine.map(projectCard).join('')}`); }
    if (others.length) { parts.push(`<div class="day">${esc(T(mine.length ? 'dkOtherProjects' : 'dkProjects'))}</div>${others.map(projectCard).join('')}`); }
    if (s.other.length) {
      const isOpen = open.has('~other');
      parts.push(`<div class="day click" data-toggle="~other">${isOpen ? '▾' : '▸'} ${esc(T('dkOtherContainers'))} · ${s.other.length}</div>${isOpen ? `<div class="card plain">${s.other.map((c) => containerRow(c, false)).join('')}</div>` : ''}`);
    }
    return parts.join('') || `<div class="empty">${esc(T('dkNoContainers'))}</div>`;
  }

  function listTab(s, name) {
    const list = s[name];
    const head = `<div class="thead"><span>${list ? esc(T('dkCount', list.length)) : ''}</span><button class="link" data-reload="${name}">${esc(T('dkReload'))}</button></div>`;
    if (!list) { return head + `<div class="empty">${esc(T('sLoading'))}</div>`; }
    if (!list.length) { return head + `<div class="empty">${esc(T('dkNone_' + name))}</div>`; }
    const used = (x) => (x.usedBy.length ? `<span title="${esc(x.usedBy.join(', '))}">${esc(T('dkUsedBy', x.usedBy.length))}</span>` : `<span class="dim">${esc(T('dkUnused'))}</span>`);
    let rows = '';
    if (name === 'images') {
      rows = list.map((i) => `<div class="li"><div class="row"><b class="grow" title="${esc(i.tags.join(', ') || i.name)}">${esc(i.name)}</b>${i.dangling ? `<span class="badge wait">${esc(T('dkDangling'))}</span>` : ''}<span class="fig">${size(i.size)}</span></div>
        <small>${esc(i.short)} · ${esc(ago(i.created))} · ${used(i)}</small>
        <div class="acts">${i.tags.length ? `<button class="link" data-r="pullImage" data-id="${esc(i.id)}" data-name="${esc(i.tags[0])}">${esc(T('dkPull'))}</button>` : ''}<button class="link" data-r="inspect" data-kind="image" data-id="${esc(i.id)}" data-name="${esc(i.name)}">${esc(T('dkInspect'))}</button><button class="link danger" data-r="removeImage" data-id="${esc(i.id)}" data-name="${esc(i.name)}">${esc(T('dkRemove'))}</button></div></div>`).join('');
    } else if (name === 'volumes') {
      rows = list.map((v) => `<div class="li"><div class="row"><b class="grow" title="${esc(v.name)}">${esc(v.anonymous ? v.name.slice(0, 12) + '…' : v.name)}</b>${v.anonymous ? `<span class="badge">${esc(T('dkAnonymous'))}</span>` : ''}<span class="fig">${size(v.size)}</span></div>
        <small>${esc(v.driver)}${v.project ? ` · ${esc(v.project)}` : ''} · ${used(v)}</small>
        <div class="acts"><button class="link" data-r="inspect" data-kind="volume" data-id="${esc(v.name)}" data-name="${esc(v.name)}">${esc(T('dkInspect'))}</button><button class="link danger" data-r="removeVolume" data-id="${esc(v.name)}" data-name="${esc(v.name)}">${esc(T('dkRemove'))}</button></div></div>`).join('');
    } else {
      rows = list.map((n) => `<div class="li"><div class="row"><b class="grow">${esc(n.name)}</b>${n.builtIn ? `<span class="badge">${esc(T('dkBuiltIn'))}</span>` : ''}<span class="fig">${esc(n.driver)}</span></div>
        <small>${n.project ? `${esc(n.project)} · ` : ''}${used(n)}</small>
        <div class="acts"><button class="link" data-r="inspect" data-kind="network" data-id="${esc(n.id)}" data-name="${esc(n.name)}">${esc(T('dkInspect'))}</button>${n.builtIn ? '' : `<button class="link danger" data-r="removeNetwork" data-id="${esc(n.id)}" data-name="${esc(n.name)}">${esc(T('dkRemove'))}</button>`}</div></div>`).join('');
    }
    return head + `<div class="card plain">${rows}</div>`;
  }

  function draw(s) {
    state = s;
    if (s.off) { root.innerHTML = `<div class="empty">${esc(T('dkOff'))}</div>`; return; }
    if (s.searching && !s.engines) { root.innerHTML = `<div class="empty">${esc(T('dkSearching'))}</div>`; return; }
    const e = s.engine;
    let body;
    if (!e) {
      body = `<div class="card"><b>${esc(T('dkNoEngine'))}</b><small class="wrap">${esc(T('dkNoEngineHint'))}</small><div class="btns"><button data-a="search">${esc(T('dkSearchAgain'))}</button></div></div>`;
    } else if (e.state !== 'running') {
      body = `<div class="card"><div class="row"><i class="dot" style="background:var(--bad)"></i><b class="grow">${esc(e.product || e.name)}</b><span class="badge bad">${esc(T(e.state === 'stopped' ? 'dkStopped' : 'dkUnreachable'))}</span></div>
        <small class="wrap">${esc(e.start ? T('dkStartWith', e.start) : e.error || '')}</small>
        <div class="btns">${e.start ? `<button class="pri" data-a="startEngine" data-id="${esc(e.id)}">${esc(T('dkStartDo'))}</button>` : ''}<button data-a="engine">${esc(T('dkChooseEngine'))}</button><button data-a="search">${esc(T('dkSearchAgain'))}</button></div></div>`;
    } else {
      body = tabs(s) + (s.tab === 'projects' ? projectsTab(s) : listTab(s, s.tab));
    }
    const scroll = window.scrollY;
    root.innerHTML = engineBar(s) + body + (e && e.state === 'running' ? `<div class="tools"><button class="link" data-a="cleanUp">${esc(T('dkCleanUp'))}</button></div>` : '');
    window.scrollTo(0, scroll);
  }

  root.addEventListener('click', (ev) => {
    const el = ev.target.closest('[data-tab],[data-toggle],[data-pick],[data-c],[data-p],[data-r],[data-a],[data-reload]');
    if (!el || el.disabled) { return; }
    const d = el.dataset;
    if (d.tab) { vscode.postMessage({ type: 'tab', tab: d.tab }); }
    else if (d.toggle) {
      if (open.has(d.toggle)) { open.delete(d.toggle); } else { open.add(d.toggle); }
      vscode.postMessage({ type: 'open', names: [...open] });
      if (state) { draw(state); }
    }
    else if (d.pick) { picked = picked === d.pick ? null : d.pick; if (state) { draw(state); } }
    else if (d.c) { vscode.postMessage({ type: 'c', act: d.c, id: d.id, port: d.port, how: d.how }); }
    else if (d.p) { vscode.postMessage({ type: 'p', act: d.p, name: d.name }); }
    else if (d.r) { vscode.postMessage({ type: 'r', act: d.r, id: d.id, name: d.name, kind: d.kind }); }
    else if (d.reload) { vscode.postMessage({ type: 'reload', section: d.reload }); }
    else if (d.a) { vscode.postMessage({ type: d.a, id: d.id }); }
  });

  window.addEventListener('message', (e) => {
    if (e.data.type === 'state') {
      const first = open === null && e.data.projects;
      draw(e.data);
      // The projects that start open are told back, so their containers get stats.
      if (first) { vscode.postMessage({ type: 'open', names: [...open] }); }
    }
  });
  vscode.postMessage({ type: 'ready' });
})();
