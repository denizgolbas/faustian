// Work item files: Markdown with front matter, in a strict subset of YAML that Faustian writes
// itself (`key: scalar` and `key: [scalar, ...]`), so no npm package is needed. Anything outside
// that subset is refused rather than guessed at: a file Faustian cannot read is shown as an error
// and never overwritten.
//
// The body has the description in prose, then `## Acceptance` as a checklist and `## Result`.

const FIELD_ORDER = ['id', 'parent', 'order', 'title', 'status', 'flags', 'owner', 'folder', 'branch', 'blockedBy', 'pr', 'createdBy', 'draft', 'created', 'updated', 'rev'];

class FrontMatterError extends Error {}

// ---------------------------------------------------------------- scalars

/** A plain scalar that YAML would read back as something other than this same string. */
function needsQuotes(s) {
  if (s === '') { return true; }
  if (/^\s|\s$/.test(s)) { return true; }
  if (/^[-?:,[\]{}#&*!|>'"%@`]/.test(s)) { return true; }
  if (/[:#]/.test(s) && /(: |:$| #)/.test(s)) { return true; }
  if (/[,[\]{}]/.test(s)) { return true; } // inside flow lists these end an item
  if (/[\n\r\t\\]/.test(s) || /[\u0000-\u001f\u007f]/.test(s)) { return true; }
  if (/^(true|false|yes|no|on|off|null|~|y|n)$/i.test(s)) { return true; }
  if (/^[-+]?(\d[\d_]*)?(\.\d+)?([eE][-+]?\d+)?$/.test(s) || /^0[xo]/i.test(s) || /^[-+]?\.(inf|nan)$/i.test(s)) { return true; }
  return false;
}

function writeScalar(v) {
  if (v === null || v === undefined) { return ''; }
  if (typeof v === 'boolean') { return v ? 'true' : 'false'; }
  if (typeof v === 'number') {
    if (!Number.isFinite(v)) { throw new FrontMatterError('numbers must be finite'); }
    return String(v);
  }
  const s = String(v);
  // JSON's double-quoted strings are valid YAML double-quoted strings.
  return needsQuotes(s) ? JSON.stringify(s) : s;
}

/** Reads one scalar starting at `text[i]`; stops at `stop` characters outside quotes. */
function readScalar(text, i, stops) {
  while (text[i] === ' ') { i++; }
  if (text[i] === '"') {
    let j = i + 1;
    while (j < text.length && text[j] !== '"') { j += text[j] === '\\' ? 2 : 1; }
    if (j >= text.length) { throw new FrontMatterError('unclosed quote'); }
    let value;
    try { value = JSON.parse(text.slice(i, j + 1)); } catch { throw new FrontMatterError('a quoted value Faustian cannot read'); }
    return { value, end: j + 1, quoted: true };
  }
  if (text[i] === "'") {
    let j = i + 1;
    let out = '';
    for (;;) {
      if (j >= text.length) { throw new FrontMatterError('unclosed quote'); }
      if (text[j] === "'") {
        if (text[j + 1] === "'") { out += "'"; j += 2; continue; }
        break;
      }
      out += text[j++];
    }
    return { value: out, end: j + 1, quoted: true };
  }
  let j = i;
  while (j < text.length && !stops.includes(text[j])) {
    if (text[j] === '#' && text[j - 1] === ' ') { break; }
    j++;
  }
  const raw = text.slice(i, j).trim();
  if (/^[&*!|>{]/.test(raw)) { throw new FrontMatterError(`YAML Faustian does not read: ${raw.slice(0, 20)}`); }
  return { value: plain(raw), end: j, quoted: false };
}

/** What a plain (unquoted) scalar means. */
function plain(raw) {
  if (raw === '' || raw === '~' || raw === 'null') { return null; }
  if (raw === 'true') { return true; }
  if (raw === 'false') { return false; }
  if (/^-?\d+$/.test(raw) && Math.abs(Number(raw)) <= Number.MAX_SAFE_INTEGER) { return Number(raw); }
  if (/^-?\d+\.\d+$/.test(raw)) { return Number(raw); }
  return raw;
}

function rest(text, i) {
  const after = text.slice(i).trim();
  if (after && !after.startsWith('#')) { throw new FrontMatterError(`unexpected text: ${after.slice(0, 20)}`); }
}

// ---------------------------------------------------------------- the block

/** `{ data, body }` from a file's text. Throws FrontMatterError when it is not the subset. */
function parse(text) {
  const src = String(text).replace(/^﻿/, '').replace(/\r\n/g, '\n');
  if (!src.startsWith('---\n')) { throw new FrontMatterError('no front matter'); }
  const close = src.indexOf('\n---', 3);
  if (close < 0 || (src[close + 4] !== undefined && src[close + 4] !== '\n')) { throw new FrontMatterError('front matter is not closed'); }
  const block = src.slice(4, close);
  const body = src.slice(close + 5).replace(/^\n/, '');
  const data = {};
  for (const line of block.split('\n')) {
    if (!line.trim() || line.trim().startsWith('#')) { continue; }
    if (/^\s/.test(line)) { throw new FrontMatterError('nested or multi-line values are not read'); }
    const m = /^([A-Za-z_][\w-]*):(?: |$)(.*)$/.exec(line);
    if (!m) { throw new FrontMatterError(`a line Faustian cannot read: ${line.slice(0, 30)}`); }
    const key = m[1];
    if (Object.prototype.hasOwnProperty.call(data, key)) { throw new FrontMatterError(`${key} is given twice`); }
    const value = m[2];
    if (value.trim().startsWith('[')) {
      const list = [];
      let i = value.indexOf('[') + 1;
      for (;;) {
        while (value[i] === ' ') { i++; }
        if (value[i] === ']') { i++; break; }
        if (i >= value.length) { throw new FrontMatterError(`${key}: list is not closed`); }
        const item = readScalar(value, i, [',', ']']);
        if (item.value !== null || item.quoted) { list.push(item.quoted ? item.value : String(item.value)); }
        i = item.end;
        while (value[i] === ' ') { i++; }
        if (value[i] === ',') { i++; continue; }
        if (value[i] === ']') { i++; break; }
        throw new FrontMatterError(`${key}: list is not closed`);
      }
      rest(value, i);
      data[key] = list;
    } else {
      const s = readScalar(value, 0, []);
      rest(value, s.end);
      data[key] = s.value;
    }
  }
  return { data, body };
}

/** The file's text from `data` and `body`; keys in the usual order, then any others. */
function stringify(data, body) {
  const keys = [...FIELD_ORDER.filter((k) => k in data), ...Object.keys(data).filter((k) => !FIELD_ORDER.includes(k)).sort()];
  const lines = ['---'];
  for (const key of keys) {
    const v = data[key];
    if (v === undefined || v === null || (Array.isArray(v) && !v.length && key !== 'flags')) { continue; }
    if (!/^[A-Za-z_][\w-]*$/.test(key)) { throw new FrontMatterError(`bad key ${key}`); }
    if (Array.isArray(v)) { lines.push(`${key}: [${v.map((x) => writeScalar(String(x))).join(', ')}]`); }
    else if (typeof v === 'object') { throw new FrontMatterError(`${key}: nested values are not written`); }
    else { lines.push(`${key}: ${writeScalar(v)}`); }
  }
  lines.push('---', '');
  const text = lines.join('\n') + String(body || '').replace(/\s+$/, '');
  return text.endsWith('\n') ? text : text + '\n';
}

// ---------------------------------------------------------------- the body

/** `{ description, criteria: [{text, done}], result }` from an item's body. */
function parseBody(body) {
  const sections = { description: [], acceptance: null, result: null };
  let current = 'description';
  for (const line of String(body || '').split('\n')) {
    const h = /^##\s+(.+?)\s*$/.exec(line);
    if (h && /^acceptance$/i.test(h[1])) { current = 'acceptance'; sections.acceptance = []; continue; }
    if (h && /^result$/i.test(h[1])) { current = 'result'; sections.result = []; continue; }
    sections[current].push(line);
  }
  const trim = (lines) => (lines || []).join('\n').replace(/^\s*\n/, '').replace(/\s+$/, '');
  const criteria = [];
  for (const line of sections.acceptance || []) {
    const m = /^\s*[-*]\s+\[([ xX])\]\s+(.*)$/.exec(line);
    if (m) { criteria.push({ text: m[2].trim(), done: m[1] !== ' ' }); }
    else if (line.trim() && criteria.length) { criteria[criteria.length - 1].text += ` ${line.trim()}`; }
  }
  return { description: trim(sections.description), criteria, result: trim(sections.result) };
}

function stringifyBody({ description, criteria, result }) {
  const parts = [];
  if (description && description.trim()) { parts.push(description.trim()); }
  if (criteria && criteria.length) { parts.push(`## Acceptance\n\n${criteria.map((c) => `- [${c.done ? 'x' : ' '}] ${String(c.text).replace(/\s*\n\s*/g, ' ').trim()}`).join('\n')}`); }
  if (result && result.trim()) { parts.push(`## Result\n\n${result.trim()}`); }
  return parts.join('\n\n');
}

module.exports = { parse, stringify, parseBody, stringifyBody, FrontMatterError, needsQuotes };
