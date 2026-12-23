// The text protocols, for agents without the `faustian` MCP server: Faustian reads them at the end of
// a turn, as the jobs plan reads `OUTCOME:`.
//
// A planner ends its reply with a fenced block:
//
//   ```faustian-items
//   - Login page
//     Email and password sign-in on the web app.
//     - [ ] A wrong password shows an error under the field.
//     after: Auth API
//     - Form validation
//   - Auth API
//   ```
//
// `- Title` starts an item, indented lines under it are its description, `- [ ]` lines its
// acceptance criteria, `after:` its dependencies (titles in the same block, or item ids), and
// deeper `- Title` lines its children.
//
// A worker ends its reply with lines such as `ITEM: done: <summary>`, `ITEM: review: <note>`,
// `ITEM: ask: <question>`, `ITEM: flag: +risky -blocked`; a reviewer with `ITEM: finding: <severity>
// <file>:<line> <text>` and `ITEM: verdict: accept` or `ITEM: verdict: reopen: <comment>`.

/** The items of the last `faustian-items` block in `text`: `{ items, problems }`, or null when there is none. */
function itemsBlock(text) {
  const blocks = [...String(text || '').matchAll(/```faustian-items[^\n]*\n([\s\S]*?)```/g)];
  if (!blocks.length) { return null; }
  const problems = [];
  const roots = [];
  const stack = []; // { indent, item }
  const lines = blocks[blocks.length - 1][1].replace(/\t/g, '  ').split('\n');
  lines.forEach((line, n) => {
    if (!line.trim()) { return; }
    const indent = line.length - line.trimStart().length;
    const body = line.trim();
    // Lines that belong to an item are deeper than its `- `.
    while (stack.length && stack[stack.length - 1].indent >= indent) { stack.pop(); }
    const owner = stack.length ? stack[stack.length - 1].item : null;
    const crit = /^[-*]\s+\[([ xX])\]\s+(.+)$/.exec(body);
    if (crit) {
      if (!owner) { problems.push(`line ${n + 1}: a criterion outside an item`); return; }
      owner.criteria.push(crit[2].trim());
      return;
    }
    const size = /^size:\s*([sml])\s*$/i.exec(body);
    if (size) {
      if (!owner) { problems.push(`line ${n + 1}: size: outside an item`); return; }
      owner.size = size[1].toUpperCase();
      return;
    }
    const after = /^after:\s*(.*)$/i.exec(body);
    if (after) {
      if (!owner) { problems.push(`line ${n + 1}: after: outside an item`); return; }
      owner.after.push(...after[1].split(',').map((s) => s.trim()).filter(Boolean));
      return;
    }
    const start = /^[-*]\s+(.+)$/.exec(body);
    if (start) {
      const item = { title: start[1].trim().slice(0, 200), description: '', criteria: [], after: [], children: [] };
      if (owner) { owner.children.push(item); } else { roots.push(item); }
      stack.push({ indent, item });
      return;
    }
    if (!owner) { problems.push(`line ${n + 1}: text outside an item`); return; }
    owner.description = owner.description ? `${owner.description}\n${body}` : body;
  });
  return { items: roots, problems };
}

/** The `ITEM:` lines at the end of a reply: `[{ kind, ... }]`; malformed ones come back as problems. */
function itemLines(text) {
  const actions = [];
  const problems = [];
  const lines = String(text || '').trimEnd().split('\n');
  // Only the closing lines count, so an agent quoting the protocol mid-reply does not trigger it.
  let i = lines.length - 1;
  while (i >= 0 && (!lines[i].trim() || /^\s*ITEM:/.test(lines[i]))) { i--; }
  for (const raw of lines.slice(i + 1)) {
    const line = raw.trim().replace(/^ITEM:\s*/, '');
    if (!raw.trim()) { continue; }
    const m = /^(done|review|ask|flag|finding|verdict)\s*:\s*(.*)$/i.exec(line);
    if (!m) { problems.push(`not understood: ITEM: ${line.slice(0, 60)}`); continue; }
    const kind = m[1].toLowerCase();
    const rest = m[2].trim();
    if (kind === 'flag') {
      const add = [], remove = [];
      for (const word of rest.split(/[\s,]+/).filter(Boolean)) {
        if (word.startsWith('-')) { remove.push(word.slice(1)); } else { add.push(word.replace(/^\+/, '')); }
      }
      if (!add.length && !remove.length) { problems.push('ITEM: flag: without flags'); continue; }
      actions.push({ kind, add: add.filter(Boolean), remove: remove.filter(Boolean) });
      continue;
    }
    if (kind === 'finding') {
      const f = /^(\w+)\s+(\S+?)(?::(\d+))?\s+(.+)$/.exec(rest);
      if (!f) { problems.push(`ITEM: finding: needs a severity, a file and text: ${rest.slice(0, 60)}`); continue; }
      actions.push({ kind, severity: f[1].toLowerCase(), file: f[2], line: f[3] ? Number(f[3]) : null, text: f[4] });
      continue;
    }
    if (kind === 'verdict') {
      const v = /^(accept|reopen)\s*(?::\s*(.*))?$/i.exec(rest);
      if (!v) { problems.push(`ITEM: verdict: must be accept or reopen: ${rest.slice(0, 60)}`); continue; }
      actions.push({ kind, verdict: v[1].toLowerCase(), comment: (v[2] || '').trim() });
      continue;
    }
    if (!rest && kind !== 'review') { problems.push(`ITEM: ${kind}: needs text`); continue; }
    actions.push({ kind, text: rest });
  }
  return { actions, problems };
}

module.exports = { itemsBlock, itemLines };
