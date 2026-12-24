// Ayarlar, the page under the top bar's sliders (docs/plans/redesign/17-ayarlar.html): Faustian's
// real settings on one page. Only the settings listed here can be changed from the page, and only
// to the values listed; the rest of the drawing that has no setting behind it is left out.
const os = require('os');
const vscode = require('vscode');
const c = require('./common');
const { keyText } = require('./command');
const types = require('./notifytypes');
const { appVersion } = require('../../appversion');
const update = require('../../updateprogress');

/** The MCP client grants (remote/agents.js GRANTS) as the page names them. */
const GRANT_NAMES = { read: 'okur', message: 'mesaj atar', autoChats: 'otomatik sohbet', start: 'ajan başlatır', permissions: 'izin verir', jobs: 'işleri görür', jobsAdmin: 'iş yazar' };

/**
 * The settings the page may change: section.key → the values it may take, with their labels.
 * `hours` sets both access lengths (phones and computers) together.
 */
const CONTROLS = {
  zoom: { key: 'window.zoomLevel', kind: 'seg', options: [[-1, 'Küçük'], [0, 'Orta'], [1, 'Büyük']] },
  names: { key: 'faustian.agentNames', kind: 'select', options: [['auto', 'Dile göre'], ['turkish', 'Karadenizli tipler'], ['english', 'Lucky Jack, Grumpy Fred…'], ['german', 'Almanca'], ['spanish', 'İspanyolca'], ['italian', 'İtalyanca'], ['french', 'Fransızca'], ['japanese', 'Japonca'], ['mythology', 'Mitoloji'], ['custom', 'Kendi listen']] },
  preview: { key: 'faustian.autoPreview', kind: 'seg', options: [['off', 'Hiç'], ['media', 'Resim ve Markdown'], ['all', 'Her dosya']] },
  reach: { key: 'faustian.mcp.agents', kind: 'toggle' },
  mayStart: { key: 'faustian.mcp.agentsMayStart', kind: 'toggle' },
  flatChats: { key: 'faustian.chats.flatList', kind: 'toggle' },
  updates: { key: 'faustian.checkForUpdates', kind: 'toggle' },
  quiet: { key: 'faustian.jobs.quietHours', kind: 'seg', options: [['', 'Kapalı'], ['22:00-07:00', '22:00–07:00'], ['23:00-08:00', '23:00–08:00']] },
  jobsAwake: { key: 'faustian.jobs.keepAwake', kind: 'toggle' },
  remoteAwake: { key: 'faustian.remote.keepAwake', kind: 'toggle' },
  hours: { key: ['faustian.remote.expiryHours', 'faustian.machines.expiryHours'], kind: 'seg', options: [[1, '1 saat'], [12, '12 saat'], [24, '1 gün'], [168, '7 gün'], [0, 'Süresiz']] },
  whenExpired: { key: 'faustian.remote.whenExpired', kind: 'seg', options: [['pairing', 'Yalnız yeni cihaz kabulü kapanır'], ['all', 'Eşli cihazlar da kopar']] },
  channel: { key: 'faustian.updateChannel', kind: 'seg', options: [['stable', 'Kararlı'], ['beta', 'Beta']] },
  keepDays: { key: 'faustian.jobs.keepTranscriptsDays', kind: 'seg', options: [[30, '30 gün sonra'], [90, '90 gün sonra'], [365, '1 yıl sonra']] },
  machineReach: { key: 'faustian.machines.agentReach', kind: 'seg', options: [['ask', 'Sor'], ['linked', 'Bağlı olanlar'], ['none', 'Hiç']] },
  tailnet: { key: 'faustian.machines.privateNetworks', kind: 'toggle' },
  // This window itself: off goes back to the classic Faustian window (the window opens again).
  shell: { key: 'faustian.shell.enabled', kind: 'toggle' },
  // Voice mode, trial (voice/index.js): macOS only for now, so the toggle is not drawn elsewhere.
  ...(process.platform === 'darwin' ? { voice: { key: 'faustian.voice.enabled', kind: 'toggle' } } : {}),
};
const THEMES = { dark: 'Faustian Dark', light: 'Default Light Modern' };

/**
 * The shell's shortcuts as the drawing lists them, with the command behind each; one with no
 * command yet is listed as not there ("henüz yok"), never with a key it does not have.
 */
const SHORTCUTS = [
  ['Komut ve arama', 'faustian.shell.commandBar'],
  ['Yeni ajan', 'faustian.newChat'],
  ['Sohbetlerde ara', 'faustian.searchChats'],
  ['Alanlar arası geç (Pano, Ajanlar, Projeler, İşler, Kod)', null],
  ['Bekleyen izni ver', null],
  ['Seçili ajanı durdur', null],
  ['Bildirimleri aç', null],
  ['Her yerden Faustian’ı aç', null],
];

