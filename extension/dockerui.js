// The Docker view and its commands, in the window (phase 1 of docs/plans/docker.md): compose
// projects first, then containers, images, volumes and networks; start, stop and restart; compose
// up, down and rebuild; logs, compose output and inspect as cards in the preview panel; a terminal in
// a container; Clean Up. Everything destructive asks first, in a modal dialog, and the tier rules of
// docker/ops.js decide what needs asking. The service itself (docker/service.js) has no editor code.
const vscode = require('vscode');
const fs = require('fs');
const os = require('os');
const path = require('path');
const { DockerService } = require('./docker/service');
const ops = require('./docker/ops');
const { SidePanel } = require('./sidebar');
const i18n = require('./i18n');

const t = i18n.t;
const HOME = os.homedir();
const MAX_CARDS = 8;

/** @type {DockerService|null} */
let service = null;
/** @type {SidePanel|null} */
let panel = null;
let host = null;
/** Cards in the preview: logs, compose output and inspect views, newest first. */
const cards = new Map();
/** The card the preview shows now, with what feeds it. */
let shown = null;
/** Projects open in the view (their containers get stats), the tab, and the lists of the other tabs. */
let openProjects = new Set();
let openSet = false;
let tab = 'projects';
const lists = { images: null, volumes: null, networks: null };
const loading = new Set();
/** Containers with an action under way: id → action. */
const busy = new Map();
let refreshTimer = null;
let tick = null;
let taskCount = 0;

const conf = () => vscode.workspace.getConfiguration('faustian.docker');
const enabled = () => conf().get('enabled', true) !== false;
const folders = () => (vscode.workspace.workspaceFolders || []).map((f) => f.uri.fsPath);
const tilde = (p) => require('./platform').tildePath(p, HOME);
const gb = (b) => (b >= 1024 ** 3 ? `${(b / 1024 ** 3).toFixed(1)} GB` : b >= 1024 ** 2 ? `${Math.round(b / 1024 ** 2)} MB` : `${Math.round((b || 0) / 1024)} KB`);

/**
 * @param {vscode.ExtensionContext} context
 * @param {{log: Function, searchPath: string[], preview: () => any, showCard: (key: string) => void, toChat: (text: string) => boolean, openLink: (url: string, how: string) => void}} h
 */
function activate(context, h) {
  host = h;
  panel = new SidePanel(context.extensionUri, 'docker', dockerState, (m) => { onPanel(m).catch((err) => failed(err)); });
  panel.script = 'docker.js';
  panel.onVisible = () => { syncWanted(); if (service && (!service.engine || service.engine.state !== 'running')) { service.refreshEngines().catch(() => {}); } };
  context.subscriptions.push(
    vscode.window.registerWebviewViewProvider('faustian.docker', panel),
    vscode.commands.registerCommand('faustian.docker', () => vscode.commands.executeCommand('faustian.docker.focus')),
    vscode.commands.registerCommand('faustian.docker.openTab', () => panel.openTab(t('dkTabTitle'))),
    vscode.commands.registerCommand('faustian.docker.chooseEngine', () => chooseEngine()),
    vscode.commands.registerCommand('faustian.docker.showLogs', () => pickContainer(false).then((c) => c && showLogs([c]))),
    vscode.commands.registerCommand('faustian.docker.openTerminal', () => pickContainer(true).then((c) => c && openTerminal(c))),
    vscode.commands.registerCommand('faustian.docker.cleanUp', () => cleanUp().catch((err) => failed(err))),
    vscode.commands.registerCommand('faustian.docker.installExtensions', () => installExtensions()),
    vscode.workspace.onDidChangeWorkspaceFolders(() => { if (service) { service.scanFolders(); refreshSoon(); } }),
    vscode.workspace.onDidChangeConfiguration((e) => { if (e.affectsConfiguration('faustian.docker')) { setUp(); } }),
    { dispose: () => { clearInterval(tick); if (service) { service.dispose(); } } },
  );
  // Logs, compose output and inspect views are cards of the preview panel.
  const preview = host.preview();
  if (preview) { preview.extra = previewCards; }
  // Discovery waits a moment so it does not compete with the window coming up.
  setTimeout(setUp, 1500);
  tick = setInterval(syncWanted, 3000);
}

