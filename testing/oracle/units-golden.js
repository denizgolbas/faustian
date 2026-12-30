#!/usr/bin/env node
// Fills the `v2` column of the golden files in testing/oracle/golden/units/: what Faustian 2's
// own functions give for each case, run here. The Rust tests read those files and never run v2
// (crates/faustiand/tests/v2_units.rs, crates/fa-chat-pane/tests/v2_units.rs,
// crates/faustian-proto/tests/v2_units.rs): the hub's function must give the same, but for the
// cases listed as diverging (`diverges`, why; `hub`, what the hub gives) and the ones that wait
// for a hub module (`waits`, which module and which item brings it).
//
//   node testing/oracle/units-golden.js [--check] [<v2 extension dir>]
//
// v2 is read at the commit testing/oracle/units.json pins: each file read is checked against
// the SHA-256 its golden file lists (`v2_files`), and an unlisted or changed file stops the run
// (a new pin is written with --pin). Only the named top-level functions and constants are cut
// out of v2's files and run on their own, in a fresh context: no v2 module is loaded, nothing
// starts a process, reads a sign-in or touches the network. With --check nothing is written: it
// fails when a file would change.
'use strict';
const crypto = require('crypto');
const fs = require('fs');
const path = require('path');
const vm = require('vm');

// v2's times of day are this computer's; the golden files are written in one zone.
process.env.TZ = 'Europe/Istanbul';

const args = process.argv.slice(2);
const check = args.includes('--check');
const pin = args.includes('--pin');
const V2 = path.resolve(args.find((a) => !a.startsWith('--')) || process.env.FAUSTIAN_V2 || path.join(process.env.HOME || '', 'Projects/faustian/extension'));
const DIR = path.join(__dirname, 'golden', 'units');
const PINNED = JSON.parse(fs.readFileSync(path.join(__dirname, 'units.json'), 'utf8')).v2_commit;

/** v2's `file`, checked against the SHA-256 `golden` lists for it. */
function source(golden, file) {
  const text = fs.readFileSync(path.join(V2, file), 'utf8');
  const sum = crypto.createHash('sha256').update(text).digest('hex');
  golden.v2_files = golden.v2_files || {};
  if (pin) {
    golden.v2_files[file] = sum;
  } else if (golden.v2_files[file] !== sum) {
    throw new Error(`${file}: SHA-256 ${sum}, ${golden.v2_files[file] ? `pinned ${golden.v2_files[file]}` : 'not pinned'}; is ${V2} at ${PINNED}?`);
  }
  return text;
}

/** The text of top-level `name` in `text`: a `function name(` up to its closing `}` line, or a one-line `const name =`. */
function cut(text, name, file) {
  const fn = text.indexOf(`\nfunction ${name}(`);
  if (fn >= 0) {
    const end = text.indexOf('\n}\n', fn);
    if (end < 0) { throw new Error(`${file}: ${name} has no end`); }
    return text.slice(fn + 1, end + 2);
  }
  const at = text.indexOf(`\nconst ${name} =`);
  if (at < 0) { throw new Error(`${file}: ${name} not found`); }
  const end = text.indexOf('\n', at + 1);
  const line = text.slice(at + 1, end);
  if (!/;$/.test(line)) { throw new Error(`${file}: ${name} is not one line`); }
  return line;
}

/**
 * v2's `names` from `file`, run on their own with `context` (what they use from other modules).
 * @returns {Record<string, Function>}
 */
function take(golden, file, names, context = {}) {
  const text = source(golden, file);
  const body = names.map((n) => cut(text, n, file)).join('\n');
  return vm.runInNewContext(`${body}\n({ ${names.join(', ')} })`, { ...context });
}

/**
 * v2's module `file` as a whole, for one that needs nothing outside it but `requires` (by the
 * name it asks for): run in a fresh context, its `module.exports`.
 */
function load(golden, file, requires = {}) {
  const module = { exports: {} };
  const require = (name) => {
    if (!(name in requires)) { throw new Error(`${file} asks for ${name}`); }
    return requires[name];
  };
  vm.runInNewContext(`(function (module, exports, require) {\n${source(golden, file)}\n})`, {})(module, module.exports, require);
  return module.exports;
}

/** A tree of items as v2's test makes one (test/workitems.test.js treeOf): `[id, parent, status, extra]`, ordered as listed. */
function treeOf(spec) {
  const items = new Map();
  spec.forEach(([id, parent, status, extra], i) => items.set(id, { id, parent, order: String.fromCharCode(98 + i), title: id, status, flags: [], blockedBy: [], draft: false, ...(extra || {}) }));
  return items;
}

/** A map as an object, its keys sorted. */
const sorted = (map, f = (v) => v) => Object.fromEntries([...map.keys()].sort().map((k) => [k, f(map.get(k))]));

