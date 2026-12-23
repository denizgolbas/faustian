// Memory at a glance (R1 of docs/plans/docker.md, with the first R2 actions): a status bar gauge
// coloured by memory pressure, and a Resources view that shows who uses the memory, grouped by
// owner: each chat's agent with its process tree, the container engine's VM with its containers per
// project, simulators and emulators, and the editor. Sampling is cheap and has two speeds: every 10
// seconds for the gauge, every 2 seconds while the view is in sight; process trees only while the
// view is in sight, and once a minute otherwise for the gauge's hover. Until the hub samples for the
// whole computer, only the focused window samples.
const vscode = require('vscode');
const { execFile } = require('child_process');
const memory = require('./resources/memory');
const procs = require('./resources/procs');
const vm = require('./resources/vm');
// Booted simulators' names come from simctl, as the device service reads them (devices/ios.js).
const simulators = require('./devices/ios');
const { SidePanel } = require('./sidebar');
const i18n = require('./i18n');

const t = i18n.t;
const HISTORY_MS = 10 * 60000;

let host = null;
let sampler = null;
let item = null;
let panel = null;
let last = null;
let lastTreeAt = 0;
let treeBusy = false;
const history = new Map();
const vmCache = { at: 0, limit: 0, engine: '' };
const simCache = { at: 0, list: [] };
/** Per-process footprints, read only while the view is in sight and at most once a minute (see procs.parseTopMem). */
const fpCache = { at: 0, map: null, busy: false };
/** Spent on process trees, to keep the sampler's own cost in check. */
const treeCost = { runs: 0, ms: 0 };

const conf = () => vscode.workspace.getConfiguration('faustian.resources');
const gb = (b) => `${(b / 1024 ** 3).toFixed(1)} GB`;
const mb = (b) => (b >= 1024 ** 3 ? gb(b) : `${Math.round(b / 1024 ** 2)} MB`);
const visible = () => !!panel && panel.shown().length > 0;

/**
 * @param {vscode.ExtensionContext} context
 * @param {{log: Function, sessions: () => {id: string, name: string, color: string, pid: number, state: string}[], docker: () => any, wantStats: (source: string, ids: string[]) => void, searchPath: string[]}} h
 */
function activate(context, h) {
  host = h;
  item = vscode.window.createStatusBarItem('faustian.ram', vscode.StatusBarAlignment.Right, 998);
  item.name = t('rsGaugeName');
  item.command = 'faustian.resources';
  panel = new SidePanel(context.extensionUri, 'resources', resourcesState, (m) => { onPanel(m).catch((err) => vscode.window.showWarningMessage(String(err.message || err))); });
  panel.script = 'resources.js';
  panel.onVisible = () => { if (sampler) { sampler.setFast('view', true); sampler.tick(); } };
  sampler = new memory.MemorySampler();
  sampler.on('sample', onSample);
  sampler.on('error', (err) => host.log('memory sample failed', { error: String(err.message || err).slice(0, 200) }));
  const focusChanged = (focused) => { if (focused && conf().get('gauge', true) !== false) { sampler.start(); } else { sampler.stop(); } };
  context.subscriptions.push(
    item,
    vscode.window.registerWebviewViewProvider('faustian.resources', panel),
    vscode.commands.registerCommand('faustian.resources', () => vscode.commands.executeCommand('faustian.resources.focus')),
    vscode.commands.registerCommand('faustian.resources.openTab', () => panel.openTab(t('rsTabTitle'))),
    vscode.window.onDidChangeWindowState((s) => focusChanged(s.focused)),
    vscode.workspace.onDidChangeConfiguration((e) => { if (e.affectsConfiguration('faustian.resources.gauge')) { focusChanged(vscode.window.state.focused); if (conf().get('gauge', true) === false) { item.hide(); } } }),
    { dispose: () => sampler.stop() },
  );
  // The view's speed follows whether it is in sight.
  const watch = setInterval(() => {
    const on = visible();
    sampler.setFast('view', on);
    if (!on) { host.wantStats('resources', []); }
  }, 2000);
  context.subscriptions.push({ dispose: () => clearInterval(watch) });
  // The sampler's own cost goes to the log every ten minutes.
  const costTimer = setInterval(() => {
    if (!sampler.cost.samples) { return; }
    host.log('resources cost', { samples: sampler.cost.samples, sampleMs: Math.round(sampler.cost.ms / sampler.cost.samples), trees: treeCost.runs, treeMs: treeCost.runs ? Math.round(treeCost.ms / treeCost.runs) : 0, footprints: treeCost.footprints || 0, footprintMs: treeCost.footprints ? Math.round(treeCost.footprintMs / treeCost.footprints) : 0 });
  }, 10 * 60000);
  context.subscriptions.push({ dispose: () => clearInterval(costTimer) });
  focusChanged(vscode.window.state.focused);
}

