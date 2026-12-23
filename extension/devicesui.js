// The window's part of devices and runs: the commands (Devices, Run…, Stop Run, Reload App, Edit Run
// Configurations, Device Tools, Record Device Screen, Show Device In Preview), the Run button in the
// status bar, the device menu of the preview, and the confirmations. Everything is done by the
// hub's device service (devices/service.js); this file only asks and shows.
const fs = require('fs');
const path = require('path');
const vscode = require('vscode');
const hub = require('./remote/client');
const projects = require('./devices/projects');
const ios = require('./devices/ios');
const shims = require('./devices/shims');

let host = null;
let item = null;
let pickItem = null;
const runs = new Map();
const appearance = new Map(); // device -> the mode set last, so the menu entry toggles
let configCache = { folder: '', at: 0, list: [] };

const t = (...a) => host.t(...a);
const GB = (bytes) => (bytes / 1024 ** 3).toFixed(1);

/**
 * @param {vscode.ExtensionContext} context
 * @param {{t: Function, log: Function, frontFolder: () => string, preview: () => object, showDevice: (device: object) => void}} h
 */
function init(context, h) {
  host = h;
  item = vscode.window.createStatusBarItem(vscode.StatusBarAlignment.Left, 50);
  item.command = 'faustian.runDefault';
  pickItem = vscode.window.createStatusBarItem(vscode.StatusBarAlignment.Left, 49);
  pickItem.command = 'faustian.run';
  pickItem.text = '$(chevron-down)';
  pickItem.tooltip = t('runPickTip');
  const timer = setInterval(updateItem, 1500);
  const cmd = (name, fn) => vscode.commands.registerCommand(name, (...a) => fn(...a).catch((err) => showError(err)));
  context.subscriptions.push(item, pickItem, { dispose: () => clearInterval(timer) },
    cmd('faustian.run', () => runPick()),
    cmd('faustian.runDefault', () => runDefault()),
    cmd('faustian.stopRun', () => stopRun()),
    cmd('faustian.reloadApp', () => reloadApp()),
    cmd('faustian.devices', () => devicesMenu()),
    cmd('faustian.editRunConfigs', () => editConfigs()),
    cmd('faustian.deviceTools', () => deviceTools()),
    cmd('faustian.recordDevice', () => recordPick()),
    vscode.workspace.onDidChangeConfiguration((e) => { if (e.affectsConfiguration('faustian.devices')) { sendConfig(); applyShims(context); } }),
  );
  applyShims(context);
  hub.devEvents.on('connected', () => {
    sendConfig();
    hub.devCall('runs.list', {}, { timeout: 10000 }).then((data) => { for (const r of data.runs || []) { runs.set(r.id, r); } updateItem(); }).catch(() => {});
  });
  hub.devEvents.on('devEvent', onEvent);
  if (hub.devConnected()) { sendConfig(); }
  const preview = host.preview();
  if (preview) { preview.deviceAction = (device, action, run, m) => deviceAction(device, action, run, m).catch((err) => showError(err)); }
  updateItem();
}

function sendConfig() {
  const cfg = vscode.workspace.getConfiguration('faustian.devices');
  hub.devSend({ t: 'devConfig', config: { idleMinutes: cfg.get('idleMinutes', 20), memoryBudgetGB: cfg.get('memoryBudgetGB', 0), maxBooted: cfg.get('maxBooted', 3), keepOnExit: cfg.get('keepOnExit', false), fps: cfg.get('fps', 15), androidSdk: cfg.get('androidSdk', ''), inPreview: cfg.get('inPreview', true) } });
}

/**
 * faustian.devices.inPreview: the device shims (devices/shims.js) are written, and put first on
 * the PATH of Faustian's terminals (FAUSTIAN_TERMINAL tells the hub's window watch that an emulator
 * was started from one). The agents' sessions get them from core/agents.js, runs from the hub.
 * Turned off, the shims stay (sessions running keep them on their PATH) but pass everything on.
 */