/** Starts the service when Docker is on in the settings, and stops it when it is turned off. */
function setUp() {
  if (!enabled()) {
    if (service) { service.dispose(); service = null; }
    if (panel) { panel.refresh(); }
    return;
  }
  if (service) { service.refreshEngines().catch(() => {}); return; }
  service = new DockerService({ log: host.log, searchPath: host.searchPath, folders, setting: () => conf().get('engine', 'auto') });
  service.scanFolders();
  service.on('change', () => { for (const id of busy.keys()) { if (!service.containers().some((c) => c.id === id)) { busy.delete(id); } } refreshSoon(); });
  service.on('stats', () => refreshSoon());
  service.on('event', (e) => { if (busy.has(e.id) && /^(start|stop|die|restart|pause|unpause|destroy|kill)$/.test(e.action)) { busy.delete(e.id); } });
  service.on('other', (e) => {
    const section = { image: 'images', volume: 'volumes', network: 'networks' }[e.type];
    if (section && lists[section]) { lists[section] = null; if (tab === section) { loadSection(section); } }
  });
  service.refreshEngines().catch((err) => host.log('docker discovery failed', { error: err.message }));
}

function refreshSoon() {
  if (refreshTimer) { return; }
  refreshTimer = setTimeout(() => { refreshTimer = null; if (panel) { panel.refresh(); updateDescription(); } }, 150);
}

function updateDescription() {
  if (!panel) { return; }
  // Kod's Docker tab counts the running containers on its tab (5-kod "Docker 3").
  const running = service ? service.containers().filter((c) => c.state === 'running').length : 0;
  for (const v of panel.others) { v.badge = running ? { value: running, tooltip: t('dkRunning', running) } : undefined; }
  if (!panel.view) { return; }
  const e = service && service.engine;
  panel.view.description = e ? (e.state === 'running' ? require('./docker/engines').label(e) : `${e.product || e.name} · ${t('dkStopped')}`) : '';
}

/** Kod's Docker tab in the bottom panel (shell/kod.js): the same page as the Docker view. */
function kodView(view) {
  if (!panel) { return; }
  panel.addView(view);
  updateDescription();
}

function failed(err) {
  const text = String(err && err.message || err).split('\n')[0].slice(0, 300);
  host.log('docker action failed', { error: text });
  vscode.window.showWarningMessage(t('dkFailed', text));
}

/** Stats only for the containers of the projects open in the view, and only while it is in sight. */
function syncWanted() {
  if (!service) { return; }
  const visible = panel && panel.shown().length > 0;
  if (!visible) { service.want('view', []); return; }
  const g = service.grouped();
  const ids = [];
  for (const p of g.projects) { if (isOpen(p)) { ids.push(...p.services.filter((c) => c.state === 'running').map((c) => c.id)); } }
  if (openProjects.has('~other')) { ids.push(...g.other.filter((c) => c.state === 'running').map((c) => c.id)); }
  service.want('view', ids);
}

/** Projects of the open folders start open; after that the page says which are open. */
const isOpen = (p) => (openSet ? openProjects.has(p.name) : !!p.folder);

// ---------------------------------------------------------------- the view's state

function containerRow(c) {
  const s = service.statsOf(c.id);
  return {
    id: c.id, short: c.short, name: c.name, service: c.service, number: c.number, image: c.image, state: c.state, status: c.status, health: c.health,
    exitCode: c.exitCode, ports: c.ports, crashes: service.watch ? service.watch.recentCrashes(c.id) : 0, busy: busy.get(c.id) || '',
    cpu: s && s.cpu !== null ? s.cpu : null, mem: s ? s.mem : null, limit: s ? s.limit : 0, oneoff: c.oneoff,
  };
}

