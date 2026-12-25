#!/usr/bin/env python3
"""Hand-made mutations for item kzejng (ED-M1-29, ED-M1-39): each one breaks a rule in the
code or the schema, and the tests named beside it must then fail.

    FAUSTIAN_V2=<v2 extension dir at schema.yml's V2_COMMIT> python3 spikes/kzejng/mutations.py [name prefix...]

Each mutation is one exact text replacement, undone afterwards (the generated files are made
again after a schema mutation). Run it on a clean tree; it needs cargo and node. The record of a
run is in logs/local-mutations.txt.
"""
import os
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
os.chdir(ROOT)
V2 = os.environ.get('FAUSTIAN_V2', '')


def run(cmd):
    return subprocess.run(cmd, shell=True, capture_output=True, text=True).returncode


RUST = 'cargo test -q -p faustian-review-ledger'
JS = 'node --test hub/review-ledger/ledger.test.js'
CROSS = 'cargo build -q -p faustian-review-ledger --example ledger_dump && node --test hub/review-ledger/cross.test.js'
GEN = 'cargo xtask schema'
SCHEMA_TESTS = ['node --test schema/tools/changes-ops.test.mjs', 'cargo test -q -p faustian-proto --test changes', 'FAUSTIAN_V2="%s" node --test schema/tools/ops-parity.test.js' % V2, JS, RUST]
R = 'crates/faustian-review-ledger/src/read.rs'
I = 'crates/faustian-review-ledger/src/ids.rs'
W = 'hub/review-ledger/index.js'
G, C, E, X, L = 'schema/hub/grants.json', 'schema/hub/ops/changes.json', 'schema/hub/ops/editor.json', 'xtask/src/grants.rs', 'schema/review-ledger.json'

