// The Faustian MCP server: a stdio MCP server through which an MCP client sees and steers the chats
// running in Faustian. The agents inside Faustian get it as their `faustian` server (with their
// chat's token, FAUSTIAN_CHAT_TOKEN); outside clients (Claude Desktop, Claude Code in a terminal,
// Codex, Cursor) run it through ~/.faustian/bin/faustian-mcp with a client token
// (FAUSTIAN_MCP_TOKEN) made by "Faustian: Connect An MCP Client".
//
// Every chat starts one of these, so it is kept small: a thin pipe that forwards each JSON-RPC line
// over the hub's socket (`{t: 'mcp', m}`, on the connection that says hello with this process's
// token), where the hub runs the protocol (protocol.js) as this caller. Nothing else is loaded here
// while the hub answers. When it cannot (Faustian is not running, or the hub is of a build without
// `mcpServe`), this process runs protocol.js itself over a Link connection, as it always did. Run
// with the editor's own Node:
//   ELECTRON_RUN_AS_NODE=1 <editor> mcp-server/server.js
const net = require('net');
const { lineReader } = require('../remote/lines');

// A chat's token always wins: an agent inside Faustian whose tool also reads a `faustian` server
// from its own settings (set up with a client token) acts as its chat, never as that client.
const CHAT_TOKEN = process.env.FAUSTIAN_CHAT_TOKEN || '';
const TOKEN = CHAT_TOKEN || process.env.FAUSTIAN_MCP_TOKEN || '';
const AGENT = !!CHAT_TOKEN;

/** This build's version, read without keeping package.json (which is large) in memory. */
let VERSION = '0.0.0';
try { VERSION = /"version"\s*:\s*"([^"]+)"/.exec(require('fs').readFileSync(require('path').join(__dirname, '..', 'package.json'), 'utf8'))[1]; } catch { /* run from a copy without it */ }

function write(msg) { process.stdout.write(JSON.stringify(msg) + '\n'); }
const fail = (id, code, message) => write({ jsonrpc: '2.0', id, error: { code, message } });
/** protocol.js's words for a hub that is gone, without loading it. */
const NOT_RUNNING = 'Faustian is not running. Open Faustian and try again.';

/** The last initialize's params, so a hub that restarts learns the version spoken and the client's name. */
let init = null;
/** The connection to a hub that runs the protocol, while there is one. */
let hub = null;
/** A hub of an older build answered: this process runs the protocol itself from then on. */
let oldHub = false;
/** How long a hub that took the connection may take to say welcome; a hub that does not (it hangs) is left alone a while. */
const JOIN_WAIT = 3000;
const SILENT_PAUSE = 30000;
let silentUntil = 0;
/** Requests sent to the hub and not answered yet, with the connection they went on: if it goes, they are answered here. */
const pending = new Map();
/** Takes the requests still waiting on `sock`. */
function leftOn(sock) {
  const left = [];
  for (const [key, p] of pending) { if (p.sock === sock) { clearTimeout(p.timer); pending.delete(key); left.push(p.msg); } }
  return left;
}
/** Takes a request the hub answered off the list. */
function answered(id) {
  const p = pending.get(keyOf(id));
  if (p) { clearTimeout(p.timer); pending.delete(keyOf(id)); }
}

/**
 * How long the hub may take over a request before it is answered here: a tool call as long as
 * protocol.js lets its Link call take (150 s, and the wait it asks for), the rest (initialize,
 * tools/list, whose whoami has 5 s) a few seconds; each with a margin.
 */
function budgetOf(msg) {
  if (msg.method !== 'tools/call') { return 15000; }
  const args = msg.params && msg.params.arguments && typeof msg.params.arguments === 'object' ? msg.params.arguments : {};
  const name = msg.params && msg.params.name;
  // (Generous: any call that names a wait gets it, a little longer than protocol.js gives.)
  const waits = args.wait || args.timeoutSeconds || name === 'wait_reply' ? (Number(args.timeoutSeconds) || 45) * 1000 : 0;
  return 150000 + waits + 15000;
}
/** A hub that took a request and never answered it (it hangs): the request is answered with an error. */
function unanswered(msg) {
  const text = 'Faustian did not answer in time. Try again; if it keeps happening, restart Faustian.';
  if (msg.method === 'tools/call') { write({ jsonrpc: '2.0', id: msg.id, result: { content: [{ type: 'text', text }], isError: true } }); } else { fail(msg.id, -32603, text); }
}
const keyOf = (id) => `${typeof id}:${id}`;

/**
 * The protocol run here (protocol.js over a Link connection), loaded only when needed: loading it
 * at the start would keep in every chat's process what the hub runs for it. Its path is settled at
 * the start, so a later load reads the file this process started with.
 */
let PROTOCOL = './protocol';
try { PROTOCOL = require.resolve('./protocol'); } catch { /* loaded by name when it is needed */ }
let localSession = null;
function local() {
  if (!localSession) {
    localSession = require(PROTOCOL).overLink({ token: TOKEN, agent: AGENT, version: VERSION });
    if (init) { localSession.restore(init); }
  }
  return localSession;
}

