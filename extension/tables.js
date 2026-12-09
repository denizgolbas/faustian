// Reads spreadsheets into plain rows for the table viewer: .xlsx/.xlsm (a zip of XML files) and
// delimited text (.csv/.tsv). No dependencies: the zip is read with Node's own inflate.
const fs = require('fs');
const zlib = require('zlib');

const MAX_ROWS = 2000;
const MAX_COLS = 100;

/**
 * Reads the files of a zip archive that `wanted` asks for.
 * @param {Buffer} buf
 * @param {(name: string) => boolean} wanted
 * @returns {Map<string, string>} File name → text.
 */
function unzip(buf, wanted) {
  const out = new Map();
  // The central directory is located through the end record, searched from the back.
  let end = buf.length - 22;
  while (end >= 0 && buf.readUInt32LE(end) !== 0x06054b50) { end -= 1; }
  if (end < 0) { throw new Error('not a zip file'); }
  const count = buf.readUInt16LE(end + 10);
  let p = buf.readUInt32LE(end + 16);
  for (let i = 0; i < count && buf.readUInt32LE(p) === 0x02014b50; i++) {
    const method = buf.readUInt16LE(p + 10);
    const size = buf.readUInt32LE(p + 20);
    const nameLength = buf.readUInt16LE(p + 28);
    const extraLength = buf.readUInt16LE(p + 30);
    const commentLength = buf.readUInt16LE(p + 32);
    const local = buf.readUInt32LE(p + 42);
    const name = buf.toString('utf8', p + 46, p + 46 + nameLength);
    if (wanted(name)) {
      const start = local + 30 + buf.readUInt16LE(local + 26) + buf.readUInt16LE(local + 28);
      const data = buf.subarray(start, start + size);
      out.set(name, (method === 0 ? data : zlib.inflateRawSync(data)).toString('utf8'));
    }
    p += 46 + nameLength + extraLength + commentLength;
  }
  return out;
}

