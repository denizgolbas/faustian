// The website builder (site/tools/build.js), from fixtures: no GitHub, no network.
//   - labels: hidden until the offered release carries a feature, New for newDays, then plain;
//     New only on the offered release's version line; a stable release offered before pre-releases;
//   - the download section: notarized or not (build-info.json, or the version fallback), Windows
//     only with Windows assets;
//   - translations: missing, stale and extra keys, changed tags;
//   - image and video budgets, release notes cleaning, the repository's own notes (site/notes),
//     and the finished-site check (videos too).
// Run: node site/tools/test/build.test.js
const fs = require('fs');
const os = require('os');
const path = require('path');
const b = require('../build');

let failed = 0;
let passed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : (extra || '')); };
const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'faustian-site-test-'));
const DAY = 86400e3;
const T0 = Date.parse('2026-06-01T12:00:00Z');
const at = (days) => new Date(T0 + days * DAY).toISOString();
const rel = (tag, days, extra = {}) => ({ tag_name: tag, prerelease: /-/.test(tag), draft: false, published_at: at(days), html_url: `https://github.com/denizgolbas/faustian/releases/tag/${tag}`, body: '', assets: [], ...extra });

// ------------------------------------------------------------------ the offered release
{
  const list = [rel('v1.0.0', 0), rel('v1.1.0-beta.1', 10), rel('v0.9.0', -40)];
  check('a stable release is offered before a newer pre-release', b.offeredRelease(list).tag_name === 'v1.0.0');
  check('without a stable release the newest pre-release is offered', b.offeredRelease([rel('v2.0.0-beta.2', 5), rel('v2.0.0-beta.10', 9), rel('v2.0.0-beta.1', 1)]).tag_name === 'v2.0.0-beta.10');
  check('drafts are never offered', b.offeredRelease([rel('v3.0.0', 1, { draft: true }), rel('v2.0.0', 0)]).tag_name === 'v2.0.0');
  check('no releases: nothing offered', b.offeredRelease([]) === null);
}

// ------------------------------------------------------------------ labels
{
  const config = { newDays: 45, features: [{ id: 'pr', prs: [7] }, { id: 'old', since: 'v0.1.0-beta.1' }, { id: 'held', since: 'v0.1.0-beta.1', hold: true }, { id: 'later', since: 'v9.0.0' }] };
  const inTags = new Set();
  const isAncestor = (sha, tag) => inTags.has(`${sha}@${tag}`);
  const state = (releases, now, prs = { 7: { merged: true, sha: 'abc' } }) => {
    const states = b.featureStates(config, { releases, offered: b.offeredRelease(releases), prs, isAncestor, now });
    return Object.fromEntries([...states].map(([id, s]) => [id, s.state]));
  };
  const before = [rel('v0.1.0-beta.1', -200), rel('v2.0.0-beta.1', 0)];
  check('a pull request not yet merged: hidden', state(before, T0, { 7: { merged: false, sha: null } }).pr === 'hidden');
  check('merged but in no release: hidden', state(before, T0).pr === 'hidden');
  inTags.add('abc@v2.0.0-beta.2');
  const after = [...before, rel('v2.0.0-beta.2', 3)];
  check('released: New', state(after, T0 + 4 * DAY).pr === 'new');
  check('still New on day 44', state(after, T0 + 47 * DAY).pr === 'new');
  check('no label 46 days after its first release', state(after, T0 + 49 * DAY).pr === 'available');
  check('a feature from the 0.1 line is not New in 2.0', state(after, T0 + 4 * DAY).old === 'available');
  check('hold keeps a released feature hidden', state(after, T0).held === 'hidden');
  check('since a version not reached: hidden', state(after, T0).later === 'hidden');
  // A stable release offered: the feature's first stable release decides, not the betas before it.
  inTags.add('abc@v2.0.0');
  const stable = [...after, rel('v2.0.0', 60)];
  check('New again in the first stable release that carries it', state(stable, T0 + 61 * DAY).pr === 'new');
  check('and plain 46 days after that', state(stable, T0 + 107 * DAY).pr === 'available');
}