function applyShims(context) {
  const cfg = vscode.workspace.getConfiguration('faustian.devices');
  let dir = '';
  try {
    dir = shims.install({ on: cfg.get('inPreview', true), node: process.execPath, surface: path.join(__dirname, 'devices', 'surface.js'), emulator: shims.findEmulator(cfg.get('androidSdk', '')) });
  } catch (err) { host.log('device shims not written', { error: String(err && err.message || err).slice(0, 200) }); }
  const vars = context.environmentVariableCollection;
  vars.delete('PATH');
  vars.delete('FAUSTIAN_TERMINAL');
  if (dir) {
    vars.prepend('PATH', dir + path.delimiter);
    vars.replace('FAUSTIAN_TERMINAL', '1');
  }
}

/** "Bring Simulator To Front": through the hub, so its window watch leaves that Simulator.app alone. */
function front(device) {
  if (hub.devConnected()) { hub.devSend({ t: 'devFront', device: device || '' }); } else { ios.front(device); }
}

function showError(err) {
  const msg = String((err && err.message) || err);
  host.log('device action failed', { error: msg.slice(0, 300) });
  vscode.window.showErrorMessage(t('devFailed', msg.split('\n')[0].slice(0, 300)));
}

function onEvent(m) {
  if (m.kind === 'run' && m.run) {
    const before = runs.get(m.run.id);
    runs.set(m.run.id, m.run);
    updateItem();
    if (before && before.state !== m.run.state && m.run.state === 'failed' && !m.run.cancelled) {
      vscode.window.showErrorMessage(t('runFailed', m.run.name, (m.run.errors[0] && m.run.errors[0].message) || m.run.error || ''), t('runLog')).then((pick) => { if (pick) { openLog(m.run); } });
    }
  } else if (m.kind === 'notice') {
    vscode.window.showInformationMessage(t(m.key, ...(m.args || [])));
  } else if (m.kind === 'recorded' && m.file) {
    vscode.window.showInformationMessage(t('devRecorded', path.basename(m.file)), t('devReveal')).then((pick) => { if (pick) { vscode.commands.executeCommand('revealFileInOS', vscode.Uri.file(m.file)); } });
  }
}

// ---------------------------------------------------------------- the Run button

/** The configurations of a folder, read again at most every 20 seconds. */
function configsOf(folder) {
  if (!folder) { return []; }
  if (configCache.folder === folder && Date.now() - configCache.at < 20000) { return configCache.list; }
  let list = [];
  try { list = projects.configs(folder); } catch { /* unreadable folder */ }
  configCache = { folder, at: Date.now(), list };
  return list;
}

/** The folder runs are for: the chat in front's, else the first workspace folder. */
function folder() { return host.frontFolder() || (vscode.workspace.workspaceFolders || [])[0]?.uri.fsPath || ''; }

const active = (r) => !['stopped', 'failed'].includes(r.state);
const runsOf = (dir) => [...runs.values()].filter((r) => active(r) && (!dir || require('./platform').isInside(r.folder, dir)));

