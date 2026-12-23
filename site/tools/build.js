#!/usr/bin/env node
// Builds the website into a folder (`_site` by default) from the readable sources in site/:
//
//   node site/tools/build.js [out] [--fixture file.json]
//   node site/tools/build.js --extract file.json     the English strings with their hashes, for translators
//   node site/tools/build.js --check [code]          only check the strings files against the English page
//
// - site/features.json says which features exist and which pull requests (or which first release)
//   make each one. A feature shows only when the release the download button offers carries it,
//   so the page changes when a release is published, never when a pull request is merged.
// - The offered release (the newest stable one, else the newest pre-release) is read from GitHub at
//   build time: version, date, download links and sizes are written into the HTML, so a visitor's
//   browser never asks GitHub for anything.
// - site/index.html is the English page. Every element with data-t="key" is translated from
//   site/i18n/<code>.json, which also keeps a hash of the English it was translated from: a missing
//   or stale key fails the build, so no language falls behind.
// - A release whose notes have no "What's new" section of their own (GitHub's own list) gets
//   site/notes/<tag>.md put before them, for the changelog and the hero's strip.
// - It also writes /changelog/ (from the release notes), /privacy/, /terms/ and /support/ (site/<name>.html), llms.txt, sitemap.xml and the JSON-LD,
//   and checks links, images and budgets.
//
// Plain Node, no dependencies. GH_TOKEN (or GITHUB_TOKEN) is used for the GitHub API when set.
'use strict';
const fs = require('fs');
const path = require('path');
const crypto = require('crypto');
const vm = require('vm');
const { execFileSync } = require('child_process');

const SITE = path.resolve(__dirname, '..');
const ROOT = path.resolve(SITE, '..');
const DAY = 86400e3;

// ---------------------------------------------------------------- versions and releases

/** "v2.0.0-beta.1" → { major, minor, patch, pre: ['beta', '1'] }, or null for other tags. */
function parseVersion(tag) {
  const m = /^v?(\d+)\.(\d+)\.(\d+)(?:-([0-9A-Za-z.-]+))?$/.exec(String(tag || ''));
  if (!m) { return null; }
  return { major: +m[1], minor: +m[2], patch: +m[3], pre: m[4] ? m[4].split('.') : [] };
}

/** Semantic version order: negative when a is older than b. */
function compareVersions(a, b) {
  const x = parseVersion(a);
  const y = parseVersion(b);
  for (const k of ['major', 'minor', 'patch']) { if (x[k] !== y[k]) { return x[k] - y[k]; } }
  if (!x.pre.length || !y.pre.length) { return (x.pre.length ? -1 : 0) - (y.pre.length ? -1 : 0); }
  for (let i = 0; i < Math.max(x.pre.length, y.pre.length); i++) {
    const p = x.pre[i];
    const q = y.pre[i];
    if (p === undefined) { return -1; }
    if (q === undefined) { return 1; }
    const pn = /^\d+$/.test(p);
    const qn = /^\d+$/.test(q);
    if (pn && qn && +p !== +q) { return +p - +q; }
    if (pn !== qn) { return pn ? -1 : 1; }
    if (!pn && p !== q) { return p < q ? -1 : 1; }
  }
  return 0;
}

const usable = (releases) => (releases || []).filter((r) => !r.draft && parseVersion(r.tag_name));

/** The release the main download button offers: the newest stable one, else the newest pre-release. */
function offeredRelease(releases) {
  const list = usable(releases);
  const stable = list.filter((r) => !r.prerelease);
  const pool = stable.length ? stable : list;
  return pool.sort((a, b) => compareVersions(b.tag_name, a.tag_name))[0] || null;
}

const line = (tag) => { const v = parseVersion(tag); return `${v.major}.${v.minor}`; };

/**
 * Each feature's state against the offered release: "new", "available" or "hidden".
 * - A feature with `prs` shows when every pull request is merged and its merge commit is in the
 *   offered release. One with `since` shows from that release on. `hold` keeps it hidden.
 * - It is "new" while the first release that carried it is less than `newDays` old and of the
 *   same version line (major.minor) as the offered release, so 0.1 features are not new in 2.0.
 *   When a stable release is offered, only stable releases count as "first", so a feature is new
 *   for those who wait for stable ones too.
 * @returns {Map<string, {state: string, first: object|null}>}
 */
function featureStates(config, { releases, offered, prs = {}, isAncestor, now = Date.now() }) {
  const states = new Map();
  const list = usable(releases);
  const pool = list
    .filter((r) => !offered || offered.prerelease || !r.prerelease)
    .filter((r) => offered && compareVersions(r.tag_name, offered.tag_name) <= 0)
    .sort((a, b) => Date.parse(a.published_at) - Date.parse(b.published_at) || compareVersions(a.tag_name, b.tag_name));
  for (const f of config.features) {
    let first = null;
    let shown = false;
    if (f.hold || !offered) {
      shown = false;
    } else if (f.since) {
      shown = compareVersions(offered.tag_name, f.since) >= 0;
      first = shown ? pool.find((r) => compareVersions(r.tag_name, f.since) >= 0) || null : null;
    } else if (Array.isArray(f.prs) && f.prs.length) {
      const shas = f.prs.map((n) => prs[n]);
      if (shas.every((p) => p && p.merged && p.sha)) {
        const carries = (r) => shas.every((p) => isAncestor(p.sha, r.tag_name));
        shown = carries(offered);
        first = shown ? pool.find(carries) || offered : null;
      }
    }
    let state = shown ? 'available' : 'hidden';
    if (shown && first && line(first.tag_name) === line(offered.tag_name)
      && now - Date.parse(first.published_at) < (config.newDays || 45) * DAY) {
      state = 'new';
    }
    states.set(f.id, { state, first });
  }
  return states;
}

// ---------------------------------------------------------------- a little HTML