/** The keys package.json binds, by command (this platform's). */
function boundKeys(extensionPath) {
  try {
    const pkg = JSON.parse(require('fs').readFileSync(require('path').join(extensionPath, 'package.json'), 'utf8'));
    return new Map((pkg.contributes.keybindings || []).map((k) => [k.command, process.platform === 'darwin' ? k.mac || k.key : k.key]));
  } catch { return new Map(); }
}

const get = (key) => { const at = key.lastIndexOf('.'); return vscode.workspace.getConfiguration(key.slice(0, at)).get(key.slice(at + 1)); };
const set = (key, value) => { const at = key.lastIndexOf('.'); return vscode.workspace.getConfiguration(key.slice(0, at)).update(key.slice(at + 1), value, vscode.ConfigurationTarget.Global); };

/** A control's current value, for the page. */
function current(name) {
  const ctl = CONTROLS[name];
  const key = Array.isArray(ctl.key) ? ctl.key[0] : ctl.key;
  const v = get(key);
  if (ctl.kind === 'toggle') { return !!v; }
  if (name === 'zoom') { const z = Number(v) || 0; return z < 0 ? -1 : z > 0 ? 1 : 0; }
  // No channel chosen: the one this build came from (a version with a "-beta" part is Beta).
  if (name === 'channel' && v !== 'stable' && v !== 'beta') { return /-/.test(appVersion()) ? 'beta' : 'stable'; }
  return v == null ? '' : v;
}

/** True when `value` is one the control offers. */
function allowed(name, value) {
  if (typeof name !== 'string' || !Object.prototype.hasOwnProperty.call(CONTROLS, name)) { return false; }
  const ctl = CONTROLS[name];
  if (ctl.kind === 'toggle') { return typeof value === 'boolean'; }
  return ctl.options.some(([v]) => v === value);
}

/**
 * The update being put in place (updateprogress.js), for the Güncelleme card: its line, how much is
 * done, and whether it can still be stopped. null when none runs or ended a while ago.
 */
function updateRow(st = update.get()) {
  const recent = st.phase === 'failed' || st.phase === 'cancelled' ? Date.now() - st.at < 10 * 60000 : update.active(st);
  if (!recent) { return null; }
  return {
    phase: st.phase, title: c.str(update.title(st, 'tr'), 80), detail: c.str(update.detail(st, 'tr'), 200), percent: update.percent(st),
    stoppable: st.phase === 'downloading' || st.phase === 'retrying', again: st.phase === 'failed' || st.phase === 'cancelled',
  };
}

