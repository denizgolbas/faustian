// Tells you when a newer Faustian is out. It reads the public release list of the repository this
// build came from (no account, nothing about you is sent) and compares release dates, so a build on
// the prerelease channel hears of every newer release and a stable build only of stable ones, unless
// another channel is chosen (faustian.updateChannel).
// Installing stays in your hands: Faustian points you to the download and says how to put it in place.
// On Windows and macOS it can also put it in place itself, after you quit (see winupdate.js and
// macupdate.js). The snap and the
// Microsoft Store build are updated by their stores, and this stands down there.
const vscode = require('vscode');
const fs = require('fs');
const path = require('path');
const { t } = require('./i18n');
const snap = require('./snap');
const msstore = require('./msstore');

const DEFAULT_REPO = 'denizgolbas/faustian';
const FIRST_CHECK = 15 * 1000;
const EVERY = 6 * 60 * 60 * 1000;
const SEEN_KEY = 'faustian.updateOffered';

/** The release this app was built as, and the repository it came from, as the build wrote them in product.json. */
function installed() {
  let product = {};
  try { product = JSON.parse(fs.readFileSync(path.join(vscode.env.appRoot, 'product.json'), 'utf8')); } catch { /* not a Faustian build */ }
  const repo = /github\.com\/([\w.-]+\/[\w.-]+)\//.exec(product.reportIssueUrl || '');
  return { version: product.faustianVersion || '', repo: repo ? repo[1] : DEFAULT_REPO };
}

async function fetchReleases(repo) {
  const response = await fetch(`https://api.github.com/repos/${repo}/releases?per_page=100`, {
    headers: { Accept: 'application/vnd.github+json', 'User-Agent': 'Faustian' },
    signal: AbortSignal.timeout(15000),
  });
  if (!response.ok) { throw new Error(`GitHub ${response.status}`); }
  return (await response.json()).filter((release) => !release.draft);
}

const versionOf = (release) => release.tag_name.replace(/^v/, '');

/**
 * The newest release published after the installed one, or null. Dates decide, not version numbers,
 * so a renumbering (an alpha after betas) cannot hide a newer build. A build that is not in the list
 * (a local build) is never offered anything.
 */
function newerRelease(list, version, channel = 'build') {
  const mine = list.find((release) => versionOf(release) === version);
  if (!mine) { return { mine: null, newer: null }; }
  // The channel chosen (faustian.updateChannel), or the one this build came from.
  const betas = channel === 'beta' || (channel !== 'stable' && mine.prerelease);
  const top = list
    .filter((release) => betas || !release.prerelease)
    .sort((a, b) => Date.parse(b.published_at) - Date.parse(a.published_at))[0];
  const newer = top && versionOf(top) !== version && Date.parse(top.published_at) > Date.parse(mine.published_at) ? top : null;
  return { mine, newer };
}

/** The download for this machine in a release, by the names the release workflow gives its files. */
function assetFor(release) {
  const want = `-${process.platform}-${process.arch}.`;
  const asset = (release.assets || []).find((a) => a.name.includes(want));
  return asset ? asset.browser_download_url : release.html_url;
}

/** The .app folder of this install on macOS (appRoot is …/Faustian.app/Contents/Resources/app). */
function appBundle() {
  const at = vscode.env.appRoot.indexOf('.app/');
  return at < 0 ? '/Applications/Faustian.app' : vscode.env.appRoot.slice(0, at + 4);
}