// ------------------------------------------------------------------ assets and facts
{
  const names = ['darwin-arm64.zip', 'darwin-x64.zip', 'linux-x64.tar.gz', 'linux-arm64.tar.gz'].map((n) => ({ name: `Faustian-2.0.0-${n}`, size: 1, browser_download_url: `https://example.test/${n}` }));
  const win = ['win32-x64-setup.exe', 'win32-x64.zip', 'win32-arm64-setup.exe', 'win32-arm64.zip'].map((n) => ({ name: `Faustian-2.0.0-${n}`, size: 1, browser_download_url: `https://example.test/${n}` }));
  const assets = b.releaseAssets({ assets: [...names, ...win] });
  check('assets are found by platform, the installer apart from the zip', !!assets['darwin-arm64'] && !!assets['win32-x64-setup'] && !!assets['win32-x64'] && !!assets['win32-arm64']);
  check('no Windows assets: no Windows', b.releaseFacts(rel('v2.0.0', 0, { assets: names }), null, []).windows === false);
  check('Windows assets: Windows', b.releaseFacts(rel('v2.0.0', 0, { assets: [...names, ...win] }), null, []).windows === true);
  check('build-info notarized', b.releaseFacts(rel('v2.0.0', 0), { macos: 'notarized' }, []).notarized === true);
  check('build-info adhoc wins over the version fallback', b.releaseFacts(rel('v2.0.0', 0), { macos: 'adhoc' }, [], 'v2.0.0-beta.2').notarized === false);
  check('no build-info, before the fallback version: not notarized', b.releaseFacts(rel('v2.0.0-beta.1', 0), null, [], 'v2.0.0-beta.2').notarized === false);
  check('no build-info, from the fallback version on: notarized', b.releaseFacts(rel('v2.0.0-beta.2', 0), null, [], 'v2.0.0-beta.2').notarized === true);
}

