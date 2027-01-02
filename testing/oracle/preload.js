// The oracle's switch (w0mzyq), loaded into every Node process of a v2 test run through
// NODE_OPTIONS=--require. v2's black-box tests start the hub as `<node> <ext>/remote/hub.js`
// (test/fakes.js startHub, test/machines-fakes.js, jobs/tick.js, the CLI, and tests that spawn it
// themselves). With FAUSTIAN_ORACLE_HUB set, every such start runs the chosen hub instead, so the
// tests run unchanged, and the run leaves evidence of which hub answered.
//
//   FAUSTIAN_ORACLE_HUB=<binary>   the hub to start (Node SEA faustiand, later the Rust hub);
//                                  unset: nothing is redirected (discovery and the v2 baseline)
//   FAUSTIAN_ORACLE_CLI=<binary>   the CLI lane (rfmv8x): every `<node> <ext>/cli/faustian.js …`
//                                  runs this binary (v3's Rust `faustian`) with the same arguments
//   FAUSTIAN_ORACLE_LOG=<file>     the evidence, one line per event (below)
//   FAUSTIAN_ORACLE_TEST           set here from the test file the run started; children inherit it
//
// Log lines (the test name has no spaces; free text goes last):
//   hub <test> <pid> <program>           a hub start (redirected to <program> when HUB is set)
//   answered <test> <pid> <build>        hub.json of that start's HOME said state ready: who answered
//   noanswer <test> <pid>                no ready hub.json within 30 s of that start
//   (a start with neither line by the end of the run is "unaccounted": red as well)
//   unredirected <test> <how>            a hub start the oracle could not redirect; the file is red
//   mcp <test> <pid> <program>           v2's MCP server (mcp-server/server.js) started as
//                                        `<rust hub> mcp` (a Rust hub's run only, below)
//   notequivalent <test> <what>          the test asked the hub for something this hub cannot do
//                                        (a --require for a non-Node hub); the file is not green
//   cli <test> <pid> <program>           a CLI start redirected to <program> (CLI lane only)
//   unredirected <test> cli-<how>        a CLI start the oracle could not redirect (a shell line,
//                                        or v2's cli/faustian.js running anyway): not green
//
// Covered: spawn, execFile, fork, exec, spawnSync, execFileSync, execSync (any call whose command
// or arguments name remote/hub.js). exec/execSync and shell:true take a command line, which is
// not rewritten: such a start is logged `unredirected`. The preload is put back into the env of
// every child (a test may build the child's env from scratch), and a Node process that finds
// itself running v2's remote/hub.js while HUB is set logs `unredirected <test> v2-hub-process`:
// the catch-all for starts made some other way (e.g. a shell script the test runs).
const cp = require('child_process');
const fs = require('fs');
const path = require('path');

if (!process.env.FAUSTIAN_ORACLE_TEST && process.argv[1] && /\.test\.js$/.test(process.argv[1])) {
  process.env.FAUSTIAN_ORACLE_TEST = path.basename(process.argv[1]);
}
const HUB = process.env.FAUSTIAN_ORACLE_HUB;
const CLI = process.env.FAUSTIAN_ORACLE_CLI;
const LOG = process.env.FAUSTIAN_ORACLE_LOG;
// Forward slashes: NODE_OPTIONS reads a backslash inside quotes as an escape (Windows).
const SELF = __filename.split('\\').join('/');
const KIND = process.env.FAUSTIAN_ORACLE_HUB_KIND || 'node';
/** NODE_OPTIONS without the oracle's own --require (whatever the slashes or quotes). */
function stripOurs(opts) {
  return String(opts || '').replace(/--require[= ]\s*("[^"]*"|'[^']*'|\S+)/g, (m, p) => (norm(p.replace(/^["']|["']$/g, '')) === SELF ? '' : m)).replace(/\s+/g, ' ').trim();
}
const norm = (a) => String(a).split('\\').join('/');
const isHubScript = (a) => typeof a === 'string' && norm(a).endsWith('remote/hub.js');
const namesHub = (s) => typeof s === 'string' && /remote[\\/]+hub\.js/.test(s);
const isCliScript = (a) => typeof a === 'string' && norm(a).endsWith('cli/faustian.js');
const namesCli = (s) => typeof s === 'string' && /cli[\\/]+faustian(\.js)?\b/.test(s);
const testOf = (options) => (options && options.env && options.env.FAUSTIAN_ORACLE_TEST) || process.env.FAUSTIAN_ORACLE_TEST || '-';

