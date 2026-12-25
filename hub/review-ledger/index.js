'use strict';
// The review ledger's writer (ED-M1-29; plan/04-deep §4, plan/12 §4 R2-4).
//
// Agent change sets and the decisions on them are kept by the hub in an append-only ledger, one
// folder per project. The hub is the only writer; the app and the `faustian` CLI read the same
// files with the Rust crate crates/faustian-review-ledger. The format has one source,
// schema/review-ledger.json: `cargo xtask schema` generates the validator (schema/gen/proto.js)
// and the constants, string shapes and field order (schema/gen/review-ledger.js) used here.
//
//   <review root>/format.json                {"format":"faustian-review","v":1,"created":...}
//   <review root>/<project key>/project.json {"v":1,"root":...,"gitDir":...}
//   <review root>/<project key>/ledger/000001.jsonl   one record per line, \n after each
//   <review root>/<project key>/ledger/.lock          {"pid","started","token"}: the one writer
//
// What this module keeps (§4.3):
// - One writer. The lock is made with link(), so it is either absent or whole. A lock whose
//   process is gone, or whose process started at another time (the pid was reused), is taken over.
// - seq rises by one per record within a project; the writer gives v, seq and (unless given) t.
// - A batch is one write. A batch with a hunk.decided is synced to disk before append() returns;
//   others within 100 ms. A batch is not one unit on disk: a cut can leave its first records
//   without its last.
// - A segment is closed when the next batch would take it past 16 MB; a new one is never opened
//   over an existing file.
// - A torn end (a last line without \n, or lines that are not JSON objects with no record after
//   them) is cut off when the ledger is opened. Anything else that does not fit is damage: the
//   ledger is not opened for writing and nothing is repaired.
// - A higher v, in format.json or on a record, opens the ledger read-only: nothing is created
//   (format.json neither), locked, cut off or appended. On a record it counts for the writer
//   only as far back as it reads: to the last segment that holds records.
// - Only what the schema knows is written: unknown fields and types, values the open enums do
//   not list, strings that are not well-formed UTF-16 (the Rust reader could not read their
//   JSON), paths that are not NFC and ids of the wrong shape are refused, and then nothing of the
//   batch is written. What is already in a ledger is held only to what a reader checks: a path
//   that is not NFC or a later value of an open enum is no damage.
//
// Not here: blobs and collection (ED-M1-30), claims and leases (ED-M1-35), state.json and the
// change-set service itself.

const nodeFs = require('fs');
const path = require('path');
const crypto = require('crypto');
const { execFileSync } = require('child_process');
const proto = require('../../schema/gen/proto.js');
const G = require('../../schema/gen/review-ledger.js');

const { FORMAT, VERSION, SEGMENT_BYTES, SEGMENT_DIGITS, LOCK_FILE, FORMATS, COMMON, TYPES, SHAPES, OPEN_ENUMS } = G;
/** Observations reach the disk within this long (§4.3). */
const SYNC_WITHIN_MS = 100;
/** Two start times of one process, read in two ways, differ by less than this. */
const START_SLACK_MS = 5000;
/** A lock file that cannot be read is someone's half-written lock for this long, then stale. */
const UNREADABLE_LOCK_MS = 10000;
/**
 * How a segment is opened: for writing, made when missing, never emptied. Not in append mode:
 * Windows cannot shorten a file opened so, and a batch that fails half way must be taken back.
 */
const SEGMENT_FLAGS = nodeFs.constants.O_WRONLY | nodeFs.constants.O_CREAT;
/** serde_json (the Rust reader) refuses JSON nested deeper than this. */
const MAX_DEPTH = 127;

class LedgerError extends Error {
  /**
   * @param {'bad-record'|'ledger-newer'|'locked'|'damaged'|'bad-format'|'closed'|'io'} code
   * @param {string} message
   * @param {object} [detail]
   */
  constructor(code, message, detail) {
    super(message);
    this.name = 'LedgerError';
    this.code = code;
    this.detail = detail || {};
  }
}