// ------------------------------------------------------------------ whole builds
{
  const config = JSON.parse(fs.readFileSync(path.join(__dirname, '..', '..', 'features.json'), 'utf8'));
  const prs = {};
  for (const n of new Set(config.features.flatMap((f) => f.prs || []))) { prs[n] = { merged: true, sha: `sha${n}` }; }
  const mac = ['darwin-arm64.zip', 'darwin-x64.zip', 'linux-x64.tar.gz', 'linux-arm64.tar.gz'];
  const win = ['win32-x64-setup.exe', 'win32-x64.zip', 'win32-arm64-setup.exe', 'win32-arm64.zip'];
  const release = (files) => rel('v2.0.0-beta.1', 0, {
    body: "## What's new\n\n- **Phone previews.** See files on the phone.\n- **Projects:** work items.\n\n## Install\n\nOld steps.\n",
    assets: files.map((n) => ({ name: `Faustian-2.0.0-beta.1-${n}`, size: 123456789, browser_download_url: `https://github.com/${config.repo}/releases/download/v2.0.0-beta.1/Faustian-2.0.0-beta.1-${n}` })),
  });
  const run = (name, files, buildInfo) => {
    const out = path.join(tmp, name);
    fs.mkdirSync(out, { recursive: true });
    b.build(out, { releases: [release(files)], prs, isAncestor: () => true, buildInfo, now: T0 + DAY, lastmod: '2026-06-02' });
    return { en: fs.readFileSync(path.join(out, 'index.html'), 'utf8'), out };
  };
  let plain;
  try { plain = run('plain', mac, null); } catch (e) { check('a build from a fixture', false, e.message); }
  if (plain) {
    check('a build from a fixture', true);
    check('no build-info: the quarantine step', plain.en.includes('xattr -dr com.apple.quarantine'));
    check('no Windows assets: no Windows card', !plain.en.includes('id="windows"'));
    check('every language has a page', ['tr', 'ar', 'ja'].every((c) => fs.existsSync(path.join(plain.out, c, 'index.html'))));
    check('Arabic is right to left', /<html[^>]*dir="rtl"/.test(fs.readFileSync(path.join(plain.out, 'ar', 'index.html'), 'utf8')));
    check('the sitemap and llms.txt are written', fs.existsSync(path.join(plain.out, 'sitemap.xml')) && fs.existsSync(path.join(plain.out, 'llms.txt')));
    const privacy = fs.existsSync(path.join(plain.out, 'privacy', 'index.html')) ? fs.readFileSync(path.join(plain.out, 'privacy', 'index.html'), 'utf8') : '';
    check('the privacy page is written, styled, with the repository filled in', /no telemetry/.test(privacy) && /<style>/.test(privacy) && !/\{\{repo\}\}|<!--style-->/.test(privacy));
    check('the sitemap lists the privacy page', /privacy\/<\/loc>/.test(fs.readFileSync(path.join(plain.out, 'sitemap.xml'), 'utf8')));
    const page = (name) => (fs.existsSync(path.join(plain.out, name, 'index.html')) ? fs.readFileSync(path.join(plain.out, name, 'index.html'), 'utf8') : '');
    check('the terms and support pages are written, styled, with the repository filled in', /MIT License/.test(page('terms')) && /issues\/new/.test(page('support'))
      && ['terms', 'support'].every((n) => /<style>/.test(page(n)) && !/\{\{repo\}\}|<!--style-->/.test(page(n))));
    check('the sitemap lists the terms and support pages', ['terms', 'support'].every((n) => fs.readFileSync(path.join(plain.out, 'sitemap.xml'), 'utf8').includes(`${n}/</loc>`)));
    check('the home page links support, privacy and terms', ['support/', 'privacy/', 'terms/'].every((h) => plain.en.includes(`href="${h}"`) || plain.en.includes(`/${h}"`)));
  }
  try {
    const signed = run('signed', [...mac, ...win], { macos: 'notarized' });
    check('notarized: no quarantine step', !signed.en.includes('xattr -dr'));
    check('Windows assets: the Windows card with its files', signed.en.includes('id="windows"') && signed.en.includes('win32-x64-setup.exe') && signed.en.includes('win32-arm64.zip'));
  } catch (e) { check('a build with Windows and build-info', false, e.message); }
}

// ------------------------------------------------------------------ translations
{
  const english = { a: 'Hello <b>there</b>', b: 'Run <code>faustian</code> now' };
  const good = { a: { en: b.hash(english.a), text: 'Merhaba <b>orada</b>' }, b: { en: b.hash(english.b), text: '<code>faustian</code> çalıştırın' } };
  check('up-to-date strings pass', b.checkStrings('tr', good, english).length === 0);
  check('a missing key fails', b.checkStrings('tr', { a: good.a }, english).some((p) => p.includes('missing')));
  check('a stale key fails', b.checkStrings('tr', { ...good, a: { ...good.a, en: '00000000' } }, english).some((p) => p.includes('stale')));
  check('an extra key fails', b.checkStrings('tr', { ...good, c: { en: 'x', text: 'y' } }, english).length > 0);
  check('dropped tags fail', b.checkStrings('tr', { ...good, a: { ...good.a, text: 'Merhaba orada' } }, english).length > 0);
  check('a translated <code> fails', b.checkStrings('tr', { ...good, b: { ...good.b, text: '<code>faustyan</code> çalıştırın' } }, english).length > 0);
}

