// Prototype of the v3 hub's transcript store (plan/05-deep §3.7.1): per chat, the items in light
// form in memory, the bodies (tool output, diffs, long text) apart, and the paging ops
// chat.subscribe / chat.page / chat.body plus deltas. The shapes are schema/chat-items.json's
// (items-ui 2); results are checked with the generated validators (schema/gen/proto.js).
//
// Here the bodies stay in the full items in memory (a stand-in for the LRU + body files of the
// plan); what is measured is what a reader is sent, and the hub's work to make it.
'use strict';
const path = require('path');
const proto = require(path.join(__dirname, '..', '..', '..', 'schema', 'gen', 'proto.js'));

const TEXT_MAX = 16384; // chat-items.json x-light.textMax
const HEAD_CHARS = 2048; // x-light.outputHeadBytes (UTF-16 units here)
const HEAD_LINES = 8; // x-light.outputHeadLines
/** Light subagent: only its last few tool calls; the rest come with chat.body part "tools". */
const SUB_TOOLS = 3;

/** Lines added and removed (v2 link/transcript.js lineChanges): no diff is run, no text is kept. */
function lineChanges(d) {
  const before = String(d.oldText || '').split('\n').filter((l, n, a) => l || n < a.length - 1);
  const after = String(d.newText || '').split('\n').filter((l, n, a) => l || n < a.length - 1);
  const left = new Map();
  for (const l of before) { left.set(l, (left.get(l) || 0) + 1); }
  let kept = 0;
  for (const l of after) { const k = left.get(l) || 0; if (k) { left.set(l, k - 1); kept++; } }
  return { path: d.path || '', added: after.length - kept, removed: before.length - kept, bytes: String(d.oldText || '').length + String(d.newText || '').length };
}

function head(text) {
  let s = text.slice(0, HEAD_CHARS);
  let at = -1;
  for (let i = 0; i < HEAD_LINES; i++) { at = s.indexOf('\n', at + 1); if (at < 0) { break; } }
  if (at >= 0) { s = s.slice(0, at); }
  return s;
}

/** A tool call in light form: no diffs or output, their size and a head instead. */
function lightTool(t) {
  const { diffs, output, rawInput, rawOutput, ...rest } = t;
  const out = { ...rest };
  const o = String(output || '');
  if (o) { out.outputHead = head(o); out.outputBytes = o.length; }
  if (Array.isArray(diffs) && diffs.length) { out.diffStat = diffs.map(lineChanges); }
  if (typeof out.input === 'string' && out.input.length > TEXT_MAX) { out.input = out.input.slice(0, HEAD_CHARS); out.inputBytes = t.input.length; }
  return out;
}

/** An item in light form (chat-items.json: "light = all fields except …"). */
function light(item, opts = {}) {
  switch (item.kind) {
    case 'tool': return lightTool(item);
    case 'user':
    case 'agent':
    case 'thought': {
      const text = String(item.text || '');
      return text.length > TEXT_MAX ? { ...item, text: text.slice(-TEXT_MAX), textBytes: text.length } : item;
    }
    case 'subagent': {
      const tools = item.tools || [];
      const keep = opts.allSubTools ? tools : tools.slice(-SUB_TOOLS);
      const out = { ...item, tools: keep.map(lightTool) };
      if (keep.length < tools.length) { out.toolsTotal = tools.length; }
      for (const k of ['prompt', 'report']) {
        if (typeof out[k] === 'string' && out[k].length > TEXT_MAX) { out[`${k}Bytes`] = out[k].length; out[k] = out[k].slice(0, TEXT_MAX); }
      }
      return out;
    }
    default: return item;
  }
}

class Transcript {
  /** `snap`: a v2 window's `full` answer ({meta, order, items}) or {meta, items}. */
  constructor(chat, snap, opts = {}) {
    this.chat = chat;
    this.epoch = 1;
    this.seq = 0;
    this.meta = snap.meta || {};
    this.full = [];
    this.rev = [];
    this.lightCache = [];
    this.opts = opts;
    this.subs = new Map();
    for (const it of snap.items || []) { this.push(it); }
  }

  push(it) {
    const n = this.full.length;
    this.full.push(it);
    this.rev.push(0);
    this.lightCache.push(null);
    return n;
  }

