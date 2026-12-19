// Cloudflare tunnels for phone access: finds `cloudflared` or installs it in ~/.faustian/bin
// (Cloudflare's own release, checked against the checksum in its release notes and GitHub's digest),
// and runs a quick tunnel (a random trycloudflare.com address, no account) or a named tunnel
// (the user's own hostname, from a token). The tunnels only forward to the hub's local port.
const fs = require('fs');
const os = require('os');
const path = require('path');
const crypto = require('crypto');
const { spawn, execFileSync } = require('child_process');

const BIN_DIR = path.join(os.homedir(), '.faustian', 'bin');
const OWN = path.join(BIN_DIR, 'cloudflared');
const RELEASES = 'https://api.github.com/repos/cloudflare/cloudflared/releases/latest';

function find() {
  const dirs = [...String(process.env.PATH || '').split(':'), '/opt/homebrew/bin', '/usr/local/bin', '/usr/bin', BIN_DIR];
  for (const dir of dirs) {
    const file = path.join(dir, 'cloudflared');
    try { fs.accessSync(file, fs.constants.X_OK); return file; } catch { /* next */ }
  }
  return null;
}

/** The release file for this machine, by the names Cloudflare uses. */
function assetName() {
  const arch = { arm64: 'arm64', x64: 'amd64' }[process.arch];
  if (!arch) { throw new Error(`no cloudflared build for ${process.arch}`); }
  if (process.platform === 'darwin') { return `cloudflared-darwin-${arch}.tgz`; }
  if (process.platform === 'linux') { return `cloudflared-linux-${arch}`; }
  throw new Error(`no cloudflared build for ${process.platform}`);
}

/** Downloads Cloudflare's latest release into ~/.faustian/bin and returns its path. */
async function install(log) {
  const name = assetName();
  const headers = { 'User-Agent': 'Faustian', Accept: 'application/vnd.github+json' };
  const release = await (await fetch(RELEASES, { headers, signal: AbortSignal.timeout(20000) })).json();
  const asset = (release.assets || []).find((a) => a.name === name);
  if (!asset) { throw new Error(`cloudflared ${release.tag_name || ''} has no ${name}`); }
  const listed = new RegExp(`^${name.replace(/[.]/g, '\\.')}:\\s*([0-9a-f]{64})\\s*$`, 'm').exec(release.body || '');
  if (!listed) { throw new Error(`no checksum for ${name} in the release notes`); }
  const response = await fetch(asset.browser_download_url, { headers: { 'User-Agent': 'Faustian' }, signal: AbortSignal.timeout(180000) });
  if (!response.ok) { throw new Error(`download failed: ${response.status}`); }
  const bytes = Buffer.from(await response.arrayBuffer());
  const sum = crypto.createHash('sha256').update(bytes).digest('hex');
  if (sum !== listed[1] || (asset.digest && asset.digest !== `sha256:${sum}`)) { throw new Error('the download does not match its published checksum'); }
  fs.mkdirSync(BIN_DIR, { recursive: true, mode: 0o700 });
  const temp = path.join(BIN_DIR, `.cloudflared-${process.pid}`);
  if (name.endsWith('.tgz')) {
    const archive = `${temp}.tgz`;
    fs.writeFileSync(archive, bytes, { mode: 0o600 });
    fs.mkdirSync(temp, { recursive: true });
    execFileSync('tar', ['-xzf', archive, '-C', temp]);
    fs.renameSync(path.join(temp, 'cloudflared'), OWN);
    fs.rmSync(temp, { recursive: true, force: true });
    fs.rmSync(archive, { force: true });
  } else {
    fs.writeFileSync(temp, bytes, { mode: 0o700 });
    fs.renameSync(temp, OWN);
  }
  fs.chmodSync(OWN, 0o755);
  log('cloudflared installed', { version: release.tag_name, file: OWN });
  return OWN;
}

/**
 * Runs a tunnel and keeps it running: restarts with growing pauses when it exits.
 * `kind` is 'quick' (address read from its output) or 'named' (token and hostname from the user).
 * Calls `update({ state, url, error })` as it goes; returns `{ stop }`.
 */
function tunnel(kind, { port, token, hostname, update, log, allowInstall = true }) {
  let child = null;
  let stopped = false;
  let pause = 2000;
  let timer = null;

  const run = async () => {
    if (stopped) { return; }
    let binary = find();
    if (!binary) {
      if (!allowInstall) { update({ state: 'failed', error: 'cloudflared is not installed' }); return; }
      update({ state: 'installing' });
      try { binary = await install(log); } catch (err) { update({ state: 'failed', error: `installing cloudflared: ${err.message}` }); return; }
    }
    if (stopped) { return; }
    update({ state: 'starting' });
    const args = kind === 'quick'
      ? ['tunnel', '--no-autoupdate', '--url', `http://127.0.0.1:${port}`]
      : ['tunnel', '--no-autoupdate', 'run'];
    // The named tunnel's token goes in the environment, not on the command line, where any process could read it.
    const env = kind === 'named' ? { ...process.env, TUNNEL_TOKEN: token } : process.env;
    child = spawn(binary, args, { env, stdio: ['ignore', 'pipe', 'pipe'] });
    const started = Date.now();
    let ready = false;
    const read = (chunk) => {
      const text = chunk.toString();
      if (kind === 'quick') {
        const found = /https:\/\/[a-z0-9-]+\.trycloudflare\.com/.exec(text);
        if (found && !ready) { ready = true; pause = 2000; update({ state: 'ready', url: found[0] }); }
      } else if (!ready && /Registered tunnel connection/i.test(text)) {
        ready = true; pause = 2000; update({ state: 'ready', url: `https://${hostname}` });
      }
    };
    child.stdout.on('data', read);
    child.stderr.on('data', read);
    child.on('error', (err) => update({ state: 'failed', error: err.message }));
    child.on('exit', (code) => {
      child = null;
      if (stopped) { return; }
      log('tunnel exited', { kind, code, ranFor: Date.now() - started });
      update({ state: 'starting', error: `cloudflared exited (${code}); restarting` });
      timer = setTimeout(run, pause);
      pause = Math.min(pause * 2, 60000);
    });
  };
  run();
  return {
    stop() {
      stopped = true;
      clearTimeout(timer);
      if (child) { child.kill('SIGTERM'); child = null; }
      update({ state: 'off' });
    },
  };
}

module.exports = { find, install, tunnel, assetName };