const VOID = new Set(['area', 'base', 'br', 'col', 'embed', 'hr', 'img', 'input', 'link', 'meta', 'source', 'track', 'wbr']);
const esc = (s) => String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
const squash = (s) => String(s).replace(/\s+/g, ' ').trim();
const text = (html) => squash(html.replace(/<[^>]*>/g, '')).replace(/&nbsp;/g, ' ').replace(/&quot;/g, '"').replace(/&#39;/g, "'").replace(/&lt;/g, '<').replace(/&gt;/g, '>').replace(/&amp;/g, '&');

/** The element whose start tag begins at `start`: its name, attributes and bounds. */
function elementAt(html, start) {
  const open = /^<([a-zA-Z][\w-]*)([^>]*)>/.exec(html.slice(start));
  if (!open) { throw new Error(`no start tag at ${start}`); }
  const name = open[1].toLowerCase();
  const openEnd = start + open[0].length;
  if (VOID.has(name) || open[2].trim().endsWith('/')) { return { name, attrs: open[2], start, openEnd, closeStart: openEnd, end: openEnd }; }
  const re = /<!--[\s\S]*?-->|<(\/?)([a-zA-Z][\w-]*)[^>]*>/g;
  re.lastIndex = openEnd;
  let depth = 1;
  let m;
  while ((m = re.exec(html))) {
    if (!m[2] || m[2].toLowerCase() !== name) { continue; }
    depth += m[1] ? -1 : 1;
    if (!depth) { return { name, attrs: open[2], start, openEnd, closeStart: m.index, end: m.index + m[0].length }; }
  }
  throw new Error(`<${name}> at ${start} is never closed`);
}

const attr = (attrs, name) => { const m = new RegExp(`\\s${name}="([^"]*)"`).exec(attrs); return m ? m[1] : null; };
const dropAttr = (tag, name) => tag.replace(new RegExp(`\\s${name}="[^"]*"`), '');

/**
 * Calls fn for every element carrying the attribute, outermost first; fn returns the element's
 * new HTML (which must no longer carry the attribute) or null to remove it.
 */
function eachElement(html, name, fn) {
  const re = new RegExp(`<[a-zA-Z][\\w-]*\\b[^>]*\\s${name}="[^"]*"[^>]*>`);
  for (let guard = 0; guard < 100000; guard++) {
    const m = re.exec(html);
    if (!m) { return html; }
    const el = elementAt(html, m.index);
    const value = attr(el.attrs, name);
    const out = fn({
      value,
      name: el.name,
      openTag: html.slice(el.start, el.openEnd),
      inner: html.slice(el.openEnd, el.closeStart),
      closeTag: html.slice(el.closeStart, el.end),
    });
    if (out !== null && new RegExp(`<[a-zA-Z][\\w-]*\\b[^>]*\\s${name}="`).test(out.slice(0, out.indexOf('>') + 1))) {
      throw new Error(`${name} left on an element`);
    }
    html = html.slice(0, el.start) + (out === null ? '' : out) + html.slice(el.end);
  }
  throw new Error('too many elements');
}

// ---------------------------------------------------------------- strings and languages

/** The plain English pages next to the home page: site/<name>.html becomes /<name>/. The Microsoft Store listing links all three (build/windows/STORE.md). */
const PAGES = ['privacy', 'terms', 'support'];
const hash = (english) => crypto.createHash('sha256').update(squash(english)).digest('hex').slice(0, 8);

/** Every translatable string of the English page: key → English HTML. */
function sourceStrings(html) {
  const out = {};
  const add = (key, value) => {
    if (key in out && squash(out[key]) !== squash(value)) { throw new Error(`data-t key "${key}" is used for two different texts`); }
    out[key] = squash(value);
  };
  eachElement(html, 'data-t', (el) => { add(el.value, el.inner); return dropAttr(el.openTag, 'data-t') + el.inner + el.closeTag; });
  for (const m of html.matchAll(/\sdata-t-([\w-]+)="([^"]+)"/g)) {
    const tag = html.slice(html.lastIndexOf('<', m.index), html.indexOf('>', m.index) + 1);
    const value = attr(tag, m[1]);
    if (value === null) { throw new Error(`data-t-${m[1]}="${m[2]}" but no ${m[1]} attribute`); }
    add(m[2], value);
  }
  return out;
}

/** The tags, {{placeholders}}, %s and code of a string, which a translation must keep. */
function skeleton(html) {
  const tags = (html.match(/<\/?[a-zA-Z][\w-]*/g) || []).map((t) => t.toLowerCase()).sort();
  const holes = (html.match(/\{\{[^}]+\}\}|%s/g) || []).sort();
  const code = (html.match(/<code>[\s\S]*?<\/code>/g) || []).sort();
  return JSON.stringify({ tags, holes, code });
}

/** Problems with a language's strings against the English source; empty when it is up to date. */
function checkStrings(code, strings, english) {
  const problems = [];
  for (const [key, value] of Object.entries(english)) {
    const t = strings[key];
    if (!t) { problems.push(`${code}: "${key}" is missing`); continue; }
    if (t.en !== hash(value)) { problems.push(`${code}: "${key}" is stale (the English changed); translate it again from: ${value}`); continue; }
    if (skeleton(t.text) !== skeleton(value)) { problems.push(`${code}: "${key}" must keep the English tags, {{…}}, %s and <code> as they are`); }
  }
  for (const key of Object.keys(strings)) {
    if (key !== '_meta' && !(key in english)) { problems.push(`${code}: "${key}" is not in the English page any more; remove it`); }
  }
  return problems;
}

function loadLanguages(dir = path.join(SITE, 'i18n')) {
  if (!fs.existsSync(dir)) { return []; }
  return fs.readdirSync(dir).filter((f) => f.endsWith('.json') && f !== 'glossary.json').sort().map((f) => {
    const strings = JSON.parse(fs.readFileSync(path.join(dir, f), 'utf8'));
    const meta = strings._meta || {};
    const code = f.replace(/\.json$/, '');
    return { code, strings, name: meta.name || code, hreflang: meta.hreflang || code, locale: meta.locale || code, dir: meta.dir || 'ltr' };
  });
}

