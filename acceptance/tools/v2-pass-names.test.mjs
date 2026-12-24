// node --test acceptance/tools/v2-pass-names.test.mjs
import test from 'node:test';
import assert from 'node:assert/strict';
import { parseRunLog, toReport } from './v2-pass-names.mjs';

const LOG = `
=== cli.test.js
PASS chats lists every chat 
PASS send waits for the turn 
PASS chats lists every chat 
FAIL follow stops on end exit 1

=== remote-crypto.test.js
remote crypto: 271 checks passed

=== zero-balance.test.js
PASS a zero balance is no block 

=== summary
FAIL cli.test.js: 3 passed, 1 failed, exit 1, 2s
ok   remote-crypto.test.js: 271 passed, 0 failed, exit 0, 0s
`;

test('splits run.js output by file and keeps PASS names', () => {
  const files = parseRunLog(LOG);
  assert.deepEqual([...files.keys()], ['cli.test.js', 'remote-crypto.test.js', 'zero-balance.test.js']);
  assert.deepEqual(files.get('cli.test.js').pass, ['chats lists every chat', 'send waits for the turn', 'chats lists every chat']);
  assert.deepEqual(files.get('cli.test.js').fail, ['follow stops on end exit 1']);
  assert.equal(files.get('remote-crypto.test.js').checksPassed, 271);
});

test('report is sorted, deduplicated and counts repeats', () => {
  const r = toReport(parseRunLog(LOG), { komut: 'node test/run.js' });
  assert.deepEqual(r.dosyalar.map((d) => d.dosya), ['cli', 'remote-crypto', 'zero-balance']);
  const cli = r.dosyalar[0];
  assert.equal(cli.pass_sayisi, 3);
  assert.deepEqual(cli.pass, ['chats lists every chat', 'send waits for the turn']);
  assert.deepEqual(cli.tekrar, [{ ad: 'chats lists every chat', kez: 2 }]);
  assert.deepEqual(cli.fail, ['follow stops on end exit 1']);
  assert.equal(r.dosyalar[1].toplu_denetim, 271);
  assert.deepEqual(r.ozet, { dosya: 3, pass_satiri: 4, ayri_pass_adi: 3, toplu_denetim: 271, fail: 1 });
});

test('the summary section is not read as a test file', () => {
  const files = parseRunLog(LOG);
  assert.equal(files.has('summary'), false);
});