function dockerState() {
  if (!enabled()) { return { off: true }; }
  if (!service) { return { searching: true }; }
  const e = service.engine;
  const base = { engines: service.engineList(), engine: e ? service.engineList().find((x) => x.using) : null, tab, searching: !!service.searching, vmMemory: e && e.about ? e.about.memory : 0 };
  if (!e || e.state !== 'running') { return base; }
  const g = service.grouped();
  const projects = g.projects.map((p) => {
    const rows = p.services.map(containerRow);
    const sampled = rows.filter((r) => r.mem !== null);
    return {
      name: p.name, folder: tilde(p.workingDir), inFolder: !!p.folder, repo: p.repo, worktree: p.worktree, running: p.running, total: p.total, health: p.health,
      problems: p.problems, notStarted: !!p.notStarted, canCompose: p.filesExist, open: isOpen(p), services: rows,
      cpu: sampled.length ? sampled.reduce((x, r) => x + (r.cpu || 0), 0) : null, mem: sampled.length ? sampled.reduce((x, r) => x + r.mem, 0) : null,
    };
  });
  // Two projects from worktrees of one repository are shown with the repository's name.
  const repos = new Map();
  for (const p of projects) { if (p.repo) { repos.set(p.repo, (repos.get(p.repo) || 0) + 1); } }
  for (const p of projects) { p.shared = p.repo && repos.get(p.repo) > 1; }
  return { ...base, projects, other: g.other.map(containerRow), otherOpen: openProjects.has('~other'), images: lists.images, volumes: lists.volumes, networks: lists.networks, loading: [...loading] };
}

async function loadSection(section) {
  if (!service || loading.has(section)) { return; }
  loading.add(section);
  refreshSoon();
  try {
    if (section === 'images') { lists.images = await service.images(); }
    else if (section === 'volumes') { lists.volumes = await service.volumes(true); }
    else if (section === 'networks') { lists.networks = (await service.networks()).map(({ id, ...n }) => ({ ...n, id })); }
  } catch (err) { failed(err); }
  loading.delete(section);
  refreshSoon();
}

// ---------------------------------------------------------------- what the view asks

/** The caller for actions made by the user in this window: destroy asks with `confirm`. */
const user = (confirm) => ({ kind: 'user', confirm });

async function onPanel(m) {
  if (m.type === 'openTab') { panel.openTab(t('dkTabTitle')); return; }
  if (!service) { return; }
  if (m.type === 'tab') { tab = m.tab; if (tab !== 'projects' && !lists[tab]) { loadSection(tab); } refreshSoon(); return; }
  if (m.type === 'open') { openProjects = new Set(m.names || []); openSet = true; syncWanted(); refreshSoon(); return; }
  if (m.type === 'engine') { await chooseEngine(); return; }
  if (m.type === 'search') { await service.refreshEngines(); return; }
  if (m.type === 'startEngine') { await startEngine(m.id); return; }
  if (m.type === 'cleanUp') { await cleanUp(); return; }
  if (m.type === 'reload') { lists[m.section] = null; await loadSection(m.section); return; }
  if (m.type === 'c') { await containerAct(m); return; }
  if (m.type === 'p') { await projectAct(m); return; }
  if (m.type === 'r') { await resourceAct(m); }
}

async function containerAct(m) {
  const c = service.containers().find((x) => x.id === m.id);
  if (!c) { return; }
  const act = m.act;
  if (['start', 'stop', 'restart', 'pause', 'unpause'].includes(act)) {
    busy.set(c.id, act);
    refreshSoon();
    try {
      const r = await service.call(`docker.${act}`, { target: c.id }, user());
      if (!r.ok) { throw new Error(r.error); }
    } finally { busy.delete(c.id); refreshSoon(); }
  }
  else if (act === 'logs') { showLogs([c]); }
  else if (act === 'terminal') { await openTerminal(c); }
  else if (act === 'inspect') { showInspect('container', c.id, c.name); }
  else if (act === 'remove') {
    const r = await service.call('docker.remove', { target: c.id }, user(async () => {
      const yes = await vscode.window.showWarningMessage(t(c.state === 'running' ? 'dkRemoveRunningAsk' : 'dkRemoveAsk', c.name), { modal: true, detail: t('dkRemoveDetail') }, t('dkRemoveDo'));
      return yes === t('dkRemoveDo');
    }));
    if (!r.ok && r.error !== 'the user did not allow it') { throw new Error(r.error); }
  }
  else if (act === 'port') { portAct(c, Number(m.port), m.how); }
}