function translate(html, strings) {
  html = eachElement(html, 'data-t', (el) => dropAttr(el.openTag, 'data-t') + (strings ? strings[el.value].text : el.inner) + el.closeTag);
  return html.replace(/<[a-zA-Z][^>]*\sdata-t-[\w-]+="[^"]*"[^>]*>/g, (tag) => {
    for (const m of [...tag.matchAll(/\sdata-t-([\w-]+)="([^"]+)"/g)]) {
      if (strings) { tag = tag.replace(new RegExp(`(\\s${m[1]}=")[^"]*(")`), (all, a, b) => a + esc(text(strings[m[2]].text)) + b); }
      tag = tag.replace(m[0], '');
    }
    return tag;
  });
}

// ---------------------------------------------------------------- the release notes

/** The notes' Markdown as HTML: with md.js, which the phone page ships; any HTML in them is escaped. */
function markdown(source) {
  const sandbox = { window: {} };
  vm.runInNewContext(fs.readFileSync(path.join(ROOT, 'extension', 'media', 'md.js'), 'utf8'), sandbox);
  // The release's own title is the page's h2, so the notes' headings go one level down.
  return sandbox.window.FaustianMarkdown.markdown(source).replace(/<(\/?)h([1-4])>/g, (all, close, n) => `<${close}h${Math.min(+n + 1, 5)}>`);
}

/** Notes cleaned for the site: no install section (the site's own is current), no names, no images. */
function cleanNotes(body) {
  let notes = String(body || '').replace(/\r\n/g, '\n');
  notes = notes.replace(/^##+\s*Install[^\n]*\n[\s\S]*?(?=^##\s|^\*\*Full changelog|(?![\s\S]))/gim, '');
  notes = notes.replace(/!\[[^\]]*\]\([^)]*\)/g, '');
  notes = notes.replace(/<sub>[\s\S]*?<\/sub>/g, '');
  notes = notes.replace(/ by @[\w-]+ in (https:\/\/github\.com\/[\w.-]+\/[\w.-]+\/pull\/(\d+))/g, ' ([#$2]($1))');
  notes = notes.replace(/(^|[\s(])@[\w-]+/g, '$1');
  return notes.replace(/\n{3,}/g, '\n\n').trim();
}

/** The bold lead-ins of the notes' "What's new" list, at most three. */
function whatsNew(body) {
  const m = /^##+\s*What['’]s new[^\n]*\n([\s\S]*?)(?=^##\s|(?![\s\S]))/im.exec(String(body || '').replace(/\r\n/g, '\n'));
  if (!m) { return []; }
  return [...m[1].matchAll(/^[-*]\s+\*\*(.+?)\*\*/gm)].map((x) => x[1].replace(/[.:]\s*$/, '')).slice(0, 3);
}

/**
 * Releases with the repository's own notes (site/notes/<tag>.md) put before a body that has no
 * "What's new" section of its own, such as the list GitHub writes by itself. A release's notes
 * show only once the release is published: a file for a tag with no release does nothing.
 */
