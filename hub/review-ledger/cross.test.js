'use strict';
// ED-M1-29, "JS writes, Rust reads", live: what this writer writes today, the Rust reader
// (crates/faustian-review-ledger, through its ledger_dump example) reads today.
//
//   cargo build -p faustian-review-ledger --example ledger_dump
//   node --test hub/review-ledger/cross.test.js      (LEDGER_DUMP=<binary> to name another build)
//
// The checked-in golden ledger is the other half: crates/faustian-review-ledger/tests/fixtures.rs
// reads it, and ledger.test.js checks it is still what the writer makes.
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('fs');
const os = require('os');
const path = require('path');
const { spawn, spawnSync } = require('child_process');
const L = require('./index.js');

const REPO = path.join(__dirname, '..', '..');
const FIX = path.join(REPO, 'schema', 'tests', 'review-ledger');
const DUMP = process.env.LEDGER_DUMP || path.join(REPO, 'target', 'debug', 'examples', `ledger_dump${process.platform === 'win32' ? '.exe' : ''}`);
const ROOT = '/work/project';
const KEY = L.projectKey(ROOT);
const CS = '01jg7k00000000000000000001';
const readJson = (file) => JSON.parse(fs.readFileSync(file, 'utf8'));

function tmp(t) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'ledger-cross-'));
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  return dir;
}
/** Runs the Rust reader; returns {status, out} with out its JSON. */
function dump(...args) {
  const r = spawnSync(DUMP, args, { encoding: 'utf8', maxBuffer: 64 * 1024 * 1024 });
  if (r.error) { throw new Error(`${DUMP}: ${r.error.message} (build it: cargo build -p faustian-review-ledger --example ledger_dump)`); }
  let out = null;
  try { out = JSON.parse(r.stdout); } catch { /* usage errors print no JSON */ }
  return { status: r.status, out, stderr: r.stderr };
}
const read = (reviewRoot) => dump('read', path.join(reviewRoot, KEY));

// A fixed random sequence, so a failure can be run again. LEDGER_CROSS_SEED and
// LEDGER_CROSS_MUTANTS widen the search by hand.
let seed = Number(process.env.LEDGER_CROSS_SEED || 0x1ed9e5);
const MUTANTS = Number(process.env.LEDGER_CROSS_MUTANTS || 400);
const rand = () => { seed = (seed * 1103515245 + 12345) % 2147483648; return seed / 2147483648; };
const int = (n) => Math.floor(rand() * n);
const pick = (a) => a[int(a.length)];
const hex = (n) => Array.from({ length: n }, () => pick('0123456789abcdef')).join('');
const ulid = () => Array.from({ length: 26 }, () => pick('0123456789abcdefghjkmnpqrstvwxyz')).join('');
const ALPHABET = ['a', 'Z', '0', ' ', '_', '-', '.', 'é', 'ş', 'İ', 'ß', '中', '😀', '🤖', '"', '\\', '/', '\n', '\t', '\r', '\u0000', '\u001f', '\u007f', '\u0085', ' ', ' ', '﻿', '�', '{', '}', '[', ']', ':', ','];
/** Text of at most `max` UTF-16 units, with what JSON must escape and what it need not. */
const text = (max) => { let s = ''; for (;;) { const c = pick(ALPHABET); if (s.length + c.length > max || rand() < 0.04) { return s; } s += c; } };
const part = () => { for (;;) { const s = text(12).replace(/[\\/\u0000-\u001f\u007f]/g, '').normalize('NFC'); if (s && s !== '.' && s !== '..') { return s; } } };
const relPath = () => Array.from({ length: 1 + int(4) }, part).join('/');
const blob = () => hex(64);
const hunk = () => `${ulid()}:${pick([0, 1, 9, 10, 65535, int(65536)])}:${pick([0, 7, 65535, int(65536)])}`;
const maybe = (o) => Object.fromEntries(Object.entries(o).filter(() => rand() < 0.5));
const MAKE = {
  'cs.open': () => ({ cs: ulid(), chat: text(40), agentName: text(60), color: `#${hex(6)}`, source: pick(['acp-diff', 'mcp-edit', 'watcher', 'cli-record', 'reconcile']), ...maybe({ toolCall: text(30), machine: text(20), turn: text(20), said: L.cutSaid(text(260)) }) }),
  'file.observed': () => ({ cs: ulid(), file: pick([0, 1, 65535, int(65536)]), path: relPath(), before: pick([blob(), 'absent', 'unknown']), after: pick([blob(), 'absent']), kind: pick(['modified', 'created', 'deleted', 'binary', 'too-large']), diffAlgo: 'histogram-v1', ...maybe({ attribution: pick(['exact', 'probable']), eol: pick(['lf', 'crlf', 'mixed']), encoding: pick(['utf-8', 'utf-16le', 'windows-1254']) }) }),
  'hunk.decided': () => ({ hunk: hunk(), state: pick(['accepted', 'rejected', 'reopened', 'superseded-final']), by: { kind: pick(['user', 'cli', 'agent', 'policy']), ...maybe({ client: text(20), chat: text(20), policy: text(20), machine: text(20) }) }, contentHash: hex(16), ...maybe({ mode: pick(['refuse', 'cascade', 'keep-later']), writtenHash: blob() }) }),
  'cs.closed': () => ({ cs: ulid() }),
  'path.moved': () => ({ from: relPath(), to: relPath() }),
  'ask.sent': () => ({ hunk: hunk(), chat: text(40), verb: pick(['ask', 'fix', 'test', 'explain']) }),
  'chain.folded': () => ({ path: relPath(), newBase: blob() }),
  'stale.marked': () => ({ hunks: Array.from({ length: int(5) }, hunk), reason: pick(['deleted', 'git-checkout', 'base-gone']) }),
};
const record = () => { const type = pick(Object.keys(MAKE)); return { type, ...MAKE[type](), ...(rand() < 0.2 ? { t: int(2 ** 31) * 1000 } : {}) }; };

