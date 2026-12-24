// Outside MCP clients (Claude Desktop, Claude Code in a terminal, Codex, Cursor): the stable command
// they run (~/.faustian/bin/faustian-mcp), "Faustian: Connect An MCP Client", which makes a client
// token and shows the settings to paste once, and "Faustian: MCP Clients", which changes what a
// client may do or removes it. The hub keeps the clients, with only a hash of each token.
const fs = require('fs');
const os = require('os');
const path = require('path');
const vscode = require('vscode');
const { DEFAULT_GRANTS, GRANTS } = require('../remote/agents');
const snap = require('../snap');
const msstore = require('../msstore');

// On Windows the command is a batch file, which clients start through `cmd /c` (see run()).
const WIN = process.platform === 'win32';
const BIN = path.join(os.homedir(), '.faustian', 'bin', WIN ? 'faustian-mcp.cmd' : 'faustian-mcp');
const SERVER = path.join(__dirname, 'server.js');

/** What extension.js gives: t, log and the remote client (for the hub). */
let host = null;
const t = (...a) => host.t(...a);

function activate(context, h) {
  host = h;
  writeCommand();
  context.subscriptions.push(
    vscode.commands.registerCommand('faustian.mcp.connectClient', connect),
    vscode.commands.registerCommand('faustian.mcp.clients', manage),
    // The hub applies the reach rules across windows: it gets the settings when they change.
    vscode.workspace.onDidChangeConfiguration((e) => { if (e.affectsConfiguration('faustian.mcp')) { host.remote.chatsChanged(); } }),
  );
}

