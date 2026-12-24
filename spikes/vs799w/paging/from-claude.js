#!/usr/bin/env node
// Turns a Claude Code session file (~/.claude/projects/…/<session>.jsonl) into the items v2's
// session.js would hold for that chat (user, agent, thought, tool with diffs and output, plan,
// subagent), the way the claude-agent-acp adapter reports them. The result stays on this computer
// (it is the owner's real chat): the benchmark reads it, and only sizes and timings are written
// to the repository (chat-shape.json via shape.js).
//
//   node from-claude.js <session.jsonl> <out.json>
//
// Approximations (said in RAPOR.md): consecutive text of one kind joins one item as v2's
// appendChunk does; TodoWrite updates one plan item; a Task/Agent call is a subagent item with
// its prompt, its report and its own tool calls (read from <session>/subagents/agent-<id>.jsonl,
// as v2 nests a subagent's tool calls inside its item); permission cards and notices are not in
// the session file and are left out.
'use strict';
const fs = require('fs');
const crypto = require('crypto');

const [src, out] = process.argv.slice(2);
if (!src || !out) { console.error('usage: from-claude.js <session.jsonl> <out.json>'); process.exit(2); }

const items = [];
const byToolId = new Map();
let plan = null;
let t0 = 0;
let into = items;
const add = (time, fields) => { const it = { id: crypto.randomUUID(), time, ...fields }; into.push(it); return it; };
const textOf = (c) => (typeof c === 'string' ? c : Array.isArray(c) ? c.map((b) => (b && b.type === 'text' ? b.text : '')).join('\n') : '');

function chunk(kind, text, time) {
  if (!text) { return; }
  const last = items[items.length - 1];
  if (last && last.kind === kind) { last.text += text; return; }
  add(time, { kind, text });
}

/** The ACP tool call the adapter makes of a Claude Code tool use (claude-agent-acp toolInfoFromToolUse). */
function toolItem(b, time) {
  const i = b.input || {};
  const name = b.name || '';
  const base = { kind: 'tool', toolId: b.id, title: name, toolKind: 'other', status: 'pending', name, diffs: [], locations: [], output: '', input: '', note: '' };
  const file = i.file_path || i.path || i.notebook_path || '';
  switch (name) {
    case 'Bash': Object.assign(base, { toolKind: 'execute', title: String(i.command || '').slice(0, 200), input: i.command || '', note: i.description || '' }); break;
    case 'Read': Object.assign(base, { toolKind: 'read', title: `Read ${file}`, locations: file ? [{ path: file, line: i.offset || null }] : [], input: file }); break;
    case 'Edit': Object.assign(base, { toolKind: 'edit', title: `Edit ${file}`, diffs: [{ path: file, oldText: i.old_string || '', newText: i.new_string || '' }], locations: file ? [{ path: file, line: null }] : [], input: file }); break;
    case 'MultiEdit': Object.assign(base, { toolKind: 'edit', title: `Edit ${file}`, diffs: (i.edits || []).map((e) => ({ path: file, oldText: e.old_string || '', newText: e.new_string || '' })), input: file }); break;
    case 'Write': Object.assign(base, { toolKind: 'edit', title: `Write ${file}`, diffs: [{ path: file, oldText: '', newText: i.content || '' }], locations: file ? [{ path: file, line: null }] : [], input: file }); break;
    case 'Grep': case 'Glob': Object.assign(base, { toolKind: 'search', title: `${name} ${i.pattern || ''}`, input: i.pattern || '' }); break;
    case 'WebFetch': case 'WebSearch': Object.assign(base, { toolKind: 'fetch', title: i.url || i.query || name, input: i.url || i.query || '' }); break;
    default: Object.assign(base, { title: name.replace(/^mcp__/, '').replace(/__/g, ' '), input: JSON.stringify(i).slice(0, 2000) });
  }
  return add(time, base);
}

const agents = new Map();
function read(file, nested) {
for (const line of fs.readFileSync(file, 'utf8').split('\n')) {
  if (!line) { continue; }
  let d;
  try { d = JSON.parse(line); } catch { continue; }
  if (d.type !== 'user' && d.type !== 'assistant') { continue; }
  if ((d.isSidechain && !nested) || d.isMeta) { continue; }
  const time = Date.parse(d.timestamp) || (t0 += 1000);
  const content = d.message && d.message.content;
  if (d.type === 'user') {
    if (typeof content === 'string') {
      if (!nested && !content.startsWith('<command-') && !content.startsWith('<local-command')) { add(time, { kind: 'user', text: content, label: null }); }
      continue;
    }
    for (const b of content || []) {
      if (b.type === 'text' && !nested) { if (!b.text.startsWith('<command-') && !b.text.startsWith('<system-reminder>')) { add(time, { kind: 'user', text: b.text, label: null }); } }
      if (b.type === 'tool_result') {
        const t = byToolId.get(b.tool_use_id);
        if (!t) { continue; }
        t.status = b.is_error ? 'failed' : 'completed';
        if (t.kind === 'subagent') {
          t.state = 'completed';
          t.report = textOf(b.content);
          if (d.toolUseResult && d.toolUseResult.agentId) { agents.set(t, d.toolUseResult.agentId); }
          continue;
        }
        // The adapter shows output for every tool but an edit (its diff is the output).
        if (t.toolKind !== 'edit') { t.output = textOf(b.content); }
      }
    }
    continue;
  }
  for (const b of content || []) {
    if (b.type === 'text' && !nested) { chunk('agent', b.text, time); }
    if (b.type === 'thinking' && !nested) { chunk('thought', b.thinking || '', time); }
    if (b.type === 'tool_use') {
      if (nested) { byToolId.set(b.id, toolItem(b, time)); continue; }
      if (b.name === 'TodoWrite') {
        const entries = ((b.input || {}).todos || []).map((e) => ({ text: e.content || '', done: e.status === 'completed' }));
        if (plan) { plan.entries = entries; } else { plan = add(time, { kind: 'plan', entries }); }
        continue;
      }
      if (b.name === 'Task' || b.name === 'Agent') {
        const i = b.input || {};
        byToolId.set(b.id, add(time, { kind: 'subagent', subId: b.id, title: i.description || '', agentType: i.subagent_type || '', state: 'running', stopReason: null, prompt: i.prompt || '', report: '', tools: [] }));
        continue;
      }
      byToolId.set(b.id, toolItem(b, time));
    }
  }
}

}
read(src, false);
const dir = src.replace(/\.jsonl$/, '');
let nestedTools = 0;
for (const [sub, agentId] of agents) {
  const file = `${dir}/subagents/agent-${agentId}.jsonl`;
  if (!fs.existsSync(file)) { continue; }
  into = sub.tools;
  read(file, true);
  nestedTools += sub.tools.length;
}
into = items;
console.log(`${agents.size} subagents with ${nestedTools} nested tool calls`);
fs.writeFileSync(out, JSON.stringify({ meta: { nickname: 'Benchmark', state: 'idle' }, items }));
const kinds = {};
for (const i of items) { kinds[i.kind] = (kinds[i.kind] || 0) + 1; }
console.log(`${items.length} items, ${(Buffer.byteLength(JSON.stringify(items)) / 1048576).toFixed(2)} MB as JSON`, kinds);
