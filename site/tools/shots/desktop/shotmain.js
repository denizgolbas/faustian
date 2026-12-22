// The window screens for the website: the real Faustian extension, started with a scratch HOME,
// with demo data put in its own panels. desktop.js copies the extension next to this file and
// makes this its entry point; nothing here ships with the app.
//
// It takes its orders from desktop.js through two files in FAUSTIAN_SHOTS_DIR: next.json holds
// the scene to set up, done.json says it is set up (or why not).
const vscode = require('vscode');
const fs = require('fs');
const path = require('path');

const DIR = process.env.FAUSTIAN_SHOTS_DIR;
const HOME = process.env.HOME;
const SHOP = path.join(HOME, 'Projects', 'shop');
const now = Date.now();
const H = 3600e3;

// Plans and usage on the account cards: made up, never read from a provider.
const usage = require('./usage.js');
const STATUS = {
  'claude-work': { plan: 'Max', windows: [{ name: 'win5h', percent: 34, resetsAt: now + 2.2 * H }, { name: 'winWeek', percent: 41, resetsAt: now + 3.5 * 24 * H }] },
  'claude-personal': { plan: 'Pro', windows: [{ name: 'win5h', percent: 8, resetsAt: now + 4.1 * H }, { name: 'winWeek', percent: 19, resetsAt: now + 5 * 24 * H }] },
  'codex-personal': { plan: 'ChatGPT Plus', windows: [{ name: 'win5h', percent: 22, resetsAt: now + 1.4 * H }, { name: 'winWeek', percent: 12, resetsAt: now + 6 * 24 * H }] },
  'opencode-zen': { plan: null, windows: [] },
};
usage.readStatus = async (account) => {
  const s = STATUS[account.id] || { plan: null, windows: [] };
  return { auth: 'ok', email: account.tool === 'opencode' ? null : `${account.id.split('-')[1]}@example.com`, plan: s.plan, identity: account.id, windows: s.windows, note: null, updatedAt: now - 3 * 60e3 };
};

const demo = require('./shotdemo.js');

// The Docker view shows the demo compose project: the real engine is never asked (desktop.js also
// turns faustian.docker.enabled off, so no Docker service starts at all).
const sidebar = require('./sidebar.js');
const RealPanel = sidebar.SidePanel;
sidebar.SidePanel = class extends RealPanel {
  constructor(root, kind, getState, ...rest) { super(root, kind, kind === 'docker' ? () => demo.docker(SHOP, now) : getState, ...rest); }
};

const faustian = require('./extension.js');
const agentmarks = require('./agentmarks.js');
const i18n = require('./i18n.js');
const { PreviewPanel } = require('./preview.js');
const { SidePanel } = sidebar;

const ACCOUNTS = {
  work: { id: 'claude-work', tool: 'claude', label: 'Work', color: '#d97757' },
  personal: { id: 'codex-personal', tool: 'codex', label: 'Personal', color: '#7ea7ff' },
  zen: { id: 'opencode-zen', tool: 'opencode', label: 'Zen', color: '#4cc38a' },
};
const logo = (tool) => { try { return fs.readFileSync(path.join(__dirname, 'media', 'tools', `${tool}.svg`), 'utf8'); } catch { return null; } };
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

function dot(color) {
  const file = path.join(DIR, `dot-${color.slice(1)}.svg`);
  fs.writeFileSync(file, `<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"><circle cx="8" cy="8" r="4" fill="${color}"/></svg>`);
  return vscode.Uri.file(file);
}

