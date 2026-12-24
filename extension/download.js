// Downloading an update (macupdate.js, winupdate.js). A release file is some hundred megabytes and a
// link can be slow (a few hundred KB/s) or drop, so the file is not held in memory and has no total
// time limit:
// - it is streamed to `<file>.part` and renamed to `file` once it is whole and checked;
// - a download is given up only when no byte has come for `stallMs` (a stall), and then tried again;
// - after a drop or a stall it goes on where it stopped (an HTTP Range request on the same file).
//   GitHub's release files redirect to a CDN that answers ranges; a server that answers a range with
//   the whole file (200) is read from the start again;
// - a few tries in a row that bring nothing new give up, with a growing wait between them;
// - what has come is said as it comes (onProgress): bytes, total, speed, time left;
// - when it is whole its size must be the release's, and its SHA-256 the one the release gives
//   (checksumFor: the `<name>.sha256` file the release workflow publishes, or GitHub's own digest).
// A cancelled download keeps its `.part`, so the next one goes on from there.
const fs = require('fs');
const os = require('os');
const path = require('path');
const crypto = require('crypto');

/** How long nothing may come before a download is given up and tried again (30 s). */
const STALL = 30 * 1000;
const RETRIES = 5;
const PROGRESS_EVERY = 500;

/** Where updates are downloaded: one folder, so that a download cut short goes on the next time. */
const downloadDir = () => path.join(os.tmpdir(), 'faustian-update-download');

class Cancelled extends Error {
  constructor() { super('the download was cancelled'); this.cancelled = true; }
}

/** A Content-Range header (`bytes 100-199/1000`, or a star for the range with a 416), read. */
function contentRange(header) {
  const m = /^bytes\s+(?:(\d+)-(\d+)|\*)\/(\d+|\*)$/i.exec(String(header || '').trim());
  if (!m) { return null; }
  return { start: m[1] === undefined ? null : Number(m[1]), end: m[2] === undefined ? null : Number(m[2]), total: m[3] === '*' ? 0 : Number(m[3]) };
}

/** Bytes per second over the last few seconds (a steady figure, not the last chunk's); 0 when nothing came lately. */
function speedMeter(windowMs = 8000, now = Date.now) {
  const samples = [];
  let started = 0;
  const trim = (t) => { while (samples.length && t - samples[0][0] > windowMs) { samples.shift(); } };
  return {
    add(bytes) {
      const t = now();
      if (!started) { started = t; }
      samples.push([t, bytes]);
      trim(t);
    },
    rate() {
      const t = now();
      trim(t);
      if (samples.length < 2 || t - started < 750) { return 0; }
      // The oldest sample's bytes came before its time, so they are left out with it.
      return samples.slice(1).reduce((n, [, b]) => n + b, 0) / ((t - samples[0][0]) / 1000);
    },
    reset() { samples.length = 0; started = 0; },
  };
}

/** A wait that a cancel ends early. */
function wait(ms, signal) {
  return new Promise((resolve, reject) => {
    if (signal && signal.aborted) { reject(new Cancelled()); return; }
    const done = () => { clearTimeout(timer); if (signal) { signal.removeEventListener('abort', stop); } };
    const stop = () => { done(); reject(new Cancelled()); };
    const timer = setTimeout(() => { done(); resolve(); }, ms);
    if (signal) { signal.addEventListener('abort', stop, { once: true }); }
  });
}

const sizeOf = (file) => { try { return fs.statSync(file).size; } catch { return -1; } };

/** The SHA-256 of a file, as hex. */
function hashFile(file) {
  return new Promise((resolve, reject) => {
    const hash = crypto.createHash('sha256');
    fs.createReadStream(file).on('error', reject).on('data', (d) => hash.update(d)).on('end', () => resolve(hash.digest('hex')));
  });
}

/**
 * The SHA-256 a release gives for `asset`, as hex, or '' when it gives none: the `<name>.sha256`
 * file beside it (written by the release workflow, `<hex>  <name>`), else GitHub's own digest of
 * the asset (`sha256:<hex>`, in the API's answer for releases uploaded since mid-2025).
 */
