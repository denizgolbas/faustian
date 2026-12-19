// Chat items as text for a terminal: the items chat.read and chat.follow give (link/transcript.js),
// one or a few lines each. Colours are optional, so the same text can go to a file or a pipe.

const PLAIN = { bold: (s) => s, dim: (s) => s, green: (s) => s, red: (s) => s, yellow: (s) => s, cyan: (s) => s };
const ANSI = {
  bold: (s) => `\x1b[1m${s}\x1b[22m`,
  dim: (s) => `\x1b[2m${s}\x1b[22m`,
  green: (s) => `\x1b[32m${s}\x1b[39m`,
  red: (s) => `\x1b[31m${s}\x1b[39m`,
  yellow: (s) => `\x1b[33m${s}\x1b[39m`,
  cyan: (s) => `\x1b[36m${s}\x1b[39m`,
};

function painter(color) { return color ? ANSI : PLAIN; }

const indent = (text, by = '  ') => String(text || '').split('\n').map((l) => by + l).join('\n');

/** A tool call's status as a short word, coloured by how it went. */
function status(s, c) {
  if (s === 'completed') { return c.green('done'); }
  if (s === 'failed') { return c.red('failed'); }
  if (s === 'in_progress' || s === 'pending') { return c.yellow('running'); }
  return c.dim(String(s || ''));
}

/** An edit as `+12 −3 src/x.js`, the paths otherwise. */
function changes(item) {
  if (item.changes && item.changes.length) { return item.changes.map((x) => `+${x.added} −${x.removed} ${x.path}`); }
  return item.paths || [];
}

/** A permission card's options, as the CLI's allow, reject and decide take them. */
function options(item, c) {
  return (item.options || []).map((o) => `${c.dim(`[${o.id}]`)} ${o.label}${o.kind ? c.dim(` (${o.kind})`) : ''}`);
}

/** The first line of an item: everything but an agent's text, which streams after it. */
function item(i, { color = false, nickname = 'Agent' } = {}) {
  const c = painter(color);
  switch (i.kind) {
    case 'user': return `${c.cyan('›')} ${i.from ? c.dim(`[${i.from}] `) : ''}${i.text}`;
    case 'agent': return `${c.bold(nickname + ':')} ${i.text}`;
    case 'thought': return c.dim(`(thinking) ${i.text}`);
    case 'tool': {
      const lines = [`${c.dim('•')} ${i.title} ${c.dim('·')} ${status(i.status, c)}`];
      for (const x of changes(i)) { lines.push(c.dim(`  ${x}`)); }
      return lines.join('\n');
    }
    case 'permission': {
      const head = `${c.yellow('?')} ${c.bold(i.title || 'Permission')}${i.decision ? c.dim(` · ${typeof i.decision === 'string' ? i.decision : 'answered'}`) : c.yellow(' · waiting')}`;
      const lines = [head];
      if (i.detail) { lines.push(indent(i.detail)); }
      if (!i.decision) { lines.push(...options(i, c).map((o) => `  ${o}`)); lines.push(c.dim(`  card ${i.id}`)); }
      return lines.join('\n');
    }
    case 'plan': return [c.dim('Plan:'), ...(i.entries || []).map((e) => `  ${e}`)].join('\n');
    case 'subagent': return `${c.dim('↳')} ${i.title} ${c.dim('·')} ${status(i.state, c)}`;
    case 'compaction': return c.dim(`(conversation compacted: ${i.status})`);
    default: return c.dim(`(${i.text || i.kind})`);
  }
}

/** A chat's state in a word or two. */
function state(s, c = PLAIN) {
  switch (s) {
    case 'running': return c.yellow('working');
    case 'permission': return c.yellow('waiting for permission');
    case 'idle': return c.green('idle');
    case 'failed': return c.red('failed');
    default: return String(s || '');
  }
}

module.exports = { item, state, options, changes, painter };
