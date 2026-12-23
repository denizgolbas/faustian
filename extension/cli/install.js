// Faustian: Install 'faustian' Command, and its opposite. The command is a link in ~/.local/bin to
// the `faustian` script inside the app (Contents/Resources/app/bin/faustian on macOS), so it needs
// no administrator rights and is updated with the app. VSCodium's own "Install 'faustian' command
// in PATH" links the same script into /usr/local/bin, for those who prefer it there.
// On Windows there are no links to make: the folder holding faustian.cmd (the app's bin\, which the
// installer also uses) goes on the user's own PATH, in the registry. The Microsoft Store build
// has its command as an app execution alias instead (faustian.exe, see msstore.js), which the
// package declares and Windows puts on PATH: its folder changes with every update.
const fs = require('fs');
const os = require('os');
const path = require('path');
const vscode = require('vscode');
const { execFileSync } = require('child_process');
const snap = require('../snap');
const msstore = require('../msstore');

const BIN = path.join(os.homedir(), '.local', 'bin');
const LINK = path.join(BIN, 'faustian');

/** The script to link to: the app's copy when there is one, the extension's own otherwise. */
function target(context) {
  const inApp = path.join(vscode.env.appRoot, 'bin', 'faustian');
  return fs.existsSync(inApp) ? inApp : path.join(context.extensionPath, 'cli', 'faustian');
}

/** Whether a file is a link this command made (to some Faustian's `faustian` script). */
function ours(file) {
  try { return fs.lstatSync(file).isSymbolicLink() && /faustian/i.test(fs.readlinkSync(file)) && path.basename(fs.readlinkSync(file)) === 'faustian'; } catch { return false; }
}

const onPath = () => String(process.env.PATH || '').split(path.delimiter).some((p) => path.resolve(p) === BIN);

/** The folder with faustian.cmd: the app's bin\ when there is one, the extension's cli\ otherwise. */
function windowsDir(context) {
  const inApp = path.join(vscode.env.appRoot, '..', '..', 'bin');
  return path.resolve(fs.existsSync(path.join(inApp, 'faustian.cmd')) ? inApp : path.join(context.extensionPath, 'cli'));
}

/**
 * Adds a folder to the user's PATH, or takes it off. Through PowerShell's [Environment], which writes
 * the registry and tells running programs; never setx, which cuts a long PATH at 1024 characters.
 * The folder goes in through the environment, so nothing in it needs quoting.
 */
function windowsPath(dir, add) {
  const script = add
    ? "$p = [Environment]::GetEnvironmentVariable('Path', 'User'); $l = @(($p -split ';') | Where-Object { $_ }); if (-not ($l | Where-Object { $_.TrimEnd('\\') -ieq $env:FAUSTIAN_BIN })) { [Environment]::SetEnvironmentVariable('Path', (@($l) + $env:FAUSTIAN_BIN) -join ';', 'User') }"
    : "$p = [Environment]::GetEnvironmentVariable('Path', 'User'); $l = @(($p -split ';') | Where-Object { $_ -and ($_.TrimEnd('\\') -ine $env:FAUSTIAN_BIN) }); [Environment]::SetEnvironmentVariable('Path', ($l -join ';'), 'User')";
  execFileSync('powershell.exe', ['-NoLogo', '-NoProfile', '-NonInteractive', '-Command', script], { env: { ...process.env, FAUSTIAN_BIN: dir }, stdio: 'ignore', windowsHide: true, timeout: 30000 });
}

/** Whether a folder is on the user's PATH as the registry keeps it. */
function windowsOnPath(dir) {
  try {
    const out = execFileSync('powershell.exe', ['-NoLogo', '-NoProfile', '-NonInteractive', '-Command', "[Environment]::GetEnvironmentVariable('Path', 'User')"], { encoding: 'utf8', windowsHide: true, timeout: 30000 });
    return out.trim().split(';').some((p) => p && path.resolve(p).toLowerCase() === dir.toLowerCase());
  } catch { return false; }
}

async function install(context, t) {
  if (process.platform === 'win32' && msstore.inStore()) { vscode.window.showInformationMessage(t('cliStore')); return; }
  if (process.platform === 'win32') {
    const dir = windowsDir(context);
    try { windowsPath(dir, true); vscode.window.showInformationMessage(t('cliInstalled', path.join(dir, 'faustian.cmd'))); } catch (err) { vscode.window.showErrorMessage(t('cliInstallFailed', err.message)); }
    return;
  }
  // The snap puts the command in /snap/bin, which is on PATH already.
  if (snap.inSnap()) { vscode.window.showInformationMessage(t('cliSnap')); return; }
  try {
    const to = target(context);
    fs.mkdirSync(BIN, { recursive: true });
    let exists = false;
    try { fs.lstatSync(LINK); exists = true; } catch { /* free */ }
    if (exists && !ours(LINK)) {
      const replace = t('cliReplace');
      if ((await vscode.window.showWarningMessage(t('cliReplaceAsk', LINK), { modal: true }, replace)) !== replace) { return; }
    }
    if (exists) { fs.rmSync(LINK, { force: true }); }
    fs.symlinkSync(to, LINK);
    try { fs.chmodSync(to, 0o755); } catch { /* read-only app: it is executable already */ }
    if (onPath()) { vscode.window.showInformationMessage(t('cliInstalled', LINK)); } else { vscode.window.showInformationMessage(t('cliInstalledNotOnPath', LINK, 'export PATH="$HOME/.local/bin:$PATH"')); }
  } catch (err) {
    vscode.window.showErrorMessage(t('cliInstallFailed', err.message));
  }
}

function uninstall(t, context) {
  if (process.platform === 'win32' && msstore.inStore()) { vscode.window.showInformationMessage(t('cliStoreRemove')); return; }
  if (process.platform === 'win32') {
    const dir = windowsDir(context);
    if (!windowsOnPath(dir)) { vscode.window.showInformationMessage(t('cliNotInstalled', dir)); return; }
    try { windowsPath(dir, false); vscode.window.showInformationMessage(t('cliUninstalled', dir)); } catch (err) { vscode.window.showErrorMessage(t('cliInstallFailed', err.message)); }
    return;
  }
  if (snap.inSnap() && !ours(LINK)) { vscode.window.showInformationMessage(t('cliSnapRemove')); return; }
  if (!ours(LINK)) { vscode.window.showInformationMessage(t('cliNotInstalled', LINK)); return; }
  fs.rmSync(LINK, { force: true });
  vscode.window.showInformationMessage(t('cliUninstalled', LINK));
}

/** The two commands, registered by extension.js. */
function activate(context, t) {
  context.subscriptions.push(
    vscode.commands.registerCommand('faustian.cli.install', () => install(context, t)),
    vscode.commands.registerCommand('faustian.cli.uninstall', () => uninstall(t, context)),
  );
}

module.exports = { activate, LINK };
