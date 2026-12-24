// Updating Faustian on macOS: download, check, then replace after quit. The new build is downloaded
// and unpacked beside the installed one, and its signature is checked: it must be valid and from the
// same developer team as the Faustian that runs. A small shell script then waits for this Faustian
// to quit, moves the new Faustian.app into the old one's place and opens it. If the swap fails the
// old app is put back. Settings, chats and accounts are in the home folder and are not touched.
const fs = require('fs');
const os = require('os');
const path = require('path');
const { spawn, execFile } = require('child_process');
const { fetchAsset, Cancelled } = require('./download');
const gate = require('./releasegate');

const run = (file, args, timeout = 10 * 60 * 1000) => new Promise((resolve, reject) => {
  execFile(file, args, { timeout, maxBuffer: 4 * 1024 * 1024 }, (error, stdout, stderr) => (error ? reject(new Error(String(stderr || error.message).trim().split('\n').pop())) : resolve(`${stdout}${stderr}`)));
});

/** The .app folder of this install (appRoot is …/Faustian.app/Contents/Resources/app), or null. */
function bundleOf(appRoot) {
  const at = String(appRoot).indexOf('.app/');
  return at < 0 ? null : appRoot.slice(0, at + 4);
}

/** The release file for this Mac, by the name the release workflow gives it (not its .sha256). */
function assetFor(release, arch = process.arch) {
  return (release.assets || []).find((a) => a.name.endsWith(`-darwin-${arch}.zip`)) || null;
}

/** The developer team that signed an app, or '' for an app that is not signed by a team (a local build). */
async function teamOf(app) {
  try {
    const found = /^TeamIdentifier=(\S+)$/m.exec(await run('/usr/bin/codesign', ['-dv', app], 60000));
    return found && found[1] !== 'not' ? found[1] : '';
  } catch { return ''; }
}

/**
 * The new app must carry a valid signature, and the team of the app that runs. An unsigned
 * Faustian (built on this computer) has no team to compare with, and is not updated this way.
 */
async function verify(fresh, installed) {
  const team = await teamOf(installed);
  if (!team) { throw new Error('this Faustian is not signed, so a download cannot be checked against it'); }
  await run('/usr/bin/codesign', ['--verify', '--deep', '--strict', fresh]);
  const theirs = await teamOf(fresh);
  if (theirs !== team) { throw new Error(`the download is signed by another developer (${theirs || 'none'})`); }
}

/**
 * The script that runs after Faustian quits. It waits (up to ten minutes) until no program from the
 * app's Contents/MacOS runs (the helpers that outlive a window, such as the phone's hub, live in
 * Frameworks and are not waited for: a file that is open stays readable after the app is moved).
 * If Faustian does not quit in that time (a question about unsaved files left open, say), the new
 * app is removed again and nothing changes.
 * Then two renames on the same volume: the old app aside, the new one into its place. If the second
 * fails, the old one is moved back. The app is opened again either way.
 */