const hasOwn = (o, k) => Object.prototype.hasOwnProperty.call(o, k);
const isObject = (v) => v !== null && typeof v === 'object' && !Array.isArray(v);
// Whole numbers up to 2^53 - 1: a larger one in the file would read here as another number, so
// neither side takes it (the Rust reader has the same limit).
const wholeFrom = (v, min) => Number.isSafeInteger(v) && v >= min;

// ------------------------------------------------------------------ names and keys

/** `000001.jsonl` for 1. */
const segmentName = (n) => `${String(n).padStart(SEGMENT_DIGITS, '0')}.jsonl`;
const SEGMENT = new RegExp(`^[0-9]{${SEGMENT_DIGITS}}\\.jsonl$`);
/** The number of a file named as a segment, or null. */
const segmentNumber = (name) => (SEGMENT.test(name) ? Number(name.slice(0, SEGMENT_DIGITS)) : null);

/** A project root as it is hashed: symbolic links resolved, as the system spells it. */
const canonicalRoot = (dir, fs = nodeFs) => fs.realpathSync.native(dir);
/** The project's folder under the review root: the first 16 hex digits of sha256(canonical root). */
const projectKey = (root) => crypto.createHash('sha256').update(String(root), 'utf8').digest('hex').slice(0, 16);

/**
 * The start of a prompt for cs.open's `said`: at most `max` UTF-16 units, cut between
 * characters, lone surrogates replaced (they cannot be written as JSON a Rust reader accepts).
 */
function cutSaid(text, max = 200) {
  const s = String(text).toWellFormed();
  if (s.length <= max) { return s; }
  const c = s.charCodeAt(max - 1);
  return s.slice(0, c >= 0xd800 && c <= 0xdbff ? max - 1 : max);
}

// ------------------------------------------------------------------ records

/** The first string under `v` (keys too) that is not well-formed UTF-16, as a path; '' when none. */
function illFormed(v, at) {
  if (typeof v === 'string') { return v.isWellFormed() ? '' : at; }
  if (Array.isArray(v)) {
    for (let i = 0; i < v.length; i++) { const e = illFormed(v[i], `${at}[${i}]`); if (e) { return e; } }
  } else if (isObject(v)) {
    for (const k of Object.keys(v)) {
      if (!k.isWellFormed()) { return `${at}: a field name`; }
      const e = illFormed(v[k], `${at}.${k}`);
      if (e) { return e; }
    }
  }
  return '';
}

/**
 * Walks `value` along `steps` ('[]': each entry of a list) and asks `problem(text, at)` of every
 * string it ends at; the first answer that is not '' is returned.
 */
function atSteps(value, steps, at, problem) {
  if (steps.length === 0) { return typeof value === 'string' ? problem(value, at) : ''; }
  const [step, ...rest] = steps;
  if (step === '[]') {
    if (!Array.isArray(value)) { return ''; }
    for (let i = 0; i < value.length; i++) { const e = atSteps(value[i], rest, `${at}[${i}]`, problem); if (e) { return e; } }
    return '';
  }
  if (!isObject(value) || !hasOwn(value, step) || value[step] === null || value[step] === undefined) { return ''; }
  return atSteps(value[step], rest, `${at}.${step}`, problem);
}

/**
 * What is wrong with the strings of `value` (a value of the def `def`) that have a shape, or ''.
 * This is what a reader checks too (the Rust reader gives the same words).
 */
function checkShapes(def, value) {
  for (const [steps, format] of SHAPES[def] || []) {
    const e = atSteps(value, steps, def, (text, at) => (FORMATS[format].test(text) ? '' : `${at} is not a valid ${format}`));
    if (e) { return e; }
  }
  return '';
}

/**
 * What only a writer refuses, or '': a path that is not NFC (the schema's pattern cannot say it,
 * and a ledger that has one is still read) and a value of an open enum that this schema does not
 * list (a reader takes any; a writer writes only what its schema knows).
 */
