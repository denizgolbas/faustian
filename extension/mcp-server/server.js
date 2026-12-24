// The Faustian MCP server: a stdio MCP server through which an MCP client sees and steers the chats
// running in Faustian. The agents inside Faustian get it as their `faustian` server (with their
// chat's token, FAUSTIAN_CHAT_TOKEN); outside clients (Claude Desktop, Claude Code in a terminal,
// Codex, Cursor) run it through ~/.faustian/bin/faustian-mcp with a client token
// (FAUSTIAN_MCP_TOKEN) made by "Faustian: Connect An MCP Client".
//
// JSON-RPC 2.0, one message per line, written by hand like acp.js (no SDK, nothing to install).
// Every tool is an operation of Faustian Link (link/ops.js), called on the hub; the hub and the
// windows apply the rules, this process only translates. Run with the editor's own Node:
//   ELECTRON_RUN_AS_NODE=1 <editor> mcp-server/server.js
const link = require('../link/client');
const ops = require('../link/ops');
const machines = require('../link/machines');

/** MCP versions spoken, newest first. Structured results came with 2025-06-18. */
const VERSIONS = ['2025-11-25', '2025-06-18', '2025-03-26', '2024-11-05'];
const STRUCTURED = new Set(['2025-11-25', '2025-06-18']);
let VERSION = '0.0.0';
try { VERSION = require('../package.json').version; } catch { /* run from a copy without it */ }

// A chat's token always wins: an agent inside Faustian whose tool also reads a `faustian` server
// from its own settings (set up with a client token) acts as its chat, never as that client.
const CHAT_TOKEN = process.env.FAUSTIAN_CHAT_TOKEN || '';
const TOKEN = CHAT_TOKEN || process.env.FAUSTIAN_MCP_TOKEN || '';
const AGENT = !!CHAT_TOKEN;

const NOT_RUNNING = 'Faustian is not running. Open Faustian and try again.';
const NOT_CONNECTED = AGENT
  ? 'This chat is not known to Faustian any more (it was closed, or Faustian restarted). Reopen the chat to use these tools.'
  : 'not connected: run "Faustian: Connect An MCP Client" in Faustian and set the FAUSTIAN_MCP_TOKEN it gives.';
/** What a tool's list comes back as, since structured content is an object. */
const LIST_KEYS = { 'chats.list': 'chats', 'accounts.list': 'accounts', 'projects.list': 'projects', 'jobs.list': 'jobs', 'jobs.history': 'runs' };

let protocol = VERSIONS[0];
let clientName = 'mcp client';
let hub = null;

function write(msg) { process.stdout.write(JSON.stringify(msg) + '\n'); }
const reply = (id, result) => write({ jsonrpc: '2.0', id, result });
const fail = (id, code, message) => write({ jsonrpc: '2.0', id, error: { code, message } });

/** The connection to the hub, made at the first call; it follows the hub when it restarts. */
function connection() {
  if (!hub) { hub = link.connect({ name: AGENT ? 'faustian-mcp (agent)' : `faustian-mcp (${clientName})`, version: VERSION, token: TOKEN }); }
  return hub;
}

/** Who this server calls as and its grants; null when the hub is not there or the token is unknown. */
async function whoami() {
  if (!TOKEN) { return null; }
  try { return await connection().call('whoami', {}, { timeout: 5000 }); } catch { return null; }
}

/** An argument of the ops table as JSON Schema. */
function schemaOf(spec) {
  const s = { type: spec.type, description: spec.description };
  if (spec.type === 'integer') {
    if (spec.min !== undefined) { s.minimum = spec.min; }
    if (spec.max !== undefined) { s.maximum = spec.max; }
  }
  if (spec.type === 'string') { s.maxLength = spec.maxLength || 10000; }
  if (spec.enum) { s.enum = spec.enum.slice(); }
  return s;
}

function toolOf(op) {
  const args = Object.entries(op.args).filter(([, spec]) => !spec.cli);
  // Another computer's chats, accounts and agents (docs/plans/multi-machine.md): `machine` where it travels.
  if (machines.ROUTABLE.has(op.name) && !op.args.machine) { args.push(['machine', machines.MACHINE_ARG]); }
  const tool = {
    name: op.tool,
    description: op.description,
    inputSchema: {
      type: 'object',
      properties: Object.fromEntries(args.map(([name, spec]) => [name, schemaOf(spec)])),
      required: args.filter(([, spec]) => spec.required).map(([name]) => name),
      additionalProperties: false,
    },
    annotations: { readOnlyHint: op.grant === 'read', openWorldHint: false },
  };
  if (STRUCTURED.has(protocol)) { tool.outputSchema = { type: 'object', additionalProperties: true }; }
  return tool;
}

/**
 * The tools this caller may use: an agent never sees answer_permission; an outside client sees the
 * tools of its grants. Without the hub, the tools the caller would usually have, each answering
 * that Faustian is not running.
 */