# (name, file, text, replacement, the test command that must fail)
CODE = [
 # --- the Rust reader
 ('R1 broken line with records after it is not damage', R, '''                    if let Some((offset, line, why)) = broken {
                        return Err(LedgerError::Damaged {''', '''                    if let Some((offset, line, why)) = broken.clone().filter(|_| false) {
                        return Err(LedgerError::Damaged {''', RUST),
 ('R2 a repeated seq is taken', R, 'if seq <= last_seq {', 'if seq < last_seq {', RUST),
 ('R3 shapes are not checked', R, 'check_shapes(def, &value).map_err(&damaged)?;', 'let _ = check_shapes(def, &value);', RUST),
 ('R4 the schema is not checked', R, 'if !problem.is_empty() {', 'if false && !problem.is_empty() {', RUST),
 ('R5 a newer record is read as ours', R, 'if v > VERSION {\n                    // Not ours', 'if v > VERSION && false {\n                    // Not ours', RUST),
 ('R6 a torn end in an earlier segment is tolerated', R, 'if index + 1 != segments.len() {', 'if false && index + 1 != segments.len() {', RUST),
 ('R7 a newer ledger is writable', R, 'if self.newest > VERSION {', 'if false && self.newest > VERSION {', RUST),
 ('R8 format.json v is ignored', R, 'ledger.newest = ledger.newest.max(v);\n        }', '}', RUST),
 ('R9 hunk index with leading zero', I, "&& (text == \"0\" || !text.starts_with('0'));", ';', RUST),
 ('R10 a path may have ..', I, '&& part != "..")', ')', RUST),
 ('R11 whole floats are not made plain', R, 'plain_numbers(&mut value);', '', RUST),
 ('R12 blank lines are broken lines', R, "line.iter().all(|b| matches!(b, b' ' | b'\\t' | b'\\r'))", 'line.is_empty() && false', RUST),
 ('R13 gaps are not listed', R, 'ledger.gaps.push((last_seq, seq));', '', RUST),
 ('R14 the torn end is counted as whole', R, 'let valid_bytes = broken.as_ref().map_or(bytes.len() as u64, |b| b.0);', 'let valid_bytes = bytes.len() as u64;', RUST),
 ('R15 a record without its line end is read', R, '''            if broken.is_none() {
                broken = Some((pos as u64, line_no, "no line end".into()));
            }
            break;''', '''            if let Ok(map) = object(&bytes[pos..]) {
                lines.push((pos as u64, line_no, map));
            } else if broken.is_none() {
                broken = Some((pos as u64, line_no, "no line end".into()));
            }
            break;''', RUST),
 ('R16 a format.json of another format is taken', R, 'if doc.get("format").and_then(Value::as_str) != Some(FORMAT) {', 'if false {', RUST),
 ('R17 seq above 2^53 is taken (cross)', R, '.filter(|n| *n <= MAX_WHOLE)', '', CROSS),
 # --- the Node writer
 ('W1 a decision is not synced', W, "const sync = opts.sync === undefined ? written.some((r) => r.type === 'hunk.decided') : !!opts.sync;", 'const sync = !!opts.sync;', JS),
 ('W2 the torn end is not cut', W, 'try { fs.ftruncateSync(cut, bytes); fs.fsyncSync(cut); }', 'try { fs.fsyncSync(cut); }', JS),
 ('W3 NFC is not checked on what is appended', W, "(text, at) => (text.normalize('NFC') === text ? '' : `${at} is not NFC`)", "() => ''", JS),
 ('W4 ill-formed text is written', W, "|| (text && `${text} is not well-formed text`) || '';", "|| '';", JS),
 ('W5 a reused pid still holds the lock', W, 'stale = started !== null && Math.abs(started - held.started) > START_SLACK_MS;', 'stale = false;', JS),
 ('W6 a dead process still holds the lock', W, 'if (!probe.alive(held.pid)) {\n        stale = true;', 'if (!probe.alive(held.pid)) {\n        stale = false;', JS),
 ('W7 a newer ledger is appended to', W, "if (this.readOnly) { throw new LedgerError('ledger-newer'", "if (false) { throw new LedgerError('ledger-newer'", JS),
 ('W8 segments are never closed', W, 'if (this._segmentBytes > 0 && this._segmentBytes + bytes.length > this._limit) { this._rotate(); }', '', JS),
 ('W9 half a batch is left behind', W, 'try { fs.ftruncateSync(this._fd, this._segmentBytes); } catch { this._broken = true; }', '', JS),
 ('W10 seq starts again after reopening', W, 'return new Ledger({ ...base, lastSeq: s.lastSeq, segment, repaired,', 'return new Ledger({ ...base, lastSeq: 0, segment, repaired,', JS),
 ('W11 lone surrogates are readable (cross)', W, "if (typeof v === 'string') { return v.isWellFormed(); }\n  if (v === null", "if (typeof v === 'string') { return true; }\n  if (v === null", CROSS),
 ('W12 unknown fields are written', W, "if (k !== 'type' && !COMMON.includes(k) && !fields.includes(k)) { return `${def}: unknown field ${k}`; }", '', JS),
 ('W13 close removes another process\'s lock', W, 'if (readJson(fs, lock)?.token === this._token) { fs.unlinkSync(lock); }', 'fs.unlinkSync(lock);', JS),
 ('W14 observations are never synced', W, 'try { this.flush(); } catch { this._broken = true; } }, SYNC_WITHIN_MS);', '}, SYNC_WITHIN_MS);', JS),
 ('W15 damage is cut off like a torn end', W, "if (broken) { throw new LedgerError('damaged', `the ledger is damaged: ${name} line ${broken.line} (byte ${broken.offset}) is not a record, and records follow it`, { segment: name, ...broken }); }", '', JS),
 ('W16 a short write drops the rest', W, 'while (done < bytes.length) { done += fs.writeSync(this._fd, bytes, done, bytes.length - done, this._segmentBytes + done); }', 'fs.writeSync(this._fd, bytes, 0, bytes.length, this._segmentBytes);', JS),
 ('W22 a batch is written at the start of the segment', W, 'bytes.length - done, this._segmentBytes + done); }', 'bytes.length - done, done); }', JS),
 ('W23 the rest of a short write lands in the wrong place', W, 'bytes.length - done, this._segmentBytes + done); }', 'bytes.length - done, this._segmentBytes); }', JS),
 ('W17 the newer ledger gets a lock and a cut', W, '  if (newest > VERSION) {\n    return new Ledger({ ...base, readOnly: true, v: newest, lastSeq: before.lastSeq, segment: before.numbers.at(-1) || 1 });\n  }\n', '', JS),
 ('W18 depth is not limited', W, 'if (depth > MAX_DEPTH) { return false; }', '', JS),
 ('W19 the lock of a live process is taken when its start is unknown', W, 'stale = started !== null && Math.abs(started - held.started) > START_SLACK_MS;', 'stale = started === null || Math.abs(started - held.started) > START_SLACK_MS;', JS),
 ('W20 a seq above 2^53 - 1 is taken by the writer', W, 'const wholeFrom = (v, min) => Number.isSafeInteger(v) && v >= min;', 'const wholeFrom = (v, min) => Number.isInteger(v) && v >= min;', JS),
 ('W21 the writer goes on past the last seq', W, "if (!Number.isSafeInteger(this.lastSeq + list.length)) { throw new LedgerError('io', 'the ledger has no seq left', {}); }", '', JS),
 ('W24 what only a writer refuses is refused when reading (review B1)', W, "const problem = proto.validate('LedgerRecord', object) || checkShapes(TYPES[object.type].def, object);", "const problem = proto.validate('LedgerRecord', object) || checkShapes(TYPES[object.type].def, object) || checkWritten(TYPES[object.type].def, object);", JS),
 ('W25 format.json is made before the ledger is looked at (review B2)', W, '  const before = survey();\n  const newest', '  if (format === undefined) { mkdirp(fs, o.reviewRoot); writeWhole(fs, formatFile, `${JSON.stringify({ format: FORMAT, v: VERSION })}\\n`); }\n  const before = survey();\n  const newest', JS),
 ('W26 a value an open enum does not list is written', W, 'for (const [steps, values] of OPEN_ENUMS[def] || []) {', 'for (const [steps, values] of []) {', JS),
 ('W27 only a decision at the end of a batch is synced (review N3)', W, "written.some((r) => r.type === 'hunk.decided')", "written.at(-1).type === 'hunk.decided'", JS),
 ('W28 the cut of the torn end is not synced (review N3)', W, 'try { fs.ftruncateSync(cut, bytes); fs.fsyncSync(cut); }', 'try { fs.ftruncateSync(cut, bytes); }', JS),
 ('W29 a failed sync from the timer is forgotten (review N4)', W, 'try { this.flush(); } catch { this._broken = true; } }, SYNC_WITHIN_MS);', 'try { this.flush(); } catch { /* forgotten */ } }, SYNC_WITHIN_MS);', JS),
 ('W30 the ledger goes on after a sync failed (review N5)', W, "        this._broken = true;\n        throw new LedgerError('io', `the ledger could not be synced", "        throw new LedgerError('io', `the ledger could not be synced", JS),
 ('W31 the next segment is opened over a file that is there (review N6)', W, 'SEGMENT_FLAGS | nodeFs.constants.O_EXCL, 0o600);\n    } catch (e) {', 'SEGMENT_FLAGS, 0o600);\n    } catch (e) {', JS),
 ('R18 a backslash in a path is refused by the reader (K2)', I, ".any(|c| c < '\\u{20}' || c == '\\u{7f}')", ".any(|c| c == '\\\\' || c < '\\u{20}' || c == '\\u{7f}')", RUST),
 ('R19 attribution "unknown" is not read as left out', R, 'raw.remove("attribution");', '', RUST),
 ('R20 a backslash is a plain name on Windows (K2)', I, "part.contains(['\\\\', ':'])", "part.contains(':')", RUST),
 ('R21 only numbers written without a fraction are whole (review N3)', R, '.filter(|f| f.fract() == 0.0 && *f >= 0.0 && *f <= MAX_WHOLE as f64)', '.filter(|_| false)', RUST),
 ("R22 a newer record's falling seq moves the count back (review N3)", R, 'let seq = raw.get("seq").and_then(whole).filter(|s| *s > last_seq);', 'let seq = raw.get("seq").and_then(whole);', RUST),
]