/** A published port: opened in the browser or the preview, or copied. Remote engines use their host's address. */
function portAct(c, port, how) {
  const e = service.engine;
  const where = e && e.endpoint.kind === 'tcp' ? e.endpoint.host : e && e.endpoint.kind === 'ssh' ? e.endpoint.target.split('@').pop() : 'localhost';
  const url = `http://${where}:${port}`;
  if (how === 'copy') { vscode.env.clipboard.writeText(url); vscode.window.setStatusBarMessage(t('dkCopied', url), 3000); return; }
  host.openLink(url, how === 'preview' ? 'preview' : 'browser');
}

async function projectAct(m) {
  const p = service.grouped().projects.find((x) => x.name === m.name);
  if (!p) { return; }
  const act = m.act;
  if (act === 'logs') { showLogs(p.services.filter((c) => !c.oneoff), p.name); return; }
  if (!p.filesExist) { vscode.window.showWarningMessage(t('dkNoFiles', p.name)); return; }
  if (act === 'down') {
    // Down is destroy tier: it always asks, and its output is shown as a card like the other compose commands.
    if (ops.decide(ops.byName['docker.composeDown'], { kind: 'user' }) === 'deny') { return; }
    const yes = await vscode.window.showWarningMessage(t('dkDownAsk', p.name, p.services.length), { modal: true, detail: t('dkDownDetail') }, t('dkDownDo'));
    if (yes === t('dkDownDo')) { runCompose(p, 'down'); }
    return;
  }
  if (act === 'downVolumes') { await downWithVolumes(p); return; }
  const action = { up: 'up', rebuild: 'rebuild', pull: 'pull', restart: 'restart' }[act];
  if (action) { runCompose(p, action); }
}

/** Removes a project and its volumes: every volume is listed with its size, and the name must be typed. */
async function downWithVolumes(p) {
  const verdict = ops.decide(ops.byName['docker.composeDown'], { kind: 'user' });
  if (verdict === 'deny') { return; }
  const vols = (await service.volumes(true)).filter((v) => v.project === p.name);
  const list = vols.length ? vols.map((v) => `• ${v.name} (${v.size >= 0 ? gb(v.size) : '?'})`).join('\n') : t('dkNoVolumes');
  const yes = await vscode.window.showWarningMessage(t('dkDownVolAsk', p.name, vols.length), { modal: true, detail: `${t('dkDownVolDetail')}\n\n${list}` }, t('dkContinue'));
  if (yes !== t('dkContinue')) { return; }
  const typed = await vscode.window.showInputBox({ title: t('dkDownVolTitle', p.name), prompt: t('dkTypeName', p.name), placeHolder: p.name, ignoreFocusOut: true, validateInput: (v) => (v === p.name ? null : t('dkTypeNameHint')) });
  if (typed !== p.name) { return; }
  runCompose(p, 'downVolumes');
}

/** Runs a compose command with its output as a card in the preview, then shows the new state. */
function runCompose(p, action) {
  let child;
  try { child = service.composeRun(p, action); } catch (err) { failed(err); return; }
  const label = { up: t('dkUp'), rebuild: t('dkRebuild'), pull: t('dkPull'), restart: t('dkRestart'), down: t('dkDown'), downVolumes: t('dkDownVol') }[action];
  const card = addCard({ key: `dk:task:${++taskCount}`, kind: 'task', title: `${p.name} · ${label}`, sub: tilde(p.workingDir), lines: [], state: 'running', exitCode: null });
  const push = () => (chunk) => {
    for (const line of String(chunk).split(/\r?\n|\r/)) {
      if (!line.trim()) { continue; }
      const l = [Date.now(), '', 0, line];
      card.lines.push(l);
      if (card.lines.length > 5000) { card.lines.shift(); }
      card.fresh.push(l);
    }
    flushTask(card);
  };
  card.fresh = [];
  // Compose writes its progress to stderr; it is not an error, so it is not marked as one.
  child.stdout.on('data', push());
  child.stderr.on('data', push());
  child.on('error', (err) => { card.lines.push([Date.now(), 'e', 0, String(err.message)]); });
  child.on('close', (code) => {
    card.state = code === 0 ? 'done' : 'failed';
    card.exitCode = code;
    flushTask(card, true);
    if (shown && shown.key === card.key) { shown.post({ type: 'dockerState', file: card.key, task: true, state: card.state, exitCode: code }); }
    refreshPreview();
    if (code !== 0) { vscode.window.showWarningMessage(t('dkComposeFailed', p.name, label, code)); }
  });
  host.showCard(card.key);
}