async function tools() {
  const me = await whoami();
  const grants = new Set(me ? me.grants : AGENT ? ['read', 'message', 'start', 'jobs'] : ['read', 'message']);
  const agent = AGENT || (me && me.role === 'chat');
  // Running and cancelling jobs, and creating projects, is an agent's only while the user allows it
  // (agentsIf); an agent reaches project.create with its own grant (agentGrant).
  const granted = (op) => grants.has(op.grant) || (agent && op.agentGrant && grants.has(op.agentGrant));
  return ops.OPS.filter((op) => op.tool && granted(op) && !(agent && op.agents === false) && !(agent && op.agentsIf && !(me && me[op.agentsIf]))).map(toolOf);
}

const toolError = (text) => ({ content: [{ type: 'text', text }], isError: true });

/** An answer's picture (`image: {mimeType, data}`, base64 PNG or JPEG) as MCP image content, or null. */
function imageOf(data) {
  const img = data && data.image;
  if (!img || typeof img !== 'object' || typeof img.data !== 'string' || !/^image\/(png|jpeg)$/.test(img.mimeType) || !/^[A-Za-z0-9+/]+=*$/.test(img.data.slice(0, 200))) { return null; }
  return { type: 'image', data: img.data, mimeType: img.mimeType };
}

async function callTool(name, args) {
  const op = ops.OPS.find((o) => o.tool && o.tool === name);
  if (!op) { return null; }
  if (!TOKEN) { return toolError(NOT_CONNECTED); }
  if (AGENT && op.agents === false) { return toolError('Agents cannot answer permission questions; only the user can.'); }
  const given = Object.fromEntries(Object.entries(args && typeof args === 'object' ? args : {}).filter(([k, v]) => v !== undefined && v !== null && !(op.args[k] && op.args[k].cli)));
  // A call that waits for a reply, or for the user's "Allow?", holds the request open that long.
  const waits = given.wait || op.name === 'reply.wait' || op.name === 'runs.wait' ? (Number(given.timeoutSeconds) || 45) * 1000 : 0;
  try {
    // A start with a model, effort or mode waits for the agent to open and take them.
    const opens = op.name === 'agent.start' && (given.model || given.effort || given.mode) ? 90000 : 0;
    const data = await connection().call(op.name, given, { timeout: 150000 + waits + opens });
    let structured = Array.isArray(data) ? { [LIST_KEYS[op.name] || 'items']: data } : data && typeof data === 'object' ? data : { result: data };
    // A picture (screenshot_page) goes to the agent as an image, and its bytes only there.
    const image = imageOf(structured);
    if (image) { const { image: _, ...rest } = structured; structured = rest; }
    return { content: [...(image ? [image] : []), { type: 'text', text: JSON.stringify(structured, null, 2) }], ...(STRUCTURED.has(protocol) ? { structuredContent: structured } : {}) };
  } catch (err) {
    if (err.code === 'NOT_RUNNING') { return toolError(NOT_RUNNING); }
    if (err.code === 'NOT_CONNECTED') { return toolError(NOT_CONNECTED); }
    return toolError(err.message);
  }
}

async function handle(msg) {
  const { id, method, params } = msg;
  const isRequest = id !== undefined && id !== null;
  switch (method) {
    case 'initialize': {
      const asked = params && params.protocolVersion;
      protocol = VERSIONS.includes(asked) ? asked : VERSIONS[0];
      if (params && params.clientInfo && params.clientInfo.name) { clientName = String(params.clientInfo.name).slice(0, 60); }
      reply(id, {
        protocolVersion: protocol,
        capabilities: { tools: { listChanged: false } },
        serverInfo: { name: 'faustian', title: 'Faustian', version: VERSION },
        instructions: AGENT
          ? 'Reach the other agents open in Faustian: list them, read their chats, message them and wait for their replies, start agents.'
          : 'See and steer the agent chats running in Faustian on this computer.',
      });
      return;
    }
    case 'ping': if (isRequest) { reply(id, {}); } return;
    case 'tools/list': reply(id, { tools: await tools() }); return;
    case 'tools/call': {
      const result = await callTool(params && params.name, params && params.arguments);
      if (!result) { fail(id, -32602, `Unknown tool: ${params && params.name}`); return; }
      reply(id, result);
      return;
    }
    case 'resources/list': reply(id, { resources: [] }); return;
    case 'prompts/list': reply(id, { prompts: [] }); return;
    default:
      // Notifications (initialized, cancelled, …) need no answer.
      if (isRequest) { fail(id, -32601, `Method not found: ${method}`); }
  }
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
    handle(msg).catch((err) => { if (msg.id !== undefined && msg.id !== null) { fail(msg.id, -32603, err.message); } });
  }
});
process.stdin.on('end', () => { if (hub) { hub.close(); } process.exit(0); });
