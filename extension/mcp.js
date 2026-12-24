// MCP servers for every agent, managed in one place. Faustian finds the servers already set up on
// this computer (Claude's settings, the projects' .mcp.json files, Codex's config, Gemini's
// settings), keeps the ones added in Faustian, and hands each new chat the servers that apply to
// its account and folder when the chat is opened. A server a tool already reads by itself is not
// handed to it again. Faustian's own choices live in ~/.faustian/mcp.json, readable by the owner
// only, since a server can carry keys.
const fs = require('fs');
const os = require('os');
const path = require('path');

const HOME = os.homedir();
const FILE = path.join(HOME, '.faustian', 'mcp.json');
const CLAUDE_FILE = path.join(HOME, '.claude.json');
const CODEX_FILE = path.join(HOME, '.codex', 'config.toml');
const GEMINI_FILE = path.join(HOME, '.gemini', 'settings.json');

/** Where a server comes from, in the order a name given twice is settled (first wins). */
const SOURCES = ['builtin', 'faustian', 'mcpjson', 'claude', 'codex', 'gemini'];

/**
 * Faustian's own server (`faustian`, see mcp-server/), set by the extension: listed first, so a
 * server of the same name found elsewhere does not replace it. Each chat gets its own copy with the
 * chat's token (`builtin` in forSession); it can be turned off or given to chosen accounts.
 * @type {{name: string, command: string, args: string[]}|null}
 */
let BUILTIN = null;
function setBuiltin(server) { BUILTIN = server; }

/**
 * The tools a server set up for one tool goes to until the user picks its accounts: a tool's own
 * servers often only make sense in that tool. Servers of a project or added in Faustian go to all.
 */
const OWN_TOOLS = { claude: ['claude'], codex: ['codex'], gemini: ['gemini', 'antigravity'] };

/** Faustian's own servers and the choices made about the others (on or off, which accounts). */
function load() {
  try {
    const data = JSON.parse(fs.readFileSync(FILE, 'utf8'));
    return { servers: Array.isArray(data.servers) ? data.servers : [], choices: data.choices && typeof data.choices === 'object' ? data.choices : {} };
  } catch {
    return { servers: [], choices: {} };
  }
}

function save(data) {
  if (!require('./ownerguard').allow('mcp', { always: true })) { return; }
  fs.mkdirSync(path.dirname(FILE), { recursive: true, mode: 0o700 });
  const tmp = `${FILE}.${process.pid}.tmp`;
  fs.writeFileSync(tmp, JSON.stringify(data, null, 2), { mode: 0o600 });
  fs.renameSync(tmp, FILE);
}

const readJson = (file) => { try { return JSON.parse(fs.readFileSync(file, 'utf8')); } catch { return null; } };

/** `${VAR}` and `${VAR:-default}` in a setting, filled from the environment as Claude does. */
const expand = (value) => (typeof value === 'string'
  ? value.replace(/\$\{([A-Za-z_][A-Za-z0-9_]*)(?::-([^}]*))?\}/g, (all, name, fallback) => process.env[name] ?? fallback ?? '')
  : value);

/** A string map with every value filled in; anything else becomes an empty map. */
const stringMap = (map) => Object.fromEntries(Object.entries(map && typeof map === 'object' ? map : {}).map(([k, v]) => [k, String(expand(v) ?? '')]));

/** A server in the shape Claude and the .mcp.json files use. */
function fromClaude(name, s, source, scope, file) {
  const type = s.type === 'http' || s.type === 'sse' ? s.type : s.url ? 'http' : 'stdio';
  return {
    name, source, scope, file, type,
    command: type === 'stdio' ? expand(s.command || '') : '',
    args: type === 'stdio' && Array.isArray(s.args) ? s.args.map((a) => String(expand(a))) : [],
    env: type === 'stdio' ? stringMap(s.env) : {},
    url: type !== 'stdio' ? expand(s.url || '') : '',
    headers: type !== 'stdio' ? stringMap(s.headers) : {},
    off: false,
  };
}