function log(line) {
  if (!LOG) { return; }
  try { fs.appendFileSync(LOG, `${line}\n`); } catch { /* best effort */ }
}

// The catch-all: v2's hub running under Node in a run that redirects hubs.
if (HUB && isHubScript(process.argv[1])) { log(`unredirected ${process.env.FAUSTIAN_ORACLE_TEST || '-'} v2-hub-process ${process.pid}`); }
// The same for the CLI lane: v2's CLI running under Node (a start made some other way, e.g. v2's
// `cli/faustian` shell script) means that check did not run the Rust CLI.
if (CLI && isCliScript(process.argv[1])) { log(`unredirected ${process.env.FAUSTIAN_ORACLE_TEST || '-'} cli-v2-process ${process.pid}`); }

// v3's MCP server is the hub's own (`faustiand mcp`, crates/faustiand/src/mcp.rs): in a Rust hub's
// run a test's start of v2's mcp-server/server.js runs that instead, so the oracle measures v3's
// tools and not v2's server talking to v3's hub (2mwct1). The Node run keeps v2's server: it is
// the baseline. v2's server started some other way (a shell script, such as the stable command
// ~/.faustian/bin/faustian-mcp that mcp-server.test.js writes) is caught here: red, as a hub.
const MCP = !!HUB && KIND === 'rust';
const isMcpServer = (a) => typeof a === 'string' && norm(a).endsWith('mcp-server/server.js');
if (MCP && isMcpServer(process.argv[1])) { log(`unredirected ${process.env.FAUSTIAN_ORACLE_TEST || '-'} v2-mcp-server-process ${process.pid}`); }

/** The env a child gets: the given one (or ours) with the oracle's variables put back. */
function withOracle(env) {
  const base = env || process.env;
  const out = { ...base };
  for (const k of ['FAUSTIAN_ORACLE_HUB', 'FAUSTIAN_ORACLE_CLI', 'FAUSTIAN_ORACLE_LOG', 'FAUSTIAN_ORACLE_TEST']) {
    if (out[k] === undefined && process.env[k] !== undefined) { out[k] = process.env[k]; }
  }
  out.NODE_OPTIONS = `${stripOurs(out.NODE_OPTIONS)} --require "${SELF}"`.trim();
  return out;
}

// Polls a hub.json until state ready (or a deadline) and appends the answer line to the log.
// Also the source of the detached watcher below, so both say the same thing.
const WATCH = `
const fs = require('fs');
const [file, test, pid, until, logFile] = process.argv.slice(1);
const end = Number(until);
const t = setInterval(() => {
  let j = null;
  try { j = JSON.parse(fs.readFileSync(file, 'utf8')); } catch { /* not yet */ }
  const line = j && j.state === 'ready' ? 'answered ' + test + ' ' + j.pid + ' ' + (j.build === undefined ? '(none)' : j.build)
    : Date.now() > end ? 'noanswer ' + test + ' ' + pid : null;
  if (line) { clearInterval(t); try { fs.appendFileSync(logFile, line + '\\n'); } catch {} }
}, 50);
`;

/** The home a hub start was given, as v2's hub reads it (and the watcher below). */
function homeOf(env) {
  return (process.platform === 'win32' ? env.USERPROFILE || env.HOME : env.HOME || env.USERPROFILE) || require('os').homedir();
}