test('the Rust reader is there', () => {
  const r = dump();
  assert.equal(r.status, 2, `${DUMP} runs (usage error expected): ${r.stderr}`);
});

test('400 records of every type, in batches and segments, read back the same', (t) => {
  const reviewRoot = path.join(tmp(t), 'review');
  const ledger = L.openLedger({ reviewRoot, projectRoot: ROOT, canonicalRoot: ROOT, segmentBytes: 20000 });
  const wrote = [];
  while (wrote.length < 400) { wrote.push(...ledger.append(Array.from({ length: 1 + int(6) }, record))); }
  // The reader may read while the hub holds the lock and has not synced.
  const during = read(reviewRoot);
  ledger.close();
  for (const r of [during, read(reviewRoot)]) {
    assert.equal(r.status, 0, r.stderr);
    assert.deepEqual([r.out.access, r.out.v, r.out.formatV, r.out.torn, r.out.gaps, r.out.lastSeq], ['read-write', 1, 1, null, [], wrote.length]);
    assert.ok(r.out.segments.length >= 5, `${r.out.segments.length} segments`);
    assert.ok(r.out.segments.every((s) => s.bytes === s.validBytes));
    assert.equal(r.out.entries.length, wrote.length);
    r.out.entries.forEach((e, i) => {
      assert.equal(e.kind, 'record', `seq ${e.seq}`);
      assert.deepEqual(e.record, wrote[i], `seq ${e.seq}`);
      assert.deepEqual([e.seq, e.t], [wrote[i].seq, wrote[i].t]);
    });
  }
  assert.deepEqual([...new Set(wrote.map((r) => r.type))].sort(), Object.keys(L.TYPES).sort(), 'every type was written');
});

test('the torn-line corpus, end to end: the writer repairs and appends, the reader reads the whole', (t) => {
  const { cases } = readJson(path.join(FIX, 'torn', 'cases.json'));
  let checked = 0;
  for (const c of cases) {
    const reviewRoot = path.join(tmp(t), 'review');
    fs.mkdirSync(path.join(reviewRoot, KEY, 'ledger'), { recursive: true });
    fs.writeFileSync(path.join(reviewRoot, 'format.json'), '{"format":"faustian-review","v":1}\n');
    fs.writeFileSync(path.join(reviewRoot, KEY, 'project.json'), `${JSON.stringify({ v: 1, root: ROOT })}\n`);
    for (const name of c.segments) { fs.copyFileSync(path.join(FIX, 'torn', c.name, name), path.join(reviewRoot, KEY, 'ledger', name)); }
    // The reader, on the files as they are.
    const before = read(reviewRoot);
    if (c.reader.damaged) {
      assert.equal(before.status, 1, c.name);
      assert.deepEqual([before.out.error.kind, before.out.error.segment, before.out.error.line, before.out.error.offset], ['damaged', c.reader.damaged.segment, c.reader.damaged.line, c.reader.damaged.offset], c.name);
    } else {
      assert.equal(before.status, 0, `${c.name}: ${before.stderr}`);
      assert.deepEqual(before.out.entries.map((e) => ({ seq: e.seq, segment: e.segment, offset: e.offset, kind: e.kind })), c.reader.entries, c.name);
      assert.deepEqual([before.out.torn, before.out.gaps, before.out.lastSeq], [c.reader.torn, c.reader.gaps, c.reader.lastSeq], c.name);
    }
    // Then the writer opens it, and the reader again.
    if (c.writer.damaged || c.reader.damaged || c.writer.lastSeq === Number.MAX_SAFE_INTEGER) { continue; }
    const ledger = L.openLedger({ reviewRoot, projectRoot: ROOT, canonicalRoot: ROOT });
    const [wrote] = ledger.append({ type: 'cs.closed', cs: CS });
    ledger.close();
    const after = read(reviewRoot);
    assert.equal(after.status, 0, `${c.name}: ${after.stderr}`);
    assert.equal(after.out.torn, null, `${c.name}: the torn end is gone`);
    assert.deepEqual(after.out.entries.map((e) => e.seq), [...c.reader.entries.map((e) => e.seq), wrote.seq], c.name);
    assert.deepEqual(after.out.entries.at(-1).record, wrote, c.name);
    assert.deepEqual(after.out.entries.slice(0, -1), before.out.entries, `${c.name}: what was whole is untouched`);
    checked++;
  }
  assert.ok(checked >= 35, `${checked}`);
});