  /** The item `n` as a reader gets it, with n and rev. */
  item(n, form) {
    if (form === 'full') { return { ...this.full[n], n, rev: this.rev[n] }; }
    if (!this.lightCache[n]) { this.lightCache[n] = { ...light(this.full[n], this.opts), n, rev: this.rev[n] }; }
    return this.lightCache[n];
  }

  openCards() {
    const out = [];
    for (let n = 0; n < this.full.length; n++) {
      const it = this.full[n];
      if (it.kind === 'permission' && !it.decision && it.state !== 'cancelled') { out.push(n); }
    }
    return out;
  }

  pageOf(first, end, form) {
    const items = [];
    for (let n = first; n < end; n++) { items.push(this.item(n, form)); }
    const page = { chat: this.chat, epoch: this.epoch, seq: this.seq, total: this.full.length, first, items, meta: this.meta, openCards: this.openCards(), form };
    if (first > 0) { page.nextBefore = first; }
    return page;
  }

  /** chat.subscribe: the last `tail` items and a subscription. */
  subscribe(args = {}) {
    const e = proto.checkArgs('chat.subscribe', { chat: this.chat, ...args });
    if (e) { throw new Error(e); }
    const tail = Number.isInteger(args.tail) ? args.tail : 50;
    const form = args.form || 'light';
    const sub = `s${this.subs.size + 1}`;
    this.subs.set(sub, { seen: this.full.length - tail });
    const page = this.pageOf(Math.max(0, this.full.length - tail), this.full.length, form);
    page.sub = sub;
    return page;
  }

  /** chat.page: before / after / around n. */
  page(args = {}) {
    const e = proto.checkArgs('chat.page', { chat: this.chat, ...args });
    if (e) { throw new Error(e); }
    const limit = args.limit || 100;
    const form = args.form || 'light';
    let first;
    let end;
    if (Number.isInteger(args.before)) { end = Math.min(args.before, this.full.length); first = Math.max(0, end - limit); } else if (Number.isInteger(args.after)) { first = Math.min(args.after + 1, this.full.length); end = Math.min(this.full.length, first + limit); } else { const at = Number.isInteger(args.around) ? args.around : this.full.length; first = Math.max(0, at - Math.floor(limit / 2)); end = Math.min(this.full.length, first + limit); }
    return this.pageOf(first, end, form);
  }

  /** chat.body: a field a light item leaves out. */
  body(args = {}) {
    const e = proto.checkArgs('chat.body', { chat: this.chat, ...args });
    if (e) { throw new Error(e); }
    const it = this.full[args.n];
    if (!it) { throw new Error('NOT_FOUND item'); }
    let text = '';
    const m = /^diff:(\d+)$/.exec(args.part);
    if (m) {
      const d = (it.diffs || [])[Number(m[1])];
      if (!d) { throw new Error('NOT_FOUND diff'); }
      return { path: d.path, oldText: d.oldText, newText: d.newText, total: d.oldText.length + d.newText.length, truncated: false };
    }
    if (args.part === 'output') { text = String(it.output || ''); } else if (args.part === 'input') { text = String(it.input || ''); } else if (args.part === 'text') { text = String(it.text || ''); } else if (args.part === 'tools') { text = JSON.stringify((it.tools || []).map(lightTool)); } else { throw new Error('BAD_ARGS part'); }
    const from = args.range ? args.range.from : 0;
    const to = args.range ? Math.min(args.range.to, text.length) : text.length;
    return { text: text.slice(from, to), total: text.length, truncated: to < text.length };
  }

  /** Text streamed into item n's field: the delta op a subscriber gets (plan §3.7.3). */
  appendText(n, field, add) {
    const it = this.full[n];
    const at = String(it[field] || '').length;
    it[field] = String(it[field] || '') + add;
    this.rev[n]++;
    this.lightCache[n] = null;
    this.seq++;
    return { chat: this.chat, epoch: this.epoch, total: this.full.length, ops: [{ op: 'text', n, field, at, add }] };
  }
}

module.exports = { Transcript, light, lightTool, lineChanges, TEXT_MAX, SUB_TOOLS };
