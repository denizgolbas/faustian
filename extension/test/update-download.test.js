// Downloading an update (download.js) and showing it (updateprogress.js, updates.js's installer, the
// shell's bell and Ayarlar). A local HTTP server stands in for GitHub: the release file's address
// redirects to a "CDN" that serves a made-up zip slowly, can drop the connection midway, stall,
// answer ranges or not, and fail. Tried: the progress as it comes, going on after a drop (Range),
// starting over when ranges are not answered, a stall given up and tried again, a slow but steady
// download with no total time limit, giving up after the tries, the size and SHA-256 checks, a
// cancel that keeps what came, and a second "Kur ve yeniden başlat" that starts no second download.
// Run: node test/update-download.test.js
const fs = require('fs');
const os = require('os');
const path = require('path');
const http = require('http');
const crypto = require('crypto');
const Module = require('module');

let failed = 0;
const check = (name, ok, extra) => { if (!ok) { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : (extra === undefined ? '' : JSON.stringify(extra))); };
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

// ------------------------------------------------------------ the editor's API, stood in for
const ed = { progress: [], messages: [], ran: [], items: [], cancel: null };
const vscodeFake = {
  ProgressLocation: { Notification: 15 },
  StatusBarAlignment: { Left: 1, Right: 2 },
  window: {
    withProgress: async (opts, task) => {
      const listeners = [];
      ed.cancel = () => { for (const fn of listeners) { fn(); } };
      ed.progressOptions = opts;
      return task({ report: (r) => ed.progress.push(r) }, { onCancellationRequested: (fn) => { listeners.push(fn); return { dispose() {} }; } });
    },
    createStatusBarItem: () => { const it = { text: '', tooltip: '', command: '', shown: false, texts: [], show() { it.shown = true; it.texts.push(it.text); }, hide() { it.shown = false; }, dispose() { it.disposed = true; } }; ed.items.push(it); return it; },
    showInformationMessage: async (m) => { ed.messages.push(['info', m]); return undefined; },
    showWarningMessage: async (m) => { ed.messages.push(['warning', m]); return undefined; },
  },
  commands: { registerCommand: () => ({ dispose() {} }), executeCommand: async (id) => { ed.ran.push(id); } },
  workspace: { getConfiguration: () => ({ get: (k, d) => d, update: async () => {} }) },
  env: { appRoot: '/nowhere', language: 'tr', openExternal: async () => {} },
  Uri: { parse: (s) => s },
};
const FAKE = path.join(__dirname, '__vscode_update_download__.js');
const resolve = Module._resolveFilename;
Module._resolveFilename = function (request, ...rest) { return request === 'vscode' ? FAKE : resolve.call(this, request, ...rest); };
require.cache[FAKE] = { id: FAKE, filename: FAKE, loaded: true, exports: vscodeFake };

const dl = require('../download');
const progress = require('../updateprogress');
const i18n = require('../i18n');

// ------------------------------------------------------------ the stand-in release server
const SIZE = 600 * 1024;
const BODY = crypto.randomBytes(SIZE);
const SHA = crypto.createHash('sha256').update(BODY).digest('hex');

/**
 * How the CDN behaves: `chunk` bytes every `every` ms; `ranges` answered or not; the first `drops`
 * requests are cut after `dropAt` bytes, the first `stalls` ones stop sending after `stallAt`;
 * `status` answers every request with that code instead.
 */