test('a higher v: both sides call the ledger read-only', (t) => {
  const { cases, key } = readJson(path.join(FIX, 'newer', 'cases.json'));
  for (const c of cases) {
    const reviewRoot = path.join(tmp(t), 'review');
    fs.cpSync(path.join(FIX, 'newer', c.name, 'review'), reviewRoot, { recursive: true });
    const r = dump('read', path.join(reviewRoot, key));
    assert.equal(r.status, 0, `${c.name}: ${r.stderr}`);
    const ledger = L.openLedger({ reviewRoot, projectRoot: ROOT, canonicalRoot: ROOT });
    assert.deepEqual([r.out.access, r.out.v, r.out.lastSeq], ['read-only', ledger.v, ledger.lastSeq], c.name);
    assert.deepEqual([ledger.readOnly, ledger.v], [true, c.v], c.name);
    assert.deepEqual(r.out.entries.map((e) => e.kind), c.kinds, c.name);
    ledger.close();
  }
});

test('both sides give a project the same key', (t) => {
  const dir = tmp(t);
  const names = ['plain', 'with space', 'proje şğı İ', '中文 😀', 'UPPER.lower'];
  for (const name of names) {
    const project = path.join(dir, name);
    fs.mkdirSync(project);
    const r = dump('key', project);
    assert.equal(r.status, 0, r.stderr);
    assert.deepEqual(r.out, { root: L.canonicalRoot(project), key: L.projectKey(L.canonicalRoot(project)) }, name);
    // A ledger the writer opens by the folder is where the reader looks for it.
    const ledger = L.openLedger({ reviewRoot: path.join(dir, 'review'), projectRoot: project });
    ledger.append({ type: 'cs.closed', cs: CS });
    ledger.close();
    const back = dump('read', path.join(dir, 'review', r.out.key));
    assert.deepEqual([back.status, back.out.lastSeq], [0, 1], name);
  }
  let linked = true;
  try { fs.symlinkSync(path.join(dir, 'plain'), path.join(dir, 'link'), 'junction'); } catch { linked = false; }
  if (linked) { assert.equal(dump('key', path.join(dir, 'link')).out.key, dump('key', path.join(dir, 'plain')).out.key, 'through a link'); }
  // Through a relative path and with a trailing separator.
  assert.equal(dump('key', path.join(dir, 'plain') + path.sep).out.key, dump('key', path.join(dir, 'plain')).out.key);
});