function checkWritten(def, value) {
  for (const [steps, format] of SHAPES[def] || []) {
    if (format !== 'path') { continue; }
    const e = atSteps(value, steps, def, (text, at) => (text.normalize('NFC') === text ? '' : `${at} is not NFC`));
    if (e) { return e; }
  }
  for (const [steps, values] of OPEN_ENUMS[def] || []) {
    const e = atSteps(value, steps, def, (text, at) => (values.includes(text) ? '' : `${at} must be one of: ${values.join(', ')}`));
    if (e) { return e; }
  }
  return '';
}

/**
 * What is wrong with a whole record (v, seq, t, type and the type's fields) that is to be
 * written, or ''. The reader's checks (schema, then shapes), and what only a writer must refuse:
 * a type or field the schema does not know, an open enum's value it does not list, a path that
 * is not NFC, and text a reader could not take.
 */
function checkRecord(record) {
  if (!isObject(record)) { return 'a record must be an object'; }
  const type = record.type;
  if (typeof type !== 'string' || !hasOwn(TYPES, type)) { return `unknown record type: ${typeof type === 'string' ? type : JSON.stringify(type)}`; }
  const { def, fields } = TYPES[type];
  for (const k of Object.keys(record)) {
    if (k !== 'type' && !COMMON.includes(k) && !fields.includes(k)) { return `${def}: unknown field ${k}`; }
  }
  const text = illFormed(record, def);
  return proto.validate('LedgerRecord', record) || checkShapes(def, record) || checkWritten(def, record) || (text && `${text} is not well-formed text`) || '';
}

/** The record with its fields in schema order and absent ones left out: what is written. */
function ordered(record) {
  const out = {};
  for (const k of COMMON) { out[k] = record[k]; }
  out.type = record.type;
  for (const k of TYPES[record.type].fields) {
    if (record[k] !== undefined && record[k] !== null) { out[k] = record[k]; }
  }
  return out;
}

/** One record as its line, \n included. */
const encode = (record) => `${JSON.stringify(ordered(record))}\n`;

// ------------------------------------------------------------------ reading what is there

const utf8 = new TextDecoder('utf-8', { fatal: true, ignoreBOM: true });

/** Whether `v` is something serde_json would also read: finite numbers, well-formed text, not too deep. */
function readable(v, depth) {
  if (typeof v === 'number') { return Number.isFinite(v); }
  if (typeof v === 'string') { return v.isWellFormed(); }
  if (v === null || typeof v !== 'object') { return true; }
  if (depth > MAX_DEPTH) { return false; }
  if (Array.isArray(v)) { return v.every((x) => readable(x, depth + 1)); }
  return Object.keys(v).every((k) => k.isWellFormed() && readable(v[k], depth + 1));
}

/** A line as a JSON object, or null. The Rust reader (serde_json) must agree on every input. */
function objectOf(line) {
  let text;
  try { text = utf8.decode(line); } catch { return null; }
  let v;
  try { v = JSON.parse(text); } catch { return null; }
  return isObject(v) && readable(v, 1) ? v : null;
}

const BLANK = new Set([0x20, 0x09, 0x0d]);
const isBlank = (line) => line.every((b) => BLANK.has(b));

/**
 * One segment's bytes as lines: `lines` are the JSON objects with their offsets, `validBytes`
 * is where the whole lines end, `broken` the first line that is not a record ({offset, line})
 * when nothing but more of the same follows it: the torn end. A line that is not a record with
 * a record after it is damage (LedgerError 'damaged').
 */
function scanSegment(bytes, name = '') {
  const lines = [];
  let broken = null;
  let pos = 0;
  let lineNo = 0;
  while (pos < bytes.length) {
    lineNo++;
    const end = bytes.indexOf(0x0a, pos);
    if (end === -1) {
      if (!broken) { broken = { offset: pos, line: lineNo }; }
      break;
    }
    const line = bytes.subarray(pos, end);
    if (!isBlank(line)) {
      const object = objectOf(line);
      if (object) {
        if (broken) { throw new LedgerError('damaged', `the ledger is damaged: ${name} line ${broken.line} (byte ${broken.offset}) is not a record, and records follow it`, { segment: name, ...broken }); }
        lines.push({ offset: pos, line: lineNo, object });
      } else if (!broken) {
        broken = { offset: pos, line: lineNo };
      }
    }
    pos = end + 1;
  }
  return { lines, validBytes: broken ? broken.offset : bytes.length, broken };
}

