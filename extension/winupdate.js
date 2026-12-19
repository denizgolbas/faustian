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

async function download(url, file) {
  const response = await fetch(url, { headers: { 'User-Agent': 'Faustian' }, signal: AbortSignal.timeout(15 * 60 * 1000) });
  if (!response.ok) { throw new Error(`download failed: ${response.status}`); }
  fs.writeFileSync(file, Buffer.from(await response.arrayBuffer()));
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
 * Downloads and unpacks `release` for this install, then starts the script that waits for the quit.
 * The caller quits Faustian after this resolves.
 * @returns {Promise<{asset: string}>}
 */
async function prepare(release, appRoot, log) {
  const dir = installDir(appRoot);
  const exe = path.join(dir, 'Faustian.exe');
  const asset = assetFor(release, dir);
  if (!asset) { throw new Error('this release has no Windows build'); }
  const work = fs.mkdtempSync(path.join(os.tmpdir(), 'faustian-update-'));
  const file = path.join(work, asset.name);
  log('update downloading', { asset: asset.name });
  await download(asset.browser_download_url, file);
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
  }
  const ps1 = path.join(work, 'update.ps1');
  fs.writeFileSync(ps1, script({ dir, exe, source, setup }));
  const child = spawn('powershell.exe', ['-NoLogo', '-NoProfile', '-NonInteractive', '-ExecutionPolicy', 'Bypass', '-WindowStyle', 'Hidden', '-File', ps1], { detached: true, stdio: 'ignore', windowsHide: true });
  child.unref();
  log('update waits for quit', { asset: asset.name, setup });
  return { asset: asset.name };
}

module.exports = { prepare, assetFor, script, installDir, fromSetup };
