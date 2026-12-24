// V2G-3: the updater never crosses a major version on its own, and an account's sign-in and
// removal accept the Preview's account folders. Tried: `newerRelease` with a 3.0.0-beta.1 in the
// list (skipped, even though it is the newest by date and the same developer would sign it), the
// cutover marker letting a 3.x through, versions that cannot be read offering nothing, the second
// check in both updaters' `prepare` (a refusal before anything is downloaded), and the account
// roots (`..` cannot step out, a folder beside the root is not inside it).
// Run: node test/release-gate.test.js
const fs = require('fs');
const os = require('os');
const path = require('path');
const Module = require('module');

let failed = 0;
const check = (name, ok, extra) => { if (!ok) { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : (extra === undefined ? '' : JSON.stringify(extra))); };

const vscodeFake = {
  ProgressLocation: { Notification: 15 }, StatusBarAlignment: { Left: 1, Right: 2 },
  window: {}, commands: { registerCommand: () => ({ dispose() {} }), executeCommand: async () => {} },
  workspace: { getConfiguration: () => ({ get: (k, d) => d }) }, env: { appRoot: '/nowhere', language: 'en' }, Uri: { parse: (s) => s },
};
const FAKE = path.join(__dirname, '__vscode_release_gate__.js');
const resolve = Module._resolveFilename;
Module._resolveFilename = function (request, ...rest) { return request === 'vscode' ? FAKE : resolve.call(this, request, ...rest); };
require.cache[FAKE] = { id: FAKE, filename: FAKE, loaded: true, exports: vscodeFake };

const { newerRelease } = require('../updates');
const gate = require('../releasegate');
const roots = require('../accountroots');

const rel = (tag, at, extra = {}) => ({ tag_name: tag, published_at: at, prerelease: /-/.test(tag), draft: false, assets: [], ...extra });
const tag = (r) => r && r.tag_name;