let how = {};
let seen = [];
const server = http.createServer((req, res) => {
  const url = new URL(req.url, 'http://x');
  if (url.pathname === '/releases/download/Faustian-darwin-arm64.zip') { res.writeHead(302, { Location: '/cdn/Faustian-darwin-arm64.zip?sig=1' }); res.end(); return; }
  if (url.pathname === '/releases/download/Faustian-darwin-arm64.zip.sha256') { res.end(`${how.sha || SHA}  Faustian-darwin-arm64.zip\n`); return; }
  if (url.pathname !== '/cdn/Faustian-darwin-arm64.zip') { res.writeHead(404); res.end(); return; }
  const n = seen.length;
  seen.push({ range: req.headers.range || '', at: Date.now() });
  if (how.status) { res.writeHead(how.status); res.end('nope'); return; }
  let start = 0;
  const m = /^bytes=(\d+)-$/.exec(req.headers.range || '');
  if (m && how.ranges !== false) {
    start = Number(m[1]);
    if (start >= SIZE) { res.writeHead(416, { 'Content-Range': `bytes */${SIZE}` }); res.end(); return; }
    res.writeHead(206, { 'Content-Length': SIZE - start, 'Content-Range': `bytes ${start}-${SIZE - 1}/${SIZE}`, 'Accept-Ranges': 'bytes' });
  } else {
    res.writeHead(200, { 'Content-Length': SIZE, ...(how.ranges === false ? {} : { 'Accept-Ranges': 'bytes' }) });
  }
  const chunk = how.chunk || 32 * 1024;
  const dropAt = n < (how.drops || 0) ? how.dropAt : Infinity;
  const stallAt = n < (how.stalls || 0) ? how.stallAt : Infinity;
  let at = start;
  let sent = 0;
  const timer = setInterval(() => {
    if (res.destroyed) { clearInterval(timer); return; }
    if (sent >= stallAt) { return; }
    if (sent >= dropAt) { clearInterval(timer); req.socket.destroy(); return; }
    const end = Math.min(SIZE, at + chunk);
    res.write(BODY.subarray(at, end));
    sent += end - at;
    at = end;
    if (at >= SIZE) { clearInterval(timer); res.end(); }
  }, how.every || 5);
  res.on('close', () => clearInterval(timer));
});

const root = fs.mkdtempSync(path.join(os.tmpdir(), 'faustian-update-download-test-'));
let base = '';
let caseNo = 0;
const fresh = (h) => { how = h; seen = []; const dir = path.join(root, `c${++caseNo}`); fs.mkdirSync(dir); return path.join(dir, 'Faustian-darwin-arm64.zip'); };
const same = (file) => { try { return fs.readFileSync(file).equals(BODY); } catch { return false; } };
const quick = { backoff: () => 20, every: 0 };

