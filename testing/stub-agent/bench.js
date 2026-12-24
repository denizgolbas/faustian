// What the stub agent costs to start: the number that decides whether the performance harness needs
// a Rust build of it (plan/00-master-plan.md C14, plan/09 §4). It only measures; it never fails.
// Run: node testing/stub-agent/bench.js [runs]      Another implementation: STUB_AGENT_CMD, as in conformance.test.js.
'use strict';
const os = require('os');
const path = require('path');
const { spawn } = require('child_process');

const CMD = process.env.STUB_AGENT_CMD ? JSON.parse(process.env.STUB_AGENT_CMD) : [process.execPath, path.join(__dirname, 'stub-agent.js')];
const RUNS = Number(process.argv[2]) || 30;
const ms = (from) => Number(process.hrtime.bigint() - from) / 1e6;

/** One agent: start, initialize, session/new, one REPLY turn. The time from spawn to each answer. */
function once() {
  return new Promise((resolve, reject) => {
    const start = process.hrtime.bigint();
    const child = spawn(CMD[0], CMD.slice(1), { stdio: ['pipe', 'pipe', 'ignore'] });
    const at = {};
    let buffer = '';
    const send = (m) => child.stdin.write(`${JSON.stringify({ jsonrpc: '2.0', ...m })}\n`);
    child.on('error', reject);
    child.stdout.on('data', (d) => {
      buffer += d;
      let nl;
      while ((nl = buffer.indexOf('\n')) >= 0) {
        const m = JSON.parse(buffer.slice(0, nl));
        buffer = buffer.slice(nl + 1);
        if (m.id === 1) { at.initialize = ms(start); send({ id: 2, method: 'session/new', params: { cwd: os.tmpdir(), mcpServers: [] } }); }
        if (m.id === 2) { send({ id: 3, method: 'session/prompt', params: { sessionId: m.result.sessionId, prompt: [{ type: 'text', text: 'REPLY: hello' }] } }); }
        if (m.id === 3) { at.turn = ms(start); child.stdin.end(); }
      }
    });
    child.on('close', () => { at.exit = ms(start); resolve(at); });
    send({ id: 1, method: 'initialize', params: { protocolVersion: 1 } });
  });
}

/** The bare runtime, for comparison: node with an empty program. */
function bare() {
  return new Promise((resolve) => {
    const start = process.hrtime.bigint();
    spawn(process.execPath, ['-e', ''], { stdio: 'ignore' }).on('close', () => resolve(ms(start)));
  });
}

const stats = (list) => {
  const s = [...list].sort((a, b) => a - b);
  const pick = (q) => s[Math.min(s.length - 1, Math.floor(q * s.length))];
  return { min: s[0], median: pick(0.5), p95: pick(0.95) };
};
const row = (name, list) => { const s = stats(list); return `${name.padEnd(34)} min ${s.min.toFixed(1).padStart(7)}  median ${s.median.toFixed(1).padStart(7)}  p95 ${s.p95.toFixed(1).padStart(7)}  ms`; };

(async () => {
  const runs = [];
  const bares = [];
  await once(); // the first start reads the program from disk; not counted
  for (let i = 0; i < RUNS; i++) { runs.push(await once()); bares.push(await bare()); }
  console.log(`${CMD.map((c) => path.basename(c)).join(' ')}, ${RUNS} runs one after another, ${os.platform()} ${os.arch()}, ${os.cpus().length} CPUs, load ${os.loadavg()[0].toFixed(1)}`);
  console.log(row('spawn -> initialize answered', runs.map((r) => r.initialize)));
  console.log(row('spawn -> first turn answered', runs.map((r) => r.turn)));
  console.log(row('spawn -> exited', runs.map((r) => r.exit)));
  console.log(row('node -e "" (spawn -> exited)', bares));
})().catch((err) => { console.error(err); process.exit(1); });