function flushTask(card, now) {
  if (card.timer && !now) { return; }
  const send = () => {
    card.timer = null;
    const lines = card.fresh.splice(0);
    if (lines.length && shown && shown.key === card.key) { shown.post({ type: 'dockerLines', file: card.key, lines }); }
  };
  if (now) { clearTimeout(card.timer); send(); } else { card.timer = setTimeout(send, 100); }
}

async function resourceAct(m) {
  const kind = { removeImage: 'image', removeVolume: 'volume', removeNetwork: 'network' }[m.act];
  if (kind) {
    const r = await service.call('docker.remove', { target: m.id, kind }, user(async () => {
      const yes = await vscode.window.showWarningMessage(t(`dkRemove_${kind}`, m.name || m.id), { modal: true, detail: kind === 'volume' ? t('dkRemoveVolumeDetail') : undefined }, t('dkRemoveDo'));
      return yes === t('dkRemoveDo');
    }));
    if (!r.ok && r.error !== 'the user did not allow it') { throw new Error(r.error); }
    if (r.ok) { lists[`${kind}s`] = null; await loadSection(`${kind}s`); }
    return;
  }
  if (m.act === 'pullImage') {
    await vscode.window.withProgress({ location: vscode.ProgressLocation.Notification, title: t('dkPulling', m.name) }, () => service.pull(m.name));
    lists.images = null;
    await loadSection('images');
    return;
  }
  if (m.act === 'inspect') { showInspect(m.kind, m.id, m.name); }
}

// ---------------------------------------------------------------- engines

async function chooseEngine() {
  if (!service) { return; }
  await service.refreshEngines();
  const items = service.engineList().map((e) => ({
    label: `${e.using ? '$(check) ' : ''}${e.label}`,
    description: e.context ? t('dkContext', e.context) : tilde(e.host),
    detail: e.state === 'running' ? undefined : `${t(e.state === 'stopped' ? 'dkStopped' : 'dkUnreachable')}${e.start ? ' · ' + t('dkStartWith', e.start) : ''}`,
    id: e.id,
    e,
  }));
  const current = service.engine;
  if (current && current.context) { items.push({ label: `$(terminal) ${t('dkUseInTerminals')}`, description: t('dkUseInTerminalsHint', current.context), id: '~terminals' }); }
  items.push({ label: `$(search) ${t('dkSearchAgain')}`, id: '~search' });
  if (!service.engines.length) { items.unshift({ label: t('dkNoEngine'), detail: t('dkNoEngineHint'), id: '~none' }); }
  const pick = await vscode.window.showQuickPick(items, { placeHolder: t('dkChooseEngine') });
  if (!pick || pick.id === '~none') { return; }
  if (pick.id === '~search') { await service.refreshEngines(); return; }
  if (pick.id === '~terminals') {
    const cli = service.cli();
    if (!cli) { return; }
    const term = vscode.window.createTerminal({ name: 'docker context' });
    term.sendText(`${cli.name} context use ${current.context}`);
    term.show();
    return;
  }
  if (pick.e.state !== 'running') { if (pick.e.start) { await startEngine(pick.id); } return; }
  // The choice is Faustian's own; kept for the folder when one is open.
  await service.use(pick.id, folders()[0] || null);
  lists.images = lists.volumes = lists.networks = null;
  refreshSoon();
}

/** Runs the command that starts a stopped engine (only when the user clicks Start). */
async function startEngine(id) {
  const e = service.engines.find((x) => x.id === id) || service.engine;
  if (!e || !e.start) { return; }
  const yes = await vscode.window.showInformationMessage(t('dkStartAsk', e.product || e.name, e.start.text), t('dkStartDo'));
  if (yes !== t('dkStartDo')) { return; }
  require('child_process').execFile(e.start.command, e.start.args, { env: service.childEnv() }, (err) => { if (err) { failed(err); } });
  host.log('docker engine start', { engine: e.name, command: e.start.text });
  // The engine takes a while to come up; it is looked for a few times.
  for (const wait of [5000, 15000, 30000, 60000]) { setTimeout(() => service && service.refreshEngines().catch(() => {}), wait); }
}

