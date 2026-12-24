// Updating Faustian on Windows: download, then replace after quit. A running program's files cannot
// be replaced on Windows, so the new build is downloaded and unpacked first, and a small PowerShell
// script waits for this Faustian to quit, puts the new files in place and starts it again. An
// install made with the setup program is updated by running the new setup instead, silently, so
// its uninstaller and Start menu entry stay right. Settings, chats and accounts are in the user's
// profile and are not touched.
const fs = require('fs');
const os = require('os');
const path = require('path');
const { spawn, execFileSync } = require('child_process');
const { fetchAsset, Cancelled } = require('./download');
const gate = require('./releasegate');

/** The install folder: the one holding Faustian.exe (appRoot is <folder>\resources\app). */
const installDir = (appRoot) => path.resolve(appRoot, '..', '..');

/** Whether this Faustian was installed with the setup program (Inno Setup leaves its uninstaller). */
const fromSetup = (dir) => fs.existsSync(path.join(dir, 'unins000.exe'));

/** The release file to fetch for this install: the setup for a setup install, else the zip. */
function assetFor(release, dir, arch = process.arch) {
  const assets = release.assets || [];
  const setup = assets.find((a) => a.name.endsWith(`-win32-${arch}-setup.exe`));
  const zip = assets.find((a) => a.name.endsWith(`-win32-${arch}.zip`));
  return (fromSetup(dir) && setup) || zip || setup || null;
}

/**
 * The script that runs after Faustian quits. It waits (up to ten minutes) until no Faustian.exe
 * from the install folder runs, then copies the new build over it (robocopy /MIR, so files the
 * new build no longer has go away) or runs the setup silently, and starts Faustian again.
 */
function script({ dir, exe, source, setup }) {
  const q = (s) => `'${String(s).replace(/'/g, "''")}'`;
  return [
    '$ErrorActionPreference = "Continue"',
    `$dir = ${q(dir)}`,
    `$exe = ${q(exe)}`,
    '$until = (Get-Date).AddMinutes(10)',
    'while ((Get-Date) -lt $until -and (Get-Process -ErrorAction SilentlyContinue | Where-Object { $_.Path -and $_.Path -ieq $exe })) { Start-Sleep -Milliseconds 500 }',
    'Start-Sleep -Seconds 1',
    setup
      ? `Start-Process -FilePath ${q(source)} -ArgumentList '/VERYSILENT','/SUPPRESSMSGBOXES','/NORESTART' -Wait`
      : `robocopy ${q(source)} $dir /MIR /R:5 /W:1 /NFL /NDL /NJH /NJS | Out-Null`,
    'Start-Process -FilePath $exe',
    '',
  ].join('\r\n');
}

/**
 * Downloads (download.js: streamed, resumed, checked) and unpacks `release` for this install, then
 * starts the script that waits for the quit. The caller quits Faustian after this resolves.
 * `onProgress`, `onPhase` and `signal` as in macupdate.js's prepare.
 * @param {{signal?: AbortSignal, onProgress?: (p: object) => void, onPhase?: (phase: string) => void, dir?: string, fetch?: typeof fetch}} [options]
 * @returns {Promise<{asset: string}>}
 */
async function prepare(release, appRoot, log, options = {}) {
  // A second check behind the offer: a release of another major version is never installed here.
  gate.assertAllowed(release, gate.installedVersion(appRoot));
  const dir = installDir(appRoot);
  const exe = path.join(dir, 'Faustian.exe');
  const asset = assetFor(release, dir);
  if (!asset) { throw new Error('this release has no Windows build'); }
  log('update downloading', { asset: asset.name, size: asset.size });
  const file = await fetchAsset(release, asset, { signal: options.signal, onProgress: options.onProgress, log, dir: options.dir, fetch: options.fetch });
  if (options.onPhase) { options.onPhase('installing'); }
  const work = fs.mkdtempSync(path.join(os.tmpdir(), 'faustian-update-'));
  let source = file;
  const setup = asset.name.endsWith('.exe');
  if (!setup) {
    // Windows' own tar (bsdtar) unpacks zips. The zip holds one folder with the build in it.
    const out = path.join(work, 'unpacked');
    fs.mkdirSync(out);
    execFileSync('tar', ['-xf', file, '-C', out], { windowsHide: true, timeout: 10 * 60 * 1000 });
    const top = fs.readdirSync(out);
    source = top.length === 1 && fs.statSync(path.join(out, top[0])).isDirectory() ? path.join(out, top[0]) : out;
    if (!fs.existsSync(path.join(source, 'Faustian.exe'))) { throw new Error('the download holds no Faustian.exe'); }
    fs.rmSync(file, { force: true });
  }
  if (options.signal && options.signal.aborted) { throw new Cancelled(); }
  const ps1 = path.join(work, 'update.ps1');
  fs.writeFileSync(ps1, script({ dir, exe, source, setup }));
  const child = spawn('powershell.exe', ['-NoLogo', '-NoProfile', '-NonInteractive', '-ExecutionPolicy', 'Bypass', '-WindowStyle', 'Hidden', '-File', ps1], { detached: true, stdio: 'ignore', windowsHide: true });
  child.unref();
  log('update waits for quit', { asset: asset.name, setup });
  return { asset: asset.name };
}

module.exports = { prepare, assetFor, script, installDir, fromSetup };