/**
 * The checks of the Rust reader on the lines of one segment: v, a rising seq, t, type, and for
 * the types this schema knows the schema itself. Returns {lastSeq, newer} (newer: the highest v
 * above ours, or 0); throws LedgerError 'damaged'.
 */
function checkLines(lines, name, after) {
  let lastSeq = after;
  let newer = 0;
  for (const { offset, line, object } of lines) {
    const damaged = (why) => new LedgerError('damaged', `the ledger is damaged: ${name} line ${line} (byte ${offset}): ${why}`, { segment: name, line, offset });
    if (!wholeFrom(object.v, 1)) { throw damaged('v is not a version'); }
    if (object.v > VERSION) {
      newer = Math.max(newer, object.v);
      if (wholeFrom(object.seq, 1) && object.seq > lastSeq) { lastSeq = object.seq; }
      continue;
    }
    if (!wholeFrom(object.seq, 1)) { throw damaged('seq is not a whole number from 1'); }
    if (object.seq <= lastSeq) { throw damaged(`seq ${object.seq} does not rise (after ${lastSeq})`); }
    lastSeq = object.seq;
    if (!wholeFrom(object.t, 0)) { throw damaged('t is not a time'); }
    if (typeof object.type !== 'string') { throw damaged('type is not a string'); }
    if (hasOwn(TYPES, object.type)) {
      const problem = proto.validate('LedgerRecord', object) || checkShapes(TYPES[object.type].def, object);
      if (problem) { throw damaged(problem); }
    }
  }
  return { lastSeq, newer };
}

// ------------------------------------------------------------------ the lock

/** When this process started (ms since 1970), as well as it can be known from inside. */
const ownStart = () => Math.round(Date.now() - process.uptime() * 1000);

/** Whether a process with this pid exists. */
function alive(pid) {
  try { process.kill(pid, 0); return true; } catch (e) { return e.code === 'EPERM'; }
}

/** When the process with this pid started (ms since 1970), or null when it cannot be known. */
function startedOf(pid) {
  try {
    if (process.platform === 'linux') {
      // Field 22 of /proc/<pid>/stat: start time in clock ticks (100 per second) since boot.
      const stat = nodeFs.readFileSync(`/proc/${pid}/stat`, 'utf8');
      const ticks = Number(stat.slice(stat.lastIndexOf(')') + 2).split(' ')[19]);
      const boot = Number(/^btime (\d+)$/m.exec(nodeFs.readFileSync('/proc/stat', 'utf8'))[1]);
      const ms = boot * 1000 + ticks * 10;
      return Number.isFinite(ms) ? ms : null;
    }
    const run = (cmd, args) => execFileSync(cmd, args, { encoding: 'utf8', timeout: 5000, windowsHide: true, stdio: ['ignore', 'pipe', 'ignore'], env: { ...process.env, LC_ALL: 'C', LANG: 'C' } }).trim();
    const text = process.platform === 'win32'
      ? run('powershell.exe', ['-NoProfile', '-NonInteractive', '-Command', `(Get-Process -Id ${Number(pid)}).StartTime.ToUniversalTime().ToString('o')`])
      : run('ps', ['-o', 'lstart=', '-p', String(Number(pid))]);
    const ms = Date.parse(text);
    return Number.isFinite(ms) ? ms : null;
  } catch {
    return null;
  }
}

const DEFAULT_PROBE = { alive, startedOf };

/**
 * Takes the lock file or throws LedgerError 'locked'. Returns the token written into it.
 * `owner` is {pid, started}; `probe` is {alive(pid), startedOf(pid)}.
 */