async function checksumFor(release, asset, { fetch: get = globalThis.fetch, signal, timeout = 60000 } = {}) {
  const digest = /^sha256:([0-9a-f]{64})$/i.exec(String(asset.digest || ''));
  const side = (release.assets || []).find((a) => a.name === `${asset.name}.sha256`);
  if (side) {
    try {
      const signals = [AbortSignal.timeout(timeout), signal].filter(Boolean);
      const response = await get(side.browser_download_url, { headers: { 'User-Agent': 'Faustian' }, signal: signals.length > 1 && AbortSignal.any ? AbortSignal.any(signals) : signals[0] });
      if (!response.ok) { throw new Error(`${response.status}`); }
      const found = /\b([0-9a-f]{64})\b/i.exec(await response.text());
      if (!found) { throw new Error('no checksum in it'); }
      return found[1].toLowerCase();
    } catch (error) {
      if (signal && signal.aborted) { throw new Cancelled(); }
      if (digest) { return digest[1].toLowerCase(); }
      throw new Error(`the checksum file ${side.name} could not be read (${error.message})`);
    }
  }
  return digest ? digest[1].toLowerCase() : '';
}

/**
 * Downloads `url` to `file` (see the top of this file).
 * @param {string} url
 * @param {string} file
 * @param {{
 *   size?: number, sha256?: string, signal?: AbortSignal, stallMs?: number, retries?: number,
 *   backoff?: (n: number) => number, every?: number, fetch?: typeof fetch,
 *   onProgress?: (p: {state: 'downloading'|'retrying'|'verifying', received: number, total: number, speed: number, eta: number|null, retry?: number, wait?: number, error?: string}) => void,
 *   log?: (what: string, data?: object) => void,
 * }} [options] `size` is the release's size of the file (0: unknown), `sha256` its checksum ('' none).
 * @returns {Promise<{file: string, size: number, restarts: number, resumes: number}>}
 */
