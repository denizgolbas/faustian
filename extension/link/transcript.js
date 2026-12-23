// A page of a chat's transcript for Faustian Link (chat.read): short text items, so a page fits
// in a model's context. Kept apart from the window code so it can be tested without the editor.

/** Text cut to `max` characters, with a note of how much was left out. */
function cut(text, max) {
  const s = String(text || '');
  return s.length > max ? `${s.slice(0, max)}… [${s.length - max} more characters]` : s;
}

/**
 * Lines added and removed by an edit, counted as a multiset of lines: close to what a diff shows,
 * without the cost of one, and without any of the text.
 */
function lineChanges(d) {
  const before = String(d.oldText || '').split('\n').filter((l, n, a) => l || n < a.length - 1);
  const after = String(d.newText || '').split('\n').filter((l, n, a) => l || n < a.length - 1);
  const left = new Map();
  for (const l of before) { left.set(l, (left.get(l) || 0) + 1); }
  let kept = 0;
  for (const l of after) { const n = left.get(l) || 0; if (n) { left.set(l, n - 1); kept++; } }
  return { path: d.path, added: after.length - kept, removed: before.length - kept };
}

/** One item of a chat in short text, at position `at`; shared by pages (chat.read) and following. */
function compact(i, at, max) {
  switch (i.kind) {
    case 'user': return { at, kind: 'user', text: cut(i.text, max), ...(i.label ? { from: i.label } : {}) };
    case 'agent': return { at, kind: 'agent', text: cut(i.text, max) };
    case 'thought': return { at, kind: 'thought', text: cut(i.text, Math.min(max, 500)) };
    case 'tool': {
      const paths = [...new Set([...(i.diffs || []).map((d) => d.path), ...(i.locations || []).map((l) => l.path)].filter(Boolean))];
      const changes = (i.diffs || []).filter((d) => d.path).map(lineChanges);
      return { at, kind: 'tool', title: cut(i.title, 300), toolKind: i.toolKind, status: i.status, ...(paths.length ? { paths } : {}), ...(changes.length ? { changes } : {}), ...(i.input ? { input: cut(i.input, 500) } : {}), ...(i.output ? { output: cut(i.output.split('\n').slice(0, 8).join('\n'), 800) } : {}) };
    }
    case 'permission': return { at, kind: 'permission', id: i.id, title: i.title, detail: cut(i.detail, max), ...(i.toolKind ? { toolKind: i.toolKind } : {}), options: (i.options || []).map((o) => ({ id: o.id, label: o.label, kind: o.kind })), decision: i.decision || null };
    case 'subagent': return { at, kind: 'subagent', title: i.title || i.agentType || '', state: i.state };
    case 'plan': return { at, kind: 'plan', entries: (i.entries || []).map((e) => `${e.done ? '[x]' : '[ ]'} ${e.text}`) };
    case 'compaction': return { at, kind: 'compaction', status: i.status };
    case 'mcp': return { at, kind: 'notice', text: `MCP servers not available: ${[...(i.failed || []), ...(i.auth || [])].map((x) => x.name).join(', ')}` };
    case 'signin': return { at, kind: 'notice', text: `MCP sign-in for ${i.server}: ${i.state}` };
    default: return { at, kind: 'notice', text: cut(i.text || i.kind, max) };
  }
}

/**
 * A page of a chat for Link: short text items, oldest first, ending before position `before`
 * (the end when not given). Diffs and long tool output are left out, so a page fits a model.
 */
function transcript(session, { before, limit, maxChars }) {
  const max = Number.isInteger(maxChars) ? maxChars : 2000;
  const all = session.items;
  const end = Number.isInteger(before) ? Math.min(before, all.length) : all.length;
  const start = Math.max(0, end - (Number.isInteger(limit) ? limit : 20));
  const items = all.slice(start, end).map((i, n) => compact(i, start + n, max));
  const open = [...all].reverse().find((i) => i.kind === 'permission' && !i.decision);
  return {
    nickname: session.nickname,
    state: session.state,
    items,
    total: all.length,
    nextBefore: start > 0 ? start : null,
    ...(open ? { permission: { id: open.id, title: open.title, detail: cut(open.detail, max), ...(open.toolKind ? { toolKind: open.toolKind } : {}), options: (open.options || []).map((o) => ({ id: o.id, label: o.label, kind: o.kind })) } } : {}),
  };
}

module.exports = { transcript, compact, cut };