function takeLock(fs, file, owner, probe, now) {
  const token = crypto.randomBytes(8).toString('hex');
  const text = `${JSON.stringify({ pid: owner.pid, started: owner.started, token })}\n`;
  const temp = `${file}.${owner.pid}.${token}.tmp`;
  const create = () => {
    // link() makes the lock appear whole or not at all. Where the file system has no hard links,
    // an exclusive create is used and a lock that cannot be read counts as held for a while.
    fs.writeFileSync(temp, text, { mode: 0o600, flag: 'wx' });
    try {
      fs.linkSync(temp, file);
      return true;
    } catch (e) {
      if (e.code === 'EEXIST') { return false; }
      try {
        fs.writeFileSync(file, text, { mode: 0o600, flag: 'wx' });
        return true;
      } catch (e2) {
        if (e2.code === 'EEXIST') { return false; }
        throw e2;
      }
    } finally {
      try { fs.unlinkSync(temp); } catch { /* nothing to remove */ }
    }
  };
  for (let attempt = 0; attempt < 3; attempt++) {
    if (create()) { return token; }
    let raw;
    try { raw = fs.readFileSync(file, 'utf8'); } catch (e) { if (e.code === 'ENOENT') { continue; } throw e; }
    let held = null;
    try { held = JSON.parse(raw); } catch { /* half written, or not ours */ }
    let stale;
    if (isObject(held) && Number.isInteger(held.pid) && Number.isFinite(held.started)) {
      if (!probe.alive(held.pid)) {
        stale = true;
      } else {
        const started = held.pid === owner.pid ? owner.started : probe.startedOf(held.pid);
        stale = started !== null && Math.abs(started - held.started) > START_SLACK_MS;
      }
      if (!stale) { throw new LedgerError('locked', `the ledger is being written by process ${held.pid}`, { pid: held.pid, started: held.started }); }
    } else {
      let age = 0;
      try { age = now() - fs.statSync(file).mtimeMs; } catch (e) { if (e.code === 'ENOENT') { continue; } throw e; }
      if (age < UNREADABLE_LOCK_MS) { throw new LedgerError('locked', 'the ledger has a lock that cannot be read yet', {}); }
    }
    // Take the stale lock away under a name of our own, and check that it is the one judged: if
    // another process replaced it in between, that lock is put back and theirs.
    const grave = `${file}.${owner.pid}.${token}.stale`;
    try { fs.renameSync(file, grave); } catch (e) { if (e.code === 'ENOENT') { continue; } throw e; }
    let moved = null;
    try { moved = fs.readFileSync(grave, 'utf8'); } catch { /* gone */ }
    if (moved !== raw) {
      try { fs.linkSync(grave, file); } catch { /* someone holds a newer lock: theirs */ }
      try { fs.unlinkSync(grave); } catch { /* nothing to remove */ }
      throw new LedgerError('locked', 'the ledger was locked by another process just now', {});
    }
    try { fs.unlinkSync(grave); } catch { /* nothing to remove */ }
  }
  throw new LedgerError('locked', 'the ledger lock could not be taken', {});
}

// ------------------------------------------------------------------ files

function mkdirp(fs, dir) {
  fs.mkdirSync(dir, { recursive: true, mode: 0o700 });
}

/** Makes a new or renamed entry of `dir` durable. Windows cannot open a folder for this. */
function syncDir(fs, dir) {
  if (process.platform === 'win32') { return; }
  let fd;
  try { fd = fs.openSync(dir, 'r'); fs.fsyncSync(fd); } catch { /* best effort */ } finally { if (fd !== undefined) { try { fs.closeSync(fd); } catch { /* closed */ } } }
}

/** Writes a small file whole: a reader sees the old one or the new one. */
function writeWhole(fs, file, text) {
  const temp = `${file}.${process.pid}.${crypto.randomBytes(4).toString('hex')}.tmp`;
  const fd = fs.openSync(temp, 'wx', 0o600);
  try { fs.writeSync(fd, text); fs.fsyncSync(fd); } finally { fs.closeSync(fd); }
  fs.renameSync(temp, file);
  syncDir(fs, path.dirname(file));
}

function readJson(fs, file) {
  let text;
  try { text = fs.readFileSync(file, 'utf8'); } catch (e) { if (e.code === 'ENOENT') { return undefined; } throw e; }
  try { return JSON.parse(text); } catch { return null; }
}

// ------------------------------------------------------------------ the ledger