// ---------------------------------------------------------------- cards in the preview

function addCard(card) {
  cards.delete(card.key);
  const next = new Map([[card.key, card], ...cards]);
  cards.clear();
  for (const [k, v] of [...next].slice(0, MAX_CARDS)) { cards.set(k, v); }
  refreshPreview();
  return card;
}

function refreshPreview() { const p = host.preview(); if (p) { p.post(); } }

/** Logs of a container, or of a project's containers merged by time. */
function showLogs(containers, project) {
  if (!service || !containers.length) { return; }
  const one = containers.length === 1 && !project;
  const key = one ? `dk:log:${containers[0].id}` : `dk:logs:${project}`;
  const labels = containers.map((c) => c.service ? `${c.service}${c.number > 1 ? `-${c.number}` : ''}` : c.name);
  addCard({ key, kind: 'log', title: t('dkLogsOf', one ? (containers[0].service || containers[0].name) : project), sub: one ? (containers[0].project || containers[0].image) : t('dkServicesN', containers.length), targets: containers.map((c, i) => ({ id: c.id, label: labels[i] })), services: labels, container: one ? containers[0].name : project });
  host.showCard(key);
}

function showInspect(kind, id, name) {
  const key = `dk:ins:${kind}:${id}`;
  addCard({ key, kind: 'inspect', title: name || id.slice(0, 12), sub: t(`dkKind_${kind}`), objKind: kind, id, state: 'done' });
  host.showCard(key);
}

const toLine = (services) => (l) => [l.t, l.s === 'err' ? 'e' : '', Math.max(0, services.indexOf(l.src)), l.text];

const previewCards = {
  cards: () => [...cards.values()].map((c) => ({ key: c.key, kind: c.kind, title: c.title, sub: c.sub, state: c.state || (c.kind === 'log' ? 'running' : 'done') })),

  open(key, post) {
    previewCards.close();
    const card = cards.get(key);
    if (!card || !service) { return; }
    shown = { key, post };
    if (card.kind === 'log') {
      if (!service.logs) { return; }
      const conv = toLine(card.services);
      const follow = service.logs.follow(card.targets, (lines) => { if (shown && shown.key === key) { post({ type: 'dockerLines', file: key, lines: lines.map(conv) }); } });
      shown.follow = follow;
      post({ type: 'content', file: key, kind: 'dockerLog', services: card.services.length > 1 ? card.services : [], lines: follow.snapshot().map(conv) });
    } else if (card.kind === 'task') {
      card.fresh = [];
      post({ type: 'content', file: key, kind: 'dockerLog', task: true, state: card.state, exitCode: card.exitCode, services: [], lines: card.lines });
    } else if (card.kind === 'inspect') {
      service.inspect(card.id, { kind: card.objKind }).then((r) => {
        if (!shown || shown.key !== key) { return; }
        post({ type: 'content', file: key, kind: 'dockerInspect', json: JSON.stringify(r.data, null, 2), summary: r.summary, hidden: r.hidden });
      }, (err) => post({ type: 'content', file: key, kind: 'dockerInspect', json: String(err.message), summary: null, hidden: 0 }));
    }
  },

  close() {
    if (shown && shown.follow) { shown.follow.close(); }
    shown = null;
  },

  async message(m) {
    const card = cards.get(m.file);
    if (m.type === 'dockerCloseCard') {
      if (shown && shown.key === m.file) { previewCards.close(); }
      cards.delete(m.file);
      refreshPreview();
      return;
    }
    if (!card) { return; }
    if (m.type === 'dockerCopy') { await vscode.env.clipboard.writeText(String(m.text || '')); vscode.window.setStatusBarMessage(t('dkCopiedLines'), 3000); }
    else if (m.type === 'dockerSaveLog') {
      const name = `${String(card.container || card.title).replace(/[^\w.-]+/g, '-')}-${new Date().toISOString().slice(0, 19).replace(/[:T]/g, '-')}.log`;
      const target = await vscode.window.showSaveDialog({ defaultUri: vscode.Uri.file(path.join(HOME, 'Downloads', name)), filters: { Log: ['log', 'txt'] } });
      if (target) { fs.writeFileSync(target.fsPath, String(m.text || '')); vscode.window.setStatusBarMessage(t('dkSaved', path.basename(target.fsPath)), 4000); }
    }
    else if (m.type === 'dockerToChat') {
      // The lines go into the composer of the chat in front, quoted, for the user to add a question; nothing is sent by itself.
      const text = `${t('dkLogsQuote', card.container || card.title)}\n\`\`\`\n${String(m.text || '').trim()}\n\`\`\`\n`;
      if (!host.toChat(text)) { await vscode.env.clipboard.writeText(text); vscode.window.showInformationMessage(t('dkNoChatCopied')); }
    }
    else if (m.type === 'dockerEarlier' && card.kind === 'log' && service) {
      const until = Math.floor(Number(m.before) / 1000);
      const since = until - 3600;
      const conv = toLine(card.services);
      const parts = await Promise.all(card.targets.map((x) => service.logs.read(x.id, x.label, { since, until }).catch(() => [])));
      const lines = parts.flat().sort((a, b) => a.t - b.t).map(conv);
      if (shown && shown.key === card.key) { shown.post({ type: 'dockerEarlierLines', file: card.key, lines }); }
      if (!lines.length) { vscode.window.setStatusBarMessage(t('dkNoEarlier'), 3000); }
    }
    else if (m.type === 'dockerReveal' && card.kind === 'inspect' && service) {
      // Shown in this view only, on this computer; nothing about the values is written to a log.
      const r = await service.inspect(card.id, { kind: card.objKind, reveal: !!m.on });
      host.log('docker inspect values', { shown: !!m.on, kind: card.objKind });
      if (shown && shown.key === card.key) { shown.post({ type: 'dockerInspectData', file: card.key, json: JSON.stringify(r.data, null, 2), revealed: !!m.on }); }
    }
  },
};

