// The Faustian MCP server's protocol: initialize, the tools a caller is shown, tool calls and their
// answers. One session per MCP client (an agent's chat, or an outside client), with the caller's
// token. It runs in the hub for the thin stdio helper each agent starts (server.js forwards the
// lines over the hub's socket, see hub.js mcpServe), so the ops table and its code are loaded once
// for every chat, not once per chat. server.js runs it itself only when the hub cannot: Faustian is
// not running, or the hub is of a build without it.
//
// JSON-RPC 2.0, written by hand like acp.js (no SDK, nothing to install). Every tool is an
// operation of Faustian Link (link/ops.js), called on the hub with the session's own identity; the
// hub and the windows apply the rules, this only translates.
const ops = require('../link/ops');
const machines = require('../link/machines');

/** MCP versions spoken, newest first. Structured results came with 2025-06-18. */
const VERSIONS = ['2025-11-25', '2025-06-18', '2025-03-26', '2024-11-05'];
const STRUCTURED = new Set(['2025-11-25', '2025-06-18']);
let VERSION = '0.0.0';
try { VERSION = require('../package.json').version; } catch { /* run from a copy without it */ }

const NOT_RUNNING = 'Faustian is not running. Open Faustian and try again.';
const notConnected = (agent) => (agent
  ? 'This chat is not known to Faustian any more (it was closed, or Faustian restarted). Reopen the chat to use these tools.'
  : 'not connected: run "Faustian: Connect An MCP Client" in Faustian and set the FAUSTIAN_MCP_TOKEN it gives.');
/** What a tool's list comes back as, since structured content is an object. */
const LIST_KEYS = { 'chats.list': 'chats', 'accounts.list': 'accounts', 'projects.list': 'projects', 'jobs.list': 'jobs', 'jobs.history': 'runs' };

/** An argument of the ops table as JSON Schema. */
function schemaOf(spec) {
  const s = { type: spec.type, description: spec.description };
  if (spec.type === 'integer') {
    if (spec.min !== undefined) { s.minimum = spec.min; }
    if (spec.max !== undefined) { s.maximum = spec.max; }
  }
  if (spec.type === 'string') { s.maxLength = spec.maxLength || 10000; }
  return s;
}