function start(context, log) {
  // snapd updates the snap by itself: nothing to look for, and the commands say where updates come from.
  if (snap.inSnap()) {
    log('updates come from the Snap Store');
    const say = () => vscode.window.showInformationMessage(t('updateSnap'));
    context.subscriptions.push(
      vscode.commands.registerCommand('faustian.checkForUpdates', say),
      vscode.commands.registerCommand('faustian.showUpdate', say),
    );
    return;
  }
  // The Microsoft Store installs new versions by itself; the commands open its updates page.
  if (msstore.inStore()) {
    log('updates come from the Microsoft Store');
    const say = async () => {
      const open = t('updateStoreOpen');
      if ((await vscode.window.showInformationMessage(t('updateStore'), open)) === open) { vscode.env.openExternal(vscode.Uri.parse('ms-windows-store://downloadsandupdates')); }
    };
    context.subscriptions.push(
      vscode.commands.registerCommand('faustian.checkForUpdates', say),
      vscode.commands.registerCommand('faustian.showUpdate', say),
    );
    return;
  }
  const item = vscode.window.createStatusBarItem(vscode.StatusBarAlignment.Right, 998);
  item.command = 'faustian.showUpdate';
  const { version, repo } = installed();
  let found = null;

  const howToInstall = async () => {
    if (process.platform === 'darwin') {
      const command = `xattr -dr com.apple.quarantine "${appBundle()}"`;
      const pick = await vscode.window.showInformationMessage(t('updateHowMac', appBundle()), { modal: true, detail: command }, t('updateCopy'));
      if (pick === t('updateCopy')) { await vscode.env.clipboard.writeText(command); }
    } else {
      vscode.window.showInformationMessage(t('updateHowLinux'), { modal: true });
    }
  };

  /** Windows and macOS: download now, replace after quit, start again. */
  const selfInstalls = process.platform === 'win32' || process.platform === 'darwin';
  let installing = false;
  const installItself = async (release) => {
    if (installing) { return; }
    installing = true;
    log('update install', { from: version, to: versionOf(release) });
    try {
      const updater = require(process.platform === 'darwin' ? './macupdate' : './winupdate');
      await vscode.window.withProgress({ location: vscode.ProgressLocation.Notification, title: t('updateWinDownloading', versionOf(release)) }, () => updater.prepare(release, vscode.env.appRoot, log));
    } catch (error) {
      installing = false;
      log('update install failed', { error: error.message });
      const pick = await vscode.window.showWarningMessage(t('updateWinFailed', error.message), t('updateDownload'));
      if (pick) { await vscode.env.openExternal(vscode.Uri.parse(assetFor(release))); if (process.platform === 'darwin') { await howToInstall(); } }
      return;
    }
    await vscode.commands.executeCommand('workbench.action.quit');
    // A quit that was called off (unsaved files): the script gives up by itself, and the offer may be taken again.
    setTimeout(() => { installing = false; }, 11 * 60 * 1000);
  };

  const offer = async () => {
    if (!found) { return; }
    if (selfInstalls) {
      const pick = await vscode.window.showInformationMessage(t('updateReady', versionOf(found), version), t('updateWinInstall'), t('updateNotes'));
      if (pick === t('updateWinInstall')) { await installItself(found); } else if (pick === t('updateNotes')) { vscode.env.openExternal(vscode.Uri.parse(found.html_url)); }
      return;
    }
    const pick = await vscode.window.showInformationMessage(t('updateReady', versionOf(found), version), t('updateDownload'), t('updateNotes'));
    if (pick === t('updateDownload')) {
      log('update download', { from: version, to: versionOf(found) });
      await vscode.env.openExternal(vscode.Uri.parse(assetFor(found)));
      await howToInstall();
    } else if (pick === t('updateNotes')) {
      vscode.env.openExternal(vscode.Uri.parse(found.html_url));
    }
  };

  /**
   * Looks for a newer release. By hand the answer is said; `quiet` (the shell's Ayarlar, which shows
   * the answer on its own page) says only a newer release. Returns what was found, in words.
   */
  const check = async (byHand, quiet) => {
    if (!byHand && !vscode.workspace.getConfiguration('faustian').get('checkForUpdates', true)) { item.hide(); return undefined; }
    let result;
    try {
      result = newerRelease(await fetchReleases(repo), version, vscode.workspace.getConfiguration('faustian').get('updateChannel', 'build'));
    } catch (error) {
      log('update check failed', { error: error.message });
      if (byHand && !quiet) { vscode.window.showWarningMessage(t('updateFailed', error.message)); }
      return { state: 'failed', text: t('updateFailed', error.message) };
    }
    found = result.newer;
    log('update check', { version, newer: found && versionOf(found) });
    if (!found) {
      item.hide();
      const text = result.mine ? t('updateNone', version) : t('updateLocal', version || '?');
      if (byHand && !quiet) { vscode.window.showInformationMessage(text); }
      return { state: result.mine ? 'none' : 'local', text };
    }
    item.text = `$(cloud-download) ${versionOf(found)}`;
    item.tooltip = t('updateTip', versionOf(found), version);
    item.show();
    // Each new release is announced once on its own; after that the status bar item stays until you update.
    if (byHand || context.globalState.get(SEEN_KEY) !== found.tag_name) {
      context.globalState.update(SEEN_KEY, found.tag_name);
      offer();
    }
    return { state: 'newer', text: t('updateReady', versionOf(found), version) };
  };

  const first = setTimeout(() => check(false), FIRST_CHECK);
  const timer = setInterval(() => check(false), EVERY);
  context.subscriptions.push(
    item,
    { dispose: () => { clearTimeout(first); clearInterval(timer); } },
    vscode.commands.registerCommand('faustian.checkForUpdates', (how) => check(true, !!(how && how.quiet))),
    vscode.commands.registerCommand('faustian.showUpdate', offer),
    vscode.workspace.onDidChangeConfiguration((e) => { if (e.affectsConfiguration('faustian.checkForUpdates') || e.affectsConfiguration('faustian.updateChannel')) { check(false); } }),
  );
}

module.exports = { start, newerRelease, installed };