function elapsed(r) {
  const s = Math.max(0, Math.round((Date.now() - r.startedAt) / 1000));
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, '0')}`;
}

/** `▶ Run on iPhone 17` for the folder in front; while a run works, its step, and a click stops it. */
function updateItem() {
  if (!item) { return; }
  const dir = folder();
  const going = runsOf(dir).sort((a, b) => b.startedAt - a.startedAt)[0];
  if (going) {
    item.text = going.state === 'running' ? `$(debug-stop) ${t('runRunning', going.device.name)}` : `$(loading~spin) ${t(`runState.${going.state}`)} ${elapsed(going)}`;
    item.tooltip = `${going.name} · ${going.device.name}\n${t('runStopTip')}`;
    item.command = 'faustian.stopRun';
    item.show();
    pickItem.show();
    return;
  }
  const list = configsOf(dir);
  if (!list.length) { item.hide(); pickItem.hide(); return; }
  const c = list[0];
  item.text = `$(play) ${c.device ? t('runOn', c.device) : t('runConfig', c.name)}`;
  item.tooltip = `${c.name}\n${t('runTip')}`;
  item.command = 'faustian.runDefault';
  item.show();
  pickItem.show();
}

// ---------------------------------------------------------------- runs

async function startRun(dir, config, device, force) {
  try {
    const run = await hub.devCall('run.start', { folder: dir, config, ...(device ? { device } : {}), force: !!force });
    runs.set(run.id, run);
    updateItem();
    host.log('run started', { name: run.name, device: run.device.name });
    // The run's card is picked in the preview beside the chat, so its progress and screen show there.
    host.showRun(run);
    return run;
  } catch (err) {
    if (!force && err.data && ['over-budget', 'max-booted'].includes(err.data.reason) && await overBudget(err.data)) { return startRun(dir, config, device, true); }
    throw err;
  }
}

/**
 * A boot would go over the memory budget: the user may shut down the device used least recently,
 * or boot anyway. True when the boot should go ahead.
 */
async function overBudget(data) {
  const lru = (data.running || [])[0];
  const shut = lru ? t('devShutAndBoot', lru.name) : null;
  const anyway = t('devBootAnyway');
  const detail = (data.running || []).map((d) => `${d.name}: ${GB(d.bytes)} GB`).join('\n');
  const pick = await vscode.window.showWarningMessage(t(data.reason === 'max-booted' ? 'devMaxBooted' : 'devOverBudget', GB(data.used), GB(data.budget)), { modal: true, detail }, ...(shut ? [shut] : []), anyway);
  if (pick === shut) { await hub.devCall('device.shutdown', { device: lru.id }); return true; }
  return pick === anyway;
}

async function runDefault() {
  const dir = folder();
  const list = configsOf(dir);
  if (!list.length) { vscode.window.showInformationMessage(t('runNoConfig')); return; }
  await startRun(dir, list[0].name);
}

/** Run…: a configuration, then a device; the choice is saved in the project's runs.json. */
async function runPick() {
  const dir = folder();
  if (!dir) { vscode.window.showInformationMessage(t('runNoConfig')); return; }
  configCache.at = 0;
  const list = await hub.devCall('runs.configs', { folder: dir });
  if (!list.length) { vscode.window.showInformationMessage(t('runNoConfig')); return; }
  const c = await vscode.window.showQuickPick(list.map((x) => ({ label: `$(play) ${x.name}`, description: [x.kind, x.platform, x.build].filter(Boolean).join(' · '), detail: [path.relative(dir, x.folder) || '.', x.lastDevice ? t('runLastDevice', x.lastDevice) : '', x.saved ? t('runSaved') : ''].filter(Boolean).join(' · '), x })), { placeHolder: t('runPickConfig') });
  if (!c) { return; }
  const device = await pickDevice(c.x.platform, t('runPickDevice'));
  if (!device) { return; }
  const config = { ...c.x, device: device.name, runtime: device.runtime };
  delete config.lastDevice;
  // Devices are saved by name: UDIDs differ between computers, names travel with the repository.
  try { hub.devCall('run.save', { folder: dir, config }).then(() => { configCache.at = 0; }).catch(() => {}); } catch { /* not saved: still run */ }
  await startRun(dir, c.x.name, device.id);
}

/** A device of a platform, booted ones first; picking a shut-down one is fine (the run boots it). */
async function pickDevice(platform, placeHolder) {
  const list = (await hub.devCall('devices.list', platform ? { platform } : {})).filter((d) => d.available !== false);
  if (!list.length) { vscode.window.showInformationMessage(t('devNone')); return null; }
  list.sort((a, b) => (b.state === 'booted') - (a.state === 'booted') || a.name.localeCompare(b.name));
  const pick = await vscode.window.showQuickPick(list.map((d) => ({ label: `${d.state === 'booted' ? '$(circle-filled)' : '$(circle-outline)'} ${d.name}`, description: [d.runtime, t(`devState.${d.state}`)].filter(Boolean).join(' · '), d })), { placeHolder });
  return pick ? pick.d : null;
}

async function pickRun(onlyActive = true) {
  const list = [...runs.values()].filter((r) => !onlyActive || active(r)).sort((a, b) => b.startedAt - a.startedAt);
  if (!list.length) { vscode.window.showInformationMessage(t('runNone')); return null; }
  if (list.length === 1) { return list[0]; }
  const pick = await vscode.window.showQuickPick(list.map((r) => ({ label: r.name, description: `${r.device.name} · ${t(`runState.${r.state}`)}`, r })), { placeHolder: t('runPick') });
  return pick ? pick.r : null;
}

async function stopRun(run) {
  const r = run || await pickRun();
  if (r) { runs.set(r.id, await hub.devCall('run.stop', { run: r.id })); updateItem(); }
}

async function reloadApp(run) {
  const r = run || await pickRun();
  if (r) { await hub.devCall('run.reload', { run: r.id }); vscode.window.setStatusBarMessage(t('runReloaded', r.name), 3000); }
}

function openLog(r) {
  if (r && r.logFile && fs.existsSync(r.logFile)) { vscode.window.showTextDocument(vscode.Uri.file(r.logFile), { preview: true, viewColumn: vscode.ViewColumn.Active }); }
}

/** Opens the project's runs.json, written first with the found configurations when there is none. */
async function editConfigs() {
  const dir = folder();
  if (!dir) { vscode.window.showInformationMessage(t('runNoConfig')); return; }
  const file = path.join(dir, projects.RUNS);
  if (!fs.existsSync(file)) {
    const found = projects.detect(dir);
    for (const c of found) { projects.save(dir, c); }
    if (!found.length) { fs.mkdirSync(path.dirname(file), { recursive: true }); fs.writeFileSync(file, JSON.stringify({ v: 1, runs: [] }, null, 2) + '\n'); }
  }
  configCache.at = 0;
  await vscode.window.showTextDocument(vscode.Uri.file(file));
}

// ---------------------------------------------------------------- devices

async function devicesMenu() {
  const list = await hub.devCall('devices.list', { memory: true });
  const items = [
    { label: `$(add) ${t('devNew')}`, run: newDevice },
    { label: `$(tools) ${t('devTools')}`, run: deviceTools },
    { label: '', kind: vscode.QuickPickItemKind.Separator },
    ...list.filter((d) => d.available !== false).sort((a, b) => (b.state === 'booted') - (a.state === 'booted') || a.name.localeCompare(b.name)).map((d) => ({
      label: `${d.state === 'booted' ? '$(circle-filled)' : '$(circle-outline)'} ${d.name}`,
      description: [d.runtime, t(`devState.${d.state}`), d.memory ? `${GB(d.memory)} GB` : ''].filter(Boolean).join(' · '),
      detail: [d.bootedByUs ? t('devBootedByUs') : '', d.madeByUs ? t('devMadeByUs') : '', d.runs ? t('devRuns', d.runs) : '', d.recording ? t('devRecording') : ''].filter(Boolean).join(' · ') || undefined,
      run: () => deviceActions(d),
    })),
  ];
  const pick = await vscode.window.showQuickPick(items, { placeHolder: t('devPick'), matchOnDescription: true });
  if (pick && pick.run) { await pick.run(); }
}

async function deviceActions(d) {
  const booted = d.state === 'booted';
  const acts = [
    { label: `$(eye) ${t('devShow')}`, run: () => showDevice(d) },
    booted ? { label: `$(debug-stop) ${t('devShutdown')}`, run: () => hub.devCall('device.shutdown', { device: d.id }) } : { label: `$(play) ${t('devBoot')}`, run: () => boot(d) },
    ...(d.platform === 'ios' ? [{ label: `$(window) ${t('devOpenSimulator')}`, run: async () => front(d.id) }] : []),
    ...(d.platform === 'ios' && !booted ? [{ label: `$(copy) ${t('devClone')}`, run: () => cloneDevice(d) }] : []),
    { label: `$(clear-all) ${t('devErase')}`, run: () => eraseOrDelete(d, 'erase') },
    { label: `$(trash) ${t('devDelete')}`, run: () => eraseOrDelete(d, 'delete') },
  ];
  const pick = await vscode.window.showQuickPick(acts, { placeHolder: `${d.name} · ${d.runtime || ''}` });
  if (pick) { await pick.run(); }
}

async function boot(d, force) {
  try {
    await vscode.window.withProgress({ location: vscode.ProgressLocation.Notification, title: t('devBooting', d.name) }, () => hub.devCall('device.boot', { device: d.id, force: !!force }));
  } catch (err) {
    if (!force && err.data && ['over-budget', 'max-booted'].includes(err.data.reason) && await overBudget(err.data)) { return boot(d, true); }
    throw err;
  }
  return null;
}

/** Shows a device beside the chat in front, booting it first when it is shut down. */
async function showDevice(d) {
  if (d.state !== 'booted') { await boot(d); }
  host.showDevice({ ...d, state: 'booted' });
}

/** Erase and delete always ask, naming the device and its apps. */
async function eraseOrDelete(d, what) {
  let apps = [];
  if (d.platform === 'ios') { apps = await hub.devCall('device.apps', { device: d.id }).catch(() => []); }
  const yes = t(what === 'erase' ? 'devEraseYes' : 'devDeleteYes');
  const detail = [d.runtime, apps.length ? t('devApps', apps.map((a) => a.name).join(', ')) : t('devNoApps')].filter(Boolean).join('\n');
  const pick = await vscode.window.showWarningMessage(t(what === 'erase' ? 'devEraseAsk' : 'devDeleteAsk', d.name), { modal: true, detail }, yes);
  if (pick !== yes) { return; }
  await vscode.window.withProgress({ location: vscode.ProgressLocation.Notification, title: t(what === 'erase' ? 'devErasing' : 'devDeleting', d.name) }, () => hub.devCall(`device.${what}`, { device: d.id }, { confirmed: true }));
}

async function cloneDevice(d) {
  const name = await vscode.window.showInputBox({ title: t('devClone'), value: `${d.name} (Faustian)`, prompt: t('devClonePrompt') });
  if (!name) { return; }
  await vscode.window.withProgress({ location: vscode.ProgressLocation.Notification, title: t('devCloning', d.name) }, () => hub.devCall('device.create', { name, from: d.id }));
}

async function newDevice() {
  const { runtimes } = await hub.devCall('runtimes.list');
  const usable = runtimes.filter((r) => r.available && r.deviceTypes.length);
  if (!usable.length) { vscode.window.showInformationMessage(t('devNoRuntime')); return; }
  const rt = usable.length === 1 ? usable[0] : (await vscode.window.showQuickPick(usable.map((r) => ({ label: r.name, r })), { placeHolder: t('devPickRuntime') }) || {}).r;
  if (!rt) { return; }
  const type = await vscode.window.showQuickPick(rt.deviceTypes.map((x) => ({ label: x.name, description: x.family, x })), { placeHolder: t('devPickType') });
  if (!type) { return; }
  const name = await vscode.window.showInputBox({ title: t('devNew'), value: `${type.x.name} (Faustian)` });
  if (!name) { return; }
  await hub.devCall('device.create', { name, deviceType: type.x.id, runtime: rt.id });
  vscode.window.showInformationMessage(t('devCreated', name));
}

async function deviceTools() {
  const rows = await hub.devCall('device.tools');
  const lines = [`# ${t('devTools')}`, '', ...rows.map((r) => `- **${r.name}**: ${r.found ? `\`${r.found}\`` : `${t('devMissing')}. ${r.note}`}`), ''];
  const doc = await vscode.workspace.openTextDocument({ language: 'markdown', content: lines.join('\n') });
  await vscode.window.showTextDocument(doc, { preview: true });
}