const ENTITIES = { amp: '&', lt: '<', gt: '>', quot: '"', apos: "'" };
const unescapeXml = (s) => s.replace(/&(#x?[0-9a-fA-F]+|\w+);/g, (all, e) => (e[0] === '#' ? String.fromCodePoint(e[1] === 'x' ? parseInt(e.slice(2), 16) : Number(e.slice(1))) : ENTITIES[e] ?? all));
const attr = (tag, name) => { const m = tag.match(new RegExp(`\\b${name}="([^"]*)"`)); return m ? unescapeXml(m[1]) : null; };

/** Column letters to a zero-based index: A → 0, Z → 25, AA → 26. */
function columnIndex(ref) {
  let n = 0;
  for (const ch of ref) { if (ch >= 'A' && ch <= 'Z') { n = n * 26 + ch.charCodeAt(0) - 64; } else { break; } }
  return n - 1;
}

/** An Excel serial day as a date, with the time when there is one. */
function serialToDate(serial) {
  const ms = Math.round((serial - 25569) * 86400000);
  const iso = new Date(ms).toISOString();
  return serial % 1 === 0 ? iso.slice(0, 10) : `${iso.slice(0, 10)} ${iso.slice(11, 16)}`;
}

/** Which cell styles are date formats (index into cellXfs → true). */
function dateStyles(stylesXml) {
  if (!stylesXml) { return []; }
  const custom = new Map();
  for (const m of stylesXml.matchAll(/<numFmt\b[^>]*>/g)) { custom.set(Number(attr(m[0], 'numFmtId')), attr(m[0], 'formatCode') || ''); }
  const xfs = (stylesXml.match(/<cellXfs\b[\s\S]*?<\/cellXfs>/) || [''])[0];
  return [...xfs.matchAll(/<xf\b[^>]*>/g)].map((m) => {
    const id = Number(attr(m[0], 'numFmtId'));
    if ((id >= 14 && id <= 22) || (id >= 45 && id <= 47)) { return true; }
    // A custom format is a date when it has day, month or year letters outside quotes and brackets.
    const code = (custom.get(id) || '').replace(/"[^"]*"|\[[^\]]*\]/g, '');
    return /[dmy]/i.test(code) && !/[#0]/.test(code.replace(/[^#0dmy]/gi, '').replace(/[dmy]/gi, ''));
  });
}

/**
 * @param {string} file
 * @returns {{sheets: {name: string, rows: string[][], total: number}[]}}
 */
function readXlsx(file) {
  const files = unzip(fs.readFileSync(file), (n) => /^xl\/(workbook\.xml|_rels\/workbook\.xml\.rels|sharedStrings\.xml|styles\.xml|worksheets\/[^/]+\.xml)$/.test(n));
  const shared = [...(files.get('xl/sharedStrings.xml') || '').matchAll(/<si\b[^>]*>([\s\S]*?)<\/si>/g)]
    .map((m) => [...m[1].replace(/<rPh\b[\s\S]*?<\/rPh>/g, '').matchAll(/<t\b[^>]*>([\s\S]*?)<\/t>/g)].map((t) => unescapeXml(t[1])).join(''));
  const isDate = dateStyles(files.get('xl/styles.xml'));
  const targets = new Map([...(files.get('xl/_rels/workbook.xml.rels') || '').matchAll(/<Relationship\b[^>]*>/g)].map((m) => [attr(m[0], 'Id'), attr(m[0], 'Target')]));
  const sheets = [];
  for (const m of (files.get('xl/workbook.xml') || '').matchAll(/<sheet\b[^>]*>/g)) {
    const target = targets.get(attr(m[0], 'r:id')) || '';
    const xml = files.get('xl/' + target.replace(/^\/?xl\//, '').replace(/^\//, ''));
    if (!xml) { continue; }
    const rows = [];
    let total = 0;
    for (const row of xml.matchAll(/<row\b[^>]*>([\s\S]*?)<\/row>/g)) {
      total += 1;
      if (rows.length >= MAX_ROWS) { continue; }
      const cells = [];
      for (const c of row[1].matchAll(/<c\b([^>]*?)(?:\/>|>([\s\S]*?)<\/c>)/g)) {
        const col = columnIndex(attr(c[1], 'r') || '');
        if (col < 0 || col >= MAX_COLS) { continue; }
        const type = attr(c[1], 't');
        const raw = (c[2] || '').match(/<v\b[^>]*>([\s\S]*?)<\/v>/);
        let value = raw ? unescapeXml(raw[1]) : '';
        if (type === 's') { value = shared[Number(value)] ?? ''; }
        else if (type === 'inlineStr') { value = [...(c[2] || '').matchAll(/<t\b[^>]*>([\s\S]*?)<\/t>/g)].map((t) => unescapeXml(t[1])).join(''); }
        else if (type === 'b') { value = value === '1' ? 'TRUE' : 'FALSE'; }
        else if (value !== '' && !type && isDate[Number(attr(c[1], 's'))] && !Number.isNaN(Number(value))) { value = serialToDate(Number(value)); }
        cells[col] = value;
      }
      rows.push(Array.from(cells, (v) => v ?? ''));
    }
    sheets.push({ name: attr(m[0], 'name') || `Sheet ${sheets.length + 1}`, rows, total });
  }
  return { sheets };
}

/**
 * Reads comma-, semicolon- or tab-separated text, with quoted fields.
 * @param {string} file
 * @returns {{sheets: {name: string, rows: string[][], total: number}[]}}
 */
function readDelimited(file) {
  const text = fs.readFileSync(file, 'utf8').replace(/^﻿/, '');
  const firstLine = text.slice(0, text.indexOf('\n') < 0 ? text.length : text.indexOf('\n'));
  const delimiter = file.toLowerCase().endsWith('.tsv') ? '\t' : [',', ';', '\t'].sort((a, b) => firstLine.split(b).length - firstLine.split(a).length)[0];
  const rows = [];
  let total = 0, row = [], field = '', quoted = false;
  const endRow = () => { row.push(field); field = ''; total += 1; if (rows.length < MAX_ROWS) { rows.push(row.slice(0, MAX_COLS)); } row = []; };
  for (let i = 0; i < text.length; i++) {
    const ch = text[i];
    if (quoted) {
      if (ch === '"' && text[i + 1] === '"') { field += '"'; i += 1; } else if (ch === '"') { quoted = false; } else { field += ch; }
    } else if (ch === '"' && field === '') { quoted = true; }
    else if (ch === delimiter) { row.push(field); field = ''; }
    else if (ch === '\n') { endRow(); }
    else if (ch !== '\r') { field += ch; }
  }
  if (field !== '' || row.length) { endRow(); }
  return { sheets: [{ name: 'Data', rows, total }] };
}

/** Reads any supported table file. */
function readTable(file) {
  return /\.(csv|tsv)$/i.test(file) ? readDelimited(file) : readXlsx(file);
}

module.exports = { readTable, MAX_ROWS };