// Where a non-Node hub may keep its data. It writes to FAUSTIAN_HOME, which the preload points
// into the test's home, so that home must be a scratch folder: inside the oracle's sandbox root or
// the temp folder (as they were when the test started), and never the real home or a folder above
// it. The real home is the oracle's (FAUSTIAN_ORACLE_REAL_HOME) and the account database's.
/** The real path; for a path not made yet, its nearest existing folder's real path and the rest. */
function real(p) {
  const abs = path.resolve(p);
  try { return fs.realpathSync.native(abs); } catch { /* not made yet */ }
  const up = path.dirname(abs);
  return up === abs ? abs : path.join(real(up), path.basename(abs));
}
const SCRATCH = [process.env.FAUSTIAN_ORACLE_ROOT, require('os').tmpdir()].filter(Boolean).map(real);
const REAL_HOMES = [process.env.FAUSTIAN_ORACLE_REAL_HOME, (() => { try { return require('os').userInfo().homedir; } catch { return ''; } })()].filter(Boolean).map(real);
const within = (p, dir) => p !== dir && p.startsWith(dir.endsWith(path.sep) ? dir : dir + path.sep);
/** Why a non-Node hub may not keep its data in `dir` (no path is named: it may be the real home). */
function notScratch(what, dir) {
  const d = real(dir);
  if (REAL_HOMES.some((h) => h === d || within(h, d))) { return `${what} is the real home or a folder above it`; }
  if (REAL_HOMES.some((h) => d === path.join(h, '.faustian') || d === path.join(h, '.faustian-preview') || within(d, path.join(h, '.faustian')) || within(d, path.join(h, '.faustian-preview')))) { return `${what} is in the real home's Faustian data`; }
  if (!SCRATCH.some((t) => within(d, t))) { return `${what} is not inside the oracle's scratch folder or the temp folder`; }
  return null;
}

/**
 * The env a redirected hub gets: the test's own, without the oracle's preload. What else the test
 * put in NODE_OPTIONS (mcp-agents: --require fixtures/clock-behind.js) is kept for a Node hub; a
 * non-Node hub cannot honour it, so the start is logged `notequivalent` and the file is not green.
 * A non-Node hub (v3's) keeps its data in `~/.faustian-preview` unless FAUSTIAN_HOME says where;
 * v2's tests look in `~/.faustian` (hub.json, the socket), so it is given that, in the test's home.
 * A home (or FAUSTIAN_HOME) outside the scratch folders is refused: the start throws, is logged
 * `refused` and the file is red.
 */
function hubEnv(test, given) {
  const env = { ...(given || process.env) };
  if (KIND !== 'node') {
    if (!env.FAUSTIAN_HOME) { env.FAUSTIAN_HOME = path.join(homeOf(env), '.faustian'); }
    const why = notScratch("the hub's HOME", homeOf(env)) || notScratch("the hub's FAUSTIAN_HOME", env.FAUSTIAN_HOME);
    if (why) {
      log(`refused ${test} ${why}`);
      throw new Error(`oracle: refused to start the hub: ${why}`);
    }
  }
  const rest = stripOurs(env.NODE_OPTIONS);
  if (!rest) { delete env.NODE_OPTIONS; return env; }
  if (KIND === 'node') { env.NODE_OPTIONS = rest; return env; }
  delete env.NODE_OPTIONS;
  log(`notequivalent ${test} NODE_OPTIONS=${rest}`);
  return env;
}

/**
 * The arguments a redirected hub gets: hub.js's own, and for a non-Node hub the test's idle time.
 * v2's hub reads FAUSTIAN_HUB_IDLE_MS (remote/hub.js; v2's tests set it to end the hub soon after
 * their last connection); v3's faustiand has the same setting as `--idle-ms N` and reads no such
 * variable, so it is given the flag. A value that is not a whole number above 0 is left out, as
 * v2 then keeps its default. A Node hub reads the variable itself: nothing is added.
 */
function hubArgs(list, env) {
  const args = list.slice(1);
  if (KIND === 'node') { return args; }
  const ms = String(env.FAUSTIAN_HUB_IDLE_MS || '');
  if (/^[1-9][0-9]*$/.test(ms)) { args.push('--idle-ms', ms); }
  return args;
}

/**
 * The env the Rust CLI gets in place of `node cli/faustian.js`: the test's own, without the
 * oracle's preload (it is no Node process). v2's CLI finds its hub in `~/.faustian`; v3's reads
 * FAUSTIAN_HOME (else `~/.faustian-preview`), so it is given `~/.faustian` in the test's home,
 * which must be a scratch folder (notScratch): a start outside is logged `refused` and throws.
 */
