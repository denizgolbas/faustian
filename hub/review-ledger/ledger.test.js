'use strict';
// The review ledger's writer (ED-M1-29). Runs with no Rust: the cross-tests against the Rust
// reader are in cross.test.js.
//
//   node --test hub/review-ledger/ledger.test.js
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('fs');
const os = require('os');
const path = require('path');
const { spawn, spawnSync } = require('child_process');
const L = require('./index.js');

const FIX = path.join(__dirname, '..', '..', 'schema', 'tests', 'review-ledger');
const readJson = (file) => JSON.parse(fs.readFileSync(file, 'utf8'));
const CS = '01jg7k00000000000000000001';
const ROOT = '/work/project';
const KEY = L.projectKey(ROOT);
const closed = (extra = {}) => ({ type: 'cs.closed', cs: CS, ...extra });
const decided = (extra = {}) => ({ type: 'hunk.decided', hunk: `${CS}:0:0`, state: 'accepted', by: { kind: 'user' }, contentHash: '0123456789abcdef', ...extra });

/** A fresh review root; removed when the test ends. */
function tmp(t) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'ledger-test-'));
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  return path.join(dir, 'review');
}
const open = (reviewRoot, extra = {}) => L.openLedger({ reviewRoot, projectRoot: ROOT, canonicalRoot: ROOT, ...extra });
const segmentFile = (reviewRoot, n = 1) => path.join(reviewRoot, KEY, 'ledger', L.segmentName(n));
const lockFile = (reviewRoot) => path.join(reviewRoot, KEY, 'ledger', L.LOCK_FILE);
const linesOf = (file) => fs.readFileSync(file, 'utf8').split('\n').filter(Boolean).map((l) => JSON.parse(l));
/** Every file under dir with its bytes, to show that nothing changed. */
function snapshot(dir) {
  const out = {};
  const walk = (d, rel) => {
    for (const name of fs.readdirSync(d).sort()) {
      const full = path.join(d, name);
      if (fs.statSync(full).isDirectory()) { walk(full, `${rel}${name}/`); } else { out[`${rel}${name}`] = fs.readFileSync(full).toString('base64'); }
    }
  };
  walk(dir, '');
  return out;
}
function throwsCode(fn, code) {
  assert.throws(fn, (e) => { assert.ok(e instanceof L.LedgerError, String(e && e.stack)); assert.equal(e.code, code, e.message); return true; });
}
/** A review root holding the given segments ({number: Buffer}) under format.json v 1. */
function seed(reviewRoot, segments, format = { format: 'faustian-review', v: 1 }) {
  fs.mkdirSync(path.join(reviewRoot, KEY, 'ledger'), { recursive: true });
  fs.writeFileSync(path.join(reviewRoot, 'format.json'), `${JSON.stringify(format)}\n`);
  fs.writeFileSync(path.join(reviewRoot, KEY, 'project.json'), `${JSON.stringify({ v: 1, root: ROOT })}\n`);
  for (const [n, bytes] of Object.entries(segments)) { fs.writeFileSync(segmentFile(reviewRoot, Number(n)), bytes); }
}

test('the fixtures are what the writer makes today', () => {
  const r = spawnSync(process.execPath, [path.join(__dirname, 'tools', 'fixtures.js'), '--check'], { encoding: 'utf8' });
  assert.equal(r.status, 0, r.stdout + r.stderr);
});

test('a new ledger: format.json, project.json, the first segment, the lock', (t) => {
  const reviewRoot = tmp(t);
  const ledger = open(reviewRoot, { gitDir: '/work/project/.git', now: () => 1798142400000 });
  assert.equal(ledger.key, '65d80d2c48b3d23b');
  assert.equal(ledger.dir, path.join(reviewRoot, KEY));
  assert.deepEqual([ledger.readOnly, ledger.v, ledger.lastSeq, ledger.segment, ledger.repaired], [false, 1, 0, 1, null]);
  assert.deepEqual(readJson(path.join(reviewRoot, 'format.json')), { format: 'faustian-review', v: 1, created: '2026-12-24T20:00:00.000Z' });
  assert.deepEqual(readJson(path.join(reviewRoot, KEY, 'project.json')), { v: 1, root: ROOT, gitDir: '/work/project/.git' });
  const lock = readJson(lockFile(reviewRoot));
  assert.equal(lock.pid, process.pid);
  assert.ok(Math.abs(lock.started - (Date.now() - process.uptime() * 1000)) < 2000);
  const wrote = ledger.append(closed());
  assert.deepEqual(wrote, [{ v: 1, seq: 1, t: 1798142400000, type: 'cs.closed', cs: CS }]);
  assert.equal(fs.readFileSync(segmentFile(reviewRoot), 'utf8'), `{"v":1,"seq":1,"t":1798142400000,"type":"cs.closed","cs":"${CS}"}\n`);
  ledger.close();
  assert.equal(fs.existsSync(lockFile(reviewRoot)), false, 'close gives the lock up');
  assert.deepEqual(fs.readdirSync(path.join(reviewRoot, KEY, 'ledger')), ['000001.jsonl']);
  if (process.platform !== 'win32') {
    const mode = (p) => fs.statSync(p).mode & 0o777;
    assert.equal(mode(reviewRoot) & 0o077, 0, 'the review root is the user\'s only');
    assert.equal(mode(path.join(reviewRoot, KEY)) & 0o077, 0);
    assert.equal(mode(segmentFile(reviewRoot)) & 0o077, 0);
    assert.equal(mode(path.join(reviewRoot, 'format.json')) & 0o077, 0);
  }
});

