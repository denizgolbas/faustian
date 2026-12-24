// Writes ops.json: the v2 ops table (link/ops.js) as data, for the Rust faustian-mcp to build its
// tool list from. (In v3 the hub hands `serve` this table at start; v2's hub has no such call.)
//   node gen-ops.js [<v2 extension dir>]
const fs = require('fs');
const path = require('path');
const V2 = path.resolve(process.argv[2] || path.join(process.env.HOME, 'Projects/faustian/extension'));
const ops = require(path.join(V2, 'link/ops'));
const machines = require(path.join(V2, 'link/machines'));
let version = '0.0.0';
try { version = require(path.join(V2, 'package.json')).version; } catch { /* none */ }
const pick = (op) => ({
  name: op.name, tool: op.tool || null, description: op.description || '', grant: op.grant || null,
  agentGrant: op.agentGrant || null, agents: op.agents !== false, agentsIf: op.agentsIf || null,
  routable: machines.ROUTABLE.has(op.name),
  args: Object.entries(op.args || {}).map(([name, s]) => ({ name, type: s.type, description: s.description || '', min: s.min ?? null, max: s.max ?? null, maxLength: s.maxLength ?? null, required: !!s.required, cli: !!s.cli })),
});
const out = { version, machineArg: machines.MACHINE_ARG, ops: ops.OPS.map(pick) };
fs.writeFileSync(path.join(__dirname, 'ops.json'), JSON.stringify(out, null, 1) + '\n');
console.log(`ops.json: ${out.ops.length} ops, ${out.ops.filter((o) => o.tool).length} tools, v2 ${version}`);