// ------------------------------------------------------------------ image budgets
{
  const dir = path.join(tmp, 'images');
  fs.mkdirSync(dir, { recursive: true });
  fs.writeFileSync(path.join(dir, 'small.webp'), Buffer.alloc(100e3));
  fs.writeFileSync(path.join(dir, 'overview.webp'), Buffer.alloc(200e3));
  check('files within their budgets pass', b.budgetProblems(dir).length === 0);
  fs.writeFileSync(path.join(dir, 'big.webp'), Buffer.alloc(160e3));
  fs.writeFileSync(path.join(dir, 'og.png'), Buffer.alloc(320e3));
  const problems = b.budgetProblems(dir);
  check('a still over 150 KB and og.png over 300 KB fail', problems.length === 2 && problems.some((p) => p.includes('big.webp')) && problems.some((p) => p.includes('og.png')));
  fs.rmSync(path.join(dir, 'big.webp'));
  fs.rmSync(path.join(dir, 'og.png'));
  fs.writeFileSync(path.join(dir, 'clip.mp4'), Buffer.alloc(1.9e6));
  fs.writeFileSync(path.join(dir, 'clip.webm'), Buffer.alloc(1.9e6));
  fs.writeFileSync(path.join(dir, 'clip-poster.webp'), Buffer.alloc(140e3));
  check('videos under 2 MB and a poster under 150 KB pass', b.budgetProblems(dir).length === 0, b.budgetProblems(dir).join('; '));
  fs.writeFileSync(path.join(dir, 'clip.mp4'), Buffer.alloc(2.1e6));
  fs.writeFileSync(path.join(dir, 'clip.webm'), Buffer.alloc(2.1e6));
  fs.writeFileSync(path.join(dir, 'clip-poster.webp'), Buffer.alloc(160e3));
  check('videos over 2 MB and a poster over 150 KB fail', b.budgetProblems(dir).length === 3, b.budgetProblems(dir).join('; '));
}

// ------------------------------------------------------------------ release notes
{
  const body = "## What's new\n\n- **Windows builds.** At last.\n- **Phone previews:** files.\n- **Faster lists.**\n- **Fourth.**\n\n## Install\n\nDownload it.\n\n## Changes\n\n* Fix the list by @someone in https://github.com/o/r/pull/12\n* Thanks @other for the report\n\n![shot](x.png)\n";
  const clean = b.cleanNotes(body);
  check('notes: no install section', !/Install|Download it/.test(clean));
  check('notes: no @names', !/@\w/.test(clean));
  check('notes: the pull request kept as a link', clean.includes('([#12](https://github.com/o/r/pull/12))'));
  check('notes: no images', !clean.includes('!['));
  const lead = b.whatsNew(body);
  check('what\'s new: the first three bold lead-ins', JSON.stringify(lead) === JSON.stringify(['Windows builds', 'Phone previews', 'Faster lists']), JSON.stringify(lead));
}

// ------------------------------------------------------------------ the repository's own notes
{
  const dir = path.join(tmp, 'notes');
  fs.mkdirSync(dir, { recursive: true });
  fs.writeFileSync(path.join(dir, 'v2.0.0-beta.3.md'), "## What's new\n\n- **A new shell.** Pano and more.\n");
  fs.writeFileSync(path.join(dir, 'v2.0.0-beta.9.md'), "## What's new\n\n- **Not out yet.**\n");
  const generated = "## What's Changed\n* Shell by @someone in https://github.com/o/r/pull/65\n";
  const [own, written, none] = b.withNotes([
    rel('v2.0.0-beta.3', 0, { body: generated }),
    rel('v2.0.0-beta.2', -1, { body: "## What's new\n\n- **Written by hand.**\n" }),
    rel('v2.0.0-beta.1', -2, { body: '' }),
  ], dir);
  check('notes file: put before GitHub\'s own list', own.body.startsWith("## What's new") && own.body.includes('pull/65'), own.body);
  check('notes file: the hero strip reads it', JSON.stringify(b.whatsNew(own.body)) === JSON.stringify(['A new shell']));
  check('notes written on the release win over the file', written.body === "## What's new\n\n- **Written by hand.**\n");
  check('no file: the body is kept', none.body === '');
  check('a notes file for a tag with no release adds nothing', b.withNotes([rel('v2.0.0-beta.3', 0)], dir).map((r) => r.tag_name).join() === 'v2.0.0-beta.3');
}