function withNotes(releases, dir) {
  return (releases || []).map((r) => {
    const file = path.join(dir, `${r.tag_name}.md`);
    if (!r.tag_name || /^##+\s*What['’]s new/im.test(String(r.body || '')) || !fs.existsSync(file)) { return r; }
    const own = fs.readFileSync(file, 'utf8').trim();
    return { ...r, body: r.body ? `${own}\n\n${r.body}` : own };
  });
}

// ---------------------------------------------------------------- images

/** Width and height of a WebP or PNG file, or null. */
function imageSize(file) {
  const b = fs.readFileSync(file);
  if (b.toString('ascii', 1, 4) === 'PNG') { return { width: b.readUInt32BE(16), height: b.readUInt32BE(20) }; }
  if (b.toString('ascii', 0, 4) !== 'RIFF' || b.toString('ascii', 8, 12) !== 'WEBP') { return null; }
  const kind = b.toString('ascii', 12, 16);
  if (kind === 'VP8X') { return { width: 1 + b.readUIntLE(24, 3), height: 1 + b.readUIntLE(27, 3) }; }
  if (kind === 'VP8L') { const n = b.readUInt32LE(21); return { width: 1 + (n & 0x3fff), height: 1 + ((n >> 14) & 0x3fff) }; }
  if (kind === 'VP8 ') { return { width: b.readUInt16LE(26) & 0x3fff, height: b.readUInt16LE(28) & 0x3fff }; }
  return null;
}

/** Files over their budget: the hero 250 KB, og.png 300 KB, posters and stills 150 KB, videos (MP4, WebM) 2 MB. */
function budgetProblems(dir) {
  const problems = [];
  if (!fs.existsSync(dir)) { return problems; }
  const walk = (d) => fs.readdirSync(d, { withFileTypes: true }).flatMap((e) => (e.isDirectory() ? walk(path.join(d, e.name)) : [path.join(d, e.name)]));
  for (const file of walk(dir)) {
    const name = path.basename(file);
    const size = fs.statSync(file).size;
    let budget = 150e3;
    if (/^overview/.test(name)) { budget = 250e3; }
    if (name === 'og.png') { budget = 300e3; }
    if (/\.(mp4|webm)$/.test(name)) { budget = 2e6; }
    if (size > budget) { problems.push(`${path.relative(dir, file)} is ${Math.round(size / 1000)} KB, over its ${budget / 1000} KB budget`); }
  }
  return problems;
}

// ---------------------------------------------------------------- the pages

const PLATFORMS = {
  'darwin-arm64': 'macOS · Apple Silicon',
  'darwin-x64': 'macOS · Intel',
  'linux-x64': 'Linux · x64',
  'linux-arm64': 'Linux · ARM64',
  'win32-x64': 'Windows · x64',
  'win32-arm64': 'Windows · ARM64',
};

/** Download links of the offered release, by key (darwin-arm64, win32-x64-setup, …). */
function releaseAssets(offered) {
  const out = {};
  for (const a of (offered && offered.assets) || []) {
    const m = /-((?:darwin|linux|win32)-(?:arm64|x64)(?:-setup)?)\.(zip|tar\.gz|exe)$/.exec(a.name);
    if (m) { out[m[1]] = { url: a.browser_download_url, size: a.size, name: a.name }; }
  }
  return out;
}

/** The facts the page's data-if conditions test. */
function releaseFacts(offered, buildInfo, notes, notarizedSince) {
  const assets = releaseAssets(offered);
  // build-info.json says how the macOS build was signed; releases from before it existed count as
  // notarized from features.json's macosNotarizedSince on.
  const macos = buildInfo && buildInfo.macos ? buildInfo.macos
    : offered && notarizedSince && compareVersions(offered.tag_name, notarizedSince) >= 0 ? 'notarized' : 'adhoc';
  return {
    release: !!offered,
    prerelease: !!(offered && offered.prerelease),
    notarized: macos === 'notarized',
    winsigned: !!(buildInfo && buildInfo.windows === 'signed'),
    windows: Object.keys(assets).some((k) => k.startsWith('win32-')),
    whatsnew: notes.length > 0,
  };
}

function localDate(iso, locale) {
  try { return new Intl.DateTimeFormat(locale, { year: 'numeric', month: 'long', day: 'numeric', timeZone: 'UTC' }).format(new Date(iso)); } catch { return iso.slice(0, 10); }
}

/** Keeps or removes the elements with data-feature and data-if; puts the New pill on data-new. */
function applyConditions(html, states, facts, pill) {
  const test = (value, check) => value.split(/\s+/).every((v) => (v.startsWith('!') ? !check(v.slice(1)) : check(v)));
  const shown = (id) => {
    if (!states.has(id)) { throw new Error(`unknown feature "${id}" (not in features.json)`); }
    return states.get(id).state !== 'hidden';
  };
  const fact = (name) => {
    if (!(name in facts)) { throw new Error(`unknown condition "${name}"`); }
    return facts[name];
  };
  html = eachElement(html, 'data-feature', (el) => (test(el.value, shown) ? dropAttr(el.openTag, 'data-feature') + el.inner + el.closeTag : null));
  html = eachElement(html, 'data-if', (el) => (test(el.value, fact) ? dropAttr(el.openTag, 'data-if') + el.inner + el.closeTag : null));
  html = eachElement(html, 'data-new', (el) => {
    const isNew = states.has(el.value) && states.get(el.value).state === 'new';
    if (!states.has(el.value)) { throw new Error(`unknown feature "${el.value}" in data-new`); }
    return dropAttr(el.openTag, 'data-new') + el.inner + (isNew ? ` <span class="pill">${pill}</span>` : '') + el.closeTag;
  });
  return html;
}

/** The download links and sizes; a file the release does not have is left out. */
function applyAssets(html, assets, lang) {
  return eachElement(html, 'data-asset', (el) => {
    const a = assets[el.value];
    if (!a) { return null; }
    const mb = new Intl.NumberFormat(lang.locale.replace('_', '-'), { maximumFractionDigits: 0 }).format(a.size / 1048576);
    const open = dropAttr(el.openTag, 'data-asset').replace(/\shref="[^"]*"/, ` href="${esc(a.url)}"`).replace(/>$/, ` data-key="${el.value}">`);
    return open + el.inner.replace('{{size}}', `${mb} MB`) + el.closeTag;
  });
}

/** The parts the language changes: lang, dir, URLs, alternates, the language menu, the og locale. */
function languageParts(html, lang, langs, site) {
  const url = (l) => (l.code === 'en' ? site : `${site}${l.code}/`);
  const alternates = langs.map((l) => `<link rel="alternate" hreflang="${l.hreflang}" href="${url(l)}">`)
    .concat(`<link rel="alternate" hreflang="x-default" href="${site}">`).join('\n');
  const locales = langs.filter((l) => l.code !== lang.code).map((l) => `<meta property="og:locale:alternate" content="${l.locale}">`).join('\n');
  const menu = langs.map((l) => `<li><a href="{{root}}${l.code === 'en' ? '' : `${l.code}/`}" hreflang="${l.hreflang}" lang="${l.hreflang}"${l.code === lang.code ? ' aria-current="page"' : ''}>${esc(l.name)}</a></li>`).join('');
  return html
    .replace(/<html lang="[^"]*"/, `<html lang="${lang.hreflang}" dir="${lang.dir}"`)
    .replace('<!--alternates-->', alternates)
    .replace('<!--og-locales-->', `<meta property="og:locale" content="${lang.locale}">\n${locales}`)
    .replace('<!--languages-->', menu)
    .replace(/\{\{pageUrl\}\}/g, url(lang))
    .replace(/\{\{langName\}\}/g, esc(lang.name));
}

/** JSON-LD from the finished page: the app (with the cards as its features) and the FAQ. */
function jsonLd(html, ctx) {
  const features = [...html.matchAll(/<h3 data-ld="feature"[^>]*>([\s\S]*?)<\/h3>/g)].map((m) => text(m[1].replace(/<span class="pill">[\s\S]*?<\/span>/, '')));
  const faq = [...html.matchAll(/<summary data-ld="q"[^>]*>([\s\S]*?)<\/summary>\s*<p data-ld="a"[^>]*>([\s\S]*?)<\/p>/g)]
    .map((m) => ({ '@type': 'Question', name: text(m[1]), acceptedAnswer: { '@type': 'Answer', text: text(m[2]) } }));
  const shots = [...new Set([...html.matchAll(/<img [^>]*src="([^"]+)"[^>]*data-ld="screenshot"/g)].map((m) => new URL(m[1], ctx.pageUrl).href))];
  const app = {
    '@context': 'https://schema.org',
    '@type': 'SoftwareApplication',
    name: 'Faustian',
    description: ctx.description,
    applicationCategory: 'DeveloperApplication',
    applicationSubCategory: 'Code editor',
    operatingSystem: ctx.facts.windows ? 'macOS, Linux, Windows' : 'macOS, Linux',
    url: ctx.pageUrl,
    inLanguage: ctx.lang.hreflang,
    image: `${ctx.site}icon-512.png`,
    screenshot: shots,
    license: 'https://opensource.org/licenses/MIT',
    isAccessibleForFree: true,
    offers: { '@type': 'Offer', price: '0', priceCurrency: 'USD' },
    sameAs: [`https://github.com/${ctx.repo}`],
    featureList: features,
  };
  if (ctx.offered) {
    Object.assign(app, {
      softwareVersion: ctx.offered.tag_name.replace(/^v/, ''),
      datePublished: ctx.offered.published_at.slice(0, 10),
      releaseNotes: `${ctx.site}changelog/`,
      downloadUrl: Object.values(ctx.assets).map((a) => a.url),
    });
  } else {
    app.downloadUrl = `https://github.com/${ctx.repo}/releases`;
  }
  const blocks = [app];
  if (faq.length) { blocks.push({ '@context': 'https://schema.org', '@type': 'FAQPage', inLanguage: ctx.lang.hreflang, mainEntity: faq }); }
  return blocks.map((b) => `<script type="application/ld+json">\n${JSON.stringify(b, null, 1).replace(/</g, '\\u003c')}\n</script>`).join('\n');
}

/** Points an image at its translated copy (images/<code>/name) when there is one. */
function localImages(html, lang, imagesDir) {
  if (lang.code === 'en') { return html; }
  return html.replace(/(src|srcset|poster|data-poster2x)="([^"]+)"/g, (all, name, value) => `${name}="${value.replace(/\{\{root\}\}images\/([\w.@-]+)/g, (m, file) => (fs.existsSync(path.join(imagesDir, lang.code, file)) ? `{{root}}images/${lang.code}/${file}` : m))}"`);
}

/** One finished page of the home page, in one language. */
function renderPage(template, ctx) {
  const { lang, langs, english } = ctx;
  let html = translate(template, lang.code === 'en' ? null : lang.strings);
  const pill = lang.code === 'en' ? english['ui.new'] : lang.strings['ui.new'].text;
  html = applyConditions(html, ctx.states, ctx.facts, pill);
  html = applyAssets(html, ctx.assets, lang);
  html = localImages(html, lang, ctx.imagesDir);
  html = languageParts(html, lang, langs, ctx.site);
  const notes = ctx.notes.map((n) => `<li><a href="{{root}}changelog/#${esc(ctx.offered.tag_name)}">${esc(n)}</a></li>`).join('');
  html = html.replace('<!--whatsnew-->', notes);
  // The source's notes for editors are not for visitors.
  html = html.replace(/<!--(?!jsonld-->)[\s\S]*?-->/g, '');
  const offered = ctx.offered;
  const values = {
    root: lang.code === 'en' ? '' : '../',
    site: ctx.site,
    repo: ctx.repo,
    version: offered ? offered.tag_name.replace(/^v/, '') : '',
    tag: offered ? offered.tag_name : '',
    date: offered ? localDate(offered.published_at, lang.hreflang) : '',
    releaseUrl: offered ? offered.html_url : `https://github.com/${ctx.repo}/releases`,
  };
  html = html.replace(/\{\{(\w+)\}\}/g, (all, k) => {
    if (!(k in values)) { throw new Error(`unknown placeholder {{${k}}}`); }
    return esc(values[k]);
  });
  // In right-to-left text a version such as 2.0.0-beta.2 is turned around ("beta.2-2.0.0"):
  // isolate it in the body's text (not in attributes, scripts or the head).
  if (lang.dir === 'rtl' && values.version) {
    const at = html.indexOf('<body');
    html = html.slice(0, at) + html.slice(at).replace(/(<script\b[\s\S]*?<\/script>)|>([^<]+)</g, (all, script, text) => (script ? all : `>${text.split(values.version).join(`<bdi>${values.version}</bdi>`)}<`));
  }
  const description = attr(/<meta name="description"[^>]*>/.exec(html)[0], 'content');
  html = html.replace('<!--jsonld-->', jsonLd(html, { ...ctx, pageUrl: ctx.site + (lang.code === 'en' ? '' : `${lang.code}/`), description }));
  return html.replace(/\sdata-ld="[^"]*"/g, '');
}

function renderChangelog(template, style, releases, repo) {
  const list = usable(releases).sort((a, b) => Date.parse(b.published_at) - Date.parse(a.published_at)).slice(0, 20);
  const items = list.map((r) => {
    const version = r.tag_name.replace(/^v/, '');
    const pre = r.prerelease ? ' <span class="tag">Pre-release</span>' : '';
    return `<article class="release" id="${esc(r.tag_name)}">
<h2><a href="#${esc(r.tag_name)}">${esc(version)}</a>${pre}</h2>
<p class="when"><time datetime="${r.published_at.slice(0, 10)}">${localDate(r.published_at, 'en')}</time> · <a href="${esc(r.html_url)}">On GitHub</a></p>
<div class="notes">${markdown(cleanNotes(r.body)) || '<p>No notes.</p>'}</div>
</article>`;
  }).join('\n');
  return template.replace('<!--style-->', style).replace('<!--releases-->', items || '<p>No releases yet.</p>').replace(/\{\{repo\}\}/g, repo);
}

function renderLlms(template, config, states, ctx) {
  const shown = config.features.filter((f) => states.get(f.id).state !== 'hidden');
  const features = shown.filter((f) => f.text).map((f) => `- ${f.text}`).join('\n');
  const fits = shown.flatMap((f) => f.fits || []).map((s) => `- ${s}`).join('\n');
  const values = {
    version: ctx.offered ? `${ctx.offered.tag_name.replace(/^v/, '')} (${ctx.offered.prerelease ? 'pre-release' : 'stable'}, ${ctx.offered.published_at.slice(0, 10)})` : 'none yet',
    platforms: ctx.facts.windows ? 'macOS (Apple Silicon, Intel), Linux (x64, ARM64) and Windows (x64)' : 'macOS (Apple Silicon, Intel) and Linux (x64, ARM64). No Windows build yet',
    macos: ctx.facts.notarized
      ? 'macOS builds are signed and notarized by Apple; they open without a warning.'
      : 'macOS builds are not notarized yet; after installing, run `xattr -dr com.apple.quarantine /Applications/Faustian.app` once.',
    status: ctx.facts.prerelease ? 'beta (the newest release is a pre-release)' : 'stable',
    features,
    fits,
    site: ctx.site,
    repo: ctx.repo,
  };
  return template.replace(/\{\{(\w+)\}\}/g, (all, k) => {
    if (!(k in values)) { throw new Error(`unknown placeholder {{${k}}} in llms.txt`); }
    return values[k];
  });
}

function renderSitemap(site, langs, lastmod) {
  const alts = langs.map((l) => `    <xhtml:link rel="alternate" hreflang="${l.hreflang}" href="${l.code === 'en' ? site : `${site}${l.code}/`}"/>`)
    .concat(`    <xhtml:link rel="alternate" hreflang="x-default" href="${site}"/>`).join('\n');
  const urls = langs.map((l) => `  <url>\n    <loc>${l.code === 'en' ? site : `${site}${l.code}/`}</loc>\n    <lastmod>${lastmod}</lastmod>\n${alts}\n  </url>`);
  urls.push(`  <url>\n    <loc>${site}changelog/</loc>\n    <lastmod>${lastmod}</lastmod>\n  </url>`);
  for (const page of PAGES) { urls.push(`  <url>\n    <loc>${site}${page}/</loc>\n    <lastmod>${lastmod}</lastmod>\n  </url>`); }
  return `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9" xmlns:xhtml="http://www.w3.org/1999/xhtml">\n${urls.join('\n')}\n</urlset>\n`;
}

// ---------------------------------------------------------------- checks on the finished site

/** Problems in the built folder: links, anchors, images, JSON-LD, requests to other hosts. */
function checkSite(out, site) {
  const problems = [];
  const pages = [];
  const walk = (d) => fs.readdirSync(d, { withFileTypes: true }).flatMap((e) => (e.isDirectory() ? walk(path.join(d, e.name)) : [path.join(d, e.name)]));
  for (const file of walk(out)) { if (file.endsWith('.html') && !file.includes(`${path.sep}remote${path.sep}`)) { pages.push(file); } }
  const ids = new Map(pages.map((p) => [p, new Set([...fs.readFileSync(p, 'utf8').matchAll(/\sid="([^"]+)"/g)].map((m) => m[1]))]));
  const host = new URL(site).host;
  for (const page of pages) {
    const rel = path.relative(out, page);
    const html = fs.readFileSync(page, 'utf8');
    if (/\{\{|\sdata-(t|t-[\w-]+|feature|if|new|asset)="/.test(html)) { problems.push(`${rel}: a placeholder or build attribute is left`); }
    for (const m of html.matchAll(/<img\b[^>]*>/g)) {
      for (const a of ['alt', 'width', 'height']) { if (attr(m[0], a) === null) { problems.push(`${rel}: <img> without ${a}: ${m[0].slice(0, 80)}`); } }
      const src = attr(m[0], 'src');
      if (src && !/^https?:/.test(src)) {
        const file = path.resolve(path.dirname(page), src);
        if (!fs.existsSync(file)) { problems.push(`${rel}: missing image ${src}`); continue; }
        const size = imageSize(file);
        const w = +attr(m[0], 'width');
        const h = +attr(m[0], 'height');
        if (size && w && h && Math.abs(size.width / size.height - w / h) > 0.02) { problems.push(`${rel}: ${src} is ${size.width}×${size.height}, not in the ratio of width="${w}" height="${h}"`); }
      }
    }
    // A video: silent, not fetched until it plays, with a poster of its own shape and an MP4
    // (H.264) before any other format, since Safari on the iPhone plays no VP9 WebM.
    for (const m of html.matchAll(/<video\b[^>]*>([\s\S]*?)<\/video>/g)) {
      const tag = m[0].slice(0, m[0].indexOf('>') + 1);
      for (const a of ['muted', 'playsinline', 'controls']) { if (!new RegExp(`\\s${a}(\\s|>|=)`).test(tag)) { problems.push(`${rel}: <video> without ${a}: ${tag.slice(0, 80)}`); } }
      if (/\sautoplay(\s|>|=)/.test(tag)) { problems.push(`${rel}: <video> with autoplay (the page's script plays it while it is in view): ${tag.slice(0, 80)}`); }
      if (attr(tag, 'preload') !== 'none') { problems.push(`${rel}: <video> without preload="none": ${tag.slice(0, 80)}`); }
      for (const a of ['aria-label', 'width', 'height', 'poster']) { if (attr(tag, a) === null) { problems.push(`${rel}: <video> without ${a}: ${tag.slice(0, 80)}`); } }
      const w = +attr(tag, 'width');
      const h = +attr(tag, 'height');
      for (const a of ['poster', 'data-poster2x']) {
        const src = attr(tag, a);
        if (!src) { continue; }
        const file = path.resolve(path.dirname(page), src);
        if (!fs.existsSync(file)) { problems.push(`${rel}: missing poster ${src}`); continue; }
        const size = imageSize(file);
        if (size && w && h && Math.abs(size.width / size.height - w / h) > 0.02) { problems.push(`${rel}: ${src} is ${size.width}×${size.height}, not in the ratio of width="${w}" height="${h}"`); }
      }
      const sources = [...m[1].matchAll(/<source\b[^>]*>/g)].map((x) => ({ src: attr(x[0], 'src'), type: attr(x[0], 'type') }));
      if (!sources.length || sources[0].type !== 'video/mp4') { problems.push(`${rel}: a <video> must offer an MP4 first: ${tag.slice(0, 80)}`); }
      for (const x of sources) { if (!x.src || !fs.existsSync(path.resolve(path.dirname(page), x.src))) { problems.push(`${rel}: missing video ${x.src}`); } }
    }
    // Anything the browser loads by itself must come from this site.
    for (const m of html.matchAll(/<(img|script|source|video|iframe|link)\b[^>]*>/g)) {
      const tag = m[0];
      const isLink = m[1] === 'link';
      const rels = isLink ? (attr(tag, 'rel') || '') : '';
      if (isLink && !/stylesheet|icon|preload|prefetch|manifest|modulepreload/.test(rels)) { continue; }
      for (const a of ['src', 'href', 'poster', 'data-poster2x', 'srcset']) {
        const v = attr(tag, a);
        if (v && /^(https?:)?\/\//.test(v) && new URL(v, site).host !== host) { problems.push(`${rel}: loads from another host: ${v}`); }
      }
    }
    if (/@import|url\(\s*['"]?(https?:)?\/\//.test(html.replace(/<script type="application\/ld\+json">[\s\S]*?<\/script>/g, ''))) { problems.push(`${rel}: CSS loads from another host`); }
    for (const m of html.matchAll(/<a\b[^>]*\shref="([^"]+)"/g)) {
      const href = m[1].replace(/&amp;/g, '&');
      if (/^(https?:|mailto:)/.test(href)) { continue; }
      const [target, anchor] = href.split('#');
      let file = target ? path.resolve(path.dirname(page), target) : page;
      if (target && (target.endsWith('/') || fs.existsSync(file) && fs.statSync(file).isDirectory())) { file = path.join(file, 'index.html'); }
      if (!fs.existsSync(file)) { problems.push(`${rel}: broken link ${href}`); continue; }
      if (anchor && file.endsWith('.html') && !(ids.get(file) || new Set()).has(decodeURIComponent(anchor))) { problems.push(`${rel}: link to a missing anchor ${href}`); }
    }
    for (const m of html.matchAll(/<script type="application\/ld\+json">([\s\S]*?)<\/script>/g)) {
      try { JSON.parse(m[1]); } catch (e) { problems.push(`${rel}: JSON-LD does not parse: ${e.message}`); }
    }
    if (/denizgolbas(?!\.github\.io|\/faustian)/i.test(html.replace(/github\.com\/denizgolbas\/faustian[^"\s<]*/g, ''))) { problems.push(`${rel}: an author name is on the page`); }
  }
  return problems;
}

// ---------------------------------------------------------------- the whole build

/**
 * Builds the site. `data` comes from GitHub (see fetchData) or from a fixture in tests:
 * { releases, prs: {n: {merged, sha}}, isAncestor(sha, tag), buildInfo, now, lastmod }
 */
function build(out, data, options = {}) {
  const site = options.site || SITE;
  const config = JSON.parse(fs.readFileSync(path.join(site, 'features.json'), 'utf8'));
  const template = fs.readFileSync(path.join(site, 'index.html'), 'utf8');
  const english = sourceStrings(template);
  const langs = [{ code: 'en', name: 'English', hreflang: 'en', locale: 'en_US', dir: 'ltr', strings: null }, ...loadLanguages(path.join(site, 'i18n'))];
  const problems = [];
  for (const l of langs.slice(1)) { problems.push(...checkStrings(l.code, l.strings, english)); }
  const imagesDir = path.join(site, 'images');
  problems.push(...budgetProblems(imagesDir));
  if (problems.length) { throw new Error(`the site was not built:\n- ${problems.join('\n- ')}`); }

  const releases = withNotes(data.releases, path.join(site, 'notes'));
  const offered = offeredRelease(releases);
  const now = data.now || Date.now();
  const states = featureStates(config, { releases, offered, prs: data.prs, isAncestor: data.isAncestor, now });
  const notes = offered ? whatsNew(offered.body) : [];
  const facts = releaseFacts(offered, data.buildInfo, notes, config.macosNotarizedSince);
  const assets = releaseAssets(offered);
  const ctx = { langs, english, states, facts, assets, offered, notes, imagesDir, site: config.site, repo: config.repo };

  fs.rmSync(out, { recursive: true, force: true });
  fs.mkdirSync(out, { recursive: true });
  for (const lang of langs) {
    const dir = lang.code === 'en' ? out : path.join(out, lang.code);
    fs.mkdirSync(dir, { recursive: true });
    fs.writeFileSync(path.join(dir, 'index.html'), renderPage(template, { ...ctx, lang }));
  }
  const style = /<style>[\s\S]*?<\/style>/.exec(template)[0];
  fs.mkdirSync(path.join(out, 'changelog'), { recursive: true });
  fs.writeFileSync(path.join(out, 'changelog', 'index.html'), renderChangelog(fs.readFileSync(path.join(site, 'changelog.html'), 'utf8'), style, releases, config.repo));
  for (const page of PAGES) {
    fs.mkdirSync(path.join(out, page), { recursive: true });
    fs.writeFileSync(path.join(out, page, 'index.html'), fs.readFileSync(path.join(site, `${page}.html`), 'utf8').replace('<!--style-->', style).replace(/\{\{repo\}\}/g, config.repo));
  }
  fs.writeFileSync(path.join(out, 'llms.txt'), renderLlms(fs.readFileSync(path.join(site, 'llms.txt'), 'utf8'), config, states, ctx));
  fs.writeFileSync(path.join(out, 'sitemap.xml'), renderSitemap(config.site, langs, data.lastmod || new Date(now).toISOString().slice(0, 10)));
  if (fs.existsSync(imagesDir)) { fs.cpSync(imagesDir, path.join(out, 'images'), { recursive: true }); }
  const icon = path.join(ROOT, 'assets', 'icon-512.png');
  if (fs.existsSync(icon)) { fs.copyFileSync(icon, path.join(out, 'icon-512.png')); }

  const after = checkSite(out, config.site);
  if (after.length) { throw new Error(`the built site has problems:\n- ${after.join('\n- ')}`); }
  return { offered, states, facts, langs: langs.map((l) => l.code) };
}

// ---------------------------------------------------------------- GitHub

async function fetchData(repo) {
  const token = process.env.GH_TOKEN || process.env.GITHUB_TOKEN;
  const headers = { Accept: 'application/vnd.github+json', 'User-Agent': 'faustian-site-build' };
  if (token) { headers.Authorization = `Bearer ${token}`; }
  const api = async (p) => {
    const r = await fetch(`https://api.github.com/${p}`, { headers });
    if (!r.ok) { throw new Error(`GitHub API ${p}: ${r.status}`); }
    return r.json();
  };
  const releases = await api(`repos/${repo}/releases?per_page=100`);
  const config = JSON.parse(fs.readFileSync(path.join(SITE, 'features.json'), 'utf8'));
  const prs = {};
  for (const n of new Set(config.features.flatMap((f) => f.prs || []))) {
    const p = await api(`repos/${repo}/pulls/${n}`);
    prs[n] = { merged: !!p.merged_at, sha: p.merge_commit_sha };
  }
  const offered = offeredRelease(releases);
  let buildInfo = null;
  const info = offered && (offered.assets || []).find((a) => a.name === 'build-info.json');
  if (info) {
    const r = await fetch(info.browser_download_url, { headers: { 'User-Agent': 'faustian-site-build' } });
    if (r.ok) { buildInfo = await r.json(); }
  }
  const isAncestor = (sha, tag) => {
    try {
      execFileSync('git', ['merge-base', '--is-ancestor', sha, `refs/tags/${tag}`], { cwd: ROOT, stdio: 'pipe' });
      return true;
    } catch (e) {
      if (e.status === 1) { return false; }
      throw new Error(`git cannot compare ${sha} with ${tag} (is the checkout complete, with tags? fetch-depth: 0): ${String(e.stderr || e.message).trim()}`);
    }
  };
  let lastmod;
  try { lastmod = execFileSync('git', ['log', '-1', '--format=%cs', '--', 'site'], { cwd: ROOT, encoding: 'utf8' }).trim(); } catch { /* no git */ }
  const dates = [lastmod, offered && offered.published_at.slice(0, 10)].filter(Boolean).sort();
  return { releases, prs, isAncestor, buildInfo, lastmod: dates[dates.length - 1] };
}

/** Writes the English strings with their hashes, for translators: key → { en, text }. */
function extract(file) {
  const english = sourceStrings(fs.readFileSync(path.join(SITE, 'index.html'), 'utf8'));
  const out = {};
  for (const [k, v] of Object.entries(english)) { out[k] = { en: hash(v), text: v }; }
  fs.writeFileSync(file, `${JSON.stringify(out, null, 2)}\n`);
}

async function main(argv) {
  const args = argv.slice(2);
  const flag = (name) => { const i = args.indexOf(name); return i >= 0 ? args.splice(i, 2)[1] : null; };
  const fixture = flag('--fixture');
  const extractTo = flag('--extract');
  if (extractTo) { extract(path.resolve(extractTo)); console.log(`wrote ${extractTo}`); return; }
  if (args[0] === '--check') {
    // Only the strings: every language against the English page, without GitHub or a build.
    const english = sourceStrings(fs.readFileSync(path.join(SITE, 'index.html'), 'utf8'));
    const only = args[1];
    const problems = loadLanguages().filter((l) => !only || l.code === only).flatMap((l) => checkStrings(l.code, l.strings, english));
    if (problems.length) { throw new Error(problems.join('\n')); }
    console.log(`strings up to date: ${only || 'every language'} (${Object.keys(english).length} keys)`);
    return;
  }
  const out = path.resolve(args[0] || '_site');
  const config = JSON.parse(fs.readFileSync(path.join(SITE, 'features.json'), 'utf8'));
  let data;
  if (fixture) {
    const f = JSON.parse(fs.readFileSync(fixture, 'utf8'));
    data = { ...f, isAncestor: (sha, tag) => ((f.ancestors || {})[tag] || []).includes(sha), now: f.now ? Date.parse(f.now) : undefined };
  } else {
    data = await fetchData(config.repo);
  }
  const result = build(out, data);
  const label = (s) => `${s.state}${s.first ? ` (first in ${s.first.tag_name})` : ''}`;
  console.log(`built ${out} for ${result.offered ? result.offered.tag_name : 'no release'} in ${result.langs.length} languages`);
  for (const [id, s] of result.states) { console.log(`  ${id.padEnd(16)} ${label(s)}`); }
  console.log(`  facts: ${Object.entries(result.facts).map(([k, v]) => `${k}=${v}`).join(' ')}`);
}

module.exports = {
  parseVersion, compareVersions, offeredRelease, featureStates, sourceStrings, checkStrings, hash, skeleton,
  cleanNotes, whatsNew, withNotes, markdown, imageSize, budgetProblems, releaseAssets, releaseFacts, applyConditions, build, checkSite,
};

if (require.main === module) {
  main(process.argv).catch((e) => { console.error(e.message); process.exit(1); });
}
