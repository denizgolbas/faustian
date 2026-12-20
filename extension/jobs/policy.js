// A job's permission rules: what its agent may do without asking (see "Unattended safety" in
// docs/plans/jobs.md). The runner asks `decide` for every permission card the agent raises, before
// the card is shown; it sees what the card shows: the ACP tool call's kind, title, locations and
// raw input.
//
// Rules are `kind` or `kind:pattern`:
//   read, search, think, fetch, other     the kind, anything
//   read:inside                           reads of paths inside the job's folder only
//   edit:inside, delete:inside, move:inside  only paths inside the folder, after `..` and links
//   edit, delete, move                    any path
//   execute:<glob>                        a command matching the glob; never one with shell operators
//   execute-raw:<glob>                    the whole command text, operators and all
//   fetch:<host>                          a fetch of that host (a glob: *.example.com)
//   mcp:<server>, mcp:<server>/<tool>     an MCP tool call
// `deny` wins over `allow`; anything matching neither is "unlisted" and follows `otherwise`.
const fs = require('fs');
const path = require('path');
const platform = require('../platform');

const KINDS = new Set(['read', 'edit', 'delete', 'move', 'search', 'execute', 'think', 'fetch', 'other']);
/** What makes one command several: such a command never matches an `execute:` rule. */
const SHELL_OPERATORS = /[;&|`<>\n\r]|\$\(|\$\{/;
const PATH_KEYS = ['file_path', 'filePath', 'path', 'Path', 'notebook_path', 'source', 'destination', 'target', 'AbsolutePath', 'TargetFile'];
const COMMAND_KEYS = ['command', 'Command', 'CommandLine', 'cmd'];

/** A glob (`*` any text, `?` one character) as a whole-text regular expression. */
function globRe(glob) {
  const body = String(glob).split('').map((c) => (c === '*' ? '[\\s\\S]*' : c === '?' ? '[\\s\\S]' : c.replace(/[.+^${}()|[\]\\]/g, '\\$&'))).join('');
  return new RegExp(`^${body}$`);
}

/** Whether a command matches an `execute` glob; "git log *" also takes "git log" alone. */
function commandMatches(glob, command) {
  const text = String(command).trim().replace(/\s+/g, ' ');
  const g = String(glob).trim().replace(/\s+/g, ' ');
  if (globRe(g).test(text)) { return true; }
  return g.endsWith(' *') && text === g.slice(0, -2);
}

/** The command of a tool call, as one line of text; '' when it has none. */
function commandOf(call) {
  const raw = call.rawInput || {};
  for (const k of COMMAND_KEYS) {
    const v = raw[k];
    if (typeof v === 'string') { return v; }
    if (Array.isArray(v) && v.every((x) => typeof x === 'string')) {
      // Codex sends ["bash", "-lc", "<script>"]: the script is the command.
      if (v.length === 3 && /(^|\/)(ba|z)?sh$/.test(v[0]) && /^-l?c$/.test(v[1])) { return v[2]; }
      return v.join(' ');
    }
  }
  return '';
}

/** The real path of `p`, following links as far as the path exists. */
function realish(p) {
  let head = p;
  const tail = [];
  for (;;) {
    try { return path.join(fs.realpathSync(head), ...tail.reverse()); } catch { /* go up */ }
    const up = path.dirname(head);
    if (up === head) { return p; }
    tail.push(path.basename(head));
    head = up;
  }
}

/** Every path a tool call names: its locations and the usual input fields, made absolute. */
function pathsOf(call, folder) {
  const raw = call.rawInput || {};
  const list = [...(call.locations || []).map((l) => l && l.path), ...PATH_KEYS.map((k) => raw[k])].filter((p) => typeof p === 'string' && p);
  return [...new Set(list.map((p) => path.resolve(folder, platform.expandHome(p))))];
}

/** Whether every path of the call lies inside the folder, links resolved; false when it names none. */
function allInside(call, folder) {
  const paths = pathsOf(call, folder);
  if (!paths.length) { return false; }
  const root = realish(path.resolve(folder));
  return paths.every((p) => platform.isInside(realish(p), root));
}

function hostOf(call) {
  const raw = call.rawInput || {};
  const url = [raw.url, raw.Url, raw.uri].find((v) => typeof v === 'string');
  if (!url) { return ''; }
  try { return new URL(url).hostname.toLowerCase(); } catch { return ''; }
}

/** An MCP call's server and tool (`mcp__server__tool`, as Claude names them), or null. */
function mcpOf(call) {
  const meta = call._meta && call._meta.claudeCode;
  const name = String((meta && meta.toolName) || call.name || '');
  const m = /^mcp__(.+?)__(.+)$/.exec(name);
  return m ? { server: m[1], tool: m[2] } : null;
}

/** The ACP kind of a call; an MCP tool counts as `mcp`. */
function kindOf(call) {
  if (mcpOf(call)) { return 'mcp'; }
  return KINDS.has(call.kind) ? call.kind : 'other';
}

/** Whether one rule covers the call. */
function ruleMatches(rule, call, folder) {
  const at = rule.indexOf(':');
  const kind = at < 0 ? rule : rule.slice(0, at);
  const arg = at < 0 ? null : rule.slice(at + 1);
  const callKind = kindOf(call);
  if (kind === 'mcp') {
    const m = mcpOf(call);
    if (!m || arg === null) { return false; }
    const [server, tool] = arg.split('/');
    return globRe(server).test(m.server) && (tool === undefined || globRe(tool).test(m.tool));
  }
  if (kind === 'execute-raw') { return callKind === 'execute' && arg !== null && globRe(arg).test(commandOf(call).trim()); }
  if (kind !== callKind) { return false; }
  if (arg === null) { return true; }
  if (kind === 'execute') {
    const command = commandOf(call);
    return !!command && !SHELL_OPERATORS.test(command) && commandMatches(arg, command);
  }
  if (arg === 'inside') { return allInside(call, folder); }
  if (kind === 'fetch') { const host = hostOf(call); return !!host && globRe(arg.toLowerCase()).test(host); }
  return false;
}

/**
 * What the job's rules say of a tool call: `allow`, `deny`, or `unlisted` (then `otherwise` applies),
 * with the rule that decided.
 * @param {{allow?: string[], deny?: string[]}} permissions
 * @param {object} call the ACP toolCall of a permission request
 * @param {string} folder the job's folder
 */
function decide(permissions, call, folder) {
  const c = call || {};
  for (const rule of permissions.deny || []) { if (ruleMatches(rule, c, folder)) { return { verdict: 'deny', rule }; } }
  for (const rule of permissions.allow || []) { if (ruleMatches(rule, c, folder)) { return { verdict: 'allow', rule }; } }
  return { verdict: 'unlisted', rule: null };
}

/** Whether a job's rules let it change things (for the one-writer-per-folder limit, and plan mode hints). */
function writes(job) {
  if (job.autoApprove) { return true; }
  return (job.permissions.allow || []).some((r) => /^(edit|delete|move|execute|execute-raw)(:|$)/.test(r)) || (job.permissions.otherwise || 'ask') === 'ask';
}

/** A short description of a call for the record and notices: its kind and command or path, no content. */
function summary(call, folder) {
  const c = call || {};
  const what = commandOf(c) || pathsOf(c, folder)[0] || hostOf(c) || (mcpOf(c) ? `${mcpOf(c).server}/${mcpOf(c).tool}` : '') || c.title || '';
  return `${kindOf(c)}${what ? `: ${String(what).slice(0, 200)}` : ''}`;
}

module.exports = { decide, ruleMatches, commandOf, commandMatches, pathsOf, allInside, kindOf, writes, summary, SHELL_OPERATORS };