/** Each unit's functions by the names its cases use. */
const UNITS = {
  'tool-output': (g) => {
    const { unfenced } = take(g, 'session.js', ['unfenced']);
    // A step's output: each content block without its fence, joined by a line (session.js
    // mergeTool, the line checked below).
    const merge = source(g, 'session.js');
    if (!merge.includes(".map((c) => unfenced(textOf(c.content))).join('\\n');")) { throw new Error('session.js: mergeTool no longer joins unfenced blocks'); }
    return { output: (blocks) => blocks.map(unfenced).join('\n') };
  },
  'zero-balance': (g) => {
    const b = take(g, 'balance.js', ['isFreeModel', 'isModelOption', 'freeModel', 'BALANCE_ERROR', 'isBalanceError']);
    return { isBalanceError: (t) => b.isBalanceError(t), freeModel: (options, tool) => b.freeModel(options, tool) };
  },
  'chat-outcome': (g) => {
    const balance = take(g, 'balance.js', ['BALANCE_ERROR', 'isBalanceError']);
    const o = take(g, 'chatoutcome.js', ['LIMIT_RE', 'lastLine', 'stopKind', 'LIMIT_REPLY_RE', 'limitAtEnd', 'outcomeOf', 'pad', 'opensAt', 'words'], { balance });
    // What a turn's end gives each kind: the reason the hub sets for it.
    const REASON = { done: 'end_turn', interrupted: 'cancelled', limit: 'limit' };
    return {
      stopKind: (reason, why) => o.stopKind({ reason, why }),
      limitAtEnd: (reply, accountFull) => o.limitAtEnd(reply, accountFull),
      outcome: (state, stop, turnWasOpen) => o.outcomeOf({ state, lastStop: stop ? { reason: REASON[stop] } : null, turnWasOpen }).key,
      words: (key, resetsAt, now, lang) => o.words({ key, resetsAt, children: 0 }, lang, now),
    };
  },
  'remote-lines': (g) => {
    const { lineReader } = take(g, 'remote/lines.js', ['lineReader'], { Buffer });
    // Each chunk as the socket hands it over (a string, or `{bytes}` to cut a character): the
    // lines read, and what each chunk's call answered (false: over the limit).
    return {
      read: (chunks, limit) => {
        const lines = [];
        const read = lineReader((line) => lines.push(line), limit);
        const ok = chunks.map((c) => read(typeof c === 'string' ? c : Buffer.from(c.bytes)));
        return { lines, ok };
      },
    };
  },
  workitems: (g) => {
    const model = load(g, 'workitems/model.js', { crypto: require('crypto') });
    const protocol = load(g, 'workitems/protocol.js');
    const tree = (name) => treeOf(g.trees[name]);
    return {
      between: (a, b) => model.between(a, b),
      spread: (n) => model.spread(n),
      numbers: (t, root) => sorted(model.index(tree(t), root).numbers),
      rollup: (t, root, own, needs) => sorted(model.rollup(tree(t), root, (id) => own.includes(id), (id) => needs.includes(id)), (r) => ({ ...r, text: model.progressText(r) })),
      blockers: (t, id, need) => { const items = tree(t); return model.blockers(items, items.get(id), need); },
      makesCycle: (t, id, blockedBy) => model.makesCycle(tree(t), id, blockedBy),
      may: (t, root, caller, action, target, settings) => { const items = tree(t); return model.may(caller, action, target ? items.get(target) : null, { items, rootId: root, settings }); },
      itemLines: (text) => protocol.itemLines(text),
      itemsBlock: (text) => protocol.itemsBlock(text),
    };
  },
  sleep: (g) => {
    const names = ['LAUNCHERS', 'base', 'SHELLS', 'INTERPRETERS', 'PACKAGE_RUNNERS', 'slashes', 'splitProcess', 'isServer', 'shownName', 'sameProcess'];
    const s = take(g, 'sleep.js', names, { path: require('path') });
    return { isServer: (proc, server) => s.isServer(proc, server), shownName: (proc) => s.shownName(proc), sameProcess: (a, b) => s.sameProcess(a, b) };
  },
};

let changed = 0;
for (const name of fs.readdirSync(DIR).filter((f) => f.endsWith('.json')).sort()) {
  const file = path.join(DIR, name);
  const before = fs.readFileSync(file, 'utf8');
  const golden = JSON.parse(before);
  const unit = UNITS[name.replace(/\.json$/, '')];
  if (!unit) { throw new Error(`${name}: no unit of that name here`); }
  if (golden.v2_commit !== PINNED) { throw new Error(`${name}: v2_commit ${golden.v2_commit}, units.json pins ${PINNED}`); }
  const fns = unit(golden);
  for (const c of golden.cases) {
    const fn = fns[c.fn];
    if (!fn) { throw new Error(`${name}: ${c.name}: no function ${c.fn}`); }
    // Through JSON, as the file keeps it (undefined is null).
    const got = fn(...c.in);
    c.v2 = got === undefined ? null : JSON.parse(JSON.stringify(got));
  }
  const text = JSON.stringify(golden, null, 2) + '\n';
  if (text !== before) {
    changed++;
    if (check) {
      console.error(`${name}: not what v2 gives; run without --check`);
    } else {
      fs.writeFileSync(file, text);
    }
  }
  const n = (k) => golden.cases.filter((c) => c[k]).length;
  console.log(`${name}: ${golden.cases.length} cases, ${n('diverges')} diverging, ${n('waits')} waiting`);
}
if (check && changed) { process.exit(1); }
