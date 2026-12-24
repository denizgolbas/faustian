// The paging prototype's store on a made-up chat of the real chat's shape (synth.js): the first
// page fits H-B1, every answer fits the schema, and the light form leaves out what it should.
//   node --test spikes/vs799w/paging/store.test.js
'use strict';
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('fs');
const path = require('path');
const zlib = require('zlib');
const { Transcript, SUB_TOOLS, TEXT_MAX } = require('./store');
const { make } = require('./synth');
const proto = require('../../../schema/gen/proto.js');

const shape = JSON.parse(fs.readFileSync(path.join(__dirname, 'chat-shape.json'), 'utf8'));
const snap = make(shape, shape.items);
const st = new Transcript('w:c', snap);

test('the synthetic chat has the real one\'s size', () => {
  assert.equal(snap.items.length, shape.items);
  const bytes = JSON.stringify(snap.items).length;
  assert.ok(bytes > shape.bytes * 0.7 && bytes < shape.bytes * 1.6, `${bytes} against ${shape.bytes}`);
});

test('H-B1: chat.subscribe tail 50, light, is at most 64 KB compressed, and fits the schema', () => {
  const page = st.subscribe({ tail: 50 });
  assert.equal(page.items.length, 50);
  assert.equal(page.first, snap.items.length - 50);
  assert.equal(page.nextBefore, page.first);
  assert.equal(proto.validate('ChatPage', page), '');
  assert.equal(proto.checkData('chat.subscribe', page), '');
  const z = zlib.deflateSync(Buffer.from(JSON.stringify(page))).length;
  assert.ok(z <= 64 * 1024, `${z} bytes`);
});

test('light items: no tool output or diffs, a short head, cut texts, the last subagent tools', () => {
  const page = st.page({ before: snap.items.length, limit: 200 });
  assert.equal(proto.validate('ChatPage', page), '');
  for (const it of page.items) {
    if (it.kind === 'tool') {
      assert.equal(it.output, undefined);
      assert.equal(it.diffs, undefined);
      if (it.outputBytes) { assert.ok(it.outputHead.length <= 2048); }
    }
    if (it.kind === 'subagent') {
      assert.ok(it.tools.length <= SUB_TOOLS);
      if (it.toolsTotal) { assert.ok(it.toolsTotal > SUB_TOOLS); }
    }
    if (it.text !== undefined) { assert.ok(it.text.length <= TEXT_MAX); }
  }
});

test('chat.page walks back to the start, and chat.body gives back what light left out', () => {
  let before = snap.items.length;
  let seen = 0;
  while (before > 0) {
    const p = st.page({ before, limit: 200 });
    assert.equal(p.first + p.items.length, before);
    seen += p.items.length;
    before = p.nextBefore || 0;
  }
  assert.equal(seen, snap.items.length);
  const n = snap.items.findIndex((it) => String(it.output || '').length > 5000);
  const b = st.body({ n, part: 'output' });
  assert.equal(b.text, snap.items[n].output);
  assert.equal(proto.checkData('chat.body', b), '');
  const r = st.body({ n, part: 'output', range: { from: 10, to: 20 } });
  assert.equal(r.text, snap.items[n].output.slice(10, 20));
  assert.equal(r.truncated, true);
  assert.throws(() => st.body({ n, part: 'output', bogus: 1 }), /unknown argument bogus/);
});

test('a streamed answer goes out as text appended at an offset', () => {
  const s = new Transcript('w:c', { meta: {}, items: [{ id: 'a', time: 1, kind: 'agent', text: 'Hel' }] });
  const d = s.appendText(0, 'text', 'lo');
  assert.deepEqual(d.ops, [{ op: 'text', n: 0, field: 'text', at: 3, add: 'lo' }]);
  assert.equal(proto.validate('ChatDelta', d), '');
  assert.equal(s.subscribe({ tail: 1 }).items[0].text, 'Hello');
});