test('records are written in schema order, absent fields left out, t given or the clock\'s', (t) => {
  const reviewRoot = tmp(t);
  const ledger = open(reviewRoot, { now: () => 5 });
  const wrote = ledger.append([
    { said: 'x', source: 'watcher', color: '#000000', agentName: 'A', chat: '', cs: CS, type: 'cs.open', toolCall: null, machine: undefined },
    closed({ t: 3 }),
    closed({ t: 0 }),
  ]);
  ledger.close();
  assert.deepEqual(Object.keys(wrote[0]), ['v', 'seq', 't', 'type', 'cs', 'chat', 'agentName', 'color', 'source', 'said']);
  assert.deepEqual(wrote.map((r) => [r.seq, r.t]), [[1, 5], [2, 3], [3, 0]]);
  assert.deepEqual(linesOf(segmentFile(reviewRoot)), wrote);
  assert.equal(L.encode({ type: 'cs.closed', seq: 9, cs: CS, t: 1, v: 1 }), `{"v":1,"seq":9,"t":1,"type":"cs.closed","cs":"${CS}"}\n`);
});

test('seq goes on after the ledger is opened again', (t) => {
  const reviewRoot = tmp(t);
  let ledger = open(reviewRoot);
  ledger.append([closed(), closed()]);
  ledger.close();
  ledger = open(reviewRoot);
  assert.equal(ledger.lastSeq, 2);
  assert.deepEqual(ledger.append(closed()).map((r) => r.seq), [3]);
  assert.deepEqual(ledger.append([closed(), closed()]).map((r) => r.seq), [4, 5]);
  ledger.close();
  assert.deepEqual(linesOf(segmentFile(reviewRoot)).map((r) => r.seq), [1, 2, 3, 4, 5]);
  throwsCode(() => ledger.append(closed()), 'closed');
});