function cliEnv(test, given) {
  const env = { ...(given || process.env) };
  if (!env.FAUSTIAN_HOME) { env.FAUSTIAN_HOME = path.join(homeOf(env), '.faustian'); }
  const why = notScratch("the CLI's HOME", homeOf(env)) || notScratch("the CLI's FAUSTIAN_HOME", env.FAUSTIAN_HOME);
  if (why) {
    log(`refused ${test} ${why}`);
    throw new Error(`oracle: refused to start the CLI: ${why}`);
  }
  const rest = stripOurs(env.NODE_OPTIONS);
  if (rest) { env.NODE_OPTIONS = rest; } else { delete env.NODE_OPTIONS; }
  return env;
}

/** Watches the HOME a redirected hub was given for hub.json state ready, and logs who it names. */
function watchAnswer(test, pid, env) {
  const file = path.join(homeOf(env), '.faustian', 'run', 'hub.json');
  const end = Date.now() + 30000;
  let done = false;
  const finish = (line) => { if (!done) { done = true; clearInterval(timer); log(line); } };
  const timer = setInterval(() => {
    let j = null;
    try { j = JSON.parse(fs.readFileSync(file, 'utf8')); } catch { /* not yet */ }
    if (j && j.state === 'ready') { finish(`answered ${test} ${j.pid} ${j.build === undefined ? '(none)' : j.build}`); }
    else if (Date.now() > end) { finish(`noanswer ${test} ${pid}`); }
  }, 50);
  timer.unref();
  // The starter may end first (jobs/tick.js starts a detached hub and exits): a detached watcher
  // with no preload carries on, so the answer is still written.
  process.once('exit', () => {
    if (done || !LOG) { return; }
    done = true;
    clearInterval(timer);
    try {
      const w = ORIG.spawn(process.execPath, ['-e', WATCH, file, test, String(pid || '-'), String(end), LOG], { detached: true, stdio: 'ignore', env: {}, windowsHide: true });
      w.unref();
    } catch { log(`noanswer ${test} ${pid}`); }
  });
}

/**
 * The env of `<rust hub> mcp` in place of v2's server: v2's chat token (FAUSTIAN_CHAT_TOKEN) is
 * given as a team chat's (FAUSTIAN_TEAM_TOKEN) with the team socket of the test's data root; an
 * outside client's token (FAUSTIAN_MCP_TOKEN) has the same name in both; the data root is the
 * test's home's `.faustian`, as the hub's (hubEnv). The preload stays out (a Rust binary).
 */
function mcpEnv(given) {
  const env = { ...(given || process.env) };
  delete env.NODE_OPTIONS;
  if (!env.FAUSTIAN_HOME) { env.FAUSTIAN_HOME = path.join(homeOf(env), '.faustian'); }
  const chat = env.FAUSTIAN_CHAT_TOKEN;
  delete env.FAUSTIAN_CHAT_TOKEN;
  if (chat) {
    env.FAUSTIAN_TEAM_TOKEN = chat;
    // On Windows the team's address is a pipe named after the hub's: not known here, so left
    // out, and the server says the hub is not reachable (the Rust run is Linux's for now).
    if (process.platform !== 'win32') { env.FAUSTIAN_TEAM_ADDRESS = path.join(env.FAUSTIAN_HOME, 'remote', 'team.sock'); }
  }
  return env;
}

const ORIG = {};
let depth = 0; // inside one of our own calls: Node's internals (execFile → spawn) pass straight through
function passThrough(orig, self, argv) { depth++; try { return orig.apply(self, argv); } finally { depth--; } }

/** [args, options] of the (command, args?, options?) and (module, args?, options?) shapes. */
function split(args, options) {
  return Array.isArray(args) ? [args, options] : [[], args && typeof args === 'object' ? args : undefined];
}
/** The same call with the env replaced. */
function rebuild(command, args, opts, more, env) {
  const o = { ...(opts || {}), env };
  return Array.isArray(args) ? [command, args, o, ...more] : [command, o, ...more];
}

