// Faustian: Install 'faustian' Command, and its opposite. The command is a link in ~/.local/bin to
// the `faustian` script inside the app (Contents/Resources/app/bin/faustian on macOS), so it needs
// no administrator rights and is updated with the app. VSCodium's own "Install 'faustian' command
// in PATH" links the same script into /usr/local/bin, for those who prefer it there.
const fs = require('fs');
const os = require('os');
const path = require('path');
const vscode = require('vscode');
const snap = require('../snap');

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

async function install(context, t) {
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

function uninstall(t) {
  if (snap.inSnap() && !ours(LINK)) { vscode.window.showInformationMessage(t('cliSnapRemove')); return; }
  if (!ours(LINK)) { vscode.window.showInformationMessage(t('cliNotInstalled', LINK)); return; }
  fs.rmSync(LINK, { force: true });
  vscode.window.showInformationMessage(t('cliUninstalled', LINK));
}

/** The two commands, registered by extension.js. */
function activate(context, t) {
  context.subscriptions.push(
    vscode.commands.registerCommand('faustian.cli.install', () => install(context, t)),
    vscode.commands.registerCommand('faustian.cli.uninstall', () => uninstall(t)),
  );
}

module.exports = { activate, LINK };
