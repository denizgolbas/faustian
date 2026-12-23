// Cloudflare tunnels for phone access: finds `cloudflared` or installs it in ~/.faustian/bin
// (Cloudflare's own release, checked against GitHub's digest, the checksum in its release notes and
// Cloudflare's code signature: codesign on macOS, Authenticode on Windows),
// and runs a quick tunnel (a random trycloudflare.com address, no account) or a named tunnel
// (the user's own hostname, from a token). The tunnels only forward to the hub's local port.
const fs = require('fs');
const os = require('os');
const path = require('path');
const crypto = require('crypto');
const { spawn, spawnSync, execFileSync } = require('child_process');
const platform = require('../../platform');

const BIN_DIR = path.join(os.homedir(), '.faustian', 'bin');
const WIN = process.platform === 'win32';
const OWN = path.join(BIN_DIR, WIN ? 'cloudflared.exe' : 'cloudflared');
const RELEASES = 'https://api.github.com/repos/cloudflare/cloudflared/releases/latest';

function find() {
  if (WIN) { return platform.which('cloudflared', [...platform.searchPath(), BIN_DIR]); }
  const dirs = [...String(process.env.PATH || '').split(':'), '/opt/homebrew/bin', '/usr/local/bin', '/usr/bin', BIN_DIR];
  for (const dir of dirs) {
    const file = path.join(dir, 'cloudflared');
    try { fs.accessSync(file, fs.constants.X_OK); return file; } catch { /* next */ }
  }
  return null;
}

/** The release file for this machine, by the names Cloudflare uses. */
function assetName() {
  // No Windows build for ARM: the x64 one runs there under emulation.
  if (process.platform === 'win32') { return `cloudflared-windows-${process.arch === 'ia32' ? '386' : 'amd64'}.exe`; }
  const arch = { arm64: 'arm64', x64: 'amd64' }[process.arch];
  if (!arch) { throw new Error(`no cloudflared build for ${process.arch}`); }
  if (process.platform === 'darwin') { return `cloudflared-darwin-${arch}.tgz`; }
  if (process.platform === 'linux') { return `cloudflared-linux-${arch}`; }
  throw new Error(`no cloudflared build for ${process.platform}`);
}

/** On macOS the program must carry Cloudflare's own valid signature. */
const CLOUDFLARE_TEAM = '68WVV388M8';
function checkSignature(file) {
  const verify = spawnSync('codesign', ['--verify', '--strict', file], { encoding: 'utf8' });
  if (verify.status !== 0) { throw new Error('cloudflared is not validly signed'); }
  const info = spawnSync('codesign', ['-dv', file], { encoding: 'utf8' }).stderr || '';
  if (!new RegExp(`^TeamIdentifier=${CLOUDFLARE_TEAM}$`, 'm').test(info)) { throw new Error('cloudflared is not signed by Cloudflare'); }
}

/** On Windows its Authenticode signature must be valid and Cloudflare's. */
function checkWindowsSignature(file) {
  const script = '$s = Get-AuthenticodeSignature -LiteralPath $env:FAUSTIAN_FILE; "$($s.Status)|$($s.SignerCertificate.Subject)"';
  const out = spawnSync('powershell.exe', ['-NoLogo', '-NoProfile', '-NonInteractive', '-Command', script], { encoding: 'utf8', env: { ...process.env, FAUSTIAN_FILE: file }, windowsHide: true, timeout: 60000 });
  const [status, subject] = String(out.stdout || '').trim().split('|');
  if (status !== 'Valid') { throw new Error(`cloudflared's signature is not valid (${status || out.error || 'unknown'})`); }
  // .NET quotes a value with a comma in it: O="Cloudflare, Inc.".
  if (!/\bO="?Cloudflare,? Inc\.?"?(,|$)/i.test(subject || '')) { throw new Error(`cloudflared is not signed by Cloudflare (${subject || 'no signer'})`); }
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
  const sha = (data) => crypto.createHash('sha256').update(data).digest('hex');
  // GitHub's digest covers the file as downloaded; the release notes list the file itself for
  // plain binaries, and the program inside for the macOS archives.
  if (asset.digest && asset.digest !== `sha256:${sha(bytes)}`) { throw new Error('the download does not match its GitHub digest'); }
  fs.mkdirSync(BIN_DIR, { recursive: true, mode: 0o700 });
  const temp = path.join(BIN_DIR, `.cloudflared-${process.pid}`);
  let binary = temp;
  try {
    if (name.endsWith('.tgz')) {
      const archive = `${temp}.tgz`;
      fs.writeFileSync(archive, bytes, { mode: 0o600 });
      fs.mkdirSync(temp, { recursive: true });
      try { execFileSync('tar', ['-xzf', archive, '-C', temp]); } finally { fs.rmSync(archive, { force: true }); }
      binary = path.join(temp, 'cloudflared');
    } else {
      // A Windows program needs its extension to be run, and to be checked as one.
      binary = WIN ? `${temp}.exe` : temp;
      fs.writeFileSync(binary, bytes, { mode: 0o700 });
    }
    if (sha(fs.readFileSync(binary)) !== listed[1] && sha(bytes) !== listed[1]) { throw new Error('the download does not match the checksum in its release notes'); }
    if (process.platform === 'darwin') { checkSignature(binary); }
    if (WIN) { checkWindowsSignature(binary); }
    fs.chmodSync(binary, 0o755);
    fs.renameSync(binary, OWN);
  } finally {
    fs.rmSync(temp, { recursive: true, force: true });
    if (WIN) { fs.rmSync(`${temp}.exe`, { force: true }); }
  }
  log('cloudflared installed', { version: release.tag_name, file: OWN });
  return OWN;
}

