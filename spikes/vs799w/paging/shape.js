#!/usr/bin/env node
// The shape of a chat without its content: how many items of each kind, and the spread of every
// size that matters to paging (texts, tool inputs and outputs, diffs, a subagent's tool calls).
// chat-shape.json is committed; the chat itself is not (it is the owner's).
//
//   node shape.js <items.json> > chat-shape.json
'use strict';
const fs = require('fs');
const zlib = require('zlib');

const snap = JSON.parse(fs.readFileSync(process.argv[2], 'utf8'));
const Q = [0, 0.1, 0.25, 0.5, 0.75, 0.9, 0.95, 0.99, 1];
const quant = (a) => {
  if (!a.length) { return null; }
  const s = [...a].sort((x, y) => x - y);
  return Q.map((q) => s[Math.min(s.length - 1, Math.floor(q * (s.length - 1)))]);
};
const len = (s) => String(s || '').length;
const diffLen = (t) => (t.diffs || []).reduce((n, d) => n + len(d.oldText) + len(d.newText), 0);

const kinds = {};
const sizes = {};
const put = (k, v) => { (sizes[k] = sizes[k] || []).push(v); };
const order = [];
for (const it of snap.items) {
  kinds[it.kind] = (kinds[it.kind] || 0) + 1;
  order.push(it.kind[0]);
  put(`${it.kind}.json`, JSON.stringify(it).length);
  if (['user', 'agent', 'thought'].includes(it.kind)) { put(`${it.kind}.text`, len(it.text)); }
  if (it.kind === 'tool') {
    put(`tool.${it.toolKind}.output`, len(it.output));
    put(`tool.${it.toolKind}.input`, len(it.input));
    put(`tool.${it.toolKind}.diffs`, diffLen(it));
    kinds[`tool.${it.toolKind}`] = (kinds[`tool.${it.toolKind}`] || 0) + 1;
  }
  if (it.kind === 'subagent') {
    put('subagent.tools', it.tools.length);
    put('subagent.prompt', len(it.prompt));
    put('subagent.report', len(it.report));
    for (const t of it.tools) {
      put('nested.output', len(t.output));
      put('nested.input', len(t.input));
      put('nested.diffs', diffLen(t));
    }
  }
}
const text = JSON.stringify(snap.items);
const out = {
  $comment: 'Sizes (UTF-16 units) of a real v2 chat converted by from-claude.js, without its content. Quantiles at ' + Q.join(', ') + '. Used by synth.js to make a chat of the same shape.',
  items: snap.items.length,
  bytes: text.length,
  deflated: zlib.deflateSync(text).length,
  kinds,
  // The kind sequence, run-length coded (u=user, a=agent, t=tool or thought, s=subagent, p=plan):
  // where subagents sit matters to the tail.
  tailKinds: order.slice(-50).join(''),
  quantiles: Q,
  sizes: Object.fromEntries(Object.entries(sizes).sort().map(([k, v]) => [k, { n: v.length, q: quant(v) }])),
};
process.stdout.write(JSON.stringify(out, null, 1).replace(/\[\s+([-\d.,\s]+?)\s+\]/g, (m, a) => `[${a.replace(/\s+/g, '')}]`) + '\n');
