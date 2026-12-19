// Runs every unit test file here, one after another, and prints each file's PASS and FAIL counts.
// Live tests (*-live.test.js, which need real simulators or Docker) are left out unless named.
// Run: node test/run.js [file …]. Exits non-zero when any file fails or times out.
const fs = require('fs');
const path = require('path');
const { spawn } = require('child_process');

const LIMIT = Number(process.env.FAUSTIAN_TEST_TIMEOUT_MS) || 5 * 60 * 1000;
const named = process.argv.slice(2);
// Tests of things one platform does not have: the snap (Linux packaging, POSIX paths and sh).
const NOT_ON = { win32: ['snap.test.js'] };
const files = named.length ? named.map((f) => path.resolve(f))
  : fs.readdirSync(__dirname).filter((f) => f.endsWith('.test.js') && !f.includes('-live') && !(NOT_ON[process.platform] || []).includes(f)).sort().map((f) => path.join(__dirname, f));

function runOne(file) {
  return new Promise((resolve) => {
    const started = Date.now();
    const child = spawn(process.execPath, [file], { cwd: path.join(__dirname, '..'), env: process.env, stdio: ['ignore', 'pipe', 'pipe'] });
    let out = '';
    child.stdout.on('data', (d) => { out += d; process.stdout.write(d); });
    child.stderr.on('data', (d) => { out += d; process.stderr.write(d); });
    const timer = setTimeout(() => { out += '\nFAIL timed out\n'; child.kill(); }, LIMIT);
    child.on('close', (code) => {
      clearTimeout(timer);
      const count = (word) => (out.match(new RegExp(`^${word}\\b`, 'gm')) || []).length;
      // A file built on assert prints one total instead ("remote crypto: 271 checks passed").
      const total = /(\d+) checks passed/.exec(out);
      const passed = count('PASS') || (total && code === 0 ? Number(total[1]) : 0);
      resolve({ file: path.basename(file), code, passed, failed: count('FAIL'), seconds: Math.round((Date.now() - started) / 1000) });
    });
  });
}

(async () => {
  const results = [];
  for (const file of files) {
    console.log(`\n=== ${path.basename(file)}`);
    results.push(await runOne(file));
  }
  console.log('\n=== summary');
  for (const r of results) { console.log(`${r.code === 0 && !r.failed ? 'ok  ' : 'FAIL'} ${r.file}: ${r.passed} passed, ${r.failed} failed, exit ${r.code}, ${r.seconds}s`); }
  process.exit(results.some((r) => r.code !== 0 || r.failed) ? 1 : 0);
})();
