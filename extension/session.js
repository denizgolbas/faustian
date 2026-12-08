// One open session with an agent: the process, the transcript and the state. Whatever the agent is
// (Claude, Codex, Gemini), it produces the same data shape, so the chat screen is identical for all.
const fs = require('fs');
const path = require('path');
const crypto = require('crypto');
const { ACPConnection } = require('./acp');
const { t } = require('./i18n');

const INPUT_KEYS = ['command', 'file_path', 'path', 'pattern', 'query', 'url', 'prompt'];
const PERMISSION_LABELS = { allow_once: 'allowOnce', allow_always: 'allowAlways', reject_once: 'rejectOnce', reject_always: 'rejectAlways' };
const STOP_TEXTS = { cancelled: 'stopCancelled', max_tokens: 'stopMaxTokens', max_turn_requests: 'stopMaxTurns', refusal: 'stopRefusal' };

class AgentSession {
  /**
   * @param {{account: object, nickname: string, cwd: string, command: {executable: string, args: string[], env: object}}} spec
   */
  constructor({ account, nickname, cwd, command }) {
    this.id = crypto.randomUUID();
    this.account = account;
    this.nickname = nickname;
    this.cwd = cwd;
    /** starting | idle | running | permission | failed | ended */
    this.state = 'starting';
    this.items = [];
    this.options = [];
    this.commands = [];
    /** Messages waiting for the agent to become idle: `{text, label, onDone}`. */
    this.queued = [];
    /** Other open agents this one can message: `{id, nickname, tool, label}`. Set by the extension. */
    this.peers = [];
    /** Session title reported by the agent, if it reports one. */
    this.title = '';
    /** Text to put in front of the next prompt (e.g. who this agent was just connected to). */
    this.preface = '';
    /** Called with the agent's text reply whenever a turn ends. @type {(reply: string) => void} */
    this.onTurnEnd = () => {};
    this.usage = null;
    this.sessionId = '';
    this.waiters = new Map();
    this.dirty = new Set();
    /** Called whenever something changes (to refresh the screen). @type {() => void} */
    this.onChange = () => {};
    this.connection = new ACPConnection(command.executable, command.args, command.env, cwd);
    this.connection.onNotification = (method, params) => this.handleNotification(method, params);
    this.connection.onRequest = (method, params) => this.handleRequest(method, params);
    this.connection.onExit = (code, stderr) => this.exited(code, stderr);
  }

  /** Starts the process, performs the handshake and opens a session; sends `prompt` if given. */
  async start(prompt) {
    try {
      this.connection.start();
      await this.connection.request('initialize', {
        protocolVersion: 1,
        clientCapabilities: { fs: { readTextFile: true, writeTextFile: true } },
        clientInfo: { name: 'faustian', title: 'Faustian', version: '0.1.0' },
      });
      const session = await this.connection.request('session/new', { cwd: this.cwd, mcpServers: [] });
      this.sessionId = session.sessionId || '';
      this.options = parseOptions(session.configOptions);
      this.setState('idle');
      if (prompt) { this.send(prompt); } else { this.sendNextQueued(); }
    } catch (err) {
      this.setState('failed');
      this.append({ kind: 'notice', text: t('startFailed', err.message) });
    }
  }

  /**
   * Sends a message to the agent; while the agent is busy the message is queued.
   * @param {string} text
   * @param {{label?: string, onDone?: (reply: string) => void}} [opts] `label` is shown above the
   *   message (who it came from); `onDone` receives the agent's text reply when the turn ends.
   */
  send(text, opts = {}) {
    if (this.state !== 'idle') {
      if (['running', 'permission', 'starting'].includes(this.state)) {
        this.queued.push({ text, ...opts });
        this.onChange();
      }
      return;
    }
    const start = this.items.length;
    this.append({ kind: 'user', text, label: opts.label || null });
    this.setState('running');
    const finish = () => {
      const reply = this.items.slice(start).filter((i) => i.kind === 'agent').map((i) => i.text).join('\n\n').trim();
      if (opts.onDone) { opts.onDone(reply); }
      this.onTurnEnd(reply);
    };
    // The preface reaches the agent but is not shown as part of the user's message.
    const prompt = this.preface ? `${this.preface}\n\n${text}` : text;
    this.preface = '';
    this.connection.request('session/prompt', { sessionId: this.sessionId, prompt: [{ type: 'text', text: prompt }] }).then(
      (result) => {
        const reason = result.stopReason || 'end_turn';
        if (reason !== 'end_turn') { this.append({ kind: 'notice', text: STOP_TEXTS[reason] ? t(STOP_TEXTS[reason]) : t('stopOther', reason) }); }
        if (this.state !== 'ended') { this.setState('idle'); }
        finish();
        this.sendNextQueued();
      },
      (err) => {
        if (this.state === 'ended') { return; }
        this.append({ kind: 'notice', text: t('error', err.message) });
        this.setState('idle');
        finish();
      },
    );
  }

