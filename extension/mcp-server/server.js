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

/** The last initialize's params, so a hub that restarts learns the version spoken and the client's name. */
let init = null;
/** The connection to a hub that runs the protocol, while there is one. */
let hub = null;
/** A hub of an older build answered: this process runs the protocol itself from then on. */
let oldHub = false;
/** Requests sent to the hub and not answered yet: if the hub goes, they are answered here. */
const pending = new Map();
const keyOf = (id) => `${typeof id}:${id}`;

/** The protocol run here (protocol.js over a Link connection), loaded only when needed. */
let localSession = null;
function local() {
  if (!localSession) {
    localSession = require('./protocol').overLink({ token: TOKEN, agent: AGENT, version: VERSION });
    if (init) { localSession.restore(init); }
  }
  return localSession;
}

function runLocally(msg) { local().handle(msg).then((answer) => { if (answer) { write(answer); } }); }

const clientName = () => (AGENT ? 'faustian-mcp (agent)' : `faustian-mcp (${init && init.clientInfo && init.clientInfo.name ? String(init.clientInfo.name).slice(0, 60) : 'mcp client'})`);

/** Joins the hub; resolves with the socket when it runs MCP sessions, else null. */
function join() {
  return new Promise((resolve) => {
    const sock = net.connect(require('../platform').hubSocket(require('os').homedir()));
    let buffer = '';
    let welcomed = false;
    sock.once('error', () => { if (!welcomed) { resolve(null); } });
    sock.on('connect', () => {
      sock.on('error', () => {});
      sock.write(JSON.stringify({ t: 'hello', role: 'client', ...(TOKEN ? { token: TOKEN } : {}), client: { name: clientName(), version: VERSION }, mcp: { agent: AGENT, version: VERSION, ...(init ? { init } : {}) } }) + '\n');
    });
    sock.on('data', (chunk) => {
      buffer += chunk.toString('utf8');
      let at;
      while ((at = buffer.indexOf('\n')) >= 0) {
        const line = buffer.slice(0, at);
        buffer = buffer.slice(at + 1);
        let m;
        try { m = JSON.parse(line); } catch { continue; }
        if (!welcomed && m.t === 'welcome') {
          welcomed = true;
          if (Array.isArray(m.features) && m.features.includes('mcpServe')) { resolve(sock); } else { oldHub = true; sock.destroy(); resolve(null); }
          continue;
        }
        if (m.t === 'mcp' && m.m && typeof m.m === 'object') {
          if (m.m.id !== undefined && m.m.id !== null) { pending.delete(keyOf(m.m.id)); }
          write(m.m);
        }
      }
    });
    sock.on('close', () => {
      if (!welcomed) { resolve(null); return; }
      if (hub !== sock) { return; }
      // The hub went (it restarts with an update, or crashed): what it had not answered is answered
      // here, as a call on a closed connection always was ("Faustian is not running"), and the next
      // line tries the hub again.
      hub = null;
      const left = [...pending.values()];
      pending.clear();
      for (const msg of left) { runLocally(msg); }
    });
  });
}

/** Lines wait for the hub's connection in order, and are never held up by each other's answers. */
let queue = Promise.resolve();
function route(msg) {
  if (msg.method === 'initialize' && msg.params && typeof msg.params === 'object') { init = msg.params; }
  queue = queue.then(async () => {
    // (A Link connection made while the hub was away is kept: a call may still be on its way there.)
    if (!hub && !oldHub) { hub = await join(); }
    if (!hub) { runLocally(msg); return; }
    if (msg.id !== undefined && msg.id !== null) { pending.set(keyOf(msg.id), msg); }
    hub.write(JSON.stringify({ t: 'mcp', m: msg }) + '\n');
  });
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