async function download(url, file, options = {}) {
  const {
    size: expected = 0, sha256 = '', signal, stallMs = STALL, retries = RETRIES, every = PROGRESS_EVERY,
    backoff = (n) => Math.min(30000, 2000 * 2 ** n), fetch: get = globalThis.fetch, onProgress = () => {}, log = () => {},
  } = options;
  const part = `${file}.part`;
  fs.mkdirSync(path.dirname(file), { recursive: true });
  const check = async () => {
    if (!sha256) { return true; }
    onProgress({ state: 'verifying', received: expected, total: expected, speed: 0, eta: 0 });
    return (await hashFile(file)) === sha256.toLowerCase();
  };
  // Whole from an earlier time (the update was stopped after the download): kept when it checks out.
  if (expected > 0 && sizeOf(file) === expected && await check()) { return { file, size: expected, restarts: 0, resumes: 0 }; }
  fs.rmSync(file, { force: true });

  let have = Math.max(0, sizeOf(part));
  if (expected > 0 && have > expected) { fs.rmSync(part, { force: true }); have = 0; }
  let total = expected;
  let restarts = 0;
  let resumes = 0;
  let failures = 0;
  const meter = speedMeter();
  let said = 0;
  const say = (force) => {
    const t = Date.now();
    if (!force && t - said < every) { return; }
    said = t;
    const speed = meter.rate();
    onProgress({ state: 'downloading', received: have, total, speed, eta: total && speed > 0 ? Math.max(0, (total - have) / speed) : null });
  };
  if (have > 0) { log('update download goes on', { from: have }); }

  /** One request: what it brings is added to `.part`. Returns when the file is whole. */
  const attempt = async () => {
    const ctl = new AbortController();
    let stalled = false;
    let timer = null;
    const arm = () => { clearTimeout(timer); timer = setTimeout(() => { stalled = true; ctl.abort(); }, stallMs); };
    const cancel = () => ctl.abort();
    if (signal) { signal.addEventListener('abort', cancel, { once: true }); }
    let fh = null;
    try {
      arm();
      const headers = { 'User-Agent': 'Faustian', 'Accept-Encoding': 'identity' };
      const from = have;
      if (from > 0) { headers.Range = `bytes=${from}-`; }
      const response = await get(url, { headers, signal: ctl.signal, redirect: 'follow' });
      arm();
      const range = contentRange(response.headers.get('content-range'));
      if (from > 0 && response.status === 416) {
        try { await response.body?.cancel(); } catch { /* nothing to read */ }
        // Asked from the end: the file was already whole.
        if (range && range.total === from && (!expected || expected === from)) { total = from; return; }
        log('update download starts over: the range was refused', { from });
        fs.rmSync(part, { force: true }); have = 0; restarts++;
        throw Object.assign(new Error('the server refused to go on from where the download stopped'), { quiet: true });
      }
      if (!response.ok) {
        try { await response.body?.cancel(); } catch { /* nothing to read */ }
        const status = response.status;
        throw Object.assign(new Error(`download failed: ${status}`), { fatal: status >= 400 && status < 500 && ![408, 425, 429].includes(status) });
      }
      let append = false;
      if (from > 0 && response.status === 206) {
        if (!range || range.start !== from) {
          try { await response.body?.cancel(); } catch { /* not read */ }
          log('update download starts over: the server sent another part', { from, range: response.headers.get('content-range') });
          fs.rmSync(part, { force: true }); have = 0; restarts++;
          throw Object.assign(new Error('the server sent another part of the file'), { quiet: true });
        }
        append = true;
        if (range.total) { total = range.total; }
        resumes++;
      } else {
        // The whole file, from the start (a server that does not answer ranges says 200).
        if (from > 0) { log('update download starts over: the server sent the whole file', { from, status: response.status }); restarts++; }
        have = 0;
        const length = Number(response.headers.get('content-length')) || 0;
        if (length) { total = length; }
      }
      if (expected && total && total !== expected) {
        throw Object.assign(new Error(`the server offers ${total} bytes, the release says ${expected}`), { fatal: true });
      }
      fh = await fs.promises.open(part, append ? 'a' : 'w');
      say(true);
      for await (const chunk of response.body) {
        arm();
        await fh.write(chunk);
        have += chunk.length;
        failures = 0;
        meter.add(chunk.length);
        if (total && have > total) { throw Object.assign(new Error('the server sent more than the file holds'), { restart: true }); }
        say(false);
      }
      if (total && have < total) { throw new Error('the connection closed before the end'); }
      if (!total) { total = have; }
    } catch (error) {
      if (signal && signal.aborted) { throw new Cancelled(); }
      if (stalled) { throw new Error(`nothing came for ${Math.round(stallMs / 1000)} s`); }
      throw error;
    } finally {
      clearTimeout(timer);
      if (signal) { signal.removeEventListener('abort', cancel); }
      if (fh) { await fh.close().catch(() => {}); }
    }
  };

  for (;;) {
    if (signal && signal.aborted) { throw new Cancelled(); }
    if (total && have === total) { break; }
    try {
      await attempt();
      break;
    } catch (error) {
      if (error.cancelled || error.fatal) { throw error; }
      if (error.restart) { fs.rmSync(part, { force: true }); have = 0; restarts++; }
      if (error.quiet) { continue; }
      failures++;
      if (failures > retries) { throw new Error(`download failed after ${retries} tries: ${error.message}`); }
      const pause = backoff(failures - 1);
      log('update download retry', { error: error.message, have, total, retry: failures, wait: pause });
      meter.reset();
      onProgress({ state: 'retrying', received: have, total, speed: 0, eta: null, retry: failures, wait: pause, error: error.message });
      await wait(pause, signal);
    }
  }
  say(true);
  if (expected && have !== expected) { fs.rmSync(part, { force: true }); throw new Error(`the download is ${have} bytes, the release says ${expected}`); }
  fs.renameSync(part, file);
  if (!await check()) { fs.rmSync(file, { force: true }); throw new Error('the download does not match the release\'s checksum'); }
  return { file, size: have, restarts, resumes };
}

/**
 * Downloads a release file for an update into downloadDir() (what other releases left there goes),
 * checked against the release's size and checksum.
 * @returns {Promise<string>} the file
 */
async function fetchAsset(release, asset, options = {}) {
  const dir = options.dir || downloadDir();
  fs.mkdirSync(dir, { recursive: true });
  for (const f of fs.readdirSync(dir)) { if (f !== asset.name && f !== `${asset.name}.part`) { fs.rmSync(path.join(dir, f), { recursive: true, force: true }); } }
  const sha256 = await checksumFor(release, asset, options);
  const file = path.join(dir, asset.name);
  await download(asset.browser_download_url, file, { ...options, size: Number(asset.size) || 0, sha256 });
  return file;
}

module.exports = { download, fetchAsset, checksumFor, hashFile, contentRange, speedMeter, downloadDir, Cancelled, STALL };