  sendNextQueued() {
    if (this.state !== 'idle' || !this.queued.length) { return; }
    const { text, ...opts } = this.queued.shift();
    this.send(text, opts);
  }

  /** Adds a message to the transcript without sending it to this agent (a record of something sent elsewhere). */
  note(text, label) {
    this.append({ kind: 'user', text, label });
  }

  /** Stops the running turn and cancels pending permission requests. */
  cancel() {
    this.connection.notify('session/cancel', { sessionId: this.sessionId });
    for (const resolve of this.waiters.values()) { resolve(null); }
    this.waiters.clear();
  }

  close() {
    this.cancel();
    this.state = 'ended';
    this.connection.stop();
  }

  /** Passes the choice made on a permission card to the agent. */
  decide(itemId, optionId) {
    const item = this.items.find((i) => i.id === itemId);
    if (!item || item.kind !== 'permission') { return; }
    const option = item.options.find((o) => o.id === optionId);
    item.decision = option ? option.label : optionId;
    this.touch(item);
    const resolve = this.waiters.get(itemId);
    this.waiters.delete(itemId);
    if (resolve) { resolve(optionId); }
    if (!this.waiters.size && this.state === 'permission') { this.setState('running'); }
  }

  /** Changes one of the agent's settings (model, effort, mode). */
  async setOption(configId, value) {
    try {
      const result = await this.connection.request('session/set_config_option', { sessionId: this.sessionId, configId, value });
      this.options = parseOptions(result.configOptions);
      this.onChange();
    } catch { /* the agent rejected the setting; the current value stays */ }
  }

  // ---- From the agent ----

  handleNotification(method, params) {
    if (method !== 'session/update' || !params.update) { return; }
    const u = params.update;
    switch (u.sessionUpdate) {
      case 'agent_message_chunk': this.appendChunk('agent', textOf(u.content)); break;
      case 'agent_thought_chunk': this.appendChunk('thought', textOf(u.content)); break;
      case 'tool_call':
      case 'tool_call_update': this.mergeTool(u); break;
      case 'plan': {
        const entries = (u.entries || []).map((e) => ({ text: e.content || '', done: e.status === 'completed' }));
        const last = [...this.items].reverse().find((i) => i.kind === 'plan');
        if (last) { last.entries = entries; this.touch(last); } else { this.append({ kind: 'plan', entries }); }
        break;
      }
      case 'available_commands_update':
        this.commands = (u.availableCommands || []).map((c) => ({ name: c.name, description: c.description || '' }));
        this.onChange();
        break;
      case 'config_option_update':
        this.options = parseOptions(u.configOptions);
        this.onChange();
        break;
      case 'session_info_update':
        if (typeof u.title === 'string' && u.title.trim()) { this.title = u.title.trim(); this.onChange(); }
        break;
      case 'usage_update':
        if (typeof u.used === 'number' && typeof u.size === 'number') { this.usage = { used: u.used, size: u.size }; this.onChange(); }
        break;
      default:
    }
  }

  async handleRequest(method, params) {
    switch (method) {
      case 'session/request_permission':
        return this.permission(params);
      case 'fs/read_text_file': {
        let text = fs.readFileSync(params.path, 'utf8');
        if (params.line || params.limit) {
          const lines = text.split('\n');
          const start = Math.max((params.line || 1) - 1, 0);
          text = lines.slice(start, start + (params.limit || lines.length)).join('\n');
        }
        return { content: text };
      }
      case 'fs/write_text_file':
        fs.mkdirSync(path.dirname(params.path), { recursive: true });
        fs.writeFileSync(params.path, params.content, 'utf8');
        return {};
      default:
        return undefined;
    }
  }

  /** Adds the permission request to the transcript as a card and waits for the user's choice. */
  permission(params) {
    const call = params.toolCall || {};
    const raw = call.rawInput || {};
    const options = (params.options || []).map((o) => ({ id: o.optionId, name: o.name, kind: o.kind }));
    // Use the translated label when the kind is unambiguous; otherwise keep the agent's own wording.
    for (const o of options) { o.label = options.filter((x) => x.kind === o.kind).length === 1 && PERMISSION_LABELS[o.kind] ? t(PERMISSION_LABELS[o.kind]) : o.name; }
    const item = this.append({
      kind: 'permission',
      title: call.title || '',
      detail: INPUT_KEYS.map((k) => raw[k]).find((v) => typeof v === 'string') || '',
      options,
      decision: null,
    });
    this.setState('permission');
    return new Promise((resolve) => {
      this.waiters.set(item.id, (chosen) => resolve(chosen ? { outcome: { outcome: 'selected', optionId: chosen } } : { outcome: { outcome: 'cancelled' } }));
    });
  }