test('a reader beside a writing hub always sees a whole prefix', async (t) => {
  const reviewRoot = path.join(tmp(t), 'review');
  const batches = 150;
  const per = 3;
  const hub = spawn(process.execPath, [path.join(__dirname, 'tools', 'append-slowly.js'), reviewRoot, ROOT, String(batches), String(per)], { stdio: ['ignore', 'ignore', 'pipe'] });
  let stderr = '';
  hub.stderr.on('data', (d) => { stderr += d; });
  const done = new Promise((resolve) => hub.once('exit', resolve));
  let exited = false;
  done.then(() => { exited = true; });
  let reads = 0;
  let midway = 0;
  let last = 0;
  while (!exited) {
    if (fs.existsSync(path.join(reviewRoot, KEY, 'ledger'))) {
      const r = read(reviewRoot);
      assert.equal(r.status, 0, `read ${reads}: ${r.stderr}`);
      const seqs = r.out.entries.map((e) => e.seq);
      assert.deepEqual(seqs, seqs.map((_, i) => i + 1), 'a prefix with no hole');
      assert.ok(seqs.length >= last, 'and it only grows');
      assert.deepEqual(r.out.gaps, []);
      assert.ok(r.out.entries.every((e) => e.kind === 'record'));
      if (seqs.length > 0 && seqs.length < batches * per) { midway++; }
      last = seqs.length;
      reads++;
    }
    await new Promise((r) => setImmediate(r));
  }
  assert.equal(await done, 0, stderr);
  const final = read(reviewRoot);
  assert.deepEqual([final.status, final.out.lastSeq, final.out.torn], [0, batches * per, null]);
  assert.ok(final.out.segments.length > 3);
  t.diagnostic(`${reads} reads while the hub wrote, ${midway} of them midway`);
  assert.ok(midway >= 3, `the reader ran while the hub wrote (${reads} reads, ${midway} midway)`);
});

test('broken bytes: the writer and the reader agree on what is torn and what is damage', (t) => {
  const dir = tmp(t);
  const lines = [];
  for (let seq = 1; seq <= 6; seq++) { const type = pick(Object.keys(MAKE)); lines.push(L.encode({ v: 1, seq, t: seq, type, ...MAKE[type]() })); }
  const whole = Buffer.from(lines.join(''), 'utf8');
  const junk = [Buffer.from('\n'), Buffer.from('}'), Buffer.from('{'), Buffer.from('"'), Buffer.from('\\'), Buffer.from([0]), Buffer.from([0xff]), Buffer.from([0xc3]), Buffer.from('\r\n'), Buffer.from(' '), Buffer.from('\\ud800'), Buffer.from('1e999'), Buffer.from(','), Buffer.from('{"v":1,"seq":99,"t":0,"type":"later.type"}\n'), Buffer.from('{"v":2}\n'), Buffer.from(lines[2]), Buffer.from('null\n'), Buffer.from([0xef, 0xbb, 0xbf])];
  const mutate = (b) => {
    const at = int(b.length + 1);
    switch (int(6)) {
      case 0: return b.subarray(0, at);                                                    // cut
      case 1: return Buffer.concat([b.subarray(0, at), pick(junk), b.subarray(at)]);        // insert
      case 2: return Buffer.concat([b.subarray(0, at), b.subarray(Math.min(b.length, at + 1 + int(4)))]);   // delete
      case 3: { const c = Buffer.from(b); if (at < c.length) { c[at] = int(256); } return c; }             // change a byte
      case 4: return Buffer.concat([b, pick(junk)]);                                        // append
      default: { const c = Buffer.from(b); if (at < c.length) { c[at] ^= 1 << int(8); } return c; }        // flip a bit
    }
  };
  const file = path.join(dir, '000001.jsonl');
  const tally = { whole: 0, torn: 0, damaged: 0 };
  for (let i = 0; i < MUTANTS; i++) {
    let bytes = whole;
    for (let n = 1 + int(3); n > 0; n--) { bytes = mutate(bytes); }
    fs.writeFileSync(file, bytes);
    // The writer's view, as openLedger takes it.
    let mine;
    try {
      const s = L.scanSegment(bytes, '000001.jsonl');
      const c = L.checkLines(s.lines, '000001.jsonl', 0);
      mine = { entries: s.lines.length, validBytes: s.validBytes, lastSeq: c.lastSeq, newer: c.newer > 0 };
    } catch (e) {
      assert.equal(e.code, 'damaged', String(e.stack));
      mine = { damaged: { line: e.detail.line, offset: e.detail.offset } };
    }
    const r = dump('segments', file);
    const theirs = r.status === 0
      ? { entries: r.out.entries.length, validBytes: r.out.segments[0].validBytes, lastSeq: r.out.lastSeq, newer: r.out.access === 'read-only' }
      : { damaged: { line: r.out.error.line, offset: r.out.error.offset } };
    assert.deepEqual(theirs, mine, `mutant ${i}: ${bytes.toString('base64')}`);
    tally[mine.damaged ? 'damaged' : mine.validBytes === bytes.length ? 'whole' : 'torn']++;
  }
  t.diagnostic(`${MUTANTS} mutants: ${tally.whole} whole, ${tally.torn} torn, ${tally.damaged} damaged`);
  assert.ok(tally.whole >= 20 && tally.torn >= 20 && tally.damaged >= 20, JSON.stringify(tally));
});