class Ledger {
  /** Use openLedger(). */
  constructor(state) {
    Object.assign(this, state);
    this._dirty = false;
    this._timer = null;
    this._closed = false;
    this._broken = false;
  }

  _fail() {
    if (this._closed) { throw new LedgerError('closed', 'the ledger is closed'); }
    if (this.readOnly) { throw new LedgerError('ledger-newer', `the ledger was written by version ${this.v}; this hub writes version ${VERSION} and may not change it`, { v: this.v }); }
    if (this._broken) { throw new LedgerError('io', 'an earlier write or sync failed: open the ledger again', {}); }
  }

  /**
   * Appends one record or a batch (one write). Each is {type, ...fields} with an optional t
   * (ms since 1970); v and seq are the writer's. Returns the records as written, in order.
   * With `sync` true the batch is on disk when this returns; that is the default for a batch
   * with a hunk.decided. Otherwise it is synced within 100 ms.
   * Throws LedgerError 'bad-record' and writes nothing when any record does not fit the schema.
   */
  append(records, opts = {}) {
    this._fail();
    const list = Array.isArray(records) ? records : [records];
    if (list.length === 0) { return []; }
    if (!Number.isSafeInteger(this.lastSeq + list.length)) { throw new LedgerError('io', 'the ledger has no seq left', {}); }
    const t = this._now();
    const written = [];
    for (let i = 0; i < list.length; i++) {
      const given = list[i];
      const at = list.length > 1 ? `record ${i}: ` : '';
      if (!isObject(given)) { throw new LedgerError('bad-record', `${at}a record must be an object`, { index: i }); }
      if (hasOwn(given, 'v') || hasOwn(given, 'seq')) { throw new LedgerError('bad-record', `${at}v and seq are given by the writer`, { index: i }); }
      const record = { ...given, v: VERSION, seq: this.lastSeq + 1 + i, t: given.t === undefined || given.t === null ? t : given.t };
      const problem = checkRecord(record);
      if (problem) { throw new LedgerError('bad-record', `${at}${problem}`, { index: i }); }
      written.push(ordered(record));
    }
    const bytes = Buffer.from(written.map((r) => `${JSON.stringify(r)}\n`).join(''), 'utf8');
    if (this._segmentBytes > 0 && this._segmentBytes + bytes.length > this._limit) { this._rotate(); }
    this._write(bytes);
    this.lastSeq += written.length;
    const sync = opts.sync === undefined ? written.some((r) => r.type === 'hunk.decided') : !!opts.sync;
    if (sync) {
      try {
        this.flush();
      } catch (e) {
        // The records are in the file, but whether they are on disk is not known: the caller
        // must not take this for "not written" and write the decision again under a new seq.
        this._broken = true;
        throw new LedgerError('io', `the ledger could not be synced: ${e.message}`, { cause: e.code, written });
      }
    } else if (!this._timer) {
      // A sync that fails here has no caller to tell, and a second try may succeed although the
      // first lost the data: the ledger stops, and the next append says so.
      this._timer = setTimeout(() => { this._timer = null; try { this.flush(); } catch { this._broken = true; } }, SYNC_WITHIN_MS);
      if (this._timer.unref) { this._timer.unref(); }
    }
    return written;
  }

  _write(bytes) {
    const fs = this._fs;
    let done = 0;
    try {
      // At a position of our own: the one writer knows where the segment ends.
      while (done < bytes.length) { done += fs.writeSync(this._fd, bytes, done, bytes.length - done, this._segmentBytes + done); }
    } catch (e) {
      // Undo a part of a batch, so that the next record does not follow half a line.
      try { fs.ftruncateSync(this._fd, this._segmentBytes); } catch { this._broken = true; }
      throw new LedgerError('io', `the ledger could not be written: ${e.message}`, { cause: e.code });
    }
    this._segmentBytes += bytes.length;
    this._dirty = true;
  }

