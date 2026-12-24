// The oracle's switch, loaded into every Node process of a v2 test run (NODE_OPTIONS=--require).
// v2's black-box tests start the hub as `<node> <ext>/remote/hub.js` and the MCP server as
// `<node> <ext>/mcp-server/server.js`. With the env below set, those two spawns start a different
// program instead, so the tests themselves run unchanged:
//   FAUSTIAN_ORACLE_HUB=<faustiand>      the hub (the Node SEA, later the Rust hub)
//   FAUSTIAN_ORACLE_MCP=<faustian-mcp>   the MCP server (Rust); args after the script are kept
//   FAUSTIAN_ORACLE_MCP_ARGS="stdio"     extra args put before them (e.g. a subcommand)
//   FAUSTIAN_ORACLE_LOG=<file>           one line per redirected spawn (to prove it happened)
const cp = require('child_process');
const fs = require('fs');
const path = require('path');

const HUB = process.env.FAUSTIAN_ORACLE_HUB;
const MCP = process.env.FAUSTIAN_ORACLE_MCP;
const MCP_ARGS = (process.env.FAUSTIAN_ORACLE_MCP_ARGS || '').split(/\s+/).filter(Boolean);
const LOG = process.env.FAUSTIAN_ORACLE_LOG;
const isScript = (a, tail) => typeof a === 'string' && a.split(path.sep).join('/').endsWith(tail);

function redirect(command, args, options) {
  if (!Array.isArray(args) || !args.length) { return null; }
  let to = null;
  if (HUB && isScript(args[0], 'remote/hub.js')) { to = [HUB, args.slice(1)]; }
  else if (MCP && isScript(args[0], 'mcp-server/server.js')) { to = [MCP, [...MCP_ARGS, ...args.slice(1)]]; }
  if (!to) { return null; }
  // The new program is not Node: keep the preload out of its environment (a SEA would load it).
  const env = { ...((options && options.env) || process.env) };
  delete env.NODE_OPTIONS;
  if (LOG) { try { fs.appendFileSync(LOG, `${process.pid} ${path.basename(args[0])} -> ${to[0]}\n`); } catch { /* best effort */ } }
  return [to[0], to[1], { ...(options || {}), env }];
}

for (const name of ['spawn', 'execFile']) {
  const orig = cp[name];
  cp[name] = function (command, args, options, ...more) {
    const r = redirect(command, args, options);
    return r ? orig.call(this, r[0], r[1], r[2], ...more) : orig.call(this, command, args, options, ...more);
  };
}