test('what the schema does not know is refused, and then nothing of the batch is written', (t) => {
  const reviewRoot = tmp(t);
  const ledger = open(reviewRoot);
  ledger.append(closed());
  const before = fs.readFileSync(segmentFile(reviewRoot));
  const open1 = { type: 'cs.open', cs: CS, chat: 'c', agentName: 'A', color: '#000000', source: 'watcher' };
  const observed = { type: 'file.observed', cs: CS, file: 0, path: 'a', before: 'absent', after: 'absent', kind: 'deleted', diffAlgo: 'histogram-v1' };
  const bad = [
    [null, /must be an object/],
    ['x', /must be an object/],
    [{}, /unknown record type/],
    [{ type: 'no.such' }, /unknown record type: no\.such/],
    [{ type: 7 }, /unknown record type/],
    [closed({ v: 1 }), /v and seq are given by the writer/],
    [closed({ seq: 7 }), /v and seq are given by the writer/],
    [closed({ extra: 1 }), /LedgerCsClosed: unknown field extra/],
    [{ type: 'cs.closed' }, /cs is required/],
    [closed({ cs: 7 }), /cs must be a string/],
    [closed({ cs: CS.toUpperCase() }), /LedgerCsClosed\.cs is not a valid ulid/],
    [closed({ t: -1 }), /t must be at least 0/],
    [closed({ t: 1.5 }), /t must be a whole number/],
    [closed({ t: '5' }), /t must be a whole number/],
    [{ ...open1, color: 'red' }, /color is not a valid color/],
    [{ ...open1, source: 'magic' }, /source must be one of/],
    [{ ...open1, said: 'x'.repeat(201) }, /said is too long/],
    [{ ...open1, said: 'cut \ud83d' }, /said is not well-formed text/],
    [{ ...open1, agentName: '\udc00' }, /agentName is not well-formed text/],
    [{ ...observed, file: 65536 }, /file must be at most 65535/],
    [{ ...observed, file: -1 }, /file must be at least 0/],
    [{ ...observed, path: '../x' }, /path is not a valid path/],
    [{ ...observed, path: '/abs' }, /path is not a valid path/],
    [{ ...observed, path: 'e\u0301.txt' }, /LedgerFileObserved\.path is not NFC/],
    [{ type: 'path.moved', from: 'a', to: 'cafe\u0301' }, /LedgerPathMoved\.to is not NFC/],
    [{ ...observed, path: 'a\nb' }, /path is not a valid path/],
    [{ ...observed, eol: 'cr' }, /LedgerFileObserved\.eol must be one of: lf, crlf, mixed/],
    [{ type: 'ask.sent', hunk: `${CS}:0:0`, chat: 'c', verb: 'rewrite' }, /LedgerAskSent\.verb must be one of/],
    [{ type: 'stale.marked', hunks: [], reason: 'moved-away' }, /LedgerStaleMarked\.reason must be one of/],
    [decided({ state: 'approved' }), /state must be one of/],
    [decided({ state: 'rejected', mode: 'force' }), /mode must be one of/],
    [{ ...observed, after: 'unknown' }, /after is not a valid sha256-or-absent/],
    [{ ...observed, before: 'ABC' }, /before is not a valid sha256-absent-unknown/],
    [{ ...observed, kind: 'renamed' }, /kind must be one of/],
    [{ ...observed, diffAlgo: 'myers-v1' }, /diffAlgo must be one of/],
    [{ ...observed, attribution: 'unknown' }, /attribution must be one of/],
    [decided({ hunk: `${CS}:0` }), /hunk is not a valid hunk/],
    [decided({ contentHash: 'XYZ' }), /contentHash is not a valid hash16/],
    [decided({ by: { kind: 'robot' } }), /by\.kind must be one of/],
    [decided({ by: 'user' }), /by must be an object/],
    [decided({ writtenHash: 'abc' }), /writtenHash is not a valid sha256/],
    [{ type: 'stale.marked', hunks: [`${CS}:0:0`, 'x'], reason: 'deleted' }, /hunks\[1\] is not a valid hunk/],
    [{ type: 'stale.marked', hunks: 'x', reason: 'deleted' }, /hunks must be a list/],
    [{ type: 'path.moved', from: 'a', to: 'b/' }, /to is not a valid path/],
  ];
  for (const [record, message] of bad) {
    assert.throws(() => ledger.append(record), (e) => e.code === 'bad-record' && message.test(e.message), `${JSON.stringify(record)} → ${message}`);
    // In a batch: the good records before it are not written either.
    assert.throws(() => ledger.append([closed(), record, closed()]), (e) => e.code === 'bad-record' && /^record 1: /.test(e.message) && e.detail.index === 1, JSON.stringify(record));
  }
  // A batch inside a batch is not a record.
  assert.throws(() => ledger.append([closed(), [closed()]]), (e) => e.code === 'bad-record' && /^record 1: a record must be an object/.test(e.message));
  assert.deepEqual(fs.readFileSync(segmentFile(reviewRoot)), before, 'nothing was written');
  assert.equal(ledger.lastSeq, 1);
  assert.deepEqual(ledger.append([]), []);
  assert.deepEqual(ledger.append(closed()).map((r) => r.seq), [2], 'a refusal does not use a seq up');
  // A backslash is part of a name: such a path is written.
  assert.equal(ledger.append({ ...observed, path: 'a\\b/..\\c' })[0].path, 'a\\b/..\\c');
  ledger.close();
});

test('the string shapes agree with the format cases', () => {
  const cases = readJson(path.join(FIX, 'formats.json'));
  const names = Object.keys(cases).filter((k) => !k.startsWith('$')).sort();
  assert.deepEqual(names, Object.keys(L.FORMATS).sort());
  for (const name of names) {
    for (const s of cases[name].valid) { assert.equal(L.FORMATS[name].test(s), true, `${name}: ${JSON.stringify(s)} must fit`); }
    for (const s of cases[name].invalid) { assert.equal(L.FORMATS[name].test(s), false, `${name}: ${JSON.stringify(s)} must not fit`); }
  }
});

