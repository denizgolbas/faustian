// The oracle's switch (w0mzyq), loaded into every Node process of a v2 test run through
// NODE_OPTIONS=--require. v2's black-box tests start the hub as `<node> <ext>/remote/hub.js`
// (test/fakes.js startHub, test/machines-fakes.js, and the tests that spawn it themselves). With
// FAUSTIAN_ORACLE_HUB set, that spawn starts the chosen hub instead, so the tests run unchanged.
//
//   FAUSTIAN_ORACLE_HUB=<binary>   the hub to start (Node SEA faustiand, later the Rust hub);
//                                  unset: nothing is redirected (discovery and the v2 baseline)
//   FAUSTIAN_ORACLE_LOG=<file>     one line per hub spawn: `hub <test file> <program>`
//   FAUSTIAN_ORACLE_TEST           set here, from the test file the run started; children inherit it
//
// Derived from spikes/nbhdjh/oracle/preload.js (the MCP redirect is left to that spike).
const cp = require('child_process');
const fs = require('fs');
const path = require('path');

if (!process.env.FAUSTIAN_ORACLE_TEST && process.argv[1] && /\.test\.js$/.test(process.argv[1])) {
  process.env.FAUSTIAN_ORACLE_TEST = path.basename(process.argv[1]);
}
const HUB = process.env.FAUSTIAN_ORACLE_HUB;
const LOG = process.env.FAUSTIAN_ORACLE_LOG;
const isHubScript = (a) => typeof a === 'string' && a.split(path.sep).join('/').endsWith('remote/hub.js');

function log(line) {
  if (!LOG) { return; }
  try { fs.appendFileSync(LOG, `${line}\n`); } catch { /* best effort */ }
}

function redirect(command, args, options) {
  if (!Array.isArray(args) || !args.length || !isHubScript(args[0])) { return null; }
  const test = (options && options.env && options.env.FAUSTIAN_ORACLE_TEST) || process.env.FAUSTIAN_ORACLE_TEST || '-';
  if (!HUB) { log(`hub ${test} ${command}`); return null; }
  // The hub binary is not this Node: keep the preload out of its environment (a SEA would load it).
  // Its own children (job runners, stub agents) are started by the hub, not by the test.
  const env = { ...((options && options.env) || process.env) };
  delete env.NODE_OPTIONS;
  log(`hub ${test} ${HUB}`);
  return [HUB, args.slice(1), { ...(options || {}), env }];
}

for (const name of ['spawn', 'execFile', 'spawnSync', 'execFileSync']) {
  const orig = cp[name];
  cp[name] = function oracleWrapped(command, args, options, ...more) {
    const r = redirect(command, args, options);
    return r ? orig.call(this, r[0], r[1], r[2], ...more) : orig.call(this, command, args, options, ...more);
  };
}