for (const name of ['spawn', 'execFile', 'spawnSync', 'execFileSync']) {
  const orig = ORIG[name] = cp[name];
  cp[name] = function oracleWrapped(command, args, options, ...more) {
    if (depth) { return orig.call(this, command, args, options, ...more); }
    const [list, opts] = split(args, options);
    const test = testOf(opts);
    if (MCP && list.length > 0 && isMcpServer(list[0]) && !(opts && opts.shell)) {
      const child = passThrough(orig, this, [HUB, ['mcp'], { ...(opts || {}), env: mcpEnv(opts && opts.env) }, ...more]);
      log(`mcp ${test} ${(child && child.pid) || '-'} ${HUB}`);
      return child;
    }
    const hubStart = list.length > 0 && isHubScript(list[0]);
    const named = namesHub(String(command)) || list.some(namesHub);
    const childEnv = withOracle(opts && opts.env);
    // The CLI lane: `<node> cli/faustian.js …` runs the Rust CLI with the same arguments.
    if (CLI && list.length > 0 && isCliScript(list[0])) {
      if (opts && opts.shell) { log(`unredirected ${test} cli-${name}-shell`); return passThrough(orig, this, rebuild(command, args, opts, more, childEnv)); }
      const env = cliEnv(test, opts && opts.env);
      const child = passThrough(orig, this, [CLI, list.slice(1), { ...(opts || {}), env }, ...more]);
      log(`cli ${test} ${(child && child.pid) || '-'} ${CLI}`);
      return child;
    }
    if (CLI && !hubStart && (namesCli(String(command)) || list.some(namesCli))) { log(`unredirected ${test} cli-${name}-command-line`); }
    if (!hubStart) {
      // A hub named some other way (a shell line, a flag, a wrapper script): not rewritten.
      if (named) { log(HUB ? `unredirected ${test} ${name}-command-line` : `hub ${test} - ${name}-command-line`); }
      return passThrough(orig, this, rebuild(command, args, opts, more, childEnv));
    }
    if (!HUB) { log(`hub ${test} - ${command}`); return passThrough(orig, this, rebuild(command, args, opts, more, childEnv)); }
    if (opts && opts.shell) { log(`unredirected ${test} ${name}-shell`); return passThrough(orig, this, rebuild(command, args, opts, more, childEnv)); }
    // Keep the preload out of the hub (a SEA would load it); keep what the test asked for.
    const env = hubEnv(test, opts && opts.env);
    const child = passThrough(orig, this, [HUB, hubArgs(list, env), { ...(opts || {}), env }, ...more]);
    const pid = child && child.pid;
    log(`hub ${test} ${pid || '-'} ${HUB}`);
    if (name === 'spawn' || name === 'execFile') { watchAnswer(test, pid, env); }
    return child;
  };
}

// fork(module, args, options) runs Node on module: a hub there becomes a spawn of the hub binary.
const origFork = cp.fork;
cp.fork = function oracleFork(modulePath, args, options) {
  if (depth) { return origFork.call(this, modulePath, args, options); }
  const [list, opts] = split(args, options);
  const test = testOf(opts);
  if (!isHubScript(modulePath) || !HUB) {
    if (isHubScript(modulePath)) { log(`hub ${test} - fork`); }
    const o = { ...(opts || {}), env: withOracle(opts && opts.env) };
    return passThrough(origFork, this, Array.isArray(args) ? [modulePath, args, o] : [modulePath, o]);
  }
  const env = hubEnv(test, opts && opts.env);
  const stdio = opts && opts.silent ? 'pipe' : Array.isArray(opts && opts.stdio) ? opts.stdio.filter((x) => x !== 'ipc') : (opts && opts.stdio) || 'inherit';
  const child = passThrough(ORIG.spawn, this, [HUB, list, { cwd: opts && opts.cwd, detached: opts && opts.detached, env, stdio }]);
  log(`hub ${test} ${child.pid || '-'} ${HUB}`);
  watchAnswer(test, child.pid, env);
  return child;
};