SCHEMA = [
 ('G1 agents hold changesDecide by default', G, '"name": "changesDecide",\n      "since": "v3",\n      "agents": "byUser"', '"name": "changesDecide",\n      "since": "v3",\n      "agents": "default"'),
 ('G2 changes.decide needs only changes', C, '"name": "changes.decide",\n      "grant": "changesDecide"', '"name": "changes.decide",\n      "grant": "changes"'),
 ('G3 changes.observe is open to agents', C, '"name": "changes.observe",\n      "grant": "changesDecide",\n      "agents": false', '"name": "changes.observe",\n      "grant": "changesDecide",\n      "agents": true'),
 ('G4 refusal() forgets agents: false (JS)', X, "if (agent && op.agents === false) {{", "if (false && agent && op.agents === false) {{"),
 ('G5 refusal() forgets agents: false (Rust)', X, "if agent && !op.agents {{", "if false && agent && !op.agents {{"),
 ('G6 a grant no table row describes', G, '"name": "ui"', '"name": "uiX"'),
 ('G7 changes.lease needs no grant to speak of', C, '"name": "changes.lease",\n      "grant": "changesDecide"', '"name": "changes.lease",\n      "grant": "read"'),
 ('G8 editor.claim is open to agents', E, '"name": "editor.claim",\n      "grant": "ui",\n      "agents": false', '"name": "editor.claim",\n      "grant": "ui",\n      "agents": true'),
 ('G9 a v2 grant is taken from agents', G, '"name": "browser",\n      "since": "v2",\n      "agents": "default"', '"name": "browser",\n      "since": "v2",\n      "agents": "never"'),
 ('G10 a field names a format the schema has not', L, '"x-format": "hash16"', '"x-format": "hash17"'),
 ('G11 changes.decide gets an agentGrant back door', C, '"name": "changes.decide",\n      "grant": "changesDecide",', '"name": "changes.decide",\n      "grant": "changesDecide",\n      "agentGrant": "changes",'),
 ('G12 edit is not an agent\'s', G, '"name": "edit",\n      "since": "v3",\n      "agents": "default"', '"name": "edit",\n      "since": "v3",\n      "agents": "byUser"'),
 ('G13 an open enum is closed again (K1)', L, '"reconcile"\n      ],\n      "maxLength": 40,\n      "x-open-enum": true', '"reconcile"\n      ],\n      "maxLength": 40,\n      "x-open-enum": false'),
 ('G14 a closed enum is opened (K1)', L, '"too-large"\n      ],\n      "maxLength": 9', '"too-large"\n      ],\n      "maxLength": 9,\n      "x-open-enum": true'),
 ('G15 the path pattern refuses a backslash again (K2)', L, '[^\\\\u0000-\\\\u001f\\\\u007f]+', '[^\\\\\\\\\\\\u0000-\\\\u001f\\\\u007f]+'),
]