/** A chat tab with the real chat page, showing a demo transcript. */
function chatPanel(context, title, account, items, meta, column = vscode.ViewColumn.One) {
  const root = context.extensionUri;
  const panel = vscode.window.createWebviewPanel('faustianChat', title, { viewColumn: column, preserveFocus: false }, { enableScripts: true, retainContextWhenHidden: true, localResourceRoots: [vscode.Uri.joinPath(root, 'media')] });
  panel.iconPath = dot(account.color);
  const asset = (f) => panel.webview.asWebviewUri(vscode.Uri.joinPath(root, 'media', f));
  const strings = JSON.stringify({ lang: i18n.language(), ...i18n.all() }).replace(/</g, '\\u003c');
  panel.webview.html = `<!DOCTYPE html><html lang="${i18n.language()}"><head><meta charset="utf-8"><link rel="stylesheet" href="${asset('steps.css')}"><link rel="stylesheet" href="${asset('chat.css')}"></head><body><div id="log"></div><div id="dock"><div id="queue"></div><div id="composer"><textarea id="input" rows="1"></textarea><div id="bar"></div></div></div><div id="menu" hidden></div><script>window.STR = ${strings};</script><script src="${asset('md.js')}"></script><script src="${asset('steps.js')}"></script><script src="${asset('chat.js')}"></script></body></html>`;
  const fullMeta = { project: 'shop', cwd: SHOP, options: [], commands: [], queued: [], steerable: [], canSteer: true, peers: [], accounts: [{}], autoApprove: false, ...meta, account: { ...account, logoSvg: logo(account.tool) } };
  // show() puts a transcript on the page; the videos call it again as the demo turn goes on.
  panel.show = (list, more = {}) => panel.webview.postMessage({ type: 'update', full: true, meta: { ...fullMeta, ...more }, order: list.map((i) => i.id), items: list });
  panel.ready = new Promise((resolve) => { panel.webview.onDidReceiveMessage((m) => { if (m.type === 'ready') { panel.show(items); resolve(); } }); });
  return panel;
}

let preview = null;
const panels = {};