/** Claude's own servers: the ones for every project, and the ones kept for a single project. */
function claudeServers() {
  const data = readJson(CLAUDE_FILE);
  if (!data) { return []; }
  const found = Object.entries(data.mcpServers || {}).map(([name, s]) => fromClaude(name, s, 'claude', null, CLAUDE_FILE));
  for (const [folder, project] of Object.entries(data.projects || {})) {
    for (const [name, s] of Object.entries((project && project.mcpServers) || {})) { found.push(fromClaude(name, s, 'claude', folder, CLAUDE_FILE)); }
  }
  return found;
}

/** The servers of a folder's .mcp.json file, for that folder. */
function mcpJsonServers(folder) {
  const file = path.join(folder, '.mcp.json');
  const data = readJson(file);
  return data ? Object.entries(data.mcpServers || {}).map(([name, s]) => fromClaude(name, s, 'mcpjson', folder, file)) : [];
}

/**
 * The tables of a TOML text that matter here, as nested objects. Enough of TOML for MCP settings:
 * tables, strings, numbers, booleans, arrays and inline tables.
 */
function parseToml(text) {
  const root = {};
  let table = root;
  const lines = text.split('\n');
  for (let i = 0; i < lines.length; i++) {
    let line = lines[i].trim();
    if (!line || line.startsWith('#')) { continue; }
    const header = line.match(/^\[([^\]]+)\]$/);
    if (header) {
      table = root;
      for (const part of header[1].split('.').map((p) => p.trim().replace(/^"|"$/g, ''))) { table = table[part] = table[part] || {}; }
      continue;
    }
    const eq = line.indexOf('=');
    if (eq < 0) { continue; }
    const key = line.slice(0, eq).trim().replace(/^"|"$/g, '');
    let raw = line.slice(eq + 1).trim();
    // An array or inline table can go on over several lines.
    const open = (s) => (s.match(/[[{]/g) || []).length - (s.match(/[\]}]/g) || []).length;
    while (open(raw.replace(/"(?:[^"\\]|\\.)*"|'[^']*'/g, '')) > 0 && i + 1 < lines.length) { raw += ' ' + lines[++i].trim(); }
    table[key] = tomlValue(raw.replace(/\s+#.*$/, ''));
  }
  return root;
}

/** One TOML value. */
function tomlValue(raw) {
  let pos = 0;
  const skip = () => { while (pos < raw.length && /[\s,]/.test(raw[pos])) { pos++; } };
  const value = () => {
    skip();
    const c = raw[pos];
    if (c === '"') {
      let out = '';
      for (pos++; pos < raw.length && raw[pos] !== '"'; pos++) {
        if (raw[pos] === '\\') { pos++; out += { n: '\n', t: '\t', '"': '"', '\\': '\\' }[raw[pos]] ?? raw[pos]; } else { out += raw[pos]; }
      }
      pos++;
      return out;
    }
    if (c === "'") { const end = raw.indexOf("'", pos + 1); const s = raw.slice(pos + 1, end); pos = end + 1; return s; }
    if (c === '[') {
      pos++;
      const list = [];
      for (skip(); pos < raw.length && raw[pos] !== ']'; skip()) { list.push(value()); }
      pos++;
      return list;
    }
    if (c === '{') {
      pos++;
      const obj = {};
      for (skip(); pos < raw.length && raw[pos] !== '}'; skip()) {
        const eq = raw.indexOf('=', pos);
        const k = raw.slice(pos, eq).trim().replace(/^"|"$/g, '');
        pos = eq + 1;
        obj[k] = value();
      }
      pos++;
      return obj;
    }
    const m = raw.slice(pos).match(/^[^,\]}\s]+/);
    pos += m ? m[0].length : 1;
    const word = m ? m[0] : '';
    return word === 'true' ? true : word === 'false' ? false : Number.isNaN(Number(word)) ? word : Number(word);
  };
  return value();
}