function register(shell, deps) {
  const context = deps.context;
  let clients = null;
  let clientsAt = 0;
  const readClients = () => {
    if (!deps.mcpClientsList || Date.now() - clientsAt < 10000) { return; }
    clientsAt = Date.now();
    Promise.resolve(deps.mcpClientsList()).then((r) => { clients = r && r.ok && Array.isArray(r.data) ? r.data : []; shell.refresh(); }, () => { clients = []; });
  };
  let commands = null;
  /** The answer of the last "Şimdi bak", shown under the version: { at, text, busy }. */
  let checked = null;

  function data() {
    readClients();
    const lang = require('../../i18n').language() === 'tr' ? 'tr' : (vscode.env && vscode.env.language) || 'en';
    const theme = get('window.autoDetectColorScheme') ? 'system' : /light/i.test(String(get('workbench.colorTheme') || '')) ? 'light' : 'dark';
    if (!commands) { commands = boundKeys(context ? context.extensionPath || (context.extensionUri && context.extensionUri.fsPath) : ''); }
    const keys = SHORTCUTS.map(([title, id]) => ({ title, key: id && commands.get(id) ? keyText(commands.get(id)) : '' }));
    const store = context && context.globalState;
    const table = types.read(store);
    return {
      controls: Object.fromEntries(Object.entries(CONTROLS).map(([name, ctl]) => [name, { kind: ctl.kind, value: current(name), options: ctl.options ? ctl.options.map(([value, label]) => ({ value, label })) : null }])),
      language: lang.startsWith('tr') ? 'Türkçe' : lang.startsWith('en') ? 'English' : lang,
      theme,
      keys, keyCount: commands.size,
      // Faustian's own version (product.json), not the extension's.
      version: c.str(appVersion(), 30),
      notify: types.EVENTS.map(([kind, label]) => ({ kind, label, ...table[kind] })),
      clients: clients === null ? null : clients.slice(0, 12).map((x) => ({ id: c.str(x.id, 80), name: c.str(x.name, 60), online: !!x.online, lastSeen: c.num(x.lastSeen), grants: Object.keys(GRANT_NAMES).map((g) => ({ g, name: GRANT_NAMES[g], on: !!(x.grants && x.grants[g]) })) })),
      here: c.str(os.hostname().replace(/\.local$/, ''), 40),
      checked: checked && { at: checked.at, text: c.str(checked.text, 200), busy: !!checked.busy },
      update: updateRow(),
    };
  }

  async function onMessage(m) {
    if (!m || typeof m !== 'object') { return; }
    if (m.op === 'set' && typeof m.name === 'string' && allowed(m.name, m.value)) {
      const ctl = CONTROLS[m.name];
      for (const key of [].concat(ctl.key)) { await set(key, m.value); }
      deps.log('shell settings set', { setting: m.name });
      // The classic window comes back with the window opened again: the chats open in Ajanlar
      // come back as tabs (restoreOpenChats), the side bars as they were.
      if (m.name === 'shell' && m.value === false) { await vscode.commands.executeCommand('workbench.action.reloadWindow'); return; }
      shell.refresh();
      return;
    }
    if (m.op === 'run' && m.what === 'checkUpdates') {
      // The answer is shown here, under the version; only a newer release is also said in the bell.
      checked = { at: Date.now(), text: 'Bakılıyor…', busy: true };
      shell.refresh();
      let r = null;
      try { r = await vscode.commands.executeCommand('faustian.checkForUpdates', { quiet: true }); } catch (err) { r = { text: `Güncelleme denetlenemedi: ${String(err && err.message || err)}` }; }
      checked = { at: Date.now(), text: (r && r.text) || 'Güncelleme denetlenemedi.' };
      shell.refresh();
      return;
    }
    if (m.op === 'run' && m.what === 'cancelUpdate') { update.cancel(); return; }
    // Stopped or failed: "Kur ve yeniden başlat" again, which goes on from where the download stopped.
    if (m.op === 'run' && m.what === 'installUpdate') { await vscode.commands.executeCommand('faustian.showUpdate'); return; }
    if (m.op === 'notify' && typeof m.kind === 'string' && typeof m.way === 'string' && typeof m.on === 'boolean') {
      if (types.set(context && context.globalState, m.kind, m.way, m.on)) { shell.refresh(); }
      return;
    }
    if (m.op === 'theme' && ['dark', 'light', 'system'].includes(m.theme)) {
      if (m.theme === 'system') { await set('workbench.preferredDarkColorTheme', THEMES.dark); await set('workbench.preferredLightColorTheme', THEMES.light); await set('window.autoDetectColorScheme', true); }
      else { await set('window.autoDetectColorScheme', false); await set('workbench.colorTheme', THEMES[m.theme]); }
      shell.refresh();
      return;
    }
    if (m.op === 'grant' && typeof m.client === 'string' && Object.prototype.hasOwnProperty.call(GRANT_NAMES, m.grant) && clients) {
      const client = clients.find((x) => x.id === m.client);
      if (!client || !deps.mcpClientsUpdate) { return; }
      const grants = { ...client.grants, [m.grant]: !(client.grants && client.grants[m.grant]) };
      const r = await deps.mcpClientsUpdate(client.id, grants);
      if (r && r.ok) { client.grants = (r.data && r.data.grants) || grants; } else { vscode.window.showErrorMessage((r && r.error) || 'MCP istemcisi değişmedi'); }
      shell.refresh();
      return;
    }
    const RUN = {
      language: ['workbench.action.configureLocale'],
      keys: ['workbench.action.openGlobalKeybindings', 'faustian'],
      connectClient: ['faustian.mcp.connectClient'],
      manageClients: ['faustian.mcp.clients'],
      allSettings: ['workbench.action.openSettings', '@ext:faustian.faustian'],
    };
    if (m.op === 'run' && Object.prototype.hasOwnProperty.call(RUN, m.what)) { const [cmd, ...args] = RUN[m.what]; await vscode.commands.executeCommand(cmd, ...args); return; }
    if (m.op === 'panel' && ['accounts', 'computers', 'pair'].includes(m.panel)) { shell.openLayer(m.panel); }
  }

  shell.registerPanel('settings', {
    opened() { clientsAt = 0; },
    // Opened at a section (the bell's "Bildirim ayarları →"): the page scrolls there.
    data: (arg) => ({ ...data(), at: ['notify', 'privacy', 'update', 'keys'].includes(arg) ? arg : null }),
    onMessage: (m) => { onMessage(m).catch((err) => deps.log('shell settings failed', { error: String(err && err.message || err) })); },
  });
}

module.exports = { register, CONTROLS, allowed, GRANT_NAMES, SHORTCUTS, updateRow };