test('a segment is closed when the next batch would take it past the limit', (t) => {
  const reviewRoot = tmp(t);
  const one = Buffer.byteLength(L.encode({ v: 1, seq: 1, t: 1798142400000, ...closed() }));
  // Room for three records, also once seq has two digits; never for four.
  const limit = one * 3 + 10;
  let ledger = open(reviewRoot, { segmentBytes: limit, now: () => 1798142400000 });
  for (let i = 0; i < 7; i++) { ledger.append(closed()); }
  assert.equal(ledger.segment, 3);
  ledger.append([closed(), closed()]);          // 1 + 2 fill the third
  ledger.append([closed(), closed(), closed(), closed(), closed()]);   // more than a segment: alone in a new one
  ledger.append(closed());
  ledger.close();
  const dir = path.join(reviewRoot, KEY, 'ledger');
  assert.deepEqual(fs.readdirSync(dir).sort(), ['000001.jsonl', '000002.jsonl', '000003.jsonl', '000004.jsonl', '000005.jsonl']);
  assert.deepEqual([1, 2, 3, 4, 5].map((n) => linesOf(segmentFile(reviewRoot, n)).map((r) => r.seq)), [[1, 2, 3], [4, 5, 6], [7, 8, 9], [10, 11, 12, 13, 14], [15]]);
  for (const n of [1, 2, 3, 5]) { assert.ok(fs.statSync(segmentFile(reviewRoot, n)).size <= limit, `segment ${n} is within the limit`); }
  // Opened again, it goes on in the last segment and from the last seq.
  ledger = open(reviewRoot, { segmentBytes: limit, now: () => 1798142400000 });
  assert.deepEqual([ledger.segment, ledger.lastSeq], [5, 15]);
  ledger.append([closed(), closed()]);
  ledger.append(closed());
  ledger.close();
  assert.deepEqual(linesOf(segmentFile(reviewRoot, 5)).map((r) => r.seq), [15, 16, 17]);
  assert.deepEqual(linesOf(segmentFile(reviewRoot, 6)).map((r) => r.seq), [18]);
  // A segment is never opened over a file that is there, and the ledger stays as it was.
  ledger = open(reviewRoot, { segmentBytes: one });
  fs.writeFileSync(segmentFile(reviewRoot, 7), '');
  const six = fs.readFileSync(segmentFile(reviewRoot, 6));
  for (let i = 0; i < 2; i++) { assert.throws(() => ledger.append(closed()), (e) => e instanceof L.LedgerError && e.code === 'io' && e.detail.cause === 'EEXIST' && e.detail.segment === 7); }
  assert.deepEqual([ledger.segment, ledger.lastSeq], [6, 18]);
  assert.deepEqual(fs.readFileSync(segmentFile(reviewRoot, 6)), six);
  fs.rmSync(segmentFile(reviewRoot, 7));
  assert.deepEqual(ledger.append(closed()).map((r) => r.seq), [19], 'with the file out of the way it goes on');
  ledger.close();
  assert.deepEqual(linesOf(segmentFile(reviewRoot, 7)).map((r) => r.seq), [19]);
});

test('the torn-line corpus: the torn end is cut off when the ledger is opened, damage is not touched', (t) => {
  const { cases } = readJson(path.join(FIX, 'torn', 'cases.json'));
  assert.ok(cases.length >= 60);
  let repaired = 0;
  let refused = 0;
  for (const c of cases) {
    const reviewRoot = tmp(t);
    const segments = Object.fromEntries(c.segments.map((name) => [L.segmentNumber(name), fs.readFileSync(path.join(FIX, 'torn', c.name, name))]));
    seed(reviewRoot, segments);
    const before = snapshot(reviewRoot);
    if (c.writer.damaged) {
      refused++;
      throwsCode(() => open(reviewRoot), 'damaged');
      assert.deepEqual(snapshot(reviewRoot), before, `${c.name}: a damaged ledger is left as it is, lock and all`);
      continue;
    }
    const ledger = open(reviewRoot);
    assert.equal(ledger.lastSeq, c.writer.lastSeq, `${c.name}: lastSeq`);
    assert.deepEqual(ledger.repaired, c.writer.repaired, `${c.name}: repaired`);
    const last = c.segments.length ? L.segmentNumber(c.segments.at(-1)) : 1;
    assert.equal(ledger.segment, last, `${c.name}: segment`);
    const whole = c.writer.repaired ? segments[last].subarray(0, c.writer.repaired.offset) : (segments[last] || Buffer.alloc(0));
    assert.deepEqual(fs.readFileSync(segmentFile(reviewRoot, last)), whole, `${c.name}: only the torn end is cut`);
    if (c.writer.repaired) { repaired++; }
    if (c.writer.lastSeq === Number.MAX_SAFE_INTEGER) {
      // No whole number is left that both sides could read.
      throwsCode(() => ledger.append(closed()), 'io');
      ledger.close();
      continue;
    }
    const [wrote] = ledger.append(closed({ t: 1 }));
    ledger.close();
    assert.equal(wrote.seq, c.writer.lastSeq + 1, `${c.name}: the next seq`);
    assert.deepEqual(fs.readFileSync(segmentFile(reviewRoot, last)), Buffer.concat([whole, Buffer.from(L.encode(wrote))]), `${c.name}: the new record follows the last whole line`);
    for (const name of c.segments.slice(0, -1)) {
      assert.deepEqual(fs.readFileSync(segmentFile(reviewRoot, L.segmentNumber(name))), segments[L.segmentNumber(name)], `${c.name}: earlier segments are not touched`);
    }
  }
  assert.ok(repaired >= 25 && refused >= 25, `${repaired} ${refused}`);
});