/** A request this process could not run (the protocol would not load: an update half on disk): an error, and the process lives on. */
function failed(msg, err) {
  if (msg.id !== undefined && msg.id !== null) { fail(msg.id, -32603, `Faustian's MCP server could not answer: ${err && err.message}`); }
}

function runLocally(msg) {
  try {
    local().handle(msg).then((answer) => { if (answer) { write(answer); } }, (err) => failed(msg, err));
  } catch (err) { failed(msg, err); }
}

const clientName = () => (AGENT ? 'faustian-mcp (agent)' : `faustian-mcp (${init && init.clientInfo && init.clientInfo.name ? String(init.clientInfo.name).slice(0, 60) : 'mcp client'})`);

/** Joins the hub; resolves with the socket when it runs MCP sessions, else null. */
function join() {
  return new Promise((resolve) => {
    const sock = net.connect(require('../platform').hubSocket(require('os').homedir()));
    let welcomed = false;
    // A hub that hangs before its welcome would hold every line, initialize too: run them here.
    const silent = setTimeout(() => { silentUntil = Date.now() + SILENT_PAUSE; sock.destroy(); }, JOIN_WAIT);
    sock.once('error', () => { clearTimeout(silent); if (!welcomed) { resolve(null); } });
    sock.on('connect', () => {
      sock.on('error', () => {});
      sock.write(JSON.stringify({ t: 'hello', role: 'client', ...(TOKEN ? { token: TOKEN } : {}), client: { name: clientName(), version: VERSION }, mcp: { agent: AGENT, version: VERSION, ...(init ? { init } : {}) } }) + '\n');
    });
    // Read in linear time, and keep a character cut between two chunks whole (see remote/lines.js):
    // read_chat's answer can be megabytes of any language.
    sock.on('data', lineReader((line) => {
      let m;
      try { m = JSON.parse(line); } catch { return; }
      if (!welcomed && m.t === 'welcome') {
        welcomed = true;
        clearTimeout(silent);
        if (Array.isArray(m.features) && m.features.includes('mcpServe')) { resolve(sock); } else { oldHub = true; sock.destroy(); resolve(null); }
        return;
      }
      if (m.t === 'mcp' && m.m && typeof m.m === 'object') {
        if (m.m.id !== undefined && m.m.id !== null) { answered(m.m.id); }
        write(m.m);
      }
      // The hub lets this connection go because its token no longer counts (an outside client was
      // removed; it answered the calls it had first). New lines join again and hear the reason.
      if (m.t === 'bye') { sock.bye = true; if (hub === sock) { hub = null; } }
    }));
    sock.on('close', () => {
      clearTimeout(silent);
      if (!welcomed) { resolve(null); return; }
      // Lines the hub got after its bye were refused, not run: they go to it again, for the reason.
      if (sock.bye) { for (const msg of leftOn(sock)) { route(msg); } return; }
      if (hub !== sock) { return; }
      // The hub went (it restarts with an update, or crashed), and the next line tries it again.
      // A tool call it had not answered is answered "Faustian is not running", as a call on a closed
      // connection always was, and never sent again: the hub may have run it already (a message
      // sent, an agent started). The rest (initialize, tools/list, ping) only read, so they are
      // answered here.
      hub = null;
      for (const msg of leftOn(sock)) {
        if (msg.method === 'tools/call') { write({ jsonrpc: '2.0', id: msg.id, result: { content: [{ type: 'text', text: NOT_RUNNING }], isError: true } }); } else { runLocally(msg); }
      }
    });
  });
}

/** Lines wait for the hub's connection in order, and are never held up by each other's answers. */
let queue = Promise.resolve();
function route(msg) {
  if (msg.method === 'initialize' && msg.params && typeof msg.params === 'object') { init = msg.params; }
  queue = queue.then(async () => {
    // (A Link connection made while the hub was away is kept: a call may still be on its way there.)
    if (!hub && !oldHub && Date.now() >= silentUntil) { hub = await join(); }
    if (!hub) { runLocally(msg); return; }
    if (msg.id !== undefined && msg.id !== null) {
      const sock = hub;
      const key = keyOf(msg.id);
      const timer = setTimeout(() => { const p = pending.get(key); if (p && p.sock === sock) { pending.delete(key); unanswered(msg); } }, budgetOf(msg));
      timer.unref();
      pending.set(key, { msg, sock, timer });
    }
    hub.write(JSON.stringify({ t: 'mcp', m: msg }) + '\n');
  }).catch((err) => failed(msg, err)); // a line that fails never stops the ones after it
}

let buffer = '';
process.stdin.setEncoding('utf8');
process.stdin.on('data', (chunk) => {
  buffer += chunk;
  let at;
  while ((at = buffer.indexOf('\n')) >= 0) {
    const line = buffer.slice(0, at).trim();
    buffer = buffer.slice(at + 1);
    if (!line) { continue; }
    let msg;
    try { msg = JSON.parse(line); } catch { fail(null, -32700, 'Parse error'); continue; }
    if (!msg || typeof msg !== 'object' || Array.isArray(msg)) { fail(null, -32600, 'Invalid request'); continue; }
    route(msg);
  }
});
process.stdin.on('end', () => { if (hub) { hub.end(); } if (localSession) { localSession.close(); } process.exit(0); });
