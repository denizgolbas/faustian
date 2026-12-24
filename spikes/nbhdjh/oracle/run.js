#!/usr/bin/env node
// Runs v2's own tests (unchanged) against a chosen hub and MCP server.
//   node oracle/run.js --hub=node|sea|<path> --mcp=node|rust|<path> [--mcp-args="stdio --via=http"]
//                      [--suite=hub|mcp] [--v2=<ext dir>] [test file …]
// hub=node and mcp=node is plain v2. With no files, runs the tests that start a hub.
const fs = require('fs');
const path = require('path');
const { spawnSync } = require('child_process');

const opt = Object.fromEntries(process.argv.slice(2).filter((a) => a.startsWith('--')).map((a) => { const [k, v] = a.slice(2).split('='); return [k, v ?? 'true']; }));
const files = process.argv.slice(2).filter((a) => !a.startsWith('--'));
const V2 = path.resolve(opt.v2 || path.join(process.env.HOME, 'Projects/faustian/extension'));
const SPIKE = path.join(__dirname, '..');
const pick = (v, named) => (v === undefined || v === 'node' ? undefined : named[v] || path.resolve(v));
const hub = pick(opt.hub, { sea: path.join(SPIKE, 'sea/out/Faustian.app/Contents/Resources/bin/faustiand') });
const mcp = pick(opt.mcp, { rust: path.join(SPIKE, 'mcp/target/release/faustian-mcp') });
for (const p of [hub, mcp]) { if (p && !fs.existsSync(p)) { console.error(`missing: ${p}`); process.exit(2); } }

const HUB_TESTS = ['link-hub', 'mcp-agents', 'mcp-server', 'mcp-same-work', 'link-terminal', 'jobs-hub', 'workitems-hub', 'workitems-agents', 'workitems-close', 'cli', 'cli-audit', 'remote-flows', 'remote-paging', 'phone-ask', 'phone-jobs', 'phone-open', 'phone-projects', 'phone-language', 'pair-method', 'remove-phone', 'devices-hub', 'agent-browser', 'zero-balance'].map((n) => `test/${n}.test.js`);
// --suite=mcp: the files that start the MCP server (mcpClient in test/fakes.js), plus link-hub.
const MCP_TESTS = ['link-hub', 'mcp-server', 'mcp-agents', 'mcp-same-work', 'workitems-agents', 'agent-browser', 'jobs-hub', 'link-terminal', 'sleep'].map((n) => `test/${n}.test.js`);
const list = (files.length ? files : opt.suite === 'mcp' ? MCP_TESTS : HUB_TESTS).map((f) => path.resolve(V2, f));
const log = path.join(require('os').tmpdir(), `nbhdjh-oracle-${process.pid}.log`);
const env = { ...process.env, NODE_OPTIONS: `${process.env.NODE_OPTIONS || ''} --require ${path.join(__dirname, 'preload.js')}`.trim(), FAUSTIAN_ORACLE_LOG: log };
if (hub) { env.FAUSTIAN_ORACLE_HUB = hub; env.HUB_NODE = hub; }
if (mcp) { env.FAUSTIAN_ORACLE_MCP = mcp; env.FAUSTIAN_ORACLE_MCP_ARGS = opt['mcp-args'] || 'stdio'; }
console.log(`oracle: hub=${hub || 'node'} mcp=${mcp || 'node'} (${list.length} files)`);
const r = spawnSync(process.execPath, [path.join(V2, 'test/run.js'), ...list], { cwd: V2, env, stdio: 'inherit' });
let redirected = '';
try { redirected = fs.readFileSync(log, 'utf8'); fs.unlinkSync(log); } catch { /* none */ }
const count = (re) => (redirected.match(re) || []).length;
console.log(`oracle: redirected spawns: hub ${count(/hub\.js ->/g)}, mcp ${count(/server\.js ->/g)}`);
// faustian-mcp serve: how many ran per data root, and how many MCP sessions each one answered.
const starts = redirected.split('\n').filter((l) => l.startsWith('serve-start ')).map((l) => l.split(' ')[2]);
const exits = redirected.split('\n').filter((l) => l.startsWith('serve-exit ')).map((l) => ({ root: l.split(' ')[2], sessions: Number(/sessions=(\d+)/.exec(l)[1]) }));
if (starts.length) {
  const perRoot = {};
  for (const r of starts) { perRoot[r] = (perRoot[r] || 0) + 1; }
  console.log(`oracle: serve processes: ${starts.length} in ${Object.keys(perRoot).length} data roots (one at a time per root: mcp.lock); sessions per serve: ${exits.map((e) => e.sessions).join(', ')}`);
}
process.exit(r.status ?? 1);