/** Codex's servers, from its config.toml. */
function codexServers() {
  let text = '';
  try { text = fs.readFileSync(CODEX_FILE, 'utf8'); } catch { return []; }
  const servers = parseToml(text).mcp_servers || {};
  return Object.entries(servers).map(([name, s]) => {
    const headers = stringMap(s.http_headers);
    for (const [header, variable] of Object.entries(s.env_http_headers || {})) { headers[header] = process.env[variable] || ''; }
    if (s.bearer_token_env_var) { headers.Authorization = `Bearer ${process.env[s.bearer_token_env_var] || ''}`; }
    const type = s.url ? 'http' : 'stdio';
    return {
      name, source: 'codex', scope: null, file: CODEX_FILE, type,
      command: type === 'stdio' ? String(s.command || '') : '',
      args: type === 'stdio' && Array.isArray(s.args) ? s.args.map(String) : [],
      env: type === 'stdio' ? stringMap(s.env) : {},
      url: type === 'http' ? String(s.url) : '',
      headers: type === 'http' ? headers : {},
      off: s.enabled === false,
    };
  });
}

/** Gemini's servers, from its settings.json. */
function geminiServers() {
  const data = readJson(GEMINI_FILE);
  if (!data) { return []; }
  return Object.entries(data.mcpServers || {}).map(([name, s]) => {
    const type = s.httpUrl ? 'http' : s.url ? 'sse' : 'stdio';
    return {
      name, source: 'gemini', scope: null, file: GEMINI_FILE, type,
      command: type === 'stdio' ? expand(s.command || '') : '',
      args: type === 'stdio' && Array.isArray(s.args) ? s.args.map((a) => String(expand(a))) : [],
      env: type === 'stdio' ? stringMap(s.env) : {},
      url: expand(s.httpUrl || s.url || ''),
      headers: type !== 'stdio' ? stringMap(s.headers) : {},
      off: false,
    };
  });
}

/** The name a server's choices are kept under. */
const keyOf = (s) => `${s.source}:${s.scope || ''}:${s.name}`;

/**
 * Every server Faustian knows of: found on the computer and added in Faustian, with the choices
 * made about each. Project servers are looked for in `folders`.
 * @param {string[]} folders
 */
function all(folders = []) {
  const data = load();
  const own = data.servers.map((s) => ({ ...s, source: 'faustian', file: FILE, env: s.env || {}, headers: s.headers || {}, args: s.args || [] }));
  const builtin = BUILTIN ? [{ name: BUILTIN.name, source: 'builtin', scope: null, file: '', type: 'stdio', command: BUILTIN.command, args: BUILTIN.args, env: {}, url: '', headers: {}, off: false }] : [];
  const found = [...builtin, ...own, ...[...new Set(folders)].flatMap(mcpJsonServers), ...claudeServers(), ...codexServers(), ...geminiServers()];
  return found.map((s) => {
    const choice = data.choices[keyOf(s)] || {};
    const accounts = Array.isArray(choice.accounts) ? choice.accounts : null;
    return { ...s, key: keyOf(s), enabled: choice.enabled ?? !s.off, accounts, tools: accounts ? null : OWN_TOOLS[s.source] || null };
  }).sort((a, b) => SOURCES.indexOf(a.source) - SOURCES.indexOf(b.source));
}

/** True when an account gets a server: the accounts picked for it, or else the tools it is for. */
const gets = (s, account) => (s.accounts ? s.accounts.includes(account.id) : !s.tools || s.tools.includes(account.tool));

/**
 * True when a server's command can be found: an absolute path that exists, a relative one inside
 * `cwd`, or a name on the search path. A server whose command is missing would only fail to start.
 */
function commandFound(s, cwd, searchPath = []) {
  if (s.type !== 'stdio') { return true; }
  const cmd = s.command;
  if (!cmd) { return false; }
  if (path.isAbsolute(cmd)) { return fs.existsSync(cmd); }
  if (/[\\/]/.test(cmd)) { return !!cwd && fs.existsSync(path.join(cwd, cmd)); }
  const dirs = [...searchPath, ...String(process.env.PATH || '').split(path.delimiter)].filter(Boolean);
  // On Windows `npx` is npx.cmd: the name is tried with each program extension.
  if (process.platform === 'win32') { return !!require('./platform').which(cmd, dirs); }
  return dirs.some((dir) => { try { return fs.statSync(path.join(dir, cmd)).isFile(); } catch { return false; } });
}