/**
 * Asks Cloudflare's DNS over HTTPS whether a name has an address: true, false ("no such name" or
 * no address), or null when it could not be asked. Not the computer's own resolver: asked too
 * early it remembers "no such name" for a minute (and so the phone, if it asks the same one).
 */
async function published(host) {
  try {
    const response = await fetch(`https://cloudflare-dns.com/dns-query?name=${encodeURIComponent(host)}&type=A`, { headers: { Accept: 'application/dns-json' }, signal: AbortSignal.timeout(5000) });
    if (!response.ok) { return null; }
    const answer = await response.json();
    return !!(answer && Array.isArray(answer.Answer) && answer.Answer.some((r) => r.type === 1));
  } catch { return null; }
}

/**
 * A quick tunnel prints its address before the name resolves: some 20-30 s before as a rule, and
 * minutes before when Cloudflare is slow. Until then the address reaches nothing, so it is given
 * out only once the name resolves. Asks `lookup` every `every` ms while `alive()` holds; calls
 * `waiting()` once when `sayAfter` ms passed without the name. Resolves 'yes' when the name has an
 * address; 'no' when `within` ms passed and it still has none (Cloudflare never published this
 * tunnel); 'unknown' when nothing could be asked for `blindFor` ms (the address may well work);
 * null when the tunnel ended meanwhile.
 */
async function whenResolvable(url, alive, { within = 2 * 60 * 1000, every = 2000, blindFor = 90000, sayAfter = 30000, lookup = published, waiting = null } = {}) {
  const host = new URL(url).hostname;
  const started = Date.now();
  let heard = started;
  let said = false;
  while (alive()) {
    const answer = await lookup(host);
    if (!alive()) { return null; }
    if (answer === true) { return 'yes'; }
    const now = Date.now();
    if (answer === false) { heard = now; } else if (now - heard >= blindFor) { return 'unknown'; }
    if (now - started >= within) { return 'no'; }
    if (!said && waiting && now - started >= sayAfter) { said = true; waiting(); }
    await new Promise((resolve) => setTimeout(resolve, every));
  }
  return null;
}

/**
 * How many connections to Cloudflare the tunnel holds, by cloudflared's own word (its metrics
 * server's /ready); null when it cannot be asked.
 */
async function connections(metrics) {
  try {
    const response = await fetch(`http://${metrics}/ready`, { signal: AbortSignal.timeout(4000) });
    const body = await response.json();
    return Number(body.readyConnections) || 0;
  } catch { return null; }
}

/** What the phone access panel says while a new tunnel is tried after one that was never published. */
const NOT_PUBLISHED = 'Cloudflare did not publish the tunnel\'s address; trying a new one';
/** ...while a tunnel's address is waited for. */
const NOT_YET = 'waiting for Cloudflare to publish the tunnel\'s address';
/** ...and while Cloudflare refuses new quick tunnels from this network. */
const REFUSED = 'Cloudflare refuses new quick tunnels from this network for now (too many were opened); trying again later';

/**
 * Runs a tunnel and keeps it running: restarts with growing pauses when it exits, and when it has
 * lost Cloudflare for good. cloudflared keeps running after the computer slept or changed network,
 * and a quick tunnel that was away too long is never taken back: the process stays, with no
 * connection, and the address answers nothing. So its connections are asked every `checkEvery` ms,
 * and after `deadAfter` readings in a row with none it is ended, which starts a new one (a quick
 * tunnel then has a new address). A quick tunnel whose address Cloudflare never publishes is ended
 * the same way (`resolve`: whenResolvable's options), and the next one is tried after `retryPause` ms;
 * when Cloudflare refuses to make one (429) the next try waits `slowPause` ms (doubling up to `slowMax`).
 * `kind` is 'quick' (address read from its output) or 'named' (token and hostname from the user).
 * Calls `update({ state, url, error })` as it goes; returns `{ stop }`.
 */
