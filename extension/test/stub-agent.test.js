// The stand-in agent (test/stub-agent.js): its script written in the message, and the scenario file
// ($STUB_AGENT_SCENARIOS) that keeps the script out of the message, so scenes read as people wrote them.
// Run: node test/stub-agent.test.js
const fs = require('fs');
const os = require('os');
const path = require('path');
const { spawn } = require('child_process');

let passed = 0;
let failed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : (extra === undefined ? '' : JSON.stringify(extra))); };

/** Starts the agent, opens a session, sends one prompt, answers its permission cards "allow"; what it said. */
function turn(text, env = {}) {
  return new Promise((resolve) => {
    const child = spawn(process.execPath, [path.join(__dirname, 'stub-agent.js')], { env: { ...process.env, STUB_AGENT_LOG: '', ...env }, stdio: ['pipe', 'pipe', 'ignore'] });
    const said = [];
    const asked = [];
    let buffer = '';
    const send = (m) => child.stdin.write(`${JSON.stringify({ jsonrpc: '2.0', ...m })}\n`);
    const timer = setTimeout(() => { child.kill(); resolve({ said, asked, timedOut: true }); }, 5000);
    child.stdout.on('data', (d) => {
      buffer += d;
      let at;
      while ((at = buffer.indexOf('\n')) >= 0) {
        const m = JSON.parse(buffer.slice(0, at));
        buffer = buffer.slice(at + 1);
        if (m.id === 1) { send({ id: 2, method: 'session/new', params: { cwd: os.tmpdir(), mcpServers: [] } }); }
        if (m.id === 2) { send({ id: 3, method: 'session/prompt', params: { sessionId: m.result.sessionId, prompt: [{ type: 'text', text }] } }); }
        if (m.method === 'session/update' && m.params.update.sessionUpdate === 'agent_message_chunk') { said.push(m.params.update.content.text.trim()); }
        if (m.method === 'session/request_permission') { asked.push(m.params.toolCall); send({ id: m.id, result: { outcome: { outcome: 'selected', optionId: 'allow' } } }); }
        if (m.id === 3) { clearTimeout(timer); child.stdin.end(); resolve({ said, asked, stop: m.result.stopReason }); }
      }
    });
    send({ id: 1, method: 'initialize', params: { protocolVersion: 1 } });
  });
}

async function main() {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'stub-scenarios-'));
  try {
    const inText = await turn('Bir şey yap\nREPLY: yazılı');
    check('a script in the message still works', inText.said.join('|') === 'yazılı' && inText.stop === 'end_turn', inText);

    const table = path.join(dir, 'scenarios.json');
    fs.writeFileSync(table, JSON.stringify({
      'Her gece bağımlılıkları güncelle': ['REPLY: 3 paket güncellendi'],
      'Her gece bağımlılıkları güncelle ve testleri çalıştır': [{ PERMIT: { title: 'npm test', kind: 'execute', rawInput: { command: 'npm test' } } }, 'REPLY: 412 test geçti', { USAGE: 900 }],
    }));
    const env = { STUB_AGENT_SCENARIOS: table };
    const played = await turn('Her gece bağımlılıkları güncelle ve testleri çalıştır.\n\nYou run as a job.', env);
    check('a message with a scenario plays it: the longest match wins', played.asked.length === 1 && played.asked[0].title === 'npm test' && played.said.join('|') === 'permission npm test: allow|412 test geçti', played);
    const shorter = await turn('Her gece bağımlılıkları güncelle.', env);
    check('another message, another scenario', shorter.said.join('|') === '3 paket güncellendi' && !shorter.asked.length, shorter);
    const none = await turn('Merhaba', env);
    check('a message no scenario matches does nothing scripted', !none.said.length && none.stop === 'end_turn', none);
    const both = await turn('Her gece bağımlılıkları güncelle.\nREPLY: önce bu', env);
    check('the message\'s own lines come first', both.said.join('|') === 'önce bu|3 paket güncellendi', both);

    fs.writeFileSync(table, JSON.stringify([{ match: 'Sabah PR özeti', script: ['REPLY: liste olarak'] }]));
    const list = await turn('Sabah PR özeti hazırla', env);
    check('the list form, read again at each prompt', list.said.join('|') === 'liste olarak', list);

    fs.writeFileSync(table, '{ not json');
    const bad = await turn('Her gece bağımlılıkları güncelle', env);
    check('an unreadable file is no scenario, not a crash', !bad.said.length && bad.stop === 'end_turn', bad);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
  console.log(`\nstub-agent: ${passed} passed, ${failed} failed`);
  process.exit(failed ? 1 : 0);
}

main().catch((err) => { console.error(err); process.exit(1); });