def main():
    only = sys.argv[1:]
    caught = missed = 0
    for name, file, old, new, cmd in CODE:
        if only and not any(name.startswith(o) for o in only):
            continue
        src = open(file).read()
        if src.count(old) != 1:
            print('SKIP    %s (the text is there %d times)' % (name, src.count(old)))
            missed += 1
            continue
        open(file, 'w').write(src.replace(old, new))
        try:
            failed = run(cmd) != 0
        finally:
            open(file, 'w').write(src)
        caught += failed
        missed += not failed
        print('%s %s  [%s]' % ('caught ' if failed else 'MISSED ', name, cmd.split(' && ')[-1]))
    for name, file, old, new in SCHEMA:
        if only and not any(name.startswith(o) for o in only):
            continue
        src = open(file).read()
        if src.count(old) != 1:
            print('SKIP    %s (the text is there %d times)' % (name, src.count(old)))
            missed += 1
            continue
        open(file, 'w').write(src.replace(old, new))
        try:
            how = 'the generator refuses' if run(GEN) != 0 else None
            if not how:
                for t in SCHEMA_TESTS:
                    if run(t) != 0:
                        how = t.split('" ')[-1]
                        break
        finally:
            open(file, 'w').write(src)
            run(GEN)
        caught += bool(how)
        missed += not how
        print('%s %s%s' % ('caught ' if how else 'MISSED ', name, '  [%s]' % how if how else ''))
    print('%d caught, %d missed' % (caught, missed))
    return 1 if missed else 0


if __name__ == '__main__':
    sys.exit(main())