function onSample(s) {
  last = { ...(last || {}), sample: s };
  drawGauge(s);
  // Process trees: every sample while the view is in sight, else once a minute for the hover.
  if (visible() || Date.now() - lastTreeAt > 60000) { computeGroups(s).catch((err) => host.log('resources groups failed', { error: String(err.message || err).slice(0, 200) })); }
}

function drawGauge(s) {
  if (conf().get('gauge', true) === false) { item.hide(); return; }
  const percent = Math.round((s.used / s.total) * 100);
  const swap = s.swapUsed > 1024 ** 3 ? ` · ${t('rsSwapShort', gb(s.swapUsed))}` : '';
  item.text = `$(pulse) ${t('rsRam', percent)}${swap}`;
  item.backgroundColor = s.pressure === 'critical' ? new vscode.ThemeColor('statusBarItem.errorBackground') : s.pressure === 'warning' ? new vscode.ThemeColor('statusBarItem.warningBackground') : undefined;
  const md = new vscode.MarkdownString();
  md.appendMarkdown(`**${t('rsUsedOf', gb(s.used), gb(s.total))}** · ${t('rsPressure_' + s.pressure)}\n\n`);
  if (s.swapTotal || s.swapUsed) { md.appendMarkdown(`${t('rsSwapLine', gb(s.swapUsed), gb(s.swapTotal))}\n\n`); }
  const top = last && last.groups ? last.groups.groups.slice(0, 5) : [];
  if (top.length) { md.appendMarkdown(top.map((g) => `- ${g.name.replace(/[*_`[\]]/g, '')}: ${gb(g.mem)}`).join('\n') + '\n\n'); }
  // Chats asleep (sleep.js): how many, and about how much memory their agents held.
  const asleep = host.sessions().filter((a) => a.sleeping);
  if (asleep.length) { md.appendMarkdown(`${t('rsGaugeSleeping', asleep.length, mb(asleep.reduce((n, a) => n + (a.freed || 0), 0)))}\n\n`); }
  md.appendMarkdown(t('rsGaugeClick'));
  item.tooltip = md;
  item.show();
}

/** Who uses the memory now. */
async function computeGroups(s) {
  if (treeBusy) { return; }
  treeBusy = true;
  const started = Date.now();
  try {
    if (visible()) { refreshFootprints(); }
    const fp = fpCache.map && Date.now() - fpCache.at < 3 * 60000 ? fpCache.map : null;
    const list = (await procs.listProcesses()).map((p) => (fp && fp.has(p.pid) ? { ...p, rss: fp.get(p.pid) } : p));
    const agents = host.sessions().filter((a) => a.pid);
    const sims = await simulatorList(list);
    const docker = await dockerPart(list);
    const result = procs.groups({ procs: list, used: s.used, agents, sims, docker });
    lastTreeAt = Date.now();
    treeCost.runs += 1;
    treeCost.ms += Date.now() - started;
    // A trend of the last ten minutes per group, kept at one point every ten seconds at most.
    const now = Date.now();
    for (const g of [...result.groups, { id: 'rest', mem: result.rest }]) {
      const h = history.get(g.id) || [];
      if (!h.length || now - h[h.length - 1].t >= 9000) { h.push({ t: now, v: g.mem }); }
      while (h.length && now - h[0].t > HISTORY_MS) { h.shift(); }
      history.set(g.id, h);
    }
    last = { ...last, groups: result, docker, footprint: !!fp };
    if (visible()) { panel.refresh(); }
  } finally {
    treeBusy = false;
  }
}

/** Reads footprints in the background; the groups are drawn again once they arrive. */
function refreshFootprints() {
  if (process.platform !== 'darwin' || fpCache.busy || Date.now() - fpCache.at < 60000) { return; }
  fpCache.busy = true;
  const started = Date.now();
  procs.footprints().then((map) => {
    fpCache.map = map;
    fpCache.at = Date.now();
    treeCost.footprints = (treeCost.footprints || 0) + 1;
    treeCost.footprintMs = (treeCost.footprintMs || 0) + (Date.now() - started);
    if (visible() && last && last.sample) { setTimeout(() => computeGroups(last.sample).catch(() => {}), 0); }
  }).catch((err) => {
    fpCache.at = Date.now();
    host.log('footprints failed', { error: String(err.message || err).slice(0, 200) });
  }).finally(() => { fpCache.busy = false; });
}

/** Booted simulators with the process that holds each, asked of simctl at most every 30 seconds. */
async function simulatorList(list) {
  if (process.platform !== 'darwin' || !list.some((p) => /(^|\/)launchd_sim$/.test(p.comm))) { return []; }
  if (Date.now() - simCache.at > 30000) {
    const [booted, roots] = await Promise.all([simulators.booted(), procs.simulatorRoots(list)]);
    simCache.list = roots.map((r) => ({ ...r, name: (booted.find((b) => b.udid.toUpperCase() === r.udid) || {}).name || t('rsSimulator') }));
    simCache.at = Date.now();
  }
  return simCache.list;
}

/** The container engine's part: its VM on the Mac, and its containers per project. */
async function dockerPart(list) {
  const service = host.docker();
  const engine = service && service.engine;
  if (!engine || engine.state !== 'running') { return null; }
  const running = service.containers().filter((c) => c.state === 'running');
  // Containers' memory comes from the Docker service's stats, asked for while this view is in sight.
  host.wantStats('resources', visible() ? running.map((c) => c.id) : []);
  if (Date.now() - vmCache.at > 60000 || vmCache.engine !== engine.id) {
    vmCache.limit = await vm.vmLimit(engine, { searchPath: host.searchPath }).catch(() => 0);
    vmCache.at = Date.now();
    vmCache.engine = engine.id;
  }
  const byProject = new Map();
  for (const c of running) {
    const st = service.statsOf(c.id);
    const name = c.project || t('rsOtherContainers');
    const x = byProject.get(name) || { name, mem: 0, cpu: 0, count: 0 };
    x.count += 1;
    if (st) { x.mem += st.mem || 0; x.cpu += st.cpu || 0; }
    byProject.set(name, x);
  }
  const inVm = vm.inVm(engine);
  return { name: engine.product || engine.name, kind: engine.kind, vmPids: inVm ? vm.vmProcesses(engine.kind, list).map((p) => p.pid) : [], limit: vmCache.limit, inVm, projects: [...byProject.values()], running: running.length };
}

function resourcesState() {
  const s = last && last.sample;
  if (!s) { return { loading: true }; }
  const r = last.groups;
  const spark = (id) => (history.get(id) || []).map((p) => p.v);
  return {
    sample: s,
    groups: r ? r.groups.map((g) => ({ ...g, spark: spark(g.id), children: (g.children || []).map(({ pids, ...c }) => ({ ...c, pid: pids && pids.length === 1 ? pids[0] : null })) })) : [],
    rest: r ? r.rest : 0,
    restSpark: spark('rest'),
    docker: last.docker ? { name: last.docker.name, limit: last.docker.limit, inVm: last.docker.inVm } : null,
    // Chats whose agents sleep, with the memory their agents held when they went to sleep.
    sleeping: host.sessions().filter((a) => a.sleeping).map((a) => ({ name: a.name, color: a.color, freed: a.freed || 0 })),
    platform: process.platform,
    footprint: !!last.footprint,
  };
}

/** R2's first actions: end one process of an agent's tree, shut down a simulator; both ask first. */
async function onPanel(m) {
  if (m.type === 'endProcess') {
    const pid = Number(m.pid);
    const g = last && last.groups && last.groups.groups.find((x) => x.id === m.group);
    const child = g && (g.children || []).find((c) => c.pids && c.pids.includes(pid));
    if (!g || !child || g.kind !== 'agent') { return; }
    const yes = await vscode.window.showWarningMessage(t('rsEndAsk', child.name, pid, g.name), { modal: true, detail: t('rsEndDetail') }, t('rsEndDo'));
    if (yes !== t('rsEndDo')) { return; }
    try { process.kill(pid, 'SIGTERM'); host.log('process ended', { pid, name: child.name, chat: g.name }); } catch (err) { vscode.window.showWarningMessage(String(err.message)); }
    setTimeout(() => last && last.sample && computeGroups(last.sample), 800);
  } else if (m.type === 'shutdownSim') {
    const g = last && last.groups && last.groups.groups.find((x) => x.id === m.group && x.kind === 'simulator');
    if (!g || !g.id.startsWith('sim:')) { return; }
    const yes = await vscode.window.showWarningMessage(t('rsSimAsk', g.name), { modal: true }, t('rsSimDo'));
    if (yes !== t('rsSimDo')) { return; }
    execFile('xcrun', ['simctl', 'shutdown', g.id.slice(4)], { timeout: 30000 }, (err) => { if (err) { vscode.window.showWarningMessage(String(err.message).split('\n')[0]); } });
    simCache.at = 0;
  } else if (m.type === 'openDocker') {
    vscode.commands.executeCommand('faustian.docker');
  } else if (m.type === 'openTab') {
    panel.openTab(t('rsTabTitle'));
  }
}

/**
 * Pano's memory card: bytes used by the agents, Docker and the simulators (from the last grouping),
 * the rest of what is used, and the total. Null until the first sample.
 */
function breakdown() {
  const s = last && last.sample;
  if (!s) { return null; }
  const groups = last.groups ? last.groups.groups : [];
  const used = Number(s.used) || 0;
  // A group's size is what it holds resident (Docker's: its VM's); together they never pass what is used.
  let left = used;
  const of = (kind) => { const v = Math.min(left, groups.filter((g) => g.kind === kind).reduce((sum, g) => sum + (Number(g.mem) || 0), 0)); left -= v; return v; };
  const agents = of('agent');
  const docker = of('docker');
  const simulators = of('simulator');
  return { agents, docker, simulators, other: Math.max(0, used - agents - docker - simulators), used, total: Number(s.total) || 0 };
}

module.exports = { activate, breakdown };