// exec / execSync take a shell command line: logged, never rewritten.
for (const name of ['exec', 'execSync']) {
  const orig = cp[name];
  cp[name] = function oracleShell(command, options, ...more) {
    if (depth) { return orig.call(this, command, options, ...more); }
    const opts = options && typeof options === 'object' ? options : undefined;
    if (namesHub(String(command))) { log(HUB ? `unredirected ${testOf(opts)} ${name}` : `hub ${testOf(opts)} - ${name}`); }
    if (CLI && namesCli(String(command))) { log(`unredirected ${testOf(opts)} cli-${name}`); }
    const argv = opts ? [command, { ...opts, env: withOracle(opts.env) }, ...more] : [command, { env: withOracle() }, ...(options === undefined ? more : [options, ...more])];
    return passThrough(orig, this, argv);
  };
}

// v3's hub sends a nonce in its welcome and closes a local client that does not answer
// `auth {mac: hex(HMAC-SHA256(cookie, nonce ‖ client.name))}` (plan/11 §6.1); v2's clients do not
// know it. For a non-Node hub the preload answers for them, on a Unix socket only: the cookie is
// `local.cookie` beside the socket (`<FAUSTIAN_HOME>/remote/`), read only when that folder passes
// notScratch above. Lines the client writes after its hello wait until the welcome is in, so the
// auth comes first. Neither the cookie nor the mac is ever logged or put in an error.
if (HUB && KIND !== 'node') {
  const net = require('net');
  const crypto = require('crypto');
  const isHubSocket = (p) => typeof p === 'string' && process.platform !== 'win32' && /[\\/]remote[\\/]hub\.sock$/.test(p);
  const sockPath = (a) => (typeof a[0] === 'string' ? a[0] : Array.isArray(a[0]) ? sockPath(a[0]) : a[0] && typeof a[0] === 'object' ? a[0].path : undefined);
  const origConnect = net.Socket.prototype.connect;
  net.Socket.prototype.connect = function oracleConnect(...a) {
    const p = sockPath(a);
    const out = origConnect.apply(this, a);
    // After it: connect puts the prototype's write back on the socket.
    if (isHubSocket(p) && !this.oracleAuth) { answerFor(this, p); }
    return out;
  };

  /** Holds the socket's writes from its hello until the hub's first line, then answers the nonce. */
  function answerFor(sock, p) {
    sock.oracleAuth = true;
    const write = sock.write;
    let state = 'before-hello';
    let name = '';
    const held = [];
    sock.write = function oracleWrite(chunk, ...rest) {
      if (state === 'open') { return write.call(this, chunk, ...rest); }
      if (state === 'held') { held.push([chunk, ...rest]); return true; }
      const text = typeof chunk === 'string' ? chunk : Buffer.isBuffer(chunk) ? chunk.toString('utf8') : '';
      const line = text.split('\n').find((l) => l.includes('"hello"'));
      if (line) {
        try { const h = JSON.parse(line); name = (h.client && h.client.name) || ''; } catch { /* not a hello line after all */ }
        state = 'held';
      }
      return write.call(this, chunk, ...rest);
    };
    let buf = '';
    const onData = (d) => {
      if (state !== 'held') { return; }
      buf += d.toString('utf8');
      const at = buf.indexOf('\n');
      if (at < 0) { return; }
      sock.removeListener('data', onData);
      let nonce = null;
      try { const m = JSON.parse(buf.slice(0, at)); if (m.t === 'welcome' && typeof m.nonce === 'string') { nonce = m.nonce; } } catch { /* not json */ }
      buf = '';
      if (nonce) {
        const dir = path.dirname(p);
        const why = notScratch("the hub socket's folder", dir);
        if (why) {
          log(`refused ${process.env.FAUSTIAN_ORACLE_TEST || '-'} cookie: ${why}`);
        } else {
          let cookie = null;
          try { cookie = fs.readFileSync(path.join(dir, 'local.cookie')); } catch { /* no cookie: the hub refuses the client */ }
          if (cookie) {
            const mac = crypto.createHmac('sha256', cookie).update(nonce).update(name).digest('hex');
            write.call(sock, JSON.stringify({ t: 'auth', mac }) + '\n');
          }
        }
      }
      state = 'open';
      for (const args of held.splice(0)) { write.apply(sock, args); }
    };
    sock.prependListener('data', onData);
  }
}
