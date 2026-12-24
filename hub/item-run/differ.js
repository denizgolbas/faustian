'use strict';
// Differential check: random inputs through the JS and Rust resolvers; prints every disagreement.
// node hub/item-run/differ.js [count]   (builds crates/faustian-item-run's example first)
const { execFileSync } = require('child_process');
const path = require('path');
const util = require('util');
const { resolve, fold } = require('./index');

const crate = path.join(__dirname, '..', '..', 'crates', 'faustian-item-run');
execFileSync('cargo', ['build', '-q', '--example', 'resolve'], { cwd: crate, stdio: 'inherit' });
const bin = path.join(crate, 'target', 'debug', 'examples', 'resolve');

// Every code point (no surrogates) through fold on both sides, in batches of text.
{
  const texts = [];
  for (let cp = 0; cp <= 0x10ffff; cp += 1) { if (cp < 0xd800 || cp > 0xdfff) { texts.push(String.fromCodePoint(cp)); } }
  const outFold = execFileSync(bin, { input: texts.map((t) => JSON.stringify({ fold: t })).join('\n') + '\n', maxBuffer: 1 << 30 }).toString().trim().split('\n');
  let diff = 0;
  texts.forEach((t, i) => { if (JSON.parse(outFold[i]) !== fold(t)) { diff += 1; if (diff <= 5) { console.log('fold differs at U+' + t.codePointAt(0).toString(16)); } } });
  console.log(`fold over ${texts.length} code points, ${diff} disagreements`);
  if (diff) { process.exitCode = 1; }
}

let seed = Number(process.env.SEED || 7);
const rnd = () => { seed = (Math.imul(seed, 1103515245) + 12345) >>> 0; return (seed >>> 8) / 0x1000000; };
const pick = (xs) => xs[Math.floor(rnd() * xs.length)];
const strs = ['', ' ', 'claude', 'deepseek', 'codex', 'constructor', '__proto__', 'opus', 'sonnet', 'claude-opus-5-5', 'opus[1m]', 'opencode/deepseek-v4.1-flash-free', 'deepseek/x', 'high', 'xhigh', 'default', 'max', 'auto', 'plan', 'build', 'bypassPermissions', 'a', 'b', 'A', 'İş', 'iş', 'IŞ', 'ΟΔΟΣ', 'οδος', '﻿Faustian', 'Faustian', 'FAUSTIAN', '\u0085x', 'fi̇kri', 'Fikri', 'Same', 'same', 'ı'];
const val = () => pick([undefined, undefined, null, ...strs, ...strs, 0, 1, 7, true, false, ['opus'], { a: 1 }]);
const { accounts: realAccounts, project: realProject } = require('./cases');
const good = { tool: ['claude', 'deepseek'], model: ['opus', 'sonnet', 'claude-opus-5-5', 'opencode/deepseek-v4.1-flash-free'], effort: ['high', 'max', 'low', 'default'], mode: ['auto', 'plan', 'default', 'build', 'bypassPermissions'], account: realAccounts.map((a) => a.id).concat(['ravenbord']) };
const v = (k) => (rnd() < 0.6 ? pick(good[k] || good.account) : val());
const sometimes = (f) => (rnd() < 0.6 ? f() : undefined);
const clean = (o) => JSON.parse(JSON.stringify(o));
const account = () => clean({ id: pick([...strs.slice(0, 12), 'a', 'b', 'A', 7, null]), label: val(), tool: pick(['claude', 'deepseek', undefined, '', 5]), group: val(), limitFull: pick([undefined, null, false, true, 0, 1, 'true', '']), resetsAt: val() });
const input = () => clean({
  item: rnd() < 0.05 ? null : { tool: sometimes(() => v('tool')), model: sometimes(() => v('model')), effort: sometimes(() => v('effort')), mode: sometimes(() => v('mode')), account: sometimes(() => v('account')), reviewModel: sometimes(() => v('model')), reviewAccount: sometimes(() => v('account')), extra: sometimes(() => ({ model: v('model'), account: v('account'), mode: v('mode') })) },
  project: rnd() < 0.05 ? null : rnd() < 0.5 ? realProject : { group: rnd() < 0.5 ? 'Faustian' : val(), defaults: sometimes(() => ({ tool: v('tool'), model: v('model'), effort: v('effort'), mode: v('mode'), account: v('account'), reviewAccount: v('account'), reviewModel: v('model') })) },
  accounts: rnd() < 0.05 ? null : realAccounts.filter(() => rnd() < 0.7).concat(Array.from({ length: Math.floor(rnd() * 3) }, () => (rnd() < 0.1 ? null : account()))),
  args: sometimes(() => (rnd() < 0.2 ? null : { account: val() })),
  lastAccount: sometimes(val),
});

const n = Number(process.argv[2] || 5000);
const cases = Array.from({ length: n }, () => ({ kind: pick(['start', 'review']), input: input() }));
const out = execFileSync(bin, { input: cases.map((c) => JSON.stringify(c)).join('\n') + '\n', maxBuffer: 1 << 28 }).toString().trim().split('\n');
let bad = 0;
cases.forEach((c, i) => {
  const js = JSON.parse(JSON.stringify(resolve(c.kind, c.input)));
  const rs = JSON.parse(out[i]);
  if (!util.isDeepStrictEqual(js, rs)) { bad += 1; if (bad <= 5) { console.log(JSON.stringify(c), '\n  js', JSON.stringify(js), '\n  rs', JSON.stringify(rs)); } }
});
const oks = out.filter((l) => l.startsWith("{\"ok\":true")).length;
console.log(`${n} random inputs (${oks} started, ${n - oks} refused), ${bad} disagreements`);
if (bad) { process.exitCode = 1; }
