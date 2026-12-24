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
const { t, language } = require('./i18n');
const progress = require('./updateprogress');
const snap = require('./snap');
const msstore = require('./msstore');
const gate = require('./releasegate');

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
 * (a local build) is never offered anything. A release of another major version is skipped unless
 * it carries the cutover marker (releasegate.js), so a running v2 is never offered a 3.x on its own.
 */
function newerRelease(list, version, channel = 'build') {
  const mine = list.find((release) => versionOf(release) === version);
  if (!mine) { return { mine: null, newer: null }; }
  // The channel chosen (faustian.updateChannel), or the one this build came from.
  const betas = channel === 'beta' || (channel !== 'stable' && mine.prerelease);
  const top = list
    .filter((release) => betas || !release.prerelease)
    .filter((release) => gate.allowed(release, version))
    .sort((a, b) => Date.parse(b.published_at) - Date.parse(a.published_at))[0];
  const newer = top && versionOf(top) !== version && Date.parse(top.published_at) > Date.parse(mine.published_at) ? top : null;
  return { mine, newer };
}

/** The download for this machine in a release, by the names the release workflow gives its files. */
function assetFor(release) {
  const want = `-${process.platform}-${process.arch}.`;
  const asset = (release.assets || []).find((a) => a.name.includes(want) && !a.name.endsWith('.sha256'));
  return asset ? asset.browser_download_url : release.html_url;
}

/** The .app folder of this install on macOS (appRoot is …/Faustian.app/Contents/Resources/app). */
function appBundle() {
  const at = vscode.env.appRoot.indexOf('.app/');
  return at < 0 ? '/Applications/Faustian.app' : vscode.env.appRoot.slice(0, at + 4);
}

/**
 * Puts a release in place from the editor (Windows and macOS): downloads it while the progress is
 * shown (a cancellable notification, the status bar, and the shell's bell and Ayarlar through
 * updateprogress.js), stages it, then quits so the script can swap it in. Asked again while it
 * runs, it brings the progress forward instead of starting a second download; asked again after
 * the quit was called off (unsaved files), it quits again, since the script still waits.
 * @param {{
 *   log: (what: string, data?: object) => void, updater: () => {prepare: Function}, appRoot: string,
 *   quit: () => Promise<any>, failed: (release: object, error: Error) => Promise<any>,
 *   item?: vscode.StatusBarItem, restartWait?: number,
 * }} deps `item` is the offer's status bar item, used for the progress while it runs.
 */
function installer(deps) {
  const { log, appRoot } = deps;
  const lang = () => (language() === 'tr' ? 'tr' : 'en');
  let running = false;
  let idleLater = null;
  // The editor's own way to show the progress again: its notification list (the shell adds its bell).
  const own = progress.addFocuser(async () => { await vscode.commands.executeCommand('notifications.showList'); return true; }, true);

  async function install(release) {
    const v = versionOf(release);
    if (running) {
      log('update already downloading: progress shown', { to: v });
      await progress.focus();
      return 'focused';
    }
    if (progress.get().phase === 'restarting' && progress.get().version === v) {
      log('update quits again', { to: v });
      await deps.quit();
      return 'quit';
    }
    running = true;
    clearTimeout(idleLater);
    const ctl = new AbortController();
    progress.setCanceller(() => ctl.abort());
    progress.set({ phase: 'downloading', version: v, received: 0, total: 0, speed: 0, eta: null, error: '', retry: 0, wait: 0 });
    const item = deps.item || vscode.window.createStatusBarItem(vscode.StatusBarAlignment.Right, 997);
    const before = { text: item.text, tooltip: item.tooltip, command: item.command };
    const showItem = (st) => {
      const p = progress.percent(st);
      item.text = st.phase === 'retrying' ? `$(sync~spin) ${v}` : `$(cloud-download) ${p == null ? progress.mb(st.received) + ' MB' : `${p}%`}${st.eta ? ` · ${progress.eta(st.eta, lang())}` : ''}`;
      item.tooltip = progress.text(st, lang());
      item.command = 'faustian.showUpdate';
      item.show();
    };
    showItem(progress.get());
    const watch = progress.onChange(showItem);
    try {
      await vscode.window.withProgress({ location: vscode.ProgressLocation.Notification, cancellable: true }, async (report, token) => {
        token.onCancellationRequested(() => ctl.abort());
        let done = 0;
        const tell = (st) => {
          const p = progress.percent(st);
          const increment = p == null ? undefined : Math.max(0, p - done);
          if (p != null) { done = Math.max(done, p); }
          report.report({ message: progress.text(st, lang()), increment });
        };
        tell(progress.get());
        const sub = progress.onChange(tell);
        try {
          return await deps.updater().prepare(release, appRoot, log, {
            signal: ctl.signal,
            onProgress: (p) => progress.set({ phase: p.state, received: p.received, total: p.total, speed: p.speed, eta: p.eta, retry: p.retry || 0, wait: p.wait || 0, error: p.error || '' }),
            onPhase: (phase) => progress.set({ phase }),
          });
        } finally { sub.dispose(); }
      });
    } catch (error) {
      if (error && error.cancelled) {
        log('update download stopped', { to: v, received: progress.get().received });
        progress.set({ phase: 'cancelled' });
        vscode.window.showInformationMessage(t('updateStopped', v));
      } else {
        log('update install failed', { error: error.message });
        progress.set({ phase: 'failed', error: String(error.message || error) });
        deps.failed(release, error);
      }
      return 'failed';
    } finally {
      running = false;
      watch.dispose();
      progress.setCanceller(null);
      Object.assign(item, before);
      if (!deps.item) { item.dispose(); } else if (!before.text) { item.hide(); }
    }
    progress.set({ phase: 'restarting' });
    // A quit that was called off: the script gives up by itself after ten minutes, and the offer may be taken again.
    idleLater = setTimeout(() => { if (progress.get().phase === 'restarting') { progress.set({ phase: 'idle' }); } }, deps.restartWait || 11 * 60 * 1000);
    if (idleLater.unref) { idleLater.unref(); }
    await deps.quit();
    return 'installed';
  }

  return { install, busy: () => running, dispose: () => { own.dispose(); clearTimeout(idleLater); } };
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
  const setup = selfInstalls ? installer({
    log, item, appRoot: vscode.env.appRoot,
    updater: () => require(process.platform === 'darwin' ? './macupdate' : './winupdate'),
    quit: () => vscode.commands.executeCommand('workbench.action.quit'),
    failed: async (release, error) => {
      const pick = await vscode.window.showWarningMessage(t('updateWinFailed', error.message), t('updateDownload'));
      if (pick) { await vscode.env.openExternal(vscode.Uri.parse(assetFor(release))); if (process.platform === 'darwin') { await howToInstall(); } }
    },
  }) : null;
  if (setup) { context.subscriptions.push(setup); }
  const installItself = (release) => {
    log('update install', { from: version, to: versionOf(release) });
    return setup.install(release);
  };

  const offer = async () => {
    // A download running: the click brings its progress forward, it does not ask again.
    if (setup && setup.busy()) { await progress.focus(); return; }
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
    // While a release is being downloaded nothing is looked for: the answer is where it stands.
    if (setup && setup.busy()) {
      if (byHand && !quiet) { await progress.focus(); }
      return { state: 'busy', text: progress.text(progress.get(), language() === 'tr' ? 'tr' : 'en') };
    }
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

module.exports = { start, newerRelease, installed, installer, assetFor };