async function main() {
  await new Promise((r) => server.listen(0, '127.0.0.1', r));
  base = `http://127.0.0.1:${server.address().port}`;
  const url = `${base}/releases/download/Faustian-darwin-arm64.zip`;

  // ---- Content-Range and the figures
  {
    check('a Content-Range is read', JSON.stringify(dl.contentRange('bytes 100-199/1000')) === JSON.stringify({ start: 100, end: 199, total: 1000 }));
    check('a 416 Content-Range gives the total', dl.contentRange('bytes */1000').total === 1000 && dl.contentRange('bytes */1000').start === null);
    check('a broken Content-Range is none', dl.contentRange('nonsense') === null && dl.contentRange('') === null);
    let t = 0;
    const meter = dl.speedMeter(8000, () => t);
    meter.add(0); t = 500; meter.add(100 * 1024);
    check('no speed before a second or so', meter.rate() === 0);
    for (let i = 0; i < 10; i++) { t += 1000; meter.add(350 * 1024); }
    check('the speed is the bytes of the last seconds', Math.abs(meter.rate() / 1024 - 350) < 40, meter.rate() / 1024);
    t += 20000;
    check('nothing lately: no speed', meter.rate() === 0);
    const s = { phase: 'downloading', version: '2.0.0-beta.21', received: 130 * 1024 * 1024, total: 209 * 1024 * 1024, speed: 350 * 1024, eta: 79 * 1024 / 350 };
    check('the line as the user reads it', progress.text(s, 'tr') === 'Faustian 2.0.0-beta.21 indiriliyor — 130 / 209 MB · 350 KB/sn · ~4 dk', progress.text(s, 'tr'));
    check('in English too', progress.text(s, 'en') === 'Downloading Faustian 2.0.0-beta.21 — 130 / 209 MB · 350 KB/s · ~4 min', progress.text(s, 'en'));
    check('the share done', progress.percent(s) === 62 && progress.percent({ ...s, total: 0 }) === null && progress.percent({ phase: 'verifying' }) === 100);
    check('a drop says it goes on', /bağlantı koptu, 4 sn sonra/.test(progress.text({ ...s, phase: 'retrying', wait: 4000 }, 'tr')));
    check('long times in hours', progress.eta(5000, 'tr') === '~1 sa 23 dk' && progress.eta(30, 'tr') === '~30 sn' && progress.eta(null) === '');
    check('fast links in MB/s', progress.rate(1.5 * 1024 * 1024, 'tr') === '1.5 MB/sn' && progress.rate(0) === '');
    // The shell registers its way before updates.js starts; the editor's list stays the last resort.
    const order = [];
    let drawn = true;
    const a = progress.addFocuser(async () => { order.push('shell'); return drawn; });
    const b = progress.addFocuser(async () => { order.push('editor'); return true; }, true);
    await progress.focus();
    check('in a drawn area the shell shows the progress, not the editor', order.join() === 'shell', order);
    order.length = 0; drawn = false;
    await progress.focus();
    check('elsewhere the editor\'s notifications show it', order.join() === 'shell,editor', order);
    a.dispose(); b.dispose();
  }

  // ---- A slow, steady download: progress as it comes, written to a file, no total time limit
  {
    const file = fresh({ chunk: 8 * 1024, every: 20 });
    const events = [];
    const started = Date.now();
    // A stall limit far below the whole download's time: only a pause that long would stop it.
    const r = await dl.download(url, file, { ...quick, size: SIZE, sha256: SHA, stallMs: 400, every: 100, onProgress: (p) => events.push({ ...p, t: Date.now() }) });
    const took = Date.now() - started;
    const down = events.filter((e) => e.state === 'downloading');
    check('a download longer than the stall limit ends well (no total limit)', same(file) && took > 1000, { took });
    check('progress came many times along the way', down.length >= 8, down.length);
    check('progress grows and ends at the whole', down.every((e, i) => i === 0 || e.received >= down[i - 1].received) && down[down.length - 1].received === SIZE);
    check('progress knows the total', down.every((e) => e.total === SIZE));
    check('progress gives a speed and a time left', down.some((e) => e.speed > 0 && e.eta > 0), down.slice(-3));
    check('progress comes no more often than asked', down.slice(1, -1).every((e, i) => e.t - down[i].t >= 90 || i === 0));
    check('the checksum was checked', events.some((e) => e.state === 'verifying'));
    check('nothing is left half way', !fs.existsSync(`${file}.part`) && r.size === SIZE && r.resumes === 0);
    check('the address redirected to the CDN was followed', seen.length === 1);
  }

  // ---- V2G-5: a link of 1 Mbit/s (125 KB/s): the progress shows from the first second, and nothing is given up
  {
    // 4 KB every 32 ms is 125 KB/s: the 600 KB file takes about five seconds.
    const file = fresh({ chunk: 4 * 1024, every: 32 });
    const events = [];
    const started = Date.now();
    const r = await dl.download(url, file, { ...quick, size: SIZE, sha256: SHA, every: 100, onProgress: (p) => events.push({ ...p, t: Date.now() - started }) });
    const down = events.filter((e) => e.state === 'downloading');
    const rate = SIZE / ((Date.now() - started) / 1000);
    check('throttled to 1 Mbit/s: the whole file comes, with the default stall limit', same(file) && r.size === SIZE && r.restarts === 0 && r.resumes === 0, { r });
    check('...and the test really was at about 1 Mbit/s', rate > 60 * 1024 && rate < 250 * 1024, Math.round(rate / 1024));
    check('...the first progress is there at once, with the total', down.length > 0 && down[0].t < 1000 && down[0].total === SIZE, down[0]);
    const early = down.filter((e) => e.t <= 1500);
    check('...within a second and a half it says how much has come', early.length >= 2 && early.some((e) => e.received > 0), early.length);
    check('...within a second and a half it gives the rate (about 125 KB/s) and a time left', early.some((e) => e.speed > 60 * 1024 && e.speed < 250 * 1024 && e.eta > 0), early.slice(-2));
    const last = down[down.length - 1];
    const text = progress.text({ phase: 'downloading', version: '2.0.0-beta.21', received: last.received, total: SIZE, speed: 125 * 1024, eta: 3 }, 'en');
    check('...the notice words it with MB and the rate', /MB/.test(text) && /KB\/(s|sn)/.test(text), text);
    check('...and the percent is known for the progress bar', progress.percent({ received: SIZE / 2, total: SIZE }) === 50);
  }

  // ---- V2G-5: the stall limit is 30 s (the real timer is shortened for the test, the value it was armed with is read)
  {
    check('the stall limit is 30 s', dl.STALL === 30000);
    const armed = [];
    const realSetTimeout = global.setTimeout;
    global.setTimeout = (fn, ms, ...rest) => { armed.push(ms); return realSetTimeout(fn, ms === 30000 ? 10 : ms, ...rest); };
    const hang = (u, o) => new Promise((resolve, reject) => { o.signal.addEventListener('abort', () => reject(Object.assign(new Error('aborted'), { name: 'AbortError' })), { once: true }); });
    let error = null;
    try { await dl.download('http://127.0.0.1:1/x.zip', path.join(root, 'stalled', 'x.zip'), { fetch: hang, retries: 0 }); } catch (e) { error = e; } finally { global.setTimeout = realSetTimeout; }
    check('a download that gets nothing for the default time is given up as a stall of 30 s', armed.includes(30000) && error && /nothing came for 30 s/.test(error.message), { armed: armed.slice(0, 5), error: error && error.message });
  }

  // ---- A drop midway: it goes on with a range on the same file
  {
    const file = fresh({ drops: 1, dropAt: 256 * 1024 });
    const events = [];
    const r = await dl.download(url, file, { ...quick, size: SIZE, onProgress: (p) => events.push(p) });
    check('after a drop the file is whole', same(file));
    check('the second request asks for the rest', seen.length === 2 && /^bytes=\d+-$/.test(seen[1].range) && Number(seen[1].range.slice(6, -1)) >= 200 * 1024, seen);
    check('it went on, it did not start over', r.resumes === 1 && r.restarts === 0, r);
    check('the drop was said, with the wait', events.some((e) => e.state === 'retrying' && e.retry === 1 && e.wait === 20));
    check('the range was kept through the redirect', seen[1].range !== '');
  }

  // ---- A server that does not answer ranges (200): read again from the start
  {
    const file = fresh({ drops: 1, dropAt: 256 * 1024, ranges: false });
    const r = await dl.download(url, file, { ...quick, size: SIZE });
    check('no range support: the file is still whole', same(file));
    check('no range support: it started over once', r.restarts === 1 && r.resumes === 0 && seen.length === 2, r);
  }

  // ---- A stall: given up after the stall limit and tried again from where it stopped
  {
    const file = fresh({ stalls: 1, stallAt: 192 * 1024 });
    const events = [];
    const started = Date.now();
    const r = await dl.download(url, file, { ...quick, size: SIZE, stallMs: 300, onProgress: (p) => events.push(p) });
    check('after a stall the file is whole', same(file));
    check('the stall was given up and said', events.some((e) => e.state === 'retrying' && /nothing came for/.test(e.error)), events.filter((e) => e.state === 'retrying'));
    check('the retry went on with a range', seen.length === 2 && seen[1].range.startsWith('bytes=') && r.resumes === 1, seen);
    check('it waited for the stall, not longer', Date.now() - started < 5000);
  }

  // ---- Giving up: a server that keeps failing, a missing file, a wrong size or checksum
  {
    const file = fresh({ status: 503 });
    let error = null;
    const events = [];
    try { await dl.download(url, file, { ...quick, size: SIZE, retries: 3, onProgress: (p) => events.push(p) }); } catch (e) { error = e; }
    check('a failing server is given up after the tries', error && /after 3 tries/.test(error.message) && seen.length === 4, { error: error && error.message, requests: seen.length });
    check('each try was said', events.filter((e) => e.state === 'retrying').length === 3);

    const file2 = fresh({ status: 404 });
    error = null;
    try { await dl.download(url, file2, { ...quick, size: SIZE }); } catch (e) { error = e; }
    check('a missing file is not tried again', error && /404/.test(error.message) && seen.length === 1);

    const file3 = fresh({});
    error = null;
    try { await dl.download(url, file3, { ...quick, size: SIZE + 1 }); } catch (e) { error = e; }
    check('a file of another size than the release says is refused', error && /bytes, the release says/.test(error.message) && !fs.existsSync(file3));

    const file4 = fresh({});
    error = null;
    try { await dl.download(url, file4, { ...quick, size: SIZE, sha256: 'ab'.repeat(32) }); } catch (e) { error = e; }
    check('a file that does not match the checksum is refused and removed', error && /checksum/.test(error.message) && !fs.existsSync(file4) && !fs.existsSync(`${file4}.part`));
  }

  // ---- The checksum the release gives
  {
    const asset = { name: 'Faustian-darwin-arm64.zip', size: SIZE, browser_download_url: url };
    const side = { name: 'Faustian-darwin-arm64.zip.sha256', browser_download_url: `${url}.sha256` };
    how = {};
    check('the .sha256 file beside the asset is read', await dl.checksumFor({ assets: [asset, side] }, asset) === SHA);
    check('else GitHub\'s digest of the asset', await dl.checksumFor({ assets: [asset] }, { ...asset, digest: `sha256:${'CD'.repeat(32)}` }) === 'cd'.repeat(32));
    check('none given: none checked', await dl.checksumFor({ assets: [asset] }, asset) === '');
    let error = null;
    try { await dl.checksumFor({ assets: [asset, { ...side, browser_download_url: `${base}/gone.sha256` }] }, asset); } catch (e) { error = e; }
    check('a checksum file that cannot be read stops the update', error && /could not be read/.test(error.message));
    const dir = path.join(root, 'assets');
    fs.mkdirSync(dir);
    fs.writeFileSync(path.join(dir, 'Faustian-old-darwin-arm64.zip.part'), 'left from another release');
    how = {}; seen = [];
    const got = await dl.fetchAsset({ assets: [asset, side] }, asset, { ...quick, dir });
    check('fetchAsset downloads and checks the release file', same(got) && path.dirname(got) === dir);
    check('what other releases left is cleared', fs.readdirSync(dir).join() === 'Faustian-darwin-arm64.zip');
    how = { sha: 'ef'.repeat(32) }; seen = [];
    fs.rmSync(got);
    error = null;
    try { await dl.fetchAsset({ assets: [asset, side] }, asset, { ...quick, dir }); } catch (e) { error = e; }
    check('fetchAsset refuses a file the .sha256 does not match', error && /checksum/.test(error.message));
  }

  // ---- Cancelled: stopped at once, what came is kept, the next download goes on from it
  {
    const file = fresh({ chunk: 16 * 1024, every: 20 });
    const ctl = new AbortController();
    let error = null;
    const stopAt = 160 * 1024;
    try { await dl.download(url, file, { ...quick, size: SIZE, signal: ctl.signal, onProgress: (p) => { if (p.received >= stopAt) { ctl.abort(); } } }); } catch (e) { error = e; }
    const kept = fs.existsSync(`${file}.part`) ? fs.statSync(`${file}.part`).size : 0;
    check('a cancel stops it as cancelled', error && error.cancelled === true, error && error.message);
    check('what came is kept', kept >= stopAt && kept < SIZE, kept);
    how = {}; seen = [];
    const r = await dl.download(url, file, { ...quick, size: SIZE });
    check('the next download goes on from it', same(file) && seen.length === 1 && seen[0].range === `bytes=${kept}-` && r.resumes === 1, seen);
    how = {}; seen = [];
    await dl.download(url, file, { ...quick, size: SIZE, sha256: SHA });
    check('a whole, checked file is not downloaded again', seen.length === 0 && same(file));
    fs.renameSync(file, `${file}.part`);
    await dl.download(url, file, { ...quick, size: SIZE });
    check('a whole .part needs no request', seen.length === 0 && same(file));
  }

  // ---- The installer: progress in the notification and the status bar; a second click starts nothing
  {
    i18n.setLanguage('tr');
    const { installer } = require('../updates');
    const logs = [];
    const dir = path.join(root, 'inst');
    let prepares = 0;
    let quits = 0;
    const offerItem = vscodeFake.window.createStatusBarItem();
    offerItem.text = '$(cloud-download) 2.0.0-beta.21';
    offerItem.show();
    const release = { tag_name: 'v2.0.0-beta.21', assets: [{ name: 'Faustian-darwin-arm64.zip', size: SIZE, browser_download_url: url }, { name: 'Faustian-darwin-arm64.zip.sha256', browser_download_url: `${url}.sha256` }] };
    const updater = {
      prepare: async (rel, appRoot, log, o) => {
        prepares++;
        await dl.fetchAsset(rel, rel.assets[0], { ...quick, every: 50, dir, signal: o.signal, onProgress: o.onProgress, log });
        o.onPhase('installing');
        return { asset: rel.assets[0].name };
      },
    };
    const failures = [];
    const inst = installer({ log: (w, d) => logs.push([w, d]), updater: () => updater, appRoot: '/nowhere', item: offerItem, quit: async () => { quits++; }, failed: async (r, e) => { failures.push(e.message); }, restartWait: 50 });
    // The shell's bell would take the focus in a drawn area; here it is the editor's notification list.
    how = { chunk: 8 * 1024, every: 15 }; seen = [];
    const states = [];
    const watch = progress.onChange((s) => states.push(s.phase));
    const first = inst.install(release);
    await sleep(300);
    check('the download shows in the status bar', offerItem.shown && /%/.test(offerItem.text) && offerItem.command === 'faustian.showUpdate' && /indiriliyor/.test(offerItem.tooltip), offerItem);
    const second = await inst.install(release);
    check('a second click starts no second download', second === 'focused' && prepares === 1);
    check('a second click shows the progress', ed.ran.includes('notifications.showList'));
    check('the notification can be cancelled', ed.progressOptions && ed.progressOptions.cancellable === true);
    check('the shell sees the download', progress.get().phase === 'downloading' && progress.get().version === '2.0.0-beta.21' && progress.active());
    check('the progress text is not a bell notice of its own', progress.isProgressText('Faustian 2.0.0-beta.21 indiriliyor — 1 / 2 MB') && !progress.isProgressText('Başka bir şey'));
    const result = await first;
    check('then it installs and quits', result === 'installed' && quits === 1, { result, quits, failures });
    check('one request for the file in all', seen.filter((s) => !s.range).length === 1, seen);
    const messages = ed.progress.map((r) => r.message);
    check('the notification says the figures', messages.some((m) => /^Faustian 2\.0\.0-beta\.21 indiriliyor — [\d.]+ \/ 0\.6 MB · \d+ KB\/sn( · ~\d+ sn)?$/.test(m)), messages.slice(0, 6));
    check('the notification\'s bar adds up to the whole', Math.abs(ed.progress.reduce((n, r) => n + (r.increment || 0), 0) - 100) <= 1, ed.progress.reduce((n, r) => n + (r.increment || 0), 0));
    check('the phases in order', states.indexOf('downloading') < states.indexOf('verifying') && states.indexOf('verifying') < states.indexOf('installing') && states.indexOf('installing') < states.indexOf('restarting'), states);
    check('the status bar item is the offer again', offerItem.text === '$(cloud-download) 2.0.0-beta.21');
    const again = await inst.install(release);
    check('asked again after a quit that was called off: it quits again', again === 'quit' && quits === 2 && prepares === 1);
    await sleep(100);
    check('after a while the offer may be taken anew', progress.get().phase === 'idle');

    // A cancel from the notification: stopped, said, kept for next time.
    const release2 = { ...release, tag_name: 'v2.0.0-beta.22', assets: [{ ...release.assets[0], name: 'Faustian-2-darwin-arm64.zip' }] };
    how = { chunk: 8 * 1024, every: 15 }; seen = [];
    ed.messages = [];
    const run = inst.install(release2);
    await sleep(250);
    ed.cancel();
    check('cancelled from the notification', await run === 'failed' && progress.get().phase === 'cancelled');
    check('the stop is said, with how to go on', ed.messages.some(([k, m]) => k === 'info' && /durduruldu/.test(m) && /kaldığı yerden/.test(m)), ed.messages);
    check('a stop is not a failure', failures.length === 0);
    check('the part downloaded is kept', fs.existsSync(path.join(dir, 'Faustian-2-darwin-arm64.zip.part')));
    // Stopped from the shell (its Durdur) the same way.
    how = { chunk: 8 * 1024, every: 15 }; seen = [];
    const run2 = inst.install(release2);
    await sleep(200);
    check('the next install goes on with a range', seen.length >= 1 && /^bytes=\d+-$/.test(seen[0].range), seen);
    check('the shell can stop it', progress.cancel() === true);
    check('stopped from the shell', await run2 === 'failed' && progress.get().phase === 'cancelled');

    // A failure is said with the way to download by hand.
    how = { status: 404 }; seen = [];
    const run3 = await inst.install(release2);
    check('a failure is said and shown', run3 === 'failed' && failures.length === 1 && /404/.test(failures[0]) && progress.get().phase === 'failed');
    watch.dispose();
    inst.dispose();
  }

  // ---- The shell: the bell's row and Ayarlar's Güncelleme card
  {
    const settings = require('../shell/panels/settings');
    const bell = require('../shell/panels/bell');
    progress.set({ phase: 'downloading', version: '2.0.0-beta.21', received: 130 * 1024 * 1024, total: 209 * 1024 * 1024, speed: 350 * 1024, eta: 230, error: '' });
    const row = settings.updateRow();
    check('Ayarlar shows the download with its figures', row && row.title === 'Faustian 2.0.0-beta.21 indiriliyor' && row.detail === '130 / 209 MB · 350 KB/sn · ~4 dk' && row.percent === 62 && row.stoppable, row);
    let provider = null;
    const opened = [];
    const fake = { registerPanel: (n, p) => { provider = p; }, closeLayer: () => {}, refresh: () => {}, openLayer: (n, a) => opened.push([n, a]), setArea: () => {} };
    const store = new Map();
    bell.register(fake, { log: () => {}, accounts: () => [], loadAccounts: () => [], sessions: () => [], toolName: (t) => t, context: { globalState: { get: (k, d) => (store.has(k) ? store.get(k) : d), update: async (k, v) => { store.set(k, v); } } } });
    const items = provider.data().items.filter((x) => x.kind === 'update');
    check('the bell has one row for the download', items.length === 1 && items[0].tag === 'GÜNCELLEME' && /130 \/ 209 MB · 350 KB\/sn · ~4 dk/.test(items[0].what) && items[0].bars[0].percent === 62, items);
    check('the bell counts it', provider.badge() >= 1);
    let stopped = 0;
    progress.setCanceller(() => { stopped++; });
    const stop = items[0].acts.find((a) => a.label === 'Durdur');
    provider.onMessage({ op: 'act', ref: stop.ref });
    await sleep(10);
    check('the bell\'s Durdur stops the download', stopped === 1);
    const show = provider.data().items.find((x) => x.kind === 'update').acts.find((a) => /Ayarlar/.test(a.label));
    provider.onMessage({ op: 'act', ref: show.ref });
    await sleep(10);
    check('the bell opens Ayarlar at Güncelleme', opened.some(([n, a]) => n === 'settings' && a === 'update'));
    progress.set({ phase: 'idle' });
    check('nothing running: no row', settings.updateRow() === null && !provider.data().items.some((x) => x.kind === 'update'));
    progress.set({ phase: 'failed', error: 'download failed: 404' });
    check('a failure stays a while, to try again', settings.updateRow().again === true && provider.data().items.some((x) => x.kind === 'update' && x.tag === 'HATA'));
    progress.reset();
  }

  // ---- The release file is picked, never its checksum
  {
    const mac = require('../macupdate');
    const win = require('../winupdate');
    const { assetFor } = require('../updates');
    const assets = ['darwin-arm64.zip.sha256', 'darwin-arm64.zip', 'win32-x64.zip.sha256', 'win32-x64.zip', 'win32-x64-setup.exe.sha256', 'win32-x64-setup.exe'].map((n) => ({ name: `Faustian-2.0.0-${n}`, browser_download_url: `https://example.test/${n}` }));
    check('the Mac updater takes the zip, not its .sha256', mac.assetFor({ assets }, 'arm64').name === 'Faustian-2.0.0-darwin-arm64.zip');
    check('the Windows updater takes the zip, not its .sha256', win.assetFor({ assets }, root, 'x64').name === 'Faustian-2.0.0-win32-x64.zip');
    const want = `${process.platform}-${process.arch}`;
    if (want === 'darwin-arm64') { check('the download link is the file, not its .sha256', assetFor({ assets, html_url: 'x' }) === 'https://example.test/darwin-arm64.zip'); }
  }

  server.close();
  fs.rmSync(root, { recursive: true, force: true });
  console.log(failed ? `${failed} failed` : 'all passed');
  process.exit(failed ? 1 : 0);
}

main().catch((error) => { console.log('FAIL', error && error.stack); server.close(); process.exit(1); });
