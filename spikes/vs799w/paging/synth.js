#!/usr/bin/env node
// A made-up chat with the shape of chat-shape.json (kinds, sizes, and the kinds of the last 50
// items), so the benchmark can run without the owner's chat (CI, other computers).
//
//   node synth.js [chat-shape.json] [items] > synthetic.json      (also: require('./synth').make())
'use strict';
const fs = require('fs');
const path = require('path');

/** A fixed pseudo-random sequence (same chat on every computer). */
function rng(seed) {
  let s = seed >>> 0;
  return () => { s = (s * 1664525 + 1013904223) >>> 0; return s / 4294967296; };
}

const WORDS = ('const let function return if else for while await async import export from require module ' +
  'the a to of and in is it that for on with as this be are file line test error value item chat hub phone ' +
  'page light full tool output diff path read write edit run npm cargo build check status done failed ' +
  'json schema rust node items order seq epoch subscribe body text agent user thought plan subagent').split(' ');

function textOf(r, n) {
  let s = '';
  let line = 0;
  while (s.length < n) {
    const w = WORDS[Math.floor(r() * WORDS.length)];
    s += w;
    line += w.length + 1;
    if (r() < 0.02) { s += String(Math.floor(r() * 100000)); }
    if (line > 40 + r() * 60) { s += '\n'; line = 0; } else { s += ' '; }
  }
  return s.slice(0, n);
}

/** A size drawn from the quantiles (linear between quantile points). */
function sizeFrom(r, entry, Q) {
  if (!entry) { return 0; }
  const u = r();
  for (let i = 1; i < Q.length; i++) {
    if (u <= Q[i]) {
      const f = (u - Q[i - 1]) / (Q[i] - Q[i - 1] || 1);
      return Math.round(entry.q[i - 1] + f * (entry.q[i] - entry.q[i - 1]));
    }
  }
  return entry.q[entry.q.length - 1];
}

function make(shape, count, seed = 7) {
  const r = rng(seed);
  const Q = shape.quantiles;
  const S = shape.sizes;
  const toolKinds = Object.entries(shape.kinds).filter(([k]) => k.startsWith('tool.')).map(([k, n]) => [k.slice(5), n]);
  const pickTool = () => {
    let u = r() * toolKinds.reduce((a, [, n]) => a + n, 0);
    for (const [k, n] of toolKinds) { u -= n; if (u <= 0) { return k; } }
    return toolKinds[0][0];
  };
  const main = ['user', 'agent', 'thought', 'tool', 'subagent'].map((k) => [k, shape.kinds[k] || 0]);
  const pickKind = () => {
    let u = r() * main.reduce((a, [, n]) => a + n, 0);
    for (const [k, n] of main) { u -= n; if (u <= 0) { return k; } }
    return 'tool';
  };
  let time = 1766500000000;
  const tool = (kind, nested) => {
    const out = sizeFrom(r, S[nested ? 'nested.output' : `tool.${kind}.output`], Q);
    const inp = sizeFrom(r, S[nested ? 'nested.input' : `tool.${kind}.input`], Q);
    const dif = sizeFrom(r, S[nested ? 'nested.diffs' : `tool.${kind}.diffs`], Q);
    const t = { kind: 'tool', toolId: `toolu_${Math.floor(r() * 1e12)}`, title: textOf(r, 30), toolKind: nested ? 'execute' : kind, status: 'completed', name: 'Bash', diffs: [], locations: [], output: textOf(r, out), input: textOf(r, inp), note: '' };
    if (dif > 0) { t.diffs = [{ path: 'src/file.rs', oldText: textOf(r, Math.floor(dif / 2)), newText: textOf(r, Math.ceil(dif / 2)) }]; }
    return t;
  };
  const tail = shape.tailKinds || '';
  const items = [];
  for (let i = 0; i < count; i++) {
    const fromTail = i - (count - tail.length);
    const letter = fromTail >= 0 ? tail[fromTail] : null;
    const kind = letter ? { u: 'user', a: 'agent', t: 'tool', s: 'subagent', p: 'plan' }[letter] || 'tool' : pickKind();
    time += 1000 + Math.floor(r() * 20000);
    const base = { id: `00000000-0000-4000-8000-${String(i).padStart(12, '0')}`, time };
    if (kind === 'user' || kind === 'agent' || kind === 'thought') {
      items.push({ ...base, kind, text: textOf(r, sizeFrom(r, S[`${kind}.text`], Q)), ...(kind === 'user' ? { label: null } : {}) });
    } else if (kind === 'subagent') {
      const n = sizeFrom(r, S['subagent.tools'], Q);
      const tools = [];
      for (let k = 0; k < n; k++) { tools.push({ id: `${base.id}-${k}`, time: time + k, ...tool('execute', true) }); }
      items.push({ ...base, kind, subId: `sub${i}`, title: textOf(r, 30), agentType: 'Explore', state: 'completed', stopReason: null, prompt: textOf(r, sizeFrom(r, S['subagent.prompt'], Q)), report: textOf(r, sizeFrom(r, S['subagent.report'], Q)), tools });
    } else {
      items.push({ ...base, ...tool(pickTool(), false) });
    }
  }
  return { meta: { nickname: 'Synthetic', state: 'idle' }, items };
}

module.exports = { make, rng };

if (require.main === module) {
  const shape = JSON.parse(fs.readFileSync(process.argv[2] || path.join(__dirname, 'chat-shape.json'), 'utf8'));
  const count = Number(process.argv[3]) || shape.items;
  process.stdout.write(JSON.stringify(make(shape, count)));
}