test('every prefix of a golden segment opens as its whole lines', (t) => {
  const golden = readJson(path.join(FIX, 'golden', 'expect.json'));
  const bytes = fs.readFileSync(path.join(FIX, 'golden', 'review', golden.key, 'ledger', '000001.jsonl'));
  const reviewRoot = tmp(t);
  for (let len = 0; len <= bytes.length; len++) {
    seed(reviewRoot, { 1: bytes.subarray(0, len) });
    const ledger = open(reviewRoot);
    const end = bytes.subarray(0, len).lastIndexOf(0x0a) + 1;
    const lines = bytes.subarray(0, end).toString('utf8').split('\n').length - 1;
    assert.equal(ledger.lastSeq, lines, `cut at ${len}`);
    assert.deepEqual(ledger.repaired, end === len ? null : { segment: 1, offset: end, bytes: len - end }, `cut at ${len}`);
    ledger.close();
    assert.equal(fs.statSync(segmentFile(reviewRoot)).size, end, `cut at ${len}`);
  }
});

test('a higher v opens read-only: nothing is made, locked, cut off or appended', (t) => {
  const { cases } = readJson(path.join(FIX, 'newer', 'cases.json'));
  assert.ok(cases.length >= 4);
  for (const c of cases) {
    const reviewRoot = tmp(t);
    fs.cpSync(path.join(FIX, 'newer', c.name, 'review'), reviewRoot, { recursive: true });
    const before = snapshot(reviewRoot);
    const ledger = open(reviewRoot);
    assert.deepEqual([ledger.readOnly, ledger.v, ledger.lastSeq], [true, c.v, c.lastSeq], c.name);
    assert.throws(() => ledger.append(closed()), (e) => e.code === 'ledger-newer' && e.detail.v === c.v, c.name);
    assert.throws(() => ledger.append([]), (e) => e.code === 'ledger-newer', c.name);
    ledger.flush();
    ledger.close();
    assert.deepEqual(snapshot(reviewRoot), before, `${c.name}: not one byte changed`);
    assert.equal(fs.existsSync(path.join(reviewRoot, 'format.json')), c.formatFile, `${c.name}: format.json is ${c.formatFile ? 'kept' : 'not made'}`);
  }
  assert.ok(cases.some((c) => !c.formatFile), 'a case without format.json is in the corpus');
  // The same for damage under a review root with no format.json: refused, and nothing made.
  {
    const reviewRoot = tmp(t);
    fs.mkdirSync(path.join(reviewRoot, KEY, 'ledger'), { recursive: true });
    fs.writeFileSync(segmentFile(reviewRoot), 'garbage\n{"v":1,"seq":1,"t":0,"type":"later"}\n');
    const before = snapshot(reviewRoot);
    throwsCode(() => open(reviewRoot), 'damaged');
    assert.deepEqual(snapshot(reviewRoot), before);
  }
  // A newer format.json and no project yet: the project's folder is not made.
  const reviewRoot = tmp(t);
  fs.mkdirSync(reviewRoot, { recursive: true });
  fs.writeFileSync(path.join(reviewRoot, 'format.json'), '{"format":"faustian-review","v":7}\n');
  const ledger = open(reviewRoot);
  assert.deepEqual([ledger.readOnly, ledger.v, ledger.lastSeq], [true, 7, 0]);
  throwsCode(() => ledger.append(closed()), 'ledger-newer');
  ledger.close();
  assert.deepEqual(fs.readdirSync(reviewRoot), ['format.json']);
});

test('a format.json or project.json that is not this ledger\'s is refused', (t) => {
  for (const text of ['{"format":"something-else","v":1}', '{}', '[]', 'not json', '{"format":"faustian-review","v":0}', '{"format":"faustian-review","v":"1"}', '{"format":"faustian-review"}']) {
    const reviewRoot = tmp(t);
    fs.mkdirSync(reviewRoot, { recursive: true });
    fs.writeFileSync(path.join(reviewRoot, 'format.json'), text);
    throwsCode(() => open(reviewRoot), 'bad-format');
    assert.deepEqual(fs.readdirSync(reviewRoot), ['format.json'], text);
  }
  const reviewRoot = tmp(t);
  seed(reviewRoot, {});
  fs.writeFileSync(path.join(reviewRoot, KEY, 'project.json'), '{"v":1,"root":"/another/project"}\n');
  throwsCode(() => open(reviewRoot), 'bad-format');
  assert.equal(fs.existsSync(lockFile(reviewRoot)), false);
});