function script({ app, staged, old, logFile, opener = '/usr/bin/open' }) {
  const q = (s) => `'${String(s).replace(/'/g, `'\\''`)}'`;
  return [
    '#!/bin/sh',
    'set -u',
    `APP=${q(app)}`,
    `STAGED=${q(staged)}`,
    `OLD=${q(old)}`,
    `LOG=${q(logFile)}`,
    'say() { echo "$(date -u +%Y-%m-%dT%H:%M:%SZ) $1" >> "$LOG"; }',
    // The path is looked for as plain text, not as a pattern: a folder name may hold any character.
    'running() { ps -axo comm= | grep -qF "$APP/Contents/MacOS/"; }',
    'n=0',
    'while [ "$n" -lt 1200 ] && running; do sleep 0.5; n=$((n + 1)); done',
    'if running; then say "update given up: Faustian did not quit"; rm -rf "$STAGED"; exit 1; fi',
    'sleep 1',
    'if [ ! -d "$STAGED" ]; then say "update given up: the new app is gone"; exit 1; fi',
    'if mv "$APP" "$OLD"; then',
    '  if mv "$STAGED" "$APP"; then',
    '    say "update in place"',
    '    rm -rf "$OLD"',
    '  else',
    '    say "update failed: the new app could not be moved in; the old one is put back"',
    '    mv "$OLD" "$APP"',
    '  fi',
    'else',
    '  say "update failed: the old app could not be moved aside"',
    'fi',
    `${q(opener)} "$APP"`,
    '',
  ].join('\n');
}

/**
 * Unpacks `zip` beside the installed app, checks it and writes the script. Split from `prepare` so
 * it can be tried without a download.
 * @returns {Promise<{script: string, staged: string}>}
 */
async function stage({ zip, app, work, check = verify, opener, logFile = path.join(os.homedir(), '.faustian', 'update.log') }) {
  const parent = path.dirname(app);
  // A copy opened straight from a download runs from a read-only place that is not where it is kept.
  if (app.includes('/AppTranslocation/')) { throw new Error('Faustian runs from a temporary place; move it to Applications first'); }
  try { fs.accessSync(parent, fs.constants.W_OK); fs.accessSync(app, fs.constants.W_OK); } catch { throw new Error(`no permission to replace ${app}`); }
  const out = path.join(work, 'unpacked');
  fs.mkdirSync(out);
  // ditto keeps what a signature needs (links, extended attributes), which unzip does not.
  await run('/usr/bin/ditto', ['-x', '-k', zip, out]);
  const name = path.basename(app);
  const found = fs.readdirSync(out).find((f) => f.endsWith('.app'));
  if (!found) { throw new Error('the download holds no app'); }
  const fresh = path.join(out, found);
  await check(fresh, app);
  // Beside the installed app, so that the swap after quit is two renames and cannot stop half way.
  const mark = `${process.pid}-${Date.now()}`;
  const staged = path.join(parent, `.${name}.update-${mark}`);
  const old = path.join(parent, `.${name}.old-${mark}`);
  try {
    await run('/usr/bin/ditto', [fresh, staged]);
    await check(staged, app);
  } catch (error) {
    fs.rmSync(staged, { recursive: true, force: true });
    throw error;
  }
  try { fs.mkdirSync(path.dirname(logFile), { recursive: true }); } catch { /* the script's notes are lost, nothing else */ }
  const file = path.join(work, 'update.sh');
  fs.writeFileSync(file, script({ app, staged, old, logFile, opener }), { mode: 0o700 });
  return { script: file, staged };
}

/**
 * Downloads `release` for this install (download.js: streamed, resumed, checked), stages it, then
 * starts the script that waits for the quit. The caller quits Faustian after this resolves.
 * `onProgress` hears the download's figures, `onPhase('installing')` when it is unpacked and
 * checked; `signal` stops it until the script starts (the part downloaded is kept for next time).
 * @param {{signal?: AbortSignal, onProgress?: (p: object) => void, onPhase?: (phase: string) => void, dir?: string, fetch?: typeof fetch}} [options]
 * @returns {Promise<{asset: string}>}
 */
async function prepare(release, appRoot, log, options = {}) {
  // A second check behind the offer: a release of another major version is never installed here.
  gate.assertAllowed(release, gate.installedVersion(appRoot));
  const app = bundleOf(appRoot);
  if (!app) { throw new Error('this Faustian is not an app bundle'); }
  const asset = assetFor(release);
  if (!asset) { throw new Error('this release has no build for this Mac'); }
  log('update downloading', { asset: asset.name, size: asset.size });
  const zip = await fetchAsset(release, asset, { signal: options.signal, onProgress: options.onProgress, log, dir: options.dir, fetch: options.fetch });
  if (options.onPhase) { options.onPhase('installing'); }
  const work = fs.mkdtempSync(path.join(os.tmpdir(), 'faustian-update-'));
  const staged = await stage({ zip, app, work });
  if (options.signal && options.signal.aborted) { fs.rmSync(staged.staged, { recursive: true, force: true }); throw new Cancelled(); }
  fs.rmSync(zip, { force: true });
  const child = spawn('/bin/sh', [staged.script], { detached: true, stdio: 'ignore' });
  child.unref();
  log('update waits for quit', { asset: asset.name });
  return { asset: asset.name };
}

module.exports = { prepare, stage, script, assetFor, bundleOf, teamOf, verify };