function tunnel(kind, { port, token, hostname, update, log, allowInstall = true, checkEvery = 30000, deadAfter = 4, resolve = {}, retryPause = 10000, slowPause = 5 * 60 * 1000, slowMax = 30 * 60 * 1000 }) {
  let child = null;
  let stopped = false;
  let pause = 2000;
  let timer = null;
  let watch = null;
  /** Set when a tunnel was ended because its address was never published. */
  let unpublished = false;
  /** Set when Cloudflare refused to make the quick tunnel (429: too many from this network). */
  let refused = false;
  // After a refusal the next try waits minutes, not seconds: Cloudflare counts the quick tunnels a
  // network asks for, and asking again at once keeps it refusing. An address that was never
  // published is not a refusal: a new tunnel is asked for after `retryPause` ms (a refusal then
  // still brings the long pause).
  let slow = slowPause;

  const run = async () => {
    if (stopped) { return; }
    let binary = find();
    if (!binary) {
      if (!allowInstall) { update({ state: 'failed', error: 'cloudflared is not installed' }); return; }
      update({ state: 'installing' });
      try { binary = await install(log); } catch (err) { log('cloudflared install failed', { error: err.message }); update({ state: 'failed', error: `installing cloudflared: ${err.message}` }); return; }
    }
    if (stopped) { return; }
    update({ state: 'starting' });
    const args = kind === 'quick'
      ? ['tunnel', '--no-autoupdate', '--url', `http://127.0.0.1:${port}`]
      : ['tunnel', '--no-autoupdate', 'run'];
    // The named tunnel's token goes in the environment, not on the command line, where any process could read it.
    const env = kind === 'named' ? { ...process.env, TUNNEL_TOKEN: token } : process.env;
    child = spawn(binary, args, { env, stdio: ['ignore', 'pipe', 'pipe'], windowsHide: true });
    const me = child;
    const started = Date.now();
    let ready = false;
    let metrics = '';
    let none = 0;
    clearInterval(watch);
    watch = setInterval(async () => {
      if (child !== me || !ready || !metrics) { return; }
      const count = await connections(metrics);
      if (child !== me) { return; }
      // No answer says nothing about the tunnel; only cloudflared saying "none" counts.
      none = count === 0 ? none + 1 : 0;
      if (none >= deadAfter) {
        log('tunnel lost its connection; restarting', { kind, ranFor: Date.now() - started });
        none = 0;
        me.kill('SIGTERM');
      }
    }, checkEvery);
    const read = (chunk) => {
      const text = chunk.toString();
      const at = /Starting metrics server on (\S+?)\/metrics/.exec(text);
      if (at) { metrics = at[1]; }
      if (kind === 'quick') {
        if (/provisioning failed with status 429/i.test(text)) { refused = true; }
        const found = /https:\/\/[a-z0-9-]+\.trycloudflare\.com/.exec(text);
        if (found && !ready) {
          ready = true;
          whenResolvable(found[0], () => child === me, { ...resolve, waiting: () => update({ state: 'starting', error: NOT_YET }) }).then((how) => {
            if (how === null) { return; }
            if (how !== 'no') { pause = 2000; slow = slowPause; update({ state: 'ready', url: found[0] }); return; }
            // Cloudflare never published this tunnel: its address reaches nothing, and a QR code
            // of it would only fail on the phone. It is ended, which starts one with a new address.
            log('tunnel address was not published; starting a new one', { kind, ranFor: Date.now() - started });
            unpublished = true;
            me.kill('SIGTERM');
          });
        }
      } else if (!ready && /Registered tunnel connection/i.test(text)) {
        ready = true; pause = 2000; update({ state: 'ready', url: `https://${hostname}` });
      }
    };
    child.stdout.on('data', read);
    child.stderr.on('data', read);
    child.on('error', (err) => update({ state: 'failed', error: err.message }));
    child.on('exit', (code) => {
      if (child === me) { child = null; }
      if (stopped) { return; }
      log('tunnel exited', { kind, code, ranFor: Date.now() - started });
      if (refused || unpublished) {
        if (refused) { log('cloudflare refused a quick tunnel (429)', { nextTryIn: slow }); }
        update({ state: 'starting', error: refused ? REFUSED : NOT_PUBLISHED });
        const wait = refused ? slow : retryPause;
        if (refused) { slow = Math.min(slow * 2, slowMax); }
        refused = false;
        unpublished = false;
        timer = setTimeout(run, wait);
        return;
      }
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
      clearInterval(watch);
      if (child) { child.kill('SIGTERM'); child = null; }
      update({ state: 'off' });
    },
  };
}

module.exports = { find, install, tunnel, assetName, whenResolvable, NOT_PUBLISHED, NOT_YET, REFUSED };