test('one writer: the lock is held, given up, and taken over only when its process is gone', (t) => {
  const reviewRoot = tmp(t);
  const me = { pid: 4242, started: 1000000 };
  const probe = (state) => ({ alive: (pid) => state[pid] !== undefined, startedOf: (pid) => state[pid] ?? null });
  const first = open(reviewRoot, { owner: me, probe: probe({ 4242: 1000000 }) });
  first.append(closed());
  // The same process again, and another process while the first lives.
  throwsCode(() => open(reviewRoot, { owner: me, probe: probe({ 4242: 1000000 }) }), 'locked');
  assert.throws(() => open(reviewRoot, { owner: { pid: 5000, started: 2000000 }, probe: probe({ 4242: 1000000, 5000: 2000000 }) }), (e) => e.code === 'locked' && e.detail.pid === 4242);
  // Its start time read another way differs by a little: still the same process.
  throwsCode(() => open(reviewRoot, { owner: { pid: 5000, started: 2000000 }, probe: probe({ 4242: 1000000 + 4000, 5000: 2000000 }) }), 'locked');
  // Alive, but when it started cannot be known: not taken.
  throwsCode(() => open(reviewRoot, { owner: { pid: 5000, started: 2000000 }, probe: { alive: () => true, startedOf: () => null } }), 'locked');
  assert.equal(readJson(lockFile(reviewRoot)).pid, 4242, 'a refused open leaves the lock alone');
  // The pid is alive but started at another time: it was reused, the lock is stale.
  const second = open(reviewRoot, { owner: { pid: 5000, started: 2000000 }, probe: probe({ 4242: 1000000 + 60000, 5000: 2000000 }) });
  assert.equal(readJson(lockFile(reviewRoot)).pid, 5000);
  assert.equal(second.lastSeq, 1);
  // The first writer closing now must not remove the second's lock.
  first.close();
  assert.equal(readJson(lockFile(reviewRoot)).pid, 5000);
  second.append(closed());
  // The process is gone: taken over.
  const third = open(reviewRoot, { owner: { pid: 6000, started: 3000000 }, probe: probe({ 6000: 3000000 }) });
  assert.equal(readJson(lockFile(reviewRoot)).pid, 6000);
  assert.equal(third.lastSeq, 2);
  third.close();
  second.close();
  assert.equal(fs.existsSync(lockFile(reviewRoot)), false);
  // A lock that cannot be read is someone's half-written lock for ten seconds, then stale.
  fs.writeFileSync(lockFile(reviewRoot), '{"pid":');
  throwsCode(() => open(reviewRoot, { owner: me, probe: probe({}) }), 'locked');
  const old = new Date(Date.now() - 60000);
  fs.utimesSync(lockFile(reviewRoot), old, old);
  const fourth = open(reviewRoot, { owner: me, probe: probe({ 4242: 1000000 }) });
  assert.equal(readJson(lockFile(reviewRoot)).pid, 4242);
  fourth.close();
  assert.deepEqual(fs.readdirSync(path.join(reviewRoot, KEY, 'ledger')).sort(), ['000001.jsonl'], 'no lock, temp or stale file is left');
});

test('one writer, with real processes: a live one holds the lock, a dead one and a reused pid do not', async (t) => {
  const reviewRoot = tmp(t);
  seed(reviewRoot, {});
  const child = spawn(process.execPath, ['-e', 'setInterval(() => {}, 1000)'], { stdio: 'ignore' });
  t.after(() => child.kill());
  await new Promise((resolve, reject) => { child.once('spawn', resolve); child.once('error', reject); });
  let started = null;
  for (let i = 0; i < 50 && started === null; i++) { started = L.startedOf(child.pid); if (started === null) { await new Promise((r) => setTimeout(r, 100)); } }
  assert.notEqual(started, null, 'the start time of a live process can be read on this system');
  assert.ok(Math.abs(started - Date.now()) < 60000, `started ${started}, now ${Date.now()}`);
  assert.equal(L.alive(child.pid), true);
  const own = L.startedOf(process.pid);
  assert.ok(Math.abs(own - (Date.now() - process.uptime() * 1000)) < 5000, 'both ways of reading a start time agree');
  // Held by the live child.
  fs.writeFileSync(lockFile(reviewRoot), `${JSON.stringify({ pid: child.pid, started, token: 'x' })}\n`);
  assert.throws(() => open(reviewRoot), (e) => e.code === 'locked' && e.detail.pid === child.pid);
  // The same pid in a lock from an hour ago: another process had it then.
  fs.writeFileSync(lockFile(reviewRoot), `${JSON.stringify({ pid: child.pid, started: started - 3600000, token: 'x' })}\n`);
  open(reviewRoot).close();
  // Dead.
  fs.writeFileSync(lockFile(reviewRoot), `${JSON.stringify({ pid: child.pid, started, token: 'x' })}\n`);
  const gone = new Promise((resolve) => child.once('exit', resolve));
  child.kill();
  await gone;
  for (let i = 0; i < 50 && L.alive(child.pid); i++) { await new Promise((r) => setTimeout(r, 100)); }
  const ledger = open(reviewRoot);
  assert.equal(readJson(lockFile(reviewRoot)).pid, process.pid);
  ledger.close();
});