// ---------------------------------------------------------------- terminal, pickers, clean up

async function openTerminal(c) {
  if (c.state !== 'running') {
    const yes = await vscode.window.showInformationMessage(t('dkStartFirst', c.name), t('dkStartAndOpen'));
    if (yes !== t('dkStartAndOpen')) { return; }
    const r = await service.call('docker.start', { target: c.id }, user());
    if (!r.ok) { throw new Error(r.error); }
  }
  const cmd = service.terminalCommand(c.id);
  const where = conf().get('terminalLocation', 'editor');
  const term = vscode.window.createTerminal({ name: `${c.service || c.name}`, shellPath: cmd.shellPath, shellArgs: cmd.shellArgs, env: cmd.env, strictEnv: true, iconPath: new vscode.ThemeIcon('vm'), location: where === 'panel' ? vscode.TerminalLocation.Panel : { viewColumn: vscode.ViewColumn.Beside } });
  term.show();
  host.log('docker terminal', { container: c.short });
}

async function pickContainer(runningOnly) {
  if (!service || !service.engine || service.engine.state !== 'running') { vscode.window.showInformationMessage(t('dkNoEngine')); return null; }
  const list = service.containers().filter((c) => !runningOnly || c.state === 'running');
  if (!list.length) { vscode.window.showInformationMessage(t('dkNoContainers')); return null; }
  const pick = await vscode.window.showQuickPick(list.map((c) => ({ label: `$(${c.state === 'running' ? 'vm-running' : 'vm-outline'}) ${c.project ? `${c.project}/${c.service}` : c.name}`, description: c.status, detail: c.image, c })), { placeHolder: t('dkPickContainer'), matchOnDescription: true });
  return pick ? pick.c : null;
}

/**
 * Clean Up: first what would go, with sizes; volumes off by default and listed one by one; nothing
 * removed before Remove is clicked, and a second question when volumes are among it.
 */
