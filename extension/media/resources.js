// The Resources panel: the computer's memory and pressure, then who uses it, grouped by owner and
// sorted by memory (agents per chat, the container engine with its projects, simulators, the
// editor) with "everything else" as one line, so the groups add up to the used memory.
(function () {
  const vscode = acquireVsCodeApi();
  const STR = window.STR || {};
  const T = (key, ...args) => args.reduce((s, a, i) => s.split(`{${i}}`).join(String(a)), STR[key] ?? key);
  const esc = (s) => String(s ?? '').replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
  const root = document.getElementById('root');
  const wide = document.body.classList.contains('wide');
  const me = document.currentScript && document.currentScript.src;
  if (me) { const link = document.createElement('link'); link.rel = 'stylesheet'; link.href = me.replace(/resources\.js(\?.*)?$/, 'docker.css'); document.head.append(link); }

  const open = new Set();
  const size = (b) => (b >= 1024 ** 3 ? `${(b / 1024 ** 3).toFixed(1)} GB` : `${Math.round((b || 0) / 1024 ** 2)} MB`);
  const KIND = { agent: 'rsKindAgent', docker: 'rsKindDocker', simulator: 'rsKindSim', editor: 'rsKindEditor' };
  const COLORS = { app: '#4f8cfa', wired: '#f0b041', compressed: '#c586c0', cached: 'color-mix(in srgb, var(--vscode-foreground) 22%, transparent)' };

  /** A small line of the last ten minutes. */
  function spark(values) {
    if (!values || values.length < 2) { return '<svg class="spark"></svg>'; }
    const max = Math.max(...values) || 1;
    const min = Math.min(...values);
    const span = max - min || max * 0.1 || 1;
    const pts = values.map((v, i) => `${(i / (values.length - 1)) * 62 + 1},${15 - ((v - min) / span) * 13}`).join(' ');
    return `<svg class="spark" viewBox="0 0 64 16" preserveAspectRatio="none"><polyline points="${pts}"/></svg>`;
  }

  function gauge(s, docker) {
    const part = (k, v) => `<i style="width:${(v / s.total) * 100}%;background:${COLORS[k]}"></i>`;
    const legend = (k, key, v) => (v ? `<span><i style="background:${COLORS[k]}"></i>${esc(T(key))} ${size(v)}</span>` : '');
    const vmLine = docker && docker.inVm && docker.vm ? `<div class="vmline">${esc(T('rsVmLine', size(docker.limit || 0), size(docker.vm), size(docker.containers)))}</div>` : '';
    return `<div class="card gauge">
      <div class="row"><span class="big">${Math.round((s.used / s.total) * 100)}%</span><span class="grow">${esc(T('rsUsedOf', size(s.used), size(s.total)))}</span><span class="pbadge ${esc(s.pressure)}">${esc(T('rsPressure_' + s.pressure))}</span></div>
      <div class="bar">${part('app', s.app)}${part('wired', s.wired)}${part('compressed', s.compressed)}${part('cached', s.cached)}</div>
      <div class="legend">${legend('app', 'rsApp', s.app)}${legend('wired', 'rsWired', s.wired)}${legend('compressed', 'rsCompressed', s.compressed)}${legend('cached', 'rsCached', s.cached)}</div>
      ${s.swapTotal || s.swapUsed ? `<div class="vmline">${esc(T('rsSwapLine', size(s.swapUsed), size(s.swapTotal)))}</div>` : ''}
      ${vmLine}
    </div>`;
  }

  function group(g, used) {
    const isOpen = open.has(g.id);
    const share = used ? Math.round((g.mem / used) * 100) : 0;
    const dot = g.color ? `<i class="dot" style="background:${esc(g.color)}"></i>` : '';
    const kids = isOpen ? (g.children || []).map((c) => {
      const end = g.kind === 'agent' && c.pid ? ` <button class="link danger" data-end="${c.pid}" data-group="${esc(g.id)}">${esc(T('rsEnd'))}</button>` : '';
      return `<div class="kid"><span title="${esc(c.name)}">${esc(c.name)}${c.count > 1 ? ` ×${c.count}` : ''}${end}</span><span>${c.cpu ? `${Math.round(c.cpu)}%` : ''}</span><span>${size(c.mem)}</span></div>`;
    }).join('') : '';
    const sub = g.kind === 'agent' ? [g.top ? T('rsBiggest', g.top) : '', g.note || ''].filter(Boolean).join(' · ') : g.kind === 'docker' ? T('rsDockerSub', size(g.containers || 0), g.children.length) : '';
    const acts = isOpen && g.kind === 'simulator' && g.id.startsWith('sim:') ? `<div class="acts"><button class="link danger" data-sim="${esc(g.id)}">${esc(T('rsSimDo'))}</button></div>`
      : isOpen && g.kind === 'docker' ? `<div class="acts"><button class="link" data-a="openDocker">${esc(T('rsOpenDocker'))}</button></div>` : '';
    return `<div class="grp">
      <div class="row click" data-toggle="${esc(g.id)}"><span class="chev">${g.children && g.children.length ? (isOpen ? '▾' : '▸') : ''}</span><span class="kindmark">${esc(T(KIND[g.kind]))}</span>${dot}<b class="grow">${esc(g.name)}</b>${spark(g.spark)}<span class="fig">${size(g.mem)} · ${share}%</span></div>
      ${sub ? `<small style="margin-left:13px">${esc(sub)}${g.cpu ? ` · CPU ${Math.round(g.cpu)}%` : ''}</small>` : g.cpu ? `<small style="margin-left:13px">CPU ${Math.round(g.cpu)}%</small>` : ''}
      <div class="bar"><i style="width:${Math.min(100, share)}%;background:var(--vscode-focusBorder);color:var(--vscode-focusBorder)"></i></div>
      ${kids}${acts}
    </div>`;
  }

  function draw(s) {
    if (s.loading) { root.innerHTML = `<div class="empty">${esc(T('sLoading'))}</div>`; return; }
    const sample = s.sample;
    const docker = s.groups.find((g) => g.kind === 'docker');
    // Footprints count memory macOS compressed or moved to swap, so the groups can add up to more
    // than the memory in use; shares are then taken of their sum, so they still add up to 100%.
    const base = Math.max(sample.used, s.groups.reduce((n, g) => n + g.mem, 0) + s.rest);
    const groups = s.groups.map((g) => group(g, base)).join('');
    const rest = `<div class="grp"><div class="row"><span class="chev"></span><b class="grow">${esc(T('rsEverythingElse'))}</b>${spark(s.restSpark)}<span class="fig">${size(s.rest)} · ${base ? Math.round((s.rest / base) * 100) : 0}%</span></div><small style="margin-left:13px" class="wrap">${esc(T(s.platform === 'darwin' && !s.footprint ? 'rsRestNoteMac' : 'rsRestNote'))}</small></div>`;
    // Chats asleep: their agents were stopped; what they held is free again.
    const asleep = s.sleeping || [];
    const sleepCard = asleep.length ? `<div class="day">${esc(T('rsSleeping'))}</div><div class="card plain"><div class="grp"><div class="row"><span class="chev"></span><b class="grow">${esc(T('rsSleepingLine', asleep.length, size(asleep.reduce((n, a) => n + (a.freed || 0), 0))))}</b></div>${asleep.map((a) => `<div class="kid"><span><i class="dot" style="background:${esc(a.color || '')}"></i> ${esc(a.name)}</span><span></span><span>${a.freed ? esc(T('rsSleepFreed', size(a.freed))) : ''}</span></div>`).join('')}</div></div>` : '';
    root.innerHTML = `${wide ? '' : `<div class="tools" style="margin:0 0 4px"><button class="link" data-a="openTab">⤢ ${esc(T('dkOpenTab'))}</button></div>`}${gauge(sample, docker && s.docker ? { ...s.docker, vm: docker.vm, containers: docker.containers } : null)}<div class="day">${esc(T('rsByOwner'))}</div>${s.footprint ? `<small class="wrap" style="display:block;margin:0 2px 6px">${esc(T('rsFootprintNote'))}</small>` : ''}<div class="card plain">${groups}${rest}</div>${sleepCard}`;
  }

  let last = null;
  root.addEventListener('click', (ev) => {
    const el = ev.target.closest('[data-toggle],[data-end],[data-sim],[data-a]');
    if (!el) { return; }
    const d = el.dataset;
    if (d.end) { vscode.postMessage({ type: 'endProcess', pid: Number(d.end), group: d.group }); return; }
    if (d.sim) { vscode.postMessage({ type: 'shutdownSim', group: d.sim }); return; }
    if (d.a) { vscode.postMessage({ type: d.a }); return; }
    if (open.has(d.toggle)) { open.delete(d.toggle); } else { open.add(d.toggle); }
    if (last) { draw(last); }
  });
  window.addEventListener('message', (e) => { if (e.data.type === 'state') { last = e.data; draw(e.data); } });
  vscode.postMessage({ type: 'ready' });
})();
