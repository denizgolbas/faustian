#!/usr/bin/env node
'use strict';
// For cross.test.js: a hub in a process of its own that appends while a reader reads.
//   node append-slowly.js <review root> <canonical project root> <batches> <records per batch>
const { openLedger } = require('../index.js');

const [reviewRoot, root, batches, per] = process.argv.slice(2);
const ledger = openLedger({ reviewRoot, projectRoot: root, canonicalRoot: root, segmentBytes: 4000 });
const CS = '01jg7k00000000000000000001';
let n = 0;
const step = () => {
  if (n === Number(batches)) { ledger.close(); return; }
  // Long records, so that a write is more than a few bytes.
  ledger.append(Array.from({ length: Number(per) }, (_, i) => ({ type: 'cs.open', cs: CS, chat: `chat-${n}-${i}`, agentName: 'Agent A', color: '#3366ff', source: 'watcher', said: 'ş😀'.repeat(60) })));
  n++;
  // A pause between batches, so that a reader gets its turns while the ledger grows whatever
  // the machine's speed.
  setTimeout(step, 3);
};
step();
