// The golden cases against the generated TypeScript (schema/gen/protocol.ts), run by Node's own
// type stripping (Node 23.6+), and the generated JavaScript (schema/gen/proto.js).
//   node --test schema/tools/golden-ts.test.mjs
import test from 'node:test';
import assert from 'node:assert/strict';
import fs from 'node:fs';
import { createRequire } from 'node:module';

const require = createRequire(import.meta.url);
const golden = JSON.parse(fs.readFileSync(new URL('../tests/golden.json', import.meta.url), 'utf8'));
const ts = await import('../gen/protocol.ts');
const js = require('../gen/proto.js');

function expand(c) {
  const input = JSON.parse(JSON.stringify(c.input === undefined ? null : c.input));
  if (!c.fill) { return input; }
  const f = c.fill;
  const value = f.text !== undefined ? f.text.repeat(f.count) + (f.tail || '') : [...Array(f.count).fill(f.item), ...(f.tail || [])];
  input[f.arg] = f.wrap ? { [f.wrap]: value } : value;
  return input;
}

for (const [name, lib] of [['TypeScript', ts], ['JavaScript', js]]) {
  test(`${name}: every golden case`, () => {
    const wrong = [];
    for (const c of golden.cases) {
      const input = expand(c);
      const got = c.kind === 'args' ? lib.checkArgs(c.op, input) : c.kind === 'type' ? lib.validate(c.type, input) : lib.checkData(c.op, input);
      if (got !== c.expect) { wrong.push(`${c.kind} ${c.op || c.type}: want ${JSON.stringify(c.expect)}, got ${JSON.stringify(got)}`); }
    }
    assert.ok(golden.cases.length > 5000);
    assert.deepEqual(wrong.slice(0, 20), []);
  });
}

test('the TypeScript and JavaScript files carry the same table hash', () => {
  assert.equal(ts.SCHEMA_HASH, js.SCHEMA_HASH);
  assert.match(ts.SCHEMA_HASH, /^[0-9a-f]{64}$/);
});