const quote = (s) => `'${String(s).replace(/'/g, `'\\''`)}'`;

/**
 * Writes ~/.faustian/bin/faustian-mcp (owner-only): it runs this build's Node with the server, so
 * the command clients keep stays the same when Faustian is updated or moved. Written at each start.
 * The Microsoft Store build goes through its app execution alias (see msstore.js), since the Store
 * updates it into a new folder while it is closed.
 */
function writeCommand(store = msstore.inStore()) {
  const text = WIN ? [
    '@echo off',
    'rem The Faustian MCP server, for MCP clients outside Faustian. Faustian writes this file each time',
    'rem it starts, so it runs the current build. Set FAUSTIAN_MCP_TOKEN to the token that',
    'rem "Faustian: Connect An MCP Client" gave.',
    ...(store ? msstore.cmdLines('__mcp-server', process.execPath, SERVER, ['echo Faustian is not installed any more 1>&2', 'exit /b 1']) : [
      'set ELECTRON_RUN_AS_NODE=1',
      `"${process.execPath}" "${SERVER}" %*`,
    ]),
    '',
  ].join('\r\n') : [
    '#!/bin/sh',
    '# The Faustian MCP server, for MCP clients outside Faustian. Faustian writes this file each time',
    '# it starts, so it runs the current build. Set FAUSTIAN_MCP_TOKEN to the token that',
    '# "Faustian: Connect An MCP Client" gave.',
    // In a snap, through its `current` link, so the command still works after the snap updates.
    `ELECTRON_RUN_AS_NODE=1 exec ${quote(snap.lasting(process.execPath))} ${quote(snap.lasting(SERVER))} "$@"`,
    '',
  ].join('\n');
  // Faustian 3 writes this launcher itself: this window leaves it as it is.
  if (!require('../ownerguard').allow('launcher', { quiet: true })) { return; }
  try {
    fs.mkdirSync(path.dirname(BIN), { recursive: true, mode: 0o700 });
    let old = '';
    try { old = fs.readFileSync(BIN, 'utf8'); } catch { /* first time */ }
    if (old !== text) { fs.writeFileSync(`${BIN}.tmp`, text, { mode: 0o700 }); fs.renameSync(`${BIN}.tmp`, BIN); }
    fs.chmodSync(BIN, 0o700);
  } catch (err) {
    host.log('mcp command not written', { error: err.message });
  }
}

/** The grants as a multiple choice, with `on` ticked. */
async function pickGrants(title, on) {
  const picked = await vscode.window.showQuickPick(GRANTS.map((g) => ({ label: t(`mcpGrant.${g}`), description: t(`mcpGrantHint.${g}`), picked: !!on[g], grant: g })), { title, canPickMany: true, ignoreFocusOut: true });
  if (!picked) { return null; }
  return Object.fromEntries(GRANTS.map((g) => [g, picked.some((p) => p.grant === g)]));
}

const grantNames = (grants) => GRANTS.filter((g) => grants[g]).map((g) => t(`mcpGrant.${g}`)).join(', ') || t('mcpGrantsNone');

/** Faustian: Connect An MCP Client. */
async function connect() {
  const name = await vscode.window.showInputBox({ title: t('mcpConnectTitle'), prompt: t('mcpConnectNamePrompt'), value: 'Claude Desktop', ignoreFocusOut: true, validateInput: (v) => (v.trim() ? '' : t('mcpConnectNameNeeded')) });
  if (!name || !name.trim()) { return; }
  const grants = await pickGrants(t('mcpConnectGrants', name.trim()), DEFAULT_GRANTS);
  if (!grants) { return; }
  const answer = await host.remote.hubRequest({ t: 'mcpClients', op: 'add', name: name.trim(), grants });
  if (!answer.ok) { vscode.window.showErrorMessage(answer.error || t('mcpNoHub')); return; }
  host.log('mcp client connected in this window', { client: answer.data.id, grants });
  showSettings(answer.data.name, answer.data.token, grants);
}

/** The settings to paste, each with a copy button. The token is shown here once and kept nowhere. */
function showSettings(name, token, grants) {
  const { command, args } = run();
  const shown = [command, ...args].map((a) => (/\s/.test(a) ? JSON.stringify(a) : a)).join(' ');
  const snippets = [
    { title: t('mcpSnippetDesktop'), text: JSON.stringify({ mcpServers: { faustian: { command, ...(args.length ? { args } : {}), env: { FAUSTIAN_MCP_TOKEN: token } } } }, null, 2) },
    { title: t('mcpSnippetCode'), text: `claude mcp add faustian -e FAUSTIAN_MCP_TOKEN=${token} -- ${shown}` },
    { title: t('mcpSnippetCodex'), text: `[mcp_servers.faustian]\ncommand = ${JSON.stringify(command)}\n${args.length ? `args = ${JSON.stringify(args)}\n` : ''}env = { FAUSTIAN_MCP_TOKEN = ${JSON.stringify(token)} }\ntool_timeout_sec = 660` },
    { title: t('mcpSnippetOther'), text: `command: ${shown}\nFAUSTIAN_MCP_TOKEN=${token}` },
  ];
  const panel = vscode.window.createWebviewPanel('faustian.mcpConnect', t('mcpConnectedTitle', name), vscode.ViewColumn.Active, { enableScripts: true });
  const nonce = Math.random().toString(36).slice(2);
  const esc = (s) => String(s).replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c]));
  panel.webview.html = `<!DOCTYPE html><html><head><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; script-src 'nonce-${nonce}';">