test('the cut of a torn end is on disk before anything is appended', (t) => {
  const reviewRoot = tmp(t);
  const whole = Buffer.from(L.encode({ v: 1, seq: 1, t: 0, ...closed() }));
  seed(reviewRoot, { 1: Buffer.concat([whole, Buffer.from('{"v":1,"se')]) });
  const events = [];
  const fds = new Map();
  const watching = wrapFs({
    openSync: (file, ...rest) => { const fd = fs.openSync(file, ...rest); if (String(file).endsWith('.jsonl')) { fds.set(fd, rest[0] === 'r+' ? 'cut' : 'segment'); } return fd; },
    ftruncateSync: (fd, len) => { events.push(`truncate ${fds.get(fd)} ${len}`); return fs.ftruncateSync(fd, len); },
    fsyncSync: (fd) => { if (fds.has(fd)) { events.push(`sync ${fds.get(fd)}`); } return fs.fsyncSync(fd); },
    writeSync: (fd, ...rest) => { if (fds.get(fd) === 'segment') { events.push('write segment'); } return fs.writeSync(fd, ...rest); },
  });
  const ledger = open(reviewRoot, { fs: watching });
  ledger.append(closed(), { sync: true });
  ledger.close();
  assert.deepEqual(events, [`truncate cut ${whole.length}`, 'sync cut', 'write segment', 'sync segment']);
});

test('a sync that fails stops the ledger: the outcome of what was written is not known', async (t) => {
  // From a sync append: the caller is told that the records were written.
  let reviewRoot = tmp(t);
  let failSync = false;
  const failing = wrapFs({ fsyncSync: (fd) => { if (failSync) { throw Object.assign(new Error('EIO: i/o error, fsync'), { code: 'EIO' }); } return fs.fsyncSync(fd); } });
  let ledger = open(reviewRoot, { fs: failing });
  ledger.append(closed());
  failSync = true;
  assert.throws(() => ledger.append(decided()), (e) => e instanceof L.LedgerError && e.code === 'io' && e.detail.cause === 'EIO' && e.detail.written.length === 1 && e.detail.written[0].seq === 2 && /could not be synced/.test(e.message));
  failSync = false;
  assert.throws(() => ledger.append(closed()), (e) => e.code === 'io' && /open the ledger again/.test(e.message), 'it does not go on as if nothing happened');
  ledger.close();
  ledger = open(reviewRoot);
  assert.equal(ledger.lastSeq, 2, 'what was written is there when the ledger is opened again');
  ledger.close();
  // From the 100 ms timer: nobody to tell, so the next append is refused.
  reviewRoot = tmp(t);
  ledger = open(reviewRoot, { fs: failing });
  ledger.append(closed());
  failSync = true;
  await new Promise((r) => setTimeout(r, 300));
  failSync = false;
  throwsCode(() => ledger.append(closed()), 'io');
  ledger.close();
});

/** The real file system with some calls counted or failing. */
function wrapFs(over) {
  const wrapped = Object.create(fs);
  for (const [k, v] of Object.entries(over)) { wrapped[k] = v; }
  wrapped.realpathSync = fs.realpathSync;
  return wrapped;
}

test('a decision is on disk before append returns; observations within 100 ms', async (t) => {
  const reviewRoot = tmp(t);
  let syncs = 0;
  let segmentFd = null;
  const counting = wrapFs({
    openSync: (file, ...rest) => { const fd = fs.openSync(file, ...rest); if (String(file).endsWith('.jsonl') && typeof rest[0] === 'number') { segmentFd = fd; } return fd; },
    fsyncSync: (fd) => { if (fd === segmentFd) { syncs++; } return fs.fsyncSync(fd); },
  });
  const ledger = open(reviewRoot, { fs: counting });
  t.after(() => ledger.close());
  ledger.append(closed());
  ledger.append([closed(), closed()]);
  assert.equal(syncs, 0, 'an observation does not wait for the disk');
  await new Promise((r) => setTimeout(r, 300));
  assert.equal(syncs, 1, 'but is synced soon after, once for both batches');
  ledger.append(decided());
  assert.equal(syncs, 2, 'a decision is synced before append returns');
  ledger.append([closed(), decided({ state: 'rejected', mode: 'refuse' })]);
  assert.equal(syncs, 3, 'so is a batch with a decision in it');
  ledger.append([decided(), closed(), closed()]);
  assert.equal(syncs, 4, 'wherever in the batch the decision is');
  syncs = 3;
  ledger.append(closed(), { sync: true });
  assert.equal(syncs, 4);
  ledger.append(decided(), { sync: false });
  assert.equal(syncs, 4, 'the caller may say otherwise');
  ledger.flush();
  assert.equal(syncs, 5);
  ledger.flush();
  assert.equal(syncs, 5, 'nothing new, nothing to sync');
  ledger.append(closed());
  ledger.close();
  assert.equal(syncs, 6, 'close syncs what is left');
});