const SCENES = {
  async overview(context) {
    await vscode.commands.executeCommand('workbench.action.closeAllEditors');
    await vscode.commands.executeCommand('workbench.action.closeAuxiliaryBar').then(() => {}, () => {});
    await vscode.commands.executeCommand('vscode.setEditorLayout', { orientation: 0, groups: [{ size: 0.62 }, { size: 0.38 }] });
    const c = demo.chats(SHOP, now);
    chatPanel(context, c.temel.title, ACCOUNTS.personal, c.temel.items, c.temel.meta);
    chatPanel(context, c.nazli.title, ACCOUNTS.zen, c.nazli.items, c.nazli.meta);
    chatPanel(context, c.recep.title, ACCOUNTS.work, c.recep.items, c.recep.meta);
    preview = preview || new PreviewPanel(context.extensionUri, () => {}, () => {}, () => {});
    const files = demo.previewFiles.map((f) => path.join(SHOP, f));
    preview.show({ id: 'demo', title: c.recep.title, color: ACCOUNTS.work.color }, files, vscode.ViewColumn.One, files[0]);
    await sleep(800);
    await vscode.commands.executeCommand('workbench.view.extension.faustian');
  },
  async mcp(context) {
    await vscode.commands.executeCommand('workbench.action.closeAllEditors');
    const c = demo.relay(SHOP, now);
    chatPanel(context, c.title, ACCOUNTS.work, c.items, c.meta);
    await vscode.commands.executeCommand('workbench.action.closeSidebar');
  },
  // The same chat for the video: mcpVideo opens it with the request only, mcpPlay lets the turn
  // go on (the question to the other agent, its answer, the fix) at a pace one can follow.
  async mcpVideo(context) {
    await vscode.commands.executeCommand('workbench.action.closeAllEditors');
    await vscode.commands.executeCommand('workbench.action.closeSidebar');
    await vscode.commands.executeCommand('workbench.action.closeAuxiliaryBar').then(() => {}, () => {});
    const c = demo.relay(SHOP, now);
    panels.relay = { panel: chatPanel(context, c.title, ACCOUNTS.work, c.items.slice(0, 1), c.meta), c };
    await panels.relay.panel.ready;
  },
  async mcpPlay() {
    const { panel, c } = panels.relay;
    const [u1, m1, u2, a1, e1, r1] = c.items;
    const steps = [
      [700, [u1, { ...m1, status: 'in_progress', output: '' }]],
      [2300, [u1, m1]],
      [700, [u1, m1, u2]],
      [1700, [u1, m1, u2, a1]],
      [1500, [u1, m1, u2, a1, e1]],
      [1400, [u1, m1, u2, a1, e1, { ...r1, output: '' }]],
      [1300, [u1, m1, u2, a1, e1, r1]],
      [1200, [u1, m1, u2, a1, e1, { ...r1, status: 'completed', output: `${r1.output}\n\n 23 tests passed` }, { id: 'a2', kind: 'agent', text: 'The checkout tests pass again.' }], { state: 'idle' }],
    ];
    for (const [wait, list, more] of steps) { await sleep(wait); panel.show(list, more); }
  },
  // An empty window, before a scene that opens its own chat.
  async tidy() {
    await vscode.commands.executeCommand('workbench.action.closeSidebar');
    await vscode.commands.executeCommand('workbench.action.closeAuxiliaryBar').then(() => {}, () => {});
    await vscode.commands.executeCommand('workbench.action.closePanel').then(() => {}, () => {});
  },
  // The phone, for the video: turned on as the user would from the status bar's menu.
  async phoneOn() {
    await vscode.commands.executeCommand('workbench.action.closeAllEditors');
    await vscode.commands.executeCommand('workbench.action.closeSidebar');
    if (!(await require('./remote/client.js').turnOn())) { throw new Error('the phone connection did not turn on'); }
  },
  async editor() {
    await vscode.commands.executeCommand('workbench.action.closeAllEditors');
    const file = path.join(SHOP, 'src', 'pricing', 'lineTotal.js');
    agentmarks.noteEdit(file, [{ path: file, oldText: '  return Math.round(net * (1 + vat / 100) * 100) / 100;', newText: '  const gross = net * (1 + vat / 100);\n  return roundMoney(gross);' }], { name: 'Deli Recep', color: ACCOUNTS.work.color });
    agentmarks.noteEdit(path.join(SHOP, 'CHANGES.md'), [], { name: 'Hayalci Nazlı', color: ACCOUNTS.zen.color });
    await vscode.window.showTextDocument(vscode.Uri.file(file), { viewColumn: vscode.ViewColumn.One });
    await vscode.commands.executeCommand('workbench.view.explorer');
  },
  async stats() {
    await vscode.commands.executeCommand('workbench.action.closeAllEditors');
    await vscode.commands.executeCommand('faustian.tokenUsage');
    await vscode.commands.executeCommand('workbench.action.closeSidebar');
  },
  async projects() {
    await vscode.commands.executeCommand('workbench.action.closeAllEditors');
    await vscode.commands.executeCommand('faustian.projects.refresh').then(() => {}, () => {});
    await vscode.commands.executeCommand('workbench.action.closeAuxiliaryBar').then(() => {}, () => {});
    await vscode.commands.executeCommand('workbench.view.extension.faustian-projects');
    await sleep(800);
    await vscode.commands.executeCommand('list.expandAll').then(() => {}, () => {});
  },
  // The Jobs panel, with the jobs desktop.js made through the window's hub and their last runs.
  async jobs() {
    await vscode.commands.executeCommand('workbench.action.closeAllEditors');
    await vscode.commands.executeCommand('workbench.view.extension.faustian');
    await vscode.commands.executeCommand('faustian.jobs.refresh').then(() => {}, () => {});
    await sleep(800);
    await vscode.commands.executeCommand('faustian.jobs.focus').then(() => {}, () => {});
  },
  // The Computers sidebar, with the paired "Studio" and its chat.
  async computers() {
    await vscode.commands.executeCommand('workbench.action.closeAllEditors');
    await vscode.commands.executeCommand('workbench.view.extension.faustian-computers');
    await vscode.commands.executeCommand('faustian.machines.refresh').then(() => {}, () => {});
    await sleep(1500);
    await vscode.commands.executeCommand('faustian.computers.focus').then(() => {}, () => {});
    await vscode.commands.executeCommand('list.expandAll').then(() => {}, () => {});
  },
  async docker(context) {
    await vscode.commands.executeCommand('workbench.action.closeAllEditors');
    if (!panels.docker) {
      panels.docker = new SidePanel(context.extensionUri, 'docker', () => demo.docker(SHOP, now), () => {});
      panels.docker.script = 'docker.js';
    }
    panels.docker.openTab('Docker');
    await vscode.commands.executeCommand('workbench.action.closeSidebar');
  },
};

exports.activate = (context) => {
  const result = faustian.activate(context);
  let busy = false;
  const timer = setInterval(async () => {
    const next = path.join(DIR, 'next.json');
    if (busy || !fs.existsSync(next)) { return; }
    busy = true;
    const { scene, id } = JSON.parse(fs.readFileSync(next, 'utf8'));
    fs.rmSync(next, { force: true });
    try {
      await SCENES[scene](context);
      await vscode.commands.executeCommand('notifications.clearAll').then(() => {}, () => {});
      fs.writeFileSync(path.join(DIR, 'done.json'), JSON.stringify({ id, ok: true }));
    } catch (err) {
      fs.writeFileSync(path.join(DIR, 'done.json'), JSON.stringify({ id, ok: false, error: String(err && err.stack || err) }));
    }
    busy = false;
  }, 250);
  context.subscriptions.push({ dispose: () => clearInterval(timer) });
  fs.writeFileSync(path.join(DIR, 'ready.json'), '{}');
  return result;
};
exports.deactivate = () => faustian.deactivate();