  _rotate() {
    const fs = this._fs;
    this.flush();
    const next = this.segment + 1;
    let fd;
    try {
      // Exclusive: a segment is never opened over a file that is already there. Opened before
      // the old one is let go, so that a failure leaves the ledger as it was.
      fd = fs.openSync(path.join(this.dir, 'ledger', segmentName(next)), SEGMENT_FLAGS | nodeFs.constants.O_EXCL, 0o600);
    } catch (e) {
      throw new LedgerError('io', `the next segment could not be opened: ${e.message}`, { cause: e.code, segment: next });
    }
    fs.closeSync(this._fd);
    this._fd = fd;
    this.segment = next;
    this._segmentBytes = 0;
    syncDir(fs, path.join(this.dir, 'ledger'));
  }

  /** Syncs what was appended to disk now. */
  flush() {
    if (this._timer) { clearTimeout(this._timer); this._timer = null; }
    if (this._dirty && this._fd !== null) { this._fs.fsyncSync(this._fd); this._dirty = false; }
  }

  /** Syncs, and gives the lock up. */
  close() {
    if (this._closed) { return; }
    this._closed = true;
    if (this._timer) { clearTimeout(this._timer); this._timer = null; }
    if (this._fd === null) { return; }
    const fs = this._fs;
    try { if (this._dirty) { fs.fsyncSync(this._fd); } } finally {
      try { fs.closeSync(this._fd); } catch { /* closed */ }
      this._fd = null;
      const lock = path.join(this.dir, 'ledger', LOCK_FILE);
      // Only our own lock: after a takeover it is another process's.
      try { if (readJson(fs, lock)?.token === this._token) { fs.unlinkSync(lock); } } catch { /* theirs now */ }
    }
  }
}

/**
 * Opens a project's ledger for writing, making it when it is not there.
 *
 * @param {object} o
 * @param {string} o.reviewRoot  <data root>/review
 * @param {string} o.projectRoot the project's folder; its canonical form names the ledger
 * @param {string} [o.gitDir]    written to project.json when the folder is made
 * @param {() => number} [o.now]
 * @param {number} [o.segmentBytes]  for tests: a smaller segment
 * @param {{pid: number, started: number}} [o.owner]  for tests: who takes the lock
 * @param {{alive: Function, startedOf: Function}} [o.probe]  for tests: what is known of processes
 * @param {object} [o.fs]  for tests: the file system
 * @returns {Ledger} with dir, key, readOnly, v, lastSeq, segment, repaired
 */