  /** Finds the tool call in the transcript or adds it, then overwrites the fields that arrived. */
  mergeTool(u) {
    if (!u.toolCallId) { return; }
    let tool = this.items.find((i) => i.kind === 'tool' && i.toolId === u.toolCallId);
    if (!tool) { tool = this.append({ kind: 'tool', toolId: u.toolCallId, title: '', toolKind: 'other', status: 'pending', diffs: [], locations: [], output: '', input: '', note: '' }); }
    if (typeof u.title === 'string') { tool.title = u.title; }
    if (typeof u.kind === 'string') { tool.toolKind = u.kind; }
    if (typeof u.status === 'string') { tool.status = u.status; }
    if (Array.isArray(u.locations)) { tool.locations = u.locations.filter((l) => l.path).map((l) => ({ path: l.path, line: l.line || null })); }
    if (u.rawInput && typeof u.rawInput === 'object') {
      const input = INPUT_KEYS.map((k) => u.rawInput[k]).find((v) => typeof v === 'string');
      if (input) { tool.input = input; }
      if (typeof u.rawInput.description === 'string') { tool.note = u.rawInput.description; }
    }
    if (Array.isArray(u.content)) {
      tool.diffs = u.content.filter((c) => c.type === 'diff').map((c) => ({ path: c.path || '', oldText: c.oldText || '', newText: c.newText || '' }));
      tool.output = u.content.filter((c) => c.type === 'content').map((c) => textOf(c.content)).join('\n');
    }
    this.touch(tool);
  }

  /** Appends streamed text to the last agent/thought item, or opens a new item if the kind differs. */
  appendChunk(kind, text) {
    if (!text) { return; }
    const last = this.items[this.items.length - 1];
    if (last && last.kind === kind) {
      last.text += text;
      this.touch(last);
    } else {
      this.append({ kind, text });
    }
  }

  append(fields) {
    const item = { id: crypto.randomUUID(), time: Date.now(), ...fields };
    this.items.push(item);
    this.touch(item);
    return item;
  }

  touch(item) {
    this.dirty.add(item.id);
    this.onChange();
  }

  setState(state) {
    this.state = state;
    this.onChange();
  }

  exited(code, stderr) {
    if (this.state === 'ended') { return; }
    const reason = stderr.trim().split('\n').pop() || '';
    this.append({ kind: 'notice', text: t('exited', code) + (reason ? `: ${reason}` : '') });
    this.setState('failed');
  }

  /** Name of the model in use, once the agent has reported its settings. */
  modelName() {
    const model = this.options.find((o) => o.category === 'model');
    return model ? model.currentName : '';
  }

  /**
   * What the chat is about: the agent's own session title when it reports one, otherwise the first
   * line of the first message the user typed. Empty until there is something to go by.
   */
  topic() {
    if (this.title) { return this.title; }
    const first = this.items.find((i) => i.kind === 'user' && !i.label);
    if (!first) { return ''; }
    const line = first.text.trim().split('\n')[0];
    return line.length > 42 ? line.slice(0, 40).trimEnd() + '…' : line;
  }

  /** The update sent to the screen: header data, item order and only the items that changed. */
  snapshot(full) {
    const items = full ? this.items : this.items.filter((i) => this.dirty.has(i.id));
    this.dirty.clear();
    return {
      meta: {
        nickname: this.nickname,
        account: { tool: this.account.tool, label: this.account.label },
        cwd: this.cwd,
        state: this.state,
        options: this.options,
        commands: this.commands,
        queued: this.queued.map((q) => q.text),
        peers: this.peers,
        usage: this.usage,
      },
      order: this.items.map((i) => i.id),
      items,
    };
  }
}

/** Extracts plain text from an ACP content block. */
function textOf(content) {
  return content && typeof content.text === 'string' ? content.text : '';
}

/** Reads the ACP `configOptions` array: keeps select options only and flattens grouped choices. */
function parseOptions(raw) {
  return (Array.isArray(raw) ? raw : []).flatMap((o) => {
    if (!o.id || !Array.isArray(o.options)) { return []; }
    const choices = o.options.flatMap((c) => (Array.isArray(c.options) ? c.options : [c])).filter((c) => typeof c.value === 'string').map((c) => ({ value: c.value, name: c.name || c.value }));
    if (!choices.length) { return []; }
    const current = choices.find((c) => c.value === o.currentValue);
    return [{ id: o.id, name: o.name || o.id, category: o.category || '', current: o.currentValue || '', currentName: current ? current.name : String(o.currentValue || ''), choices }];
  });
}

module.exports = { AgentSession };