<style>body{font-family:var(--vscode-font-family);color:var(--vscode-foreground);padding:24px 28px;max-width:860px;line-height:1.5}
h2{margin:0 0 6px}p{margin:6px 0 14px;color:var(--vscode-descriptionForeground)}
.s{border:1px solid var(--vscode-panel-border);border-radius:8px;margin:0 0 14px;overflow:hidden}
.h{display:flex;justify-content:space-between;align-items:center;padding:8px 12px;background:var(--vscode-sideBar-background);font-weight:600}
pre{margin:0;padding:10px 12px;white-space:pre-wrap;word-break:break-all;font-family:var(--vscode-editor-font-family);font-size:12px}
button{background:var(--vscode-button-background);color:var(--vscode-button-foreground);border:0;border-radius:4px;padding:4px 12px;cursor:pointer}
button:hover{background:var(--vscode-button-hoverBackground)}.g{font-size:12px}</style></head>
<body><h2>${esc(t('mcpConnectedTitle', name))}</h2><p>${esc(t('mcpConnectHow'))}</p><p class="g">${esc(t('mcpConnectMay', grantNames(grants)))}</p>
${snippets.map((s, i) => `<div class="s"><div class="h"><span>${esc(s.title)}</span><button data-i="${i}">${esc(t('mcpCopy'))}</button></div><pre>${esc(s.text)}</pre></div>`).join('')}
<script nonce="${nonce}">const vs=acquireVsCodeApi();document.querySelectorAll('button').forEach((b)=>b.addEventListener('click',()=>{vs.postMessage({i:Number(b.dataset.i)});b.textContent=${JSON.stringify(t('mcpCopied'))};setTimeout(()=>{b.textContent=${JSON.stringify(t('mcpCopy'))};},1500);}));</script></body></html>`;
  panel.webview.onDidReceiveMessage(async (m) => {
    const s = snippets[m && m.i];
    if (s) { await vscode.env.clipboard.writeText(s.text); }
  });
  panel.onDidDispose(() => { snippets.length = 0; });
}

/**
 * The command a client runs. A batch file cannot be started on its own by most clients on Windows
 * (Node refuses to without a shell), so there it is `cmd /c <file>`.
 */
const run = () => (WIN ? { command: 'cmd', args: ['/c', BIN] } : { command: BIN, args: [] });

/** Faustian: MCP Clients: change what a client may do, or remove it. */
async function manage() {
  const answer = await host.remote.hubRequest({ t: 'mcpClients', op: 'list' });
  if (!answer.ok) { vscode.window.showErrorMessage(answer.error || t('mcpNoHub')); return; }
  const list = answer.data || [];
  if (!list.length) {
    const one = t('mcpConnectOne');
    if ((await vscode.window.showInformationMessage(t('mcpClientsNone'), one)) === one) { await connect(); }
    return;
  }
  const pick = await vscode.window.showQuickPick(list.map((c) => ({
    label: `${c.online ? '$(circle-filled) ' : ''}${c.name}`,
    description: grantNames(c.grants),
    detail: c.lastSeen ? t('mcpLastSeen', new Date(c.lastSeen).toLocaleString()) : t('mcpNever'),
    client: c,
  })), { title: t('mcpClientsTitle') });
  if (!pick) { return; }
  const c = pick.client;
  const what = await vscode.window.showQuickPick([
    { label: `$(checklist) ${t('mcpChangeGrants')}`, run: 'grants' },
    { label: `$(trash) ${t('mcpRemoveClient')}`, run: 'remove' },
  ], { title: c.name });
  if (!what) { return; }
  if (what.run === 'grants') {
    const grants = await pickGrants(t('mcpConnectGrants', c.name), c.grants);
    if (!grants) { return; }
    const done = await host.remote.hubRequest({ t: 'mcpClients', op: 'update', client: c.id, grants });
    if (done.ok) { vscode.window.showInformationMessage(t('mcpGrantsSaved', c.name, grantNames(done.data.grants))); } else { vscode.window.showErrorMessage(done.error); }
    return;
  }
  const yes = t('mcpRemoveClient');
  if ((await vscode.window.showWarningMessage(t('mcpRemoveClientAsk', c.name), { modal: true }, yes)) !== yes) { return; }
  const done = await host.remote.hubRequest({ t: 'mcpClients', op: 'remove', client: c.id });
  if (done.ok) { vscode.window.showInformationMessage(t('mcpClientRemoved', c.name)); } else { vscode.window.showErrorMessage(done.error); }
}

module.exports = { activate, BIN, writeCommand };