// ------------------------------------------------------------------ the finished-site check
{
  const out = path.join(tmp, 'site-check');
  fs.mkdirSync(out, { recursive: true });
  const page = (extra) => `<!DOCTYPE html><html lang="en"><head><title>x</title></head><body><a href="#a" id="a">a</a>${extra}</body></html>`;
  fs.writeFileSync(path.join(out, 'index.html'), page(''));
  check('a clean page passes', b.checkSite(out, 'https://example.github.io/faustian/').length === 0, b.checkSite(out, 'https://example.github.io/faustian/').join('; '));
  fs.writeFileSync(path.join(out, 'index.html'), page('<script src="https://cdn.example.com/x.js"></script>'));
  check('a script from another host fails', b.checkSite(out, 'https://example.github.io/faustian/').length > 0);
  fs.writeFileSync(path.join(out, 'index.html'), page('<a href="#nowhere">x</a>'));
  check('a link to a missing anchor fails', b.checkSite(out, 'https://example.github.io/faustian/').length > 0);
  fs.writeFileSync(path.join(out, 'index.html'), page('<img src="x.png">'));
  check('an image without alt, width and height fails', b.checkSite(out, 'https://example.github.io/faustian/').length > 0);
  // Videos: silent, fetched only when played, a poster, and an MP4 first (Safari on the iPhone plays no VP9 WebM).
  for (const f of ['v.mp4', 'v.webm']) { fs.writeFileSync(path.join(out, f), 'x'); }
  // A 4×2 PNG: the poster's shape is checked against width and height.
  const png = Buffer.alloc(24);
  png.write('\x89PNG', 0, 'latin1');
  png.writeUInt32BE(4, 16);
  png.writeUInt32BE(2, 20);
  fs.writeFileSync(path.join(out, 'p.png'), png);
  const video = (attrs, sources) => `<video ${attrs}>${sources}</video>`;
  const good = 'controls muted loop playsinline preload="none" width="400" height="200" poster="p.png" aria-label="A video"';
  const both = '<source src="v.mp4" type="video/mp4"><source src="v.webm" type="video/webm">';
  const problemsOf = (html) => { fs.writeFileSync(path.join(out, 'index.html'), page(html)); return b.checkSite(out, 'https://example.github.io/faustian/'); };
  check('a silent video with a poster and an MP4 first passes', problemsOf(video(good, both)).length === 0, problemsOf(video(good, both)).join('; '));
  check('a video that is not muted fails', problemsOf(video(good.replace('muted ', ''), both)).some((p) => p.includes('without muted')));
  check('a video with autoplay fails', problemsOf(video(`autoplay ${good}`, both)).some((p) => p.includes('autoplay')));
  check('a video that preloads fails', problemsOf(video(good.replace(' preload="none"', ''), both)).some((p) => p.includes('preload')));
  check('a video without a poster fails', problemsOf(video(good.replace(' poster="p.png"', ''), both)).some((p) => p.includes('without poster')));
  check('a video without a label fails', problemsOf(video(good.replace(' aria-label="A video"', ''), both)).some((p) => p.includes('aria-label')));
  check('a video with only a WebM fails', problemsOf(video(good, '<source src="v.webm" type="video/webm">')).some((p) => p.includes('MP4 first')));
  check('a video whose file is missing fails', problemsOf(video(good, '<source src="gone.mp4" type="video/mp4">')).some((p) => p.includes('missing video')));
  check('a poster of another shape fails', problemsOf(video(good.replace('height="200"', 'height="400"'), both)).some((p) => p.includes('ratio')));
}

fs.rmSync(tmp, { recursive: true, force: true });
console.log(`\n${passed} passed, ${failed} failed`);
process.exit(failed ? 1 : 0);