(async () => {
  // ---- newerRelease
  const list = [
    rel('v2.0.0-beta.20', '2026-12-01T00:00:00Z'),
    rel('v2.0.0-beta.21', '2026-12-10T00:00:00Z'),
    rel('v3.0.0-beta.1', '2026-12-20T00:00:00Z'),
  ];
  check('a 3.0.0-beta.1 (the newest by date) is not offered to a 2.x build', tag(newerRelease(list, '2.0.0-beta.20').newer) === 'v2.0.0-beta.21');
  check('...and not when the 2.x build is already the last 2.x', newerRelease(list, '2.0.0-beta.21').newer === null);
  check('...also on the beta channel chosen by hand', newerRelease(list, '2.0.0-beta.21', 'beta').newer === null);
  check('a plain 3.0.0 is not offered on the stable channel either', newerRelease([rel('v2.1.0', '2026-12-01T00:00:00Z'), rel('v3.0.0', '2026-12-20T00:00:00Z')], '2.1.0', 'stable').newer === null);
  const cut = [...list.slice(0, 2), rel('v3.0.0', '2026-12-30T00:00:00Z', { body: 'The move.\n<!-- faustian-cutover -->' })];
  check('a release with the cutover marker is offered across majors', tag(newerRelease(cut, '2.0.0-beta.21').newer) === 'v3.0.0');
  check('a marker in a release of the same major changes nothing', tag(newerRelease([rel('v2.0.0-beta.20', '2026-12-01T00:00:00Z'), rel('v2.0.0-beta.21', '2026-12-10T00:00:00Z', { body: '<!-- faustian-cutover -->' })], '2.0.0-beta.20').newer) === 'v2.0.0-beta.21');
  check('a 3.x build looking at 2.x releases is offered none (the gate is symmetrical)', newerRelease([rel('v3.0.0-beta.1', '2026-12-01T00:00:00Z'), rel('v2.0.0-beta.30', '2026-12-10T00:00:00Z')], '3.0.0-beta.1').newer === null);
  check('a body that is not text is no marker', newerRelease([...list.slice(0, 2), rel('v3.0.0', '2026-12-30T00:00:00Z', { body: null }), rel('v3.1.0', '2026-12-31T00:00:00Z', { body: { marker: gate.CUTOVER } })], '2.0.0-beta.21').newer === null);
  check('a tag that is not a version is never offered', newerRelease([rel('v2.0.0-beta.20', '2026-12-01T00:00:00Z'), rel('nightly', '2026-12-30T00:00:00Z')], '2.0.0-beta.20').newer === null);
  check('a build whose version cannot be read is offered nothing', newerRelease([rel('v2.0.0-beta.20', '2026-12-01T00:00:00Z'), rel('v2.0.0-beta.21', '2026-12-10T00:00:00Z')], '').newer === null);
  check('a local build (not in the list) is offered nothing, as before', newerRelease(list, '2.0.0-dev').newer === null);

  // ---- releasegate
  check('majorOf reads versions with and without v', gate.majorOf('v3.0.0-beta.1') === 3 && gate.majorOf('2.10.4') === 2 && gate.majorOf('12.0.0+build') === 12);
  check('majorOf refuses what is not a version', [undefined, null, '', 'v', '2', '2.0', 'x.y.z', {}, 7].every((v) => gate.majorOf(v) === null));
  check('allowed: same major yes, other major no, unreadable no', gate.allowed(rel('v2.0.1', 'x'), '2.0.0') && !gate.allowed(rel('v3.0.0', 'x'), '2.0.0') && !gate.allowed(rel('v2.0.1', 'x'), '') && !gate.allowed(null, '2.0.0'));
  check('allowed: cutover crosses', gate.allowed(rel('v3.0.0', 'x', { body: `a ${gate.CUTOVER} b` }), '2.0.0'));
  check('assertAllowed throws for another major', (() => { try { gate.assertAllowed(rel('v3.0.0-beta.1', 'x'), '2.0.0-beta.21'); return false; } catch (e) { return /another major/.test(e.message); } })());

  // ---- the second check in the updaters (before anything is downloaded)
  const app = fs.mkdtempSync(path.join(os.tmpdir(), 'faustian-gate-'));
  const resources = path.join(app, 'Faustian.app', 'Contents', 'Resources', 'app');
  fs.mkdirSync(resources, { recursive: true });
  const logs = [];
  const log = (w) => logs.push(w);
  let fetched = 0;
  const trap = async () => { fetched++; throw new Error('should not be fetched'); };
  const v3 = { tag_name: 'v3.0.0-beta.1', assets: [{ name: 'Faustian-3.0.0-beta.1-darwin-arm64.zip', size: 1, browser_download_url: 'https://example.test/a' }, { name: 'Faustian-3.0.0-beta.1-darwin-x64.zip', size: 1, browser_download_url: 'https://example.test/b' }, { name: 'Faustian-3.0.0-beta.1-win32-x64.zip', size: 1, browser_download_url: 'https://example.test/c' }, { name: 'Faustian-3.0.0-beta.1-win32-arm64.zip', size: 1, browser_download_url: 'https://example.test/d' }] };
  const attempt = async (mod, root, release) => { try { await mod.prepare(release, root, log, { fetch: trap, dir: path.join(app, 'dl') }); return null; } catch (e) { return e.message; } };
  // macupdate.js finds the .app in a path with `/` (it only runs on a Mac); on Windows the same folder is spelled with `/` too.
  const macRoot = resources.split(path.sep).join('/');
  const mac = require('../macupdate');
  const win = require('../winupdate');
  fs.writeFileSync(path.join(resources, 'product.json'), JSON.stringify({ faustianVersion: '2.0.0-beta.21' }));
  check('macOS prepare refuses a 3.x release before downloading', /another major/.test(await attempt(mac, macRoot, v3)) && fetched === 0 && !logs.includes('update downloading'));
  const winRoot = path.join(app, 'win', 'resources', 'app');
  fs.mkdirSync(winRoot, { recursive: true });
  fs.writeFileSync(path.join(winRoot, 'product.json'), JSON.stringify({ faustianVersion: '2.0.0-beta.21' }));
  check('Windows prepare refuses a 3.x release before downloading', /another major/.test(await attempt(win, winRoot, v3)) && fetched === 0 && !logs.includes('update downloading'));
  fs.rmSync(path.join(resources, 'product.json'));
  check('macOS prepare refuses when the running version cannot be read', /another major/.test(await attempt(mac, macRoot, { ...v3, tag_name: 'v2.0.0-beta.22' })) && fetched === 0);
  fs.writeFileSync(path.join(resources, 'product.json'), '{ not json');
  check('...also when product.json is broken', /another major/.test(await attempt(mac, macRoot, { ...v3, tag_name: 'v2.0.0-beta.22' })) && fetched === 0);
  fs.writeFileSync(path.join(resources, 'product.json'), JSON.stringify({ faustianVersion: '2.0.0-beta.21' }));
  // A same-major release passes the gate: it gets as far as the download (its first request is ours, which fails at once).
  const same = { ...v3, tag_name: 'v2.0.0-beta.22' };
  const slow = { ...same, assets: [] };
  const noBuild = await attempt(mac, macRoot, slow);
  check('a release of the same major passes the gate (it reaches the asset check, not the refusal)', /no build for this Mac/.test(String(noBuild)) && fetched === 0, noBuild);
  fs.rmSync(app, { recursive: true, force: true });

  // ---- account roots
  const home = path.join(path.sep, 'home', 'u');
  const inside = (p) => roots.inRoots(p, home, 'linux');
  check('~/.faustian/accounts/<id> is inside', inside(path.join(home, '.faustian', 'accounts', 'claude-1')));
  check('~/.faustian-preview/accounts/<id> is inside', inside(path.join(home, '.faustian-preview', 'accounts', 'claude-2')));
  check('the root itself is not an account folder', !inside(path.join(home, '.faustian', 'accounts')) && !inside(path.join(home, '.faustian-preview', 'accounts') + path.sep));
  check('a tool\'s usual folder is not inside', !inside(path.join(home, '.claude')) && !inside(path.join(home, '.codex')));
  check('a folder beside the root is not inside (prefix of the name only)', !inside(path.join(home, '.faustian', 'accounts-old', 'x')) && !inside(path.join(home, '.faustian-previews', 'accounts', 'x')));
  check('.. cannot step out of the root', !inside(path.join(home, '.faustian-preview', 'accounts', '..', '..', '.claude')) && !inside(`${path.join(home, '.faustian', 'accounts')}/../../.ssh`));
  check('a relative or missing directory is not inside', !inside('accounts/x') && !inside('') && !inside(undefined) && !inside(null));
  check('on Windows the case does not matter', roots.inRoots('C:\\Users\\U\\.Faustian-Preview\\Accounts\\x', 'C:\\Users\\U', 'win32') === (process.platform === 'win32'));
  check('the roots are resolved like the path asked about (a home spelled without a drive, as on Windows, still matches)', roots.roots(path.join('rel', 'home')).every((r) => path.isAbsolute(r)) && roots.roots(home).every((r) => path.isAbsolute(r)));
  check('roots lists the two folders with a separator', roots.roots(home).length === 2 && roots.roots(home).every((r) => r.endsWith(path.sep)));

  console.log(failed ? `${failed} failed` : 'all passed');
  process.exit(failed ? 1 : 0);
})().catch((error) => { console.log('FAIL', error && error.stack); process.exit(1); });
