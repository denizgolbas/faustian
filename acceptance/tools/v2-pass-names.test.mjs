// node --test acceptance/tools/v2-pass-names.test.mjs
import test from 'node:test';
import assert from 'node:assert/strict';
import { parseRunLog, toReport, planRun, assertExclusionActive, stableName, EXCLUDED } from './v2-pass-names.mjs';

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

test('the launch guard skips the excluded files and says why', () => {
  const all = ['cli.test.js', 'cli-audit.test.js', 'snap.test.js', 'devices-live.test.js', 'device-shims.test.js', 'mac-update.test.js'];
  const plan = planRun(all, EXCLUDED, 'darwin');
  assert.deepEqual(plan.run, ['cli-audit.test.js', 'snap.test.js']);
  const skipped = Object.fromEntries(plan.skipped.map((x) => [x.file, x.why]));
  assert.equal(skipped['cli.test.js'], EXCLUDED['cli.test.js']);
  assert.equal(skipped['device-shims.test.js'], EXCLUDED['device-shims.test.js']);
  assert.equal(skipped['mac-update.test.js'], EXCLUDED['mac-update.test.js']);
  assert.equal(plan.run.includes('devices-live.test.js'), false);
  assert.equal(planRun(all, EXCLUDED, 'win32').skipped.some((x) => x.file === 'snap.test.js'), true);
  assert.equal(assertExclusionActive(plan, EXCLUDED, all), true);
});

test('the run refuses when the guard is off, a reason is missing, the list is stale, or an excluded file would run', () => {
  const all = ['cli.test.js', 'cli-audit.test.js'];
  const plan = planRun(all, EXCLUDED, 'darwin');
  assert.throws(() => assertExclusionActive(plan, {}, all), /EXCLUDED is empty/);
  assert.throws(() => assertExclusionActive(plan, { 'cli-audit.test.js': 'short' }, all), /no reason/);
  assert.throws(() => assertExclusionActive(plan, { 'gone.test.js': 'a reason that is long enough' }, all), /stale/);
  const leaky = { run: ['cli.test.js'], skipped: [] };
  const tree = ['cli.test.js', 'device-shims.test.js', 'mac-update.test.js'];
  assert.throws(() => assertExclusionActive(leaky, EXCLUDED, tree), /excluded file\(s\) in the run list: cli.test.js/);
});

test('stableName cuts measured values and dumped objects, keeps fixed thresholds', () => {
  assert.equal(stableName('chats answers quickly (1930 ms, process start included)'), 'chats answers quickly (<ms>, process start included)');
  assert.equal(stableName('x (1930 ms)', true), 'x (1930 ms)');
  assert.equal(stableName('cron: fast enough for a check every minute 4677 ms', true), 'cron: fast enough for a check every minute <ms>');
  assert.equal(stableName('cron: fast enough for a check every minute 4677 ms'), 'cron: fast enough for a check every minute 4677 ms');
  assert.equal(stableName('the window answers in under 200 ms {"device":"j-LnEVGYAclx","items":2000}'), 'the window answers in under 200 ms');
  assert.equal(stableName('a window answered, device j-LnEVGYAclx', true), 'a window answered, device <id>');
  assert.equal(stableName('x [[],["Faustian\'s hub is not running"]]'), 'x');
  assert.equal(stableName('the view\'s list is there within 300 ms'), 'the view\'s list is there within 300 ms');
  assert.equal(stableName('auto-approve on --yes goes to the window'), 'auto-approve on --yes goes to the window');
  assert.equal(stableName('updates: the command takes { quiet } and returns what it found'), 'updates: the command takes { quiet } and returns what it found');
  assert.equal(stableName('a refusal waits: the slow pause (500 ms)'), 'a refusal waits: the slow pause (500 ms)');
});

test('the report stores stable names and counts names that become equal', () => {
  const log = '=== chats.test.js\nPASS a (1930 ms, x)\nPASS a (1821 ms, x)\nFAIL b (4677 ms, x) {"id":1}\n';
  const r = toReport(parseRunLog(log), {});
  const f = r.dosyalar[0];
  assert.deepEqual(f.pass, ['a (<ms>, x)']);
  assert.deepEqual(f.tekrar, [{ ad: 'a (<ms>, x)', kez: 2 }]);
  assert.deepEqual(f.fail, ["b (<ms>, x)"]);
  assert.deepEqual(toReport(parseRunLog('=== c.test.js\nFAIL d 1 ms x 4677 ms\n'), {}).dosyalar[0].fail, ['d 1 ms x <ms>']);
});