test('a write that fails half way leaves no half line behind', (t) => {
  const reviewRoot = tmp(t);
  let fail = null;
  const failing = wrapFs({
    writeSync: (fd, buffer, offset, length, ...rest) => {
      if (fail && Buffer.isBuffer(buffer)) {
        const mode = fail;
        fail = null;
        if (mode === 'short') { return fs.writeSync(fd, buffer, offset, Math.floor(length / 2), ...rest); }
        fs.writeSync(fd, buffer, offset, Math.floor(length / 2), ...rest);
        throw Object.assign(new Error('ENOSPC: no space left on device, write'), { code: 'ENOSPC' });
      }
      return fs.writeSync(fd, buffer, offset, length, ...rest);
    },
  });
  let ledger = open(reviewRoot, { fs: failing });
  ledger.append(closed());
  const before = fs.readFileSync(segmentFile(reviewRoot));
  // The system takes only half the bytes at first: the rest is written, not dropped.
  fail = 'short';
  ledger.append([closed(), closed()]);
  assert.deepEqual(linesOf(segmentFile(reviewRoot)).map((r) => r.seq), [1, 2, 3]);
  const three = fs.readFileSync(segmentFile(reviewRoot));
  // The disk is full half way through a batch: half of it reaches the file, then the write fails.
  let longest = 0;
  const watching = failing.ftruncateSync;
  failing.ftruncateSync = (fd, len) => { longest = Math.max(longest, fs.fstatSync(fd).size); return fs.ftruncateSync(fd, len); };
  fail = 'throw';
  assert.throws(() => ledger.append([decided(), closed()]), (e) => e.code === 'io' && e.detail.cause === 'ENOSPC');
  assert.deepEqual(fs.readFileSync(segmentFile(reviewRoot)), three, 'the half batch is taken back');
  assert.ok(longest > three.length, 'and it had reached the file');
  failing.ftruncateSync = watching;
  assert.equal(ledger.lastSeq, 3);
  assert.deepEqual(ledger.append(closed()).map((r) => r.seq), [4], 'and the ledger goes on');
  ledger.close();
  assert.deepEqual(linesOf(segmentFile(reviewRoot)).map((r) => r.seq), [1, 2, 3, 4]);
  // When the half batch cannot be taken back either, the ledger stops, and the next open repairs it.
  const stuck = wrapFs({ writeSync: failing.writeSync, ftruncateSync: () => { throw Object.assign(new Error('EIO'), { code: 'EIO' }); } });
  ledger = open(reviewRoot, { fs: stuck });
  fail = 'throw';
  throwsCode(() => ledger.append(closed()), 'io');
  throwsCode(() => ledger.append(closed()), 'io');
  ledger.close();
  assert.ok(fs.readFileSync(segmentFile(reviewRoot)).length > before.length);
  ledger = open(reviewRoot);
  assert.equal(ledger.repaired.segment, 1);
  assert.deepEqual(ledger.append(closed()).map((r) => r.seq), [5]);
  ledger.close();
  assert.deepEqual(linesOf(segmentFile(reviewRoot)).map((r) => r.seq), [1, 2, 3, 4, 5]);
});

test('said is cut between characters', () => {
  assert.equal(L.cutSaid('short'), 'short');
  assert.equal(L.cutSaid('x'.repeat(250)).length, 200);
  const emojiAtTheEdge = `${'x'.repeat(199)}😀tail`;
  assert.equal(L.cutSaid(emojiAtTheEdge), 'x'.repeat(199), 'not half an emoji');
  assert.equal(L.cutSaid(`${'x'.repeat(198)}😀tail`), `${'x'.repeat(198)}😀`);
  assert.equal(L.cutSaid('a\ud83db'), 'a\ufffdb', 'a lone surrogate cannot be written');
  assert.equal(L.cutSaid('abcdef', 3), 'abc');
  for (const s of [emojiAtTheEdge, 'a\ud83d', '\udc00'.repeat(300), '😀'.repeat(150)]) {
    assert.equal(L.checkRecord({ v: 1, seq: 1, t: 0, type: 'cs.open', cs: CS, chat: '', agentName: '', color: '#000000', source: 'watcher', said: L.cutSaid(s) }), '');
  }
});

test('the project key is the start of the sha256 of the canonical root', (t) => {
  assert.equal(L.projectKey('/work/project'), '65d80d2c48b3d23b');
  assert.match(L.projectKey('C:\\Users\\someone\\proje ş'), /^[0-9a-f]{16}$/);
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'ledger-key-'));
  t.after(() => fs.rmSync(dir, { recursive: true, force: true }));
  const real = path.join(dir, 'proje ş');
  fs.mkdirSync(real);
  const canonical = L.canonicalRoot(real);
  assert.equal(path.basename(canonical), 'proje ş');
  let linked = true;
  try { fs.symlinkSync(real, path.join(dir, 'link'), 'junction'); } catch { linked = false; }
  if (linked) { assert.equal(L.canonicalRoot(path.join(dir, 'link')), canonical, 'a link to the project is the same project'); }
  // Opened by its folder, the ledger lands under that key.
  const ledger = L.openLedger({ reviewRoot: path.join(dir, 'review'), projectRoot: linked ? path.join(dir, 'link') : real });
  ledger.close();
  assert.equal(ledger.key, L.projectKey(canonical));
  assert.equal(readJson(path.join(dir, 'review', ledger.key, 'project.json')).root, canonical);
});