function openLedger(o) {
  const fs = o.fs || nodeFs;
  const now = o.now || Date.now;
  const root = o.canonicalRoot || canonicalRoot(o.projectRoot, fs);
  const key = projectKey(root);
  const dir = path.join(o.reviewRoot, key);
  const ledgerDir = path.join(dir, 'ledger');
  const base = { dir, key, root, readOnly: false, v: VERSION, lastSeq: 0, segment: 1, repaired: null, _fs: fs, _now: now, _fd: null, _token: null, _segmentBytes: 0, _limit: o.segmentBytes || SEGMENT_BYTES };

  /** The segments there, and what the last one that holds anything says. */
  const survey = () => {
    let names = [];
    try { names = fs.readdirSync(ledgerDir); } catch (e) { if (e.code !== 'ENOENT') { throw e; } }
    const numbers = names.map(segmentNumber).filter((n) => n !== null).sort((a, b) => a - b);
    let scan = null;
    let lastSeq = 0;
    let newer = 0;
    // The last segment may be torn; any before it must end whole. Only as many are read as it
    // takes to find the last seq (the Rust reader checks them all).
    for (let i = numbers.length - 1; i >= 0; i--) {
      const name = segmentName(numbers[i]);
      const s = scanSegment(fs.readFileSync(path.join(ledgerDir, name)), name);
      if (i === numbers.length - 1) { scan = s; } else if (s.broken) { throw new LedgerError('damaged', `the ledger is damaged: ${name} line ${s.broken.line} (byte ${s.broken.offset}) is not a record, in a segment that is not the last`, { segment: name, ...s.broken }); }
      const c = checkLines(s.lines, name, 0);
      newer = Math.max(newer, c.newer);
      if (c.lastSeq > 0) { lastSeq = c.lastSeq; break; }
    }
    return { numbers, scan, lastSeq, newer };
  };

  // 1. Look first: a ledger a newer version wrote is not touched at all. Nothing is made, locked
  //    or cut off before both format.json and the records have been read.
  const formatFile = path.join(o.reviewRoot, 'format.json');
  const format = readJson(fs, formatFile);
  if (format !== undefined && (!isObject(format) || format.format !== FORMAT || !wholeFrom(format.v, 1))) { throw new LedgerError('bad-format', `${formatFile} is not a review ledger's`); }
  const before = survey();
  const newest = Math.max(format ? format.v : VERSION, before.newer);
  if (newest > VERSION) {
    return new Ledger({ ...base, readOnly: true, v: newest, lastSeq: before.lastSeq, segment: before.numbers.at(-1) || 1 });
  }

  // 2. format.json, when this is the first ledger under the review root.
  if (format === undefined) {
    mkdirp(fs, o.reviewRoot);
    const doc = { format: FORMAT, v: VERSION, created: new Date(now()).toISOString() };
    const problem = proto.validate('LedgerFormat', doc);
    if (problem) { throw new LedgerError('bad-format', problem); }
    writeWhole(fs, formatFile, `${JSON.stringify(doc)}\n`);
  }

  // 3. The project's folder; a new one is made durable in its parents.
  const fresh = !fs.existsSync(ledgerDir);
  mkdirp(fs, ledgerDir);
  if (fresh) { syncDir(fs, dir); syncDir(fs, o.reviewRoot); }
  const projectFile = path.join(dir, 'project.json');
  const project = readJson(fs, projectFile);
  if (project === undefined) {
    const doc = { v: VERSION, root, ...(o.gitDir ? { gitDir: o.gitDir } : {}) };
    const problem = proto.validate('LedgerProject', doc);
    if (problem) { throw new LedgerError('bad-format', problem); }
    writeWhole(fs, projectFile, `${JSON.stringify(doc)}\n`);
  } else if (!isObject(project) || project.root !== root) {
    throw new LedgerError('bad-format', `${projectFile} is another project's`);
  }

  // 4. The lock, then the state under it.
  const owner = o.owner || { pid: process.pid, started: ownStart() };
  const token = takeLock(fs, path.join(ledgerDir, LOCK_FILE), owner, o.probe || DEFAULT_PROBE, now);
  let fd = null;
  try {
    const s = survey();
    if (s.newer > VERSION) { throw new LedgerError('ledger-newer', `the ledger was written by version ${s.newer}`, { v: s.newer }); }
    const segment = s.numbers.at(-1) || 1;
    const file = path.join(ledgerDir, segmentName(segment));
    let repaired = null;
    let bytes = 0;
    if (s.scan) {
      bytes = s.scan.validBytes;
      if (s.scan.broken) {
        // 5. The torn end is cut off, and the cut made durable before anything follows it.
        const size = fs.statSync(file).size;
        const cut = fs.openSync(file, 'r+');
        try { fs.ftruncateSync(cut, bytes); fs.fsyncSync(cut); } finally { fs.closeSync(cut); }
        repaired = { segment, offset: bytes, bytes: size - bytes };
      }
    }
    fd = fs.openSync(file, SEGMENT_FLAGS, 0o600);
    if (!s.scan) { syncDir(fs, ledgerDir); }
    return new Ledger({ ...base, lastSeq: s.lastSeq, segment, repaired, _fd: fd, _token: token, _segmentBytes: bytes });
  } catch (e) {
    if (fd !== null) { try { fs.closeSync(fd); } catch { /* closed */ } }
    try { fs.unlinkSync(path.join(ledgerDir, LOCK_FILE)); } catch { /* nothing to remove */ }
    throw e;
  }
}

module.exports = {
  openLedger, LedgerError,
  checkRecord, checkShapes, checkWritten, encode, scanSegment, checkLines,
  projectKey, canonicalRoot, segmentName, segmentNumber, cutSaid, startedOf, alive,
  FORMAT, VERSION, SEGMENT_BYTES, LOCK_FILE, FORMATS, TYPES,
};