async function recordPick() {
  const preview = host.preview();
  const shown = preview && preview.shownDevice && preview.shownDevice();
  const d = shown ? { id: shown } : await pickDevice('', t('devPick'));
  if (d) { await toggleRecord(d.id); }
}

async function toggleRecord(device) {
  const list = await hub.devCall('devices.list');
  const d = list.find((x) => x.id === device);
  if (d && d.recording) { await hub.devCall('device.record', { device, action: 'stop' }); return; }
  await hub.devCall('device.record', { device, action: 'start' });
  vscode.window.setStatusBarMessage(t('devRecordingStarted'), 4000);
}

// ---------------------------------------------------------------- the preview's device menu

/** An action from the preview: its device menu, or a run card's buttons. */
async function deviceAction(device, action, run, m) {
  switch (action) {
    case 'appearance': {
      const next = appearance.get(device) === 'dark' ? 'light' : 'dark';
      await hub.devCall('device.appearance', { device, mode: next });
      appearance.set(device, next);
      return;
    }
    case 'link': {
      const url = await vscode.window.showInputBox({ title: t('devOpenLink'), prompt: t('devOpenLinkPrompt'), placeHolder: 'myapp://orders/12' });
      if (url) { await hub.devCall('device.openUrl', { device, url: url.trim() }); }
      return;
    }
    case 'location': {
      const text = await vscode.window.showInputBox({ title: t('devLocation'), prompt: t('devLocationPrompt'), placeHolder: '41.0082, 28.9784' });
      if (text === undefined) { return; }
      const m2 = /(-?\d+(?:\.\d+)?)\s*[, ]\s*(-?\d+(?:\.\d+)?)/.exec(text);
      await hub.devCall('device.location', m2 ? { device, lat: Number(m2[1]), lon: Number(m2[2]) } : { device, clear: true });
      return;
    }
    case 'statusbar': {
      const clean = t('devStatusClean');
      const pick = await vscode.window.showQuickPick([clean, t('devStatusReal')], { placeHolder: t('devStatusBar') });
      if (pick) { await hub.devCall('device.statusBar', { device, clear: pick !== clean }); }
      return;
    }
    case 'push': {
      let bundle = run && run.bundle;
      if (!bundle) {
        const apps = await hub.devCall('device.apps', { device });
        const pick = await vscode.window.showQuickPick(apps.map((a) => ({ label: a.name, description: a.bundle, a })), { placeHolder: t('devPushApp') });
        if (!pick) { return; }
        bundle = pick.a.bundle;
      }
      const text = await vscode.window.showInputBox({ title: t('devPush'), prompt: t('devPushPrompt'), value: '{"aps":{"alert":{"title":"Faustian","body":"Hello"},"sound":"default"}}' });
      if (text) { await hub.devCall('device.push', { device, bundle, payload: text }); }
      return;
    }
    case 'record': await toggleRecord(device); return;
    case 'run.log': openLog(run); return;
    case 'run.stop': await stopRun(run); return;
    case 'run.reload': await reloadApp(run); return;
    case 'run.again': await startRun(run.folder, run.name, run.device.id); return;
    case 'run.openError': {
      if (m && m.file && fs.existsSync(m.file)) {
        const pos = new vscode.Position(Math.max(0, (m.line || 1) - 1), 0);
        await vscode.window.showTextDocument(vscode.Uri.file(m.file), { selection: new vscode.Range(pos, pos), viewColumn: vscode.ViewColumn.One });
      }
      return;
    }
    default:
  }
}

/** The devices for Show Device In Preview: booted and shut-down ones (picking a shut-down one boots it). */
async function listForShow() { return (await hub.devCall('devices.list')).filter((d) => d.available !== false); }

module.exports = { init, showDevice, listForShow, front };