function toolOf(op, protocol) {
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

const toolError = (text) => ({ content: [{ type: 'text', text }], isError: true });

/** An answer's picture (`image: {mimeType, data}`, base64 PNG or JPEG) as MCP image content, or null. */
function imageOf(data) {
  const img = data && data.image;
  if (!img || typeof img !== 'object' || typeof img.data !== 'string' || !/^image\/(png|jpeg)$/.test(img.mimeType) || !/^[A-Za-z0-9+/]+=*$/.test(img.data.slice(0, 200))) { return null; }
  return { type: 'image', data: img.data, mimeType: img.mimeType };
}

/**
 * One MCP client's session.
 * @param {{agent: boolean, hasToken: boolean, call: (op: string, args: object, opts: {timeout: number}) => Promise<any>, version?: string, named?: (clientName: string) => void}} opts
 *   `agent`: an agent inside Faustian (it has a chat's token). `hasToken`: any token at all.
 *   `call`: a Link operation as the caller, rejecting with the hub's reason (`code` NOT_RUNNING,
 *   NOT_CONNECTED, …). `named`: told the client's name when it says it (initialize).
 * @returns {{handle: (msg: object) => Promise<object|null>, restore: (params: object) => void, abort: (code: string, message: string) => void}}
 *   `handle` gives the answer to write, or null for a notification.
 */
function session({ agent, hasToken, call, version = VERSION, named = () => {} }) {
  const NOT_CONNECTED = notConnected(agent);
  let protocol = VERSIONS[0];
  /** Calls on their way, so abort() can end them as a closed connection did. */
  const open = new Set();
  const linkCall = (op, args, opts) => new Promise((resolve, reject) => {
    open.add(reject);
    Promise.resolve().then(() => call(op, args, opts)).then((v) => { open.delete(reject); resolve(v); }, (err) => { open.delete(reject); reject(err); });
  });

  /** Who this session calls as and its grants; null when the hub is not there or the token is unknown. */
  async function whoami() {
    if (!hasToken) { return null; }
    try { return await linkCall('whoami', {}, { timeout: 5000 }); } catch { return null; }
  }

  /**
   * The tools this caller may use: an agent never sees answer_permission; an outside client sees the
   * tools of its grants. Without the hub, the tools the caller would usually have, each answering
   * that Faustian is not running.
   */
  async function tools() {
    const me = await whoami();
    const grants = new Set(me ? me.grants : agent ? ['read', 'message', 'start', 'jobs'] : ['read', 'message']);
    const asAgent = agent || (me && me.role === 'chat');
    // Running and cancelling jobs, and creating projects, is an agent's only while the user allows it
    // (agentsIf); an agent reaches project.create with its own grant (agentGrant).
    const granted = (op) => grants.has(op.grant) || (asAgent && op.agentGrant && grants.has(op.agentGrant));
    return ops.OPS.filter((op) => op.tool && granted(op) && !(asAgent && op.agents === false) && !(asAgent && op.agentsIf && !(me && me[op.agentsIf]))).map((op) => toolOf(op, protocol));
  }

  async function callTool(name, args) {
    const op = ops.OPS.find((o) => o.tool && o.tool === name);
    if (!op) { return null; }
    if (!hasToken) { return toolError(NOT_CONNECTED); }
    if (agent && op.agents === false) { return toolError('Agents cannot answer permission questions; only the user can.'); }
    const given = Object.fromEntries(Object.entries(args && typeof args === 'object' ? args : {}).filter(([k, v]) => v !== undefined && v !== null && !(op.args[k] && op.args[k].cli)));
    // A call that waits for a reply, or for the user's "Allow?", holds the request open that long.
    const waits = given.wait || op.name === 'reply.wait' || op.name === 'runs.wait' ? (Number(given.timeoutSeconds) || 45) * 1000 : 0;
    try {
      const data = await linkCall(op.name, given, { timeout: 150000 + waits });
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

  /** What initialize settles: the version spoken and the client's name. */
  function restore(params) {
    const asked = params && params.protocolVersion;
    protocol = VERSIONS.includes(asked) ? asked : VERSIONS[0];
    if (params && params.clientInfo && params.clientInfo.name) { named(String(params.clientInfo.name).slice(0, 60)); }
  }

  const reply = (id, result) => ({ jsonrpc: '2.0', id, result });
  const fail = (id, code, message) => ({ jsonrpc: '2.0', id, error: { code, message } });

  async function answer(msg) {
    const { id, method, params } = msg;
    const isRequest = id !== undefined && id !== null;
    switch (method) {
      case 'initialize':
        restore(params);
        return reply(id, {
          protocolVersion: protocol,
          capabilities: { tools: { listChanged: false } },
          serverInfo: { name: 'faustian', title: 'Faustian', version },
          instructions: agent
            ? 'Reach the other agents open in Faustian: list them, read their chats, message them and wait for their replies, start agents.'
            : 'See and steer the agent chats running in Faustian on this computer.',
        });
      case 'ping': return isRequest ? reply(id, {}) : null;
      case 'tools/list': return reply(id, { tools: await tools() });
      case 'tools/call': {
        const result = await callTool(params && params.name, params && params.arguments);
        return result ? reply(id, result) : fail(id, -32602, `Unknown tool: ${params && params.name}`);
      }
      case 'resources/list': return reply(id, { resources: [] });
      case 'prompts/list': return reply(id, { prompts: [] });
      default:
        // Notifications (initialized, cancelled, …) need no answer.
        return isRequest ? fail(id, -32601, `Method not found: ${method}`) : null;
    }
  }

  return {
    handle: (msg) => answer(msg).catch((err) => (msg.id !== undefined && msg.id !== null ? fail(msg.id, -32603, err.message) : null)),
    restore,
    /** Ends the calls on their way with this reason, as a connection the hub closed does. */
    abort(code, message) {
      const err = Object.assign(new Error(message), { code });
      for (const reject of [...open]) { reject(err); }
      open.clear();
    },
  };
}

/** A session that reaches the hub over its own Link connection: server.js when the hub cannot run it. */
function overLink({ token, agent, version = VERSION }) {
  const link = require('../link/client');
  let clientName = 'mcp client';
  let hub = null;
  // The connection is made at the first call, after initialize named the client; it follows the hub when it restarts.
  const connection = () => {
    if (!hub) { hub = link.connect({ name: agent ? 'faustian-mcp (agent)' : `faustian-mcp (${clientName})`, version, token }); }
    return hub;
  };
  const s = session({ agent, hasToken: !!token, version, call: (op, args, opts) => connection().call(op, args, opts), named: (name) => { clientName = name; } });
  return { ...s, close() { if (hub) { hub.close(); hub = null; } } };
}

module.exports = { session, overLink, VERSIONS, NOT_RUNNING, notConnected };