async function cleanUp() {
  if (!service) { return; }
  if (ops.decide(ops.byName['docker.prune'], { kind: 'user' }) !== 'confirm') { return; }
  const est = await vscode.window.withProgress({ location: vscode.ProgressLocation.Notification, title: t('dkMeasuring') }, () => service.pruneEstimate());
  const item = (id, key, x, picked, extra) => ({ id, label: `${id === 'volumes' ? '$(warning) ' : ''}${t(key)}`, description: `${x.count} · ${gb(x.size)}`, detail: extra, picked });
  const items = [
    item('containers', 'dkPruneContainers', est.containers, est.containers.count > 0),
    item('dangling', 'dkPruneDangling', est.dangling, est.dangling.count > 0),
    item('unusedImages', 'dkPruneUnused', est.unusedImages, false, t('dkPruneUnusedHint')),
    item('networks', 'dkPruneNetworks', est.networks, est.networks.count > 0),
    item('buildCache', 'dkPruneCache', est.buildCache, est.buildCache.count > 0),
    item('volumes', 'dkPruneVolumes', est.volumes, false, est.volumes.list.length ? est.volumes.list.slice(0, 12).map((v) => `${v.name.length > 24 ? v.name.slice(0, 12) + '…' : v.name} ${gb(v.size)}${v.project ? ` (${v.project})` : ''}`).join(', ') : t('dkNoVolumes')),
  ];
  const picked = await vscode.window.showQuickPick(items, { canPickMany: true, title: t('dkCleanUpTitle'), placeHolder: t('dkCleanUpHint'), ignoreFocusOut: true });
  if (!picked || !picked.length) { return; }
  const kinds = Object.fromEntries(picked.map((p) => [p.id, true]));
  const total = picked.reduce((s, p) => s + (p.id === 'unusedImages' && kinds.dangling ? 0 : est[p.id].size), 0);
  const yes = await vscode.window.showWarningMessage(t('dkCleanUpAsk', gb(total)), { modal: true, detail: picked.map((p) => `• ${p.label.replace('$(warning) ', '')}: ${p.description}`).join('\n') }, t('dkRemoveDo'));
  if (yes !== t('dkRemoveDo')) { return; }
  if (kinds.volumes) {
    const v = est.volumes;
    const again = await vscode.window.showWarningMessage(t('dkVolumesForGood', v.count, gb(v.size)), { modal: true, detail: v.list.map((x) => `• ${x.name} (${gb(x.size)})${x.project ? ` · ${x.project}` : ''}`).join('\n') }, t('dkVolumesForGoodDo', v.count, gb(v.size)));
    if (again !== t('dkVolumesForGoodDo', v.count, gb(v.size))) { return; }
  }
  await vscode.window.withProgress({ location: vscode.ProgressLocation.Notification, title: t('dkCleaning') }, () => service.prune(kinds));
  lists.images = lists.volumes = lists.networks = null;
  vscode.window.showInformationMessage(t('dkCleaned'));
  refreshSoon();
}

/** Offers the container extensions from Open VSX; installs only what is picked. */
async function installExtensions() {
  const picks = await vscode.window.showQuickPick([
    { label: 'Container Tools', description: 'ms-azuretools.vscode-containers', detail: t('dkExtTools'), id: 'ms-azuretools.vscode-containers' },
    { label: 'Docker DX', description: 'docker.docker', detail: t('dkExtDx'), id: 'docker.docker' },
  ], { canPickMany: true, placeHolder: t('dkExtPick') });
  for (const p of picks || []) {
    try { await vscode.commands.executeCommand('workbench.extensions.installExtension', p.id); } catch (err) { failed(err); }
  }
}

// ---------------------------------------------------------------- Faustian Link

/**
 * A `docker.*` operation asked by a Link client through the hub. The hub sends the client's grants;
 * the tier rules of docker/ops.js decide, and destroy is not offered over Link yet.
 */
async function linkCall(op, args, grants) {
  if (!service) { return { ok: false, error: 'Docker is turned off in this window' }; }
  if (!service.engine) { await service.refreshEngines(); }
  try {
    return await service.call(op, args || {}, { kind: 'link', grants: new Set(Array.isArray(grants) ? grants : ['read']) });
  } catch (err) {
    return { ok: false, error: err.message };
  }
}

/** The service, for the resources view (containers per project, the engine's VM). */
const getService = () => service;
const wantStats = (source, ids) => { if (service) { service.want(source, ids); } };

module.exports = { activate, linkCall, getService, wantStats, kodView };