/** True when `folder` is `scope` or inside it. */
const within = (folder, scope) => {
  const rel = path.relative(scope, folder);
  return rel === '' || (!rel.startsWith('..') && !path.isAbsolute(rel));
};

/**
 * The servers to hand a new chat, in the shape the agent protocol takes.
 * @param {{id: string}} account
 * @param {string} cwd The chat's folder.
 * @param {{http?: boolean, sse?: boolean}} caps What the agent said it can connect to.
 * @param {string[]} native Sources the account's tool already reads by itself.
 * @param {{path?: string[], skipped?: string[], builtin?: object|null}} [opts] Where commands are
 *   looked for; `skipped` collects the servers left out because their command is missing; `builtin`
 *   is this chat's own entry for Faustian's server (none: the chat does not get it).
 */
function forSession(account, cwd, caps = {}, native = [], opts = {}) {
  const folders = [];
  for (let dir = cwd; dir && dir !== HOME && dir !== path.dirname(dir); dir = path.dirname(dir)) { folders.push(dir); }
  const picked = new Map();
  for (const s of all(folders)) {
    if (!s.enabled || picked.has(s.name) || native.includes(s.source)) { continue; }
    if (s.scope && !within(cwd, s.scope)) { continue; }
    if (!gets(s, account)) { continue; }
    if (s.source === 'builtin') { if (opts.builtin) { picked.set(s.name, opts.builtin); } continue; }
    if ((s.type === 'http' && !caps.http) || (s.type === 'sse' && !caps.sse) || (s.type === 'stdio' && !s.command) || (s.type !== 'stdio' && !s.url)) { continue; }
    if (!commandFound(s, cwd, opts.path)) { if (opts.skipped) { opts.skipped.push(s.name); } continue; }
    picked.set(s.name, entryOf(s));
  }
  return [...picked.values()];
}

/** A server as a chat is given it (ACP's `mcpServers`). */
function entryOf(s) {
  return s.type === 'stdio'
    ? { name: s.name, command: s.command, args: s.args, env: Object.entries(s.env).map(([name, value]) => ({ name, value })) }
    : { type: s.type, name: s.name, url: s.url, headers: Object.entries(s.headers).map(([name, value]) => ({ name, value })) };
}

/** Keeps a choice about a server: on or off, and which accounts get it (`null` for all). */
function choose(key, choice) {
  const data = load();
  data.choices[key] = { ...(data.choices[key] || {}), ...choice };
  save(data);
}

/**
 * Adds a server in Faustian, or replaces the one with the same name and folder.
 * @param {{name: string, type: string, command?: string, args?: string[], env?: object, url?: string, headers?: object, scope?: string|null}} server
 */
function add(server) {
  const data = load();
  const clean = {
    name: server.name, type: server.type, scope: server.scope || null,
    command: server.type === 'stdio' ? server.command || '' : '', args: server.type === 'stdio' ? server.args || [] : [],
    env: server.type === 'stdio' ? server.env || {} : {}, url: server.type !== 'stdio' ? server.url || '' : '', headers: server.type !== 'stdio' ? server.headers || {} : {},
  };
  data.servers = [...data.servers.filter((s) => !(s.name === clean.name && (s.scope || null) === clean.scope)), clean];
  save(data);
}

/** Removes a server added in Faustian and the choices made about it. */
function remove(key) {
  const data = load();
  data.servers = data.servers.filter((s) => keyOf({ ...s, source: 'faustian' }) !== key);
  delete data.choices[key];
  save(data);
}

module.exports = { all, forSession, gets, commandFound, choose, add, remove, parseToml, FILE, entryOf, setBuiltin };
