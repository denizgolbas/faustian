// One open session with an agent: the process, the transcript and the state. Whatever the agent is
// (Claude, Codex, Gemini), it produces the same data shape, so the chat screen is identical for all.
const fs = require('fs');
const os = require('os');
const path = require('path');
const crypto = require('crypto');
const { ACPConnection } = require('./acp');
const { t } = require('./i18n');
const balance = require('./balance');
const chatflags = require('./chatflags');
const modes = require('./link/modes');

// Agents name their tool inputs differently (`file_path`, `Path`, `CommandLine`…); the first that is present wins.
const INPUT_KEYS = ['command', 'Command', 'CommandLine', 'file_path', 'filePath', 'path', 'Path', 'AbsolutePath', 'TargetFile', 'pattern', 'Pattern', 'query', 'Query', 'url', 'Url', 'prompt', 'Prompt'];
const PERMISSION_LABELS = { allow_once: 'allowOnce', allow_always: 'allowAlways', reject_once: 'rejectOnce', reject_always: 'rejectAlways' };
/** What a playback consists of: dropped while a chat wakes (see wake). Settings and commands still count. */
const MUTED = new Set(['user_message_chunk', 'agent_message_chunk', 'agent_thought_chunk', 'tool_call', 'tool_call_update', 'notice', 'compaction_update', 'plan', 'subagent_update', 'session_message', 'usage_update']);
/** Updates that are the agent at work (not settings, commands or a title). */
const WORK = new Set(['user_message_chunk', 'agent_message_chunk', 'agent_thought_chunk', 'tool_call', 'tool_call_update', 'plan', 'subagent_update', 'session_message', 'compaction_update']);
/** Claude Code's tools that leave timers or watches in the agent: their input and result are kept (sleep.js). */
const SCHEDULERS = new Set(['ScheduleWakeup', 'CronCreate', 'CronDelete', 'Monitor', 'TaskStop']);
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
    /**
     * starting | idle | running | permission | failed | ended. A chat put to sleep (see sleep.js)
     * stays `idle` with `sleeping` set: its agent's processes are stopped, its transcript is kept,
     * and the next message or action wakes it (state `starting` with `waking` set until it is back).
     */
    this.state = 'starting';
    this.sleeping = false;
    /** The wake in progress, if any. @type {Promise<boolean>|null} */
    this.waking = null;
    /** When the chat last did anything: an item came or changed, or its state changed. */
    this.activeAt = Date.now();
    /**
     * A turn the agent started on its own (a scheduled wakeup or cron firing, see sleep.js): when
     * its first and its last update came. It goes by no session/prompt, so the state stays `idle`.
     */
    this.selfTurnStartedAt = 0;
    this.selfTurnAt = 0;
    /** True once the chat was closed: a wake under way stops there. */
    this.closed = false;
    /**
     * Messages that could not be sent (the agent could not be started again): handed back so none is
     * lost; the extension puts the user's own back in the composer. Set by the extension.
     * @type {(texts: string[]) => void}
     */
    this.onUnsent = () => {};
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
    /** Called once the agent has given the chat its id (new or reopened). @type {(sessionId: string) => void} */
    this.onSessionId = () => {};
    /** Contents of files being written, by tool call id, until the call ends. @type {Map<string,{path: string, content: string}>} */
    this.writes = new Map();
    /** True while an earlier chat is being played back; nothing in it should trigger anything. */
    this.replaying = false;
    /** Files the earlier chat had written, in order; handed to `onReplayed` after the playback. */
    this.replayedFiles = [];
    /** @type {(files: string[]) => void} */
    this.onReplayed = () => {};
    /** Called with the path of a file once the agent has finished writing it. @type {(file: string) => void} */
    this.onFileTouched = () => {};
    /** Called with an image or document the agent looked at or opened with `open`. @type {(file: string) => void} */
    this.onFileShown = () => {};
    /**
     * Called with the agent's text reply whenever a turn ends, and how it ended ('end_turn',
     * 'cancelled', 'error', …). @type {(reply: string, stop: string) => void}
     */
    this.onTurnEnd = () => {};
    /**
     * Called when a turn ends with what it used: the token counts the agent reported (null when it
     * reports none), the cost it reported for the turn, and how the turn ended.
     * `quota` is the agent's split by model; for Claude only it includes the subagents' calls.
     * @type {(turn: {usage: object|null, quota: object|null, cost: {amount: number, currency: string}|null, stop: string, ms: number}) => void}
     */
    this.onTurnUsage = () => {};
    /**
     * A job's permission rules (set by jobs/runner.js): `(toolCall, options) => {answer: 'allow'|'reject', label} | null`.
     * @type {null|((call: object, options: object[]) => {answer: string, label?: string}|null)}
     */
    this.policy = null;
    /** Called when a permission card waits for a person. @type {(item: object, call: object) => void} */
    this.onPermission = () => {};
    /**
     * Called when a turn failed because the account has no balance or credit left (balance.js): the
     * chat shows a `balance` card with the way on (a free model, another account).
     * @type {(item: object) => void}
     */
    this.onBalance = () => {};
    /** The chat's running cost, when the agent reports one (OpenCode, for paid models). */
    this.cost = null;
    this.usage = null;
    this.sessionId = '';
    this.waiters = new Map();
    /** Subagent task id (the tool call that launched it) → subagent session id. */
    this.taskIds = new Map();
    this.dirty = new Set();
    /** Called whenever something changes (to refresh the screen). @type {() => void} */
    this.onChange = () => {};
    /** Opens a page the agent handed over (set by the extension: the account's own browser window). */
    this.onOpenUrl = () => {};
    /** What the agent said it can do; set by `connect`. */
    this.capabilities = {};
    // The process itself runs in the home folder; each chat names its own folder when it is opened.
    this.connection = new ACPConnection(command.executable, command.args, command.env, os.homedir());
    this.wire(this.connection);
  }

  /** Hands the connection's messages to this session. */
  wire(connection) {
    connection.onNotification = (method, params) => this.handleNotification(method, params);
    connection.onRequest = (method, params) => this.handleRequest(method, params);
    connection.onExit = (code, stderr) => { if (connection === this.connection) { this.exited(code, stderr); } };
  }

  /** Starts the process, performs the handshake and opens a session; sends `prompt` if given. */
  /**
   * Starts the agent process and performs the handshake. After this the agent's earlier chats can
   * be listed; `open` then opens a chat. Throws when the agent cannot be reached.
   */
  async connect() {
    await AgentSession.beforeStart();
    this.connection.start();
    const init = await this.connection.request('initialize', {
      protocolVersion: 1,
      // `subagents` asks the agent to report subagents as their own updates instead of one opaque tool call.
      // `elicitation.url`: the agent may hand over a sign-in page (MCP servers that need OAuth);
      // `session.notices`: warnings come as notices instead of lines in the reply.
      // `session.compaction`: a compaction reports its start and its end (done, failed or cancelled)
      // as its own updates. Without it the agent shows one as a tool call that, when the compaction
      // is cut short, never ends, and the chat looks stuck.
      clientCapabilities: { fs: { readTextFile: true, writeTextFile: true }, subagents: {}, elicitation: { url: {} }, session: { notices: {}, compaction: {} } },
      clientInfo: { name: 'faustian', title: 'Faustian', version: '0.1.0' },
    });
    this.capabilities = init.agentCapabilities || {};
    // Whether a message can join the turn that is running (Claude Code and Codex), the way typing
    // during a turn works in their own apps, instead of waiting for the turn to end.
    this.canSteer = !!(init._meta && init._meta.steering && init._meta.steering.supported);
  }

  /**
   * The chats this account already has, newest first, whichever program they were made in (the
   * agent's own app counts too). Empty when the agent cannot list them.
   * @param {string} [cwd] Only chats of this folder.
   * @returns {Promise<{sessionId: string, cwd: string, title: string, updatedAt: number}[]>}
   */
  async listSessions(cwd) {
    if (!this.capabilities || !(this.capabilities.sessionCapabilities || {}).list) { return []; }
    const all = [];
    let cursor;
    // A few pages are enough to offer recent work; an account can have thousands of chats.
    for (let page = 0; page < 4; page++) {
      const result = await this.connection.request('session/list', { ...(cwd ? { cwd } : {}), ...(cursor ? { cursor } : {}) });
      for (const s of result.sessions || []) {
        if (s.sessionId && s.cwd) { all.push({ sessionId: s.sessionId, cwd: s.cwd, title: s.title || '', updatedAt: s.updatedAt ? Date.parse(s.updatedAt) || 0 : 0 }); }
      }
      cursor = result.nextCursor;
      if (!cursor) { break; }
    }
    return all.sort((x, y) => y.updatedAt - x.updatedAt);
  }

  /** The MCP servers this chat is given (see mcp.js); none when they cannot be read. */
  mcpServers() {
    try { this.mcpList = AgentSession.mcpFor(this.account, this.cwd, this.capabilities.mcpCapabilities || {}, this) || []; } catch { this.mcpList = []; }
    return this.mcpList;
  }

  /**
   * Opens a chat in `this.cwd`: a new one, or an earlier one when `resumeId` is given.
   * @param {string} [prompt] First message to send.
   * @param {string} [resumeId] Id of the earlier chat to reopen.
   */
  async open(prompt, resumeId) {
    try {
      let session = null;
      if (resumeId && this.capabilities.loadSession) {
        // The agent plays the earlier chat back as ordinary updates, then answers the request.
        this.replaying = true;
        this.sessionId = resumeId;
        try {
          session = await this.requestWithNote('session/load', { sessionId: resumeId, cwd: this.cwd, mcpServers: this.mcpServers() });
        } catch {
          this.items = [];
          this.append({ kind: 'notice', text: t('resumeFailed') });
        }
        this.replaying = false;
        this.onReplayed(this.replayedFiles);
      }
      if (!session) {
        session = await this.requestWithNote('session/new', { cwd: this.cwd, mcpServers: this.mcpServers() });
        this.sessionId = session.sessionId || '';
        // The chat could not be reopened and goes on as a new one: its marks go with it.
        if (resumeId && this.sessionId && this.sessionId !== resumeId) { chatflags.carry(resumeId, this, { move: true }); }
      }
      this.onSessionId(this.sessionId);
      this.options = parseOptions(session.configOptions);
      // A new chat of an account whose balance is used up starts on a free model, when the agent has one.
      const fresh = !resumeId || !this.sessionId || this.sessionId !== resumeId;
      if (fresh) { await this.freeModelForBalance(); }
      // The model, effort and mode asked for at the start (start_agent), else the account's default
      // model: set before the chat takes any message, so the first turn already runs on them.
      await this.applyStartOptions(fresh);
      this.setState('idle');
      if (prompt) { this.send(prompt); } else { this.sendNextQueued(); }
    } catch (err) {
      this.setState('failed');
      this.append({ kind: 'notice', text: t('startFailed', err.message) });
      this.startOptionsDone({ ok: false, error: `the agent did not start: ${err.message}` });
    }
  }

  /**
   * Sets what the chat was asked to start with (`startOptions`: `{model, effort, mode}`, set by
   * whoever starts the chat before it opens), else, for a new chat, the account's default model and
   * effort (accounts.json `defaultModel`, `defaultEffort`). What was asked is checked against the
   * agent's own choices; the answer goes to `startOptionsResult`. A default the agent does not offer
   * is said in the chat and left.
   */
  async applyStartOptions(fresh) {
    const asked = this.startOptions;
    const own = fresh && this.account ? { model: this.account.defaultModel || undefined, effort: this.account.defaultEffort || undefined } : {};
    const set = (id, value) => this.setOption(id, value);
    const options = () => this.options;
    if (asked) {
      // The account's defaults for what was not asked go first, as best they can: one the tool no
      // longer offers is said in the chat and never fails what was asked for.
      const rest = { model: asked.model ? undefined : own.model, effort: asked.effort ? undefined : own.effort };
      if (rest.model || rest.effort) {
        const own2 = await modes.applyChoices(rest, { options, set, automatic: false });
        if (!own2.ok) { this.append({ kind: 'notice', text: t('defaultModelMissing', own2.error) }); }
      }
      const result = await modes.applyChoices(asked, { options, set, automatic: !!asked.automatic });
      if (result.ok && Object.keys(result.applied).length) { AgentSession.log('start options set', { chat: this.nickname, ...result.applied }); }
      this.startOptionsDone(result);
      return;
    }
    if (!own.model && !own.effort) { return; }
    const result = await modes.applyChoices(own, { options, set, automatic: false });
    if (!result.ok) { this.append({ kind: 'notice', text: t('defaultModelMissing', result.error) }); }
    this.startOptionsDone(result);
  }

  /** The answer to `startOptions` (see applyStartOptions), once; resolves `startOptionsResult`. */
  startOptionsDone(result) {
    if (this.startOptionsResolve) { const done = this.startOptionsResolve; this.startOptionsResolve = null; done(result); }
  }

  /**
   * Asks the chat, before it opens, to start on these options; resolves with `{ok, error, applied}`
   * once they are set (or refused), before the chat takes its first message.
   * @param {{model?: string, effort?: string, mode?: string}} wanted
   */
  startWith(wanted) {
    this.startOptions = wanted;
    this.startOptionsResult = new Promise((resolve) => { this.startOptionsResolve = resolve; });
    return this.startOptionsResult;
  }

  /**
   * When the account's balance is used up (AgentSession.balanceOf), a new chat picks the free model
   * the agent offers (OpenCode Zen's), and says so; with no free model on offer it only says the
   * balance is 0. A zero balance never stops the chat from starting.
   */
  async freeModelForBalance() {
    let st = null;
    try { st = AgentSession.balanceOf(this.account); } catch { st = null; }
    // A DeepSeek card without its key (the tool starts it on DeepSeek's paid API) runs on the free model too.
    const deepseek = !!this.account && this.account.tool === 'deepseek';
    const noKey = deepseek && !!st && st.note === 'signInMissing';
    // A DeepSeek chat always runs a DeepSeek model: OpenCode falls back to a model of its own (Big
    // Pickle) when the DeepSeek one it is told to start on cannot run (no key, or no balance yet read).
    const model = (this.options.find((o) => o.category === 'model') || {}).current || '';
    const offVendor = deepseek && !!model && !/deepseek/i.test(model);
    if (!balance.isEmpty(st) && !noKey && !offVendor) { return; }
    // The account's own default model, or the one asked for at the start, is set after this and wins.
    if ((this.startOptions && this.startOptions.model) || (this.account && this.account.defaultModel)) { return; }
    const amount = balance.amountText(st);
    const said = (picked) => (noKey ? t('dsNoKeyFree', picked) : balance.isEmpty(st) ? t('balanceFreePicked', amount, picked) : t('dsFreePicked', picked));
    let free = balance.freeModel(this.options, this.account && this.account.tool);
    if (deepseek && free && !/deepseek/i.test(free.value)) { free = null; }
    if (!free) { if (!noKey && !offVendor) { this.append({ kind: 'notice', text: t('balanceNoFree', amount) }); } return; }
    if (!free.current) {
      await this.setOption(free.id, free.value);
      const now = this.options.find((o) => o.id === free.id);
      if (!now || now.current !== free.value) { if (!noKey && !offVendor) { this.append({ kind: 'notice', text: t('balanceNoFree', amount) }); } return; }
    }
    AgentSession.log('free model for a zero balance', { chat: this.nickname, model: free.value, noKey, offVendor });
    this.append({ kind: 'notice', text: said(free.name) });
  }

  /**
   * A turn failed for want of balance or credit: a card in the chat says so in the user's words, with
   * "Continue on a free model" when the agent offers one, and "Pick another account". The provider's
   * own words are kept in `reason`.
   */
  balanceFailed(reason, retry, opts = {}) {
    // An agent that has exited takes no model change: only another account is offered then.
    const free = opts.exited ? null : balance.freeModel(this.options, this.account && this.account.tool);
    const offer = free && !free.current ? { id: free.id, value: free.value, name: free.name } : null;
    const item = this.append({
      kind: 'balance', state: 'ask', reason: balance.shortError(reason, 300), retry: typeof retry === 'string' ? retry : '', free: offer,
      text: `${t('balanceFailed')} ${t(offer ? 'balanceFailedHint' : 'balanceFailedNoFree')}`,
    });
    AgentSession.log('balance used up', { chat: this.nickname, free: !!offer });
    try { this.onBalance(item); } catch { /* never breaks the chat */ }
    return item;
  }

  /** "Continue on a free model" on a balance card: the free model is picked and the failed message sent again. */
  async continueFree(itemId) {
    const item = this.items.find((i) => i.id === itemId && i.kind === 'balance');
    if (!item || item.state !== 'ask' || !item.free) { return false; }
    item.state = 'switching';
    this.touch(item);
    await this.setOption(item.free.id, item.free.value);
    const now = this.options.find((o) => o.id === item.free.id);
    if (!now || now.current !== item.free.value) {
      item.state = 'ask';
      this.touch(item);
      this.append({ kind: 'notice', text: t('balanceFreeRefused') });
      return false;
    }
    item.state = 'free';
    this.touch(item);
    this.append({ kind: 'notice', text: t('balanceFreeOn', item.free.name) });
    if (item.retry) { this.send(item.retry); }
    return true;
  }

  /** A balance card was answered by handing the chat to another account. */
  balanceHandedOver(itemId) {
    const item = this.items.find((i) => i.id === itemId && i.kind === 'balance');
    if (item && item.state === 'ask') { item.state = 'other'; this.touch(item); }
  }

  /**
   * Opens or reopens a chat with Faustian's note added to the agent's instructions, when the agent
   * takes one (Claude Code and Codex). An agent that refuses the note gets the request without it.
   */
  async requestWithNote(method, params) {
    const note = AgentSession.systemNote(this);
    if (!note || !(this.capabilities.sessionCapabilities || {}).systemPrompt) { return this.connection.request(method, params); }
    try {
      return await this.connection.request(method, { ...params, systemPrompt: { mode: 'append', content: [{ type: 'text', text: note }] } });
    } catch (err) {
      AgentSession.log('system note refused', { chat: this.nickname, method, error: String(err && err.message || err).slice(0, 200) });
      return this.connection.request(method, params);
    }
  }

  /** Connects and opens a chat in one go. */
  async start(prompt, resumeId) {
    try {
      await this.connect();
    } catch (err) {
      this.setState('failed');
      this.append({ kind: 'notice', text: t('startFailed', err.message) });
      this.startOptionsDone({ ok: false, error: `the agent did not start: ${err.message}` });
      return;
    }
    await this.open(prompt, resumeId);
  }

  /**
   * Sends a message to the agent; while the agent is busy the message is queued.
   * @param {string} text
   * @param {{label?: string, onDone?: (reply: string) => void}} [opts] `label` is shown above the
   *   message (who it came from); `onDone` receives the agent's text reply when the turn ends.
   */
  send(text, opts = {}) {
    // A sleeping chat keeps the message until its agent is back, then sends it (see wake).
    if (this.sleeping) {
      this.queued.push({ text, ...opts });
      this.onChange();
      this.wake();
      return true;
    }
    if (this.state !== 'idle') {
      // The user's own message joins the running turn; a message with a sender or waiting for its
      // reply needs a turn of its own, so it waits.
      if (['running', 'permission'].includes(this.state) && this.canSteer && !opts.label && !opts.onDone) {
        this.steer(text);
        return true;
      }
      if (['running', 'permission', 'starting'].includes(this.state)) {
        this.queued.push({ text, ...opts });
        this.onChange();
        return true;
      }
      // A failed or closed chat takes nothing: the message goes back, never dropped in silence.
      this.unsent([{ text, ...opts }], t('notSentChat'));
      return false;
    }
    const start = this.items.length;
    this.mcpItem = null;
    // How the last turn ended (chatoutcome.js): none while this one runs.
    this.lastStop = null;
    this.turnWasOpen = false;
    this.append({ kind: 'user', text, label: opts.label || null });
    this.setState('running');
    // Each turn has a number, so the answer of a turn given up on (see cancel) cannot end a later one.
    const turn = this.turn = (this.turn || 0) + 1;
    const started = Date.now();
    // The agent reports the chat's running cost; a turn's cost is what it added. Until the first
    // report the starting point is unknown (a reopened chat's first report carries its whole past).
    const costBefore = this.cost ? this.cost.amount : null;
    const used = (result, stop) => {
      const cost = this.cost && costBefore !== null && this.cost.amount > costBefore ? { amount: this.cost.amount - costBefore, currency: this.cost.currency } : null;
      const quota = result && result._meta && result._meta.quota || null;
      try { this.onTurnUsage({ usage: result && result.usage || null, quota, cost, stop, ms: Date.now() - started }); } catch { /* never breaks the chat */ }
    };
    const finish = (stop) => {
      const reply = this.items.slice(start).filter((i) => i.kind === 'agent').map((i) => i.text).join('\n\n').trim();
      if (opts.onDone) { opts.onDone(reply); }
      this.onTurnEnd(reply, stop);
    };
    // The preface reaches the agent but is not shown as part of the user's message.
    const prompt = this.preface ? `${this.preface}\n\n${text}` : text;
    this.preface = '';
    this.connection.request('session/prompt', { sessionId: this.sessionId, prompt: [{ type: 'text', text: prompt }] }).then(
      (result) => {
        const reason = result.stopReason || 'end_turn';
        used(result, reason);
        if (turn !== this.turn) { return; }
        this.lastStop = { reason, at: Date.now() };
        if (reason !== 'end_turn') { this.append({ kind: 'notice', text: STOP_TEXTS[reason] ? t(STOP_TEXTS[reason]) : t('stopOther', reason) }); }
        if (this.state !== 'ended') { this.setState('idle'); }
        finish(reason);
        this.sendNextQueued();
      },
      (err) => {
        if (this.state === 'ended' || turn !== this.turn) { return; }
        // The agent died under the turn: the chat already says so and is `failed` (exited), which
        // must stay, so "Start again" shows and nothing goes to the dead connection.
        if (this.state === 'failed') { if (!this.lastStop) { this.lastStop = { reason: 'exited', at: Date.now(), why: String((err && err.message) || '').slice(0, 300) }; } used(null, 'error'); finish('error'); return; }
        // The process's end is told by exited(), in the user's language; its raw error is not shown too.
        // Out of balance or credit: a card with the way on instead of the provider's raw words.
        if (!err || err.code !== 'AGENT_EXITED') {
          const why = err && (err.message || (err.data && JSON.stringify(err.data)));
          if (balance.isBalanceError(`${why || ''} ${err && err.data ? JSON.stringify(err.data) : ''}`)) { this.balanceFailed(why, text); } else {
            this.append({ kind: 'notice', text: t('error', err && err.message) });
            this.credentialRejected(`${why || ''} ${err && err.data ? JSON.stringify(err.data) : ''}`);
          }
        }
        this.lastStop = { reason: 'error', at: Date.now(), why: `${(err && err.message) || ''} ${err && err.data ? JSON.stringify(err.data) : ''}`.slice(0, 300) };
        used(null, 'error');
        // A turn cut short because the agent's process exited stays failed (exited() set it).
        this.setState(this.state === 'failed' ? 'failed' : 'idle');
        finish('error');
      },
    );
    return true;
  }

  /**
   * Messages that will not be sent: each sender learns it, and no text is lost. One waiting for a
   * reply (another agent, an MCP client) gets `onFail`; the user's own typed here go back to the
   * composer (`onUnsent`); any other (a relayed reply, a message restored with its label, one sent
   * from a phone or another computer) stays in the chat as a notice with its label and text.
   * @param {{text: string, label?: string, remote?: boolean, onDone?: Function, onFail?: (why: string) => void}[]} list
   * @param {string} why
   */
  unsent(list, why) {
    if (!list.length) { return; }
    const own = [];
    const kept = [];
    for (const q of list) {
      if (q.onFail) { try { q.onFail(why); } catch { /* the sender is gone */ } continue; }
      if (!q.label && !q.onDone && !q.remote) { own.push(q.text); } else { kept.push(q); }
    }
    this.append({ kind: 'notice', text: t('notSent', list.length, why) });
    for (const q of kept) { this.append({ kind: 'notice', text: t('notSentItem', q.label || t('notSentRemote'), q.text) }); }
    if (own.length) { try { this.onUnsent(own); } catch { /* the tab is gone */ } }
    AgentSession.log('messages not sent', { chat: this.nickname, count: list.length, own: own.length, kept: kept.length });
  }

  /**
   * Adds a message to the turn that is running. The agent takes it in at its next step (after an
   * open permission question is answered). When the turn ended meanwhile the message is sent as
   * a new one; when the agent refuses, it waits in the queue as before.
   */
  async steer(text) {
    try {
      const result = await this.connection.request('_session/steering', {
        sessionId: this.sessionId,
        prompt: [{ type: 'text', text }],
        _meta: { steering: { idleBehavior: 'promptRequired' } },
      });
      if (result && result.outcome === 'injected') {
        this.append({ kind: 'user', text, label: null });
        return;
      }
    } catch (err) {
      AgentSession.log('steer failed', { chat: this.nickname, error: String(err && err.message || err).slice(0, 200) });
    }
    // No turn to join (it ended meanwhile), or the agent would not take it: the ordinary way.
    if (this.state === 'idle') { this.send(text); return; }
    this.queued.push({ text });
    this.onChange();
  }

  /** Sends a queued message of the user's into the running turn now, instead of after it. */
  steerQueued(index) {
    const q = this.queued[index];
    if (!q || q.label || q.onDone || !this.canSteer || !['running', 'permission'].includes(this.state)) { return; }
    this.queued.splice(index, 1);
    this.onChange();
    this.steer(q.text);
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
    if (!this.sleeping) { this.connection.notify('session/cancel', { sessionId: this.sessionId }); }
    for (const resolve of this.waiters.values()) { resolve(null); }
    this.waiters.clear();
    // An agent that never answers a stop (it holds a turn it is no longer running) would keep the
    // chat busy for good: after a few seconds the turn is given up, the chat is free again and the
    // next queued message goes.
    const turn = this.turn;
    if (['running', 'permission'].includes(this.state)) {
      // Its tool calls stop with it: none is left "running" under a stopped turn (chatoutcome.js).
      this.endTools('cancelled');
      setTimeout(() => {
        if (turn !== this.turn || !['running', 'permission'].includes(this.state)) { return; }
        this.turn += 1;
        this.lastStop = { reason: 'cancelled', at: Date.now() };
        this.endTools('cancelled');
        this.append({ kind: 'notice', text: t('stopForced') });
        this.setState('idle');
        this.sendNextQueued();
      }, 5000);
    }
  }

  /** Tool calls still pending or in progress are over (a stopped turn, a dead agent). */
  endTools(why) {
    for (const i of this.items) {
      if (i.kind === 'tool' && (i.status === 'pending' || i.status === 'in_progress')) { i.status = 'failed'; i.stopReason = why; this.touch(i); }
    }
  }

  /**
   * Puts the chat to sleep: the agent's processes (the adapter, the agent and its MCP servers) are
   * stopped; the transcript, settings and queue stay. Only an idle chat sleeps (sleep.js decides
   * when). Returns false when it cannot sleep now.
   */
  sleep() {
    if (this.sleeping || this.state !== 'idle' || !this.sessionId) { return false; }
    this.sleeping = true;
    this.sleptAt = Date.now();
    const gone = this.connection;
    // The process ends because it was asked to: that is no failure of the chat.
    gone.onExit = () => {};
    gone.stop();
    AgentSession.log('chat asleep', { chat: this.nickname, items: this.items.length });
    this.onChange();
    return true;
  }

  /**
   * Wakes a sleeping chat: the agent is started again and the chat continued with the agent's own
   * resume (`session/resume`, which plays nothing back; else `session/load`, whose playback is not
   * shown again: the transcript is still here). The mode, model and effort it had are set again,
   * then the messages that waited go. Resolves true once it is back, false when it failed.
   * @returns {Promise<boolean>}
   */
  wake() {
    if (!this.sleeping) { return Promise.resolve(this.state !== 'failed' && this.state !== 'ended'); }
    if (this.waking) { return this.waking; }
    const wanted = this.options.map((o) => ({ id: o.id, category: o.category, current: o.current }));
    const started = Date.now();
    const CLOSED = Symbol('closed');
    this.waking = (async () => {
      this.setState('starting');
      const spec = this.connection.spec;
      const connection = new ACPConnection(spec.executable, spec.args, spec.env, spec.cwd);
      this.connection = connection;
      this.wire(connection);
      // The chat may be closed at any step: the wake then ends there, and leaves nothing running.
      const still = () => { if (this.closed) { throw CLOSED; } };
      try {
        still();
        await this.connect();
        still();
        const caps = this.capabilities.sessionCapabilities || {};
        const params = { sessionId: this.sessionId, cwd: this.cwd, mcpServers: this.mcpServers() };
        let session = null;
        let how = 'resume';
        if (caps.resume) {
          try { session = await this.requestWithNote('session/resume', params); } catch (err) {
            still();
            if (!this.capabilities.loadSession) { throw err; }
            AgentSession.log('chat resume refused, loading', { chat: this.nickname, error: String(err && err.message || err).slice(0, 200) });
          }
          still();
        }
        if (!session && this.capabilities.loadSession) {
          how = 'load';
          this.muted = true;
          try { session = await this.requestWithNote('session/load', params); } finally { this.muted = false; }
          still();
        }
        if (!session) { throw new Error('the agent cannot continue a chat'); }
        if (session && Array.isArray(session.configOptions)) { this.options = parseOptions(session.configOptions); }
        await this.restoreOptions(wanted);
        still();
        this.sleeping = false;
        this.wakeFailed = false;
        this.wokeAt = Date.now();
        AgentSession.log('chat awake', { chat: this.nickname, ms: Date.now() - started, how });
        this.setState('idle');
        this.sendNextQueued();
        return true;
      } catch (err) {
        this.sleeping = false;
        // Nothing of the failed start stays running.
        connection.onExit = () => {};
        try { connection.stop(); } catch { /* already gone */ }
        if (err === CLOSED || this.closed) { AgentSession.log('chat closed while waking', { chat: this.nickname }); return false; }
        const why = String(err && err.message || err);
        AgentSession.log('chat wake failed', { chat: this.nickname, error: why.slice(0, 200) });
        // It can be started again ("Start again", see restart); what waited for it is handed back.
        this.wakeFailed = true;
        this.append({ kind: 'notice', text: t('wakeFailed', why) });
        this.setState('failed');
        this.unsent(this.queued.splice(0), t('notSentWake'));
        this.onChange();
        return false;
      } finally {
        this.waking = null;
      }
    })();
    return this.waking;
  }

  /** True when a failed chat can be started again with the agent's own resume or load. */
  canRestart() {
    const caps = this.capabilities || {};
    return this.state === 'failed' && !this.closed && !!this.sessionId && !!((caps.sessionCapabilities || {}).resume || caps.loadSession);
  }

  /**
   * Starts a failed chat's agent again and continues the same chat (resume, else load), as a wake
   * does: the tab stays as it is. Resolves true once it is back.
   * @returns {Promise<boolean>}
   */
  restart() {
    if (!this.canRestart()) { return Promise.resolve(false); }
    // What is left of the old agent goes first.
    const old = this.connection;
    old.onExit = () => {};
    try { old.stop(); } catch { /* already gone */ }
    this.sleeping = true;
    AgentSession.log('chat started again', { chat: this.nickname });
    return this.wake();
  }

  /**
   * Sets the chat's settings back to what they were: the model first (it decides which efforts
   * there are), then the others. A value the agent no longer offers is left as the agent has it.
   * @param {{id: string, category: string, current: string}[]} wanted
   */
  async restoreOptions(wanted) {
    const order = [...wanted].sort((a, b) => (b.category === 'model') - (a.category === 'model'));
    for (const w of order) {
      const now = this.options.find((o) => o.id === w.id);
      if (!now || !w.current || now.current === w.current || !now.choices.some((c) => c.value === w.current)) { continue; }
      try {
        const result = await this.connection.request('session/set_config_option', { sessionId: this.sessionId, configId: w.id, value: w.current });
        if (result && Array.isArray(result.configOptions)) { this.options = parseOptions(result.configOptions); }
      } catch { /* refused: the agent's value stays */ }
    }
  }

  close() {
    this.closed = true;
    this.cancel();
    this.state = 'ended';
    this.connection.stop();
  }

  /**
   * A warning or note from the agent. Notes about MCP servers that did not start are gathered in
   * one line per message, so a chat does not open with a wall of them.
   */
  notice(u) {
    const title = String(u.title || '');
    const one = title.match(/^MCP server "(.+)" (failed to start|needs authentication)$/);
    const many = title.match(/^\d+ MCP servers failed to start$/);
    if (one || many) {
      if (!this.mcpItem || !this.items.includes(this.mcpItem)) { this.mcpItem = this.append({ kind: 'mcp', failed: [], auth: [] }); }
      const names = one ? [one[1]] : [...String(u.description || '').matchAll(/"([^"]+)"/g)].map((m) => m[1]);
      const list = one && one[2] === 'needs authentication' ? this.mcpItem.auth : this.mcpItem.failed;
      // The agent's stock sentence says nothing; only an actual error is kept.
      const why = String(u.description || '').replace(/^(The tools of .+? are|Its tools are) unavailable (in this session|until the server is authenticated)\.\s*(Run \/mcp for the error\.)?\s*/, '').trim();
      for (const name of names) { if (!list.some((x) => x.name === name)) { list.push({ name, why }); } }
      this.touch(this.mcpItem);
      return;
    }
    this.append({ kind: 'notice', text: [title, u.description].filter(Boolean).join(': ') });
  }

  /**
   * The agent compacts the chat's context: on `/compact`, when the context is full, or by itself
   * when a chat sits idle (before the prompt cache expires). It may start while no turn of ours
   * runs, so the item shows it is at work, and a message sent meanwhile waits behind it.
   */
  compaction(u) {
    if (!u.compactionId) { return; }
    let item = this.items.find((i) => i.kind === 'compaction' && i.compactionId === u.compactionId);
    if (!item) { item = this.append({ kind: 'compaction', compactionId: u.compactionId, status: 'in_progress', summary: '', error: '' }); }
    if (typeof u.status === 'string') { item.status = u.status; }
    if (Array.isArray(u.summary)) { item.summary = u.summary.map(textOf).join('\n').trim(); }
    if (typeof u.error === 'string') { item.error = u.error; }
    this.touch(item);
  }

  /**
   * The agent hands over a page for the user to visit, such as an MCP server's sign-in. It is shown
   * as a card; the page opens when the user chooses Sign In, and the agent hears of the choice.
   */
  elicitation(params) {
    if (params.mode !== 'url' || !params.url) { return Promise.resolve({ action: 'decline' }); }
    const server = (String(params.message || '').match(/MCP server (.+)$/) || [])[1] || '';
    // Claude asks at chat start for every server that needs a sign-in, one after the other. That is
    // put off: the server stays listed as needing one, and the agent asks through the server's
    // authenticate tool when it actually needs it (see signInFromTool).
    if (String(params.elicitationId || '').startsWith('mcp-oauth-') && server) {
      this.signInLater(server);
      return Promise.resolve({ action: 'cancel' });
    }
    const item = this.append({ kind: 'signin', server, message: String(params.message || ''), url: params.url, elicitationId: params.elicitationId || '', state: 'ask' });
    return new Promise((resolve) => { this.waiters.set(item.id, (choice) => resolve({ action: choice === 'accept' ? 'accept' : choice === 'decline' ? 'decline' : 'cancel' })); });
  }

  /** Notes in the chat's MCP line that a server needs a sign-in, asked for when the agent uses it. */
  signInLater(server) {
    if (!this.mcpItem || !this.items.includes(this.mcpItem)) { this.mcpItem = this.append({ kind: 'mcp', failed: [], auth: [] }); }
    if (!this.mcpItem.auth.some((x) => x.name === server)) { this.mcpItem.auth.push({ name: server, why: '' }); }
    this.touch(this.mcpItem);
  }

  /**
   * Claude gives a server that needs a sign-in a stand-in tool, `mcp__<server>__authenticate`; the
   * agent calls it when it needs the server and gets the sign-in address back. That address becomes
   * a sign-in card. Claude itself waits for the sign-in to come back; once the agent uses one of the
   * server's real tools, the card reads as signed in.
   */
  signInFromTool(tool) {
    const name = tool.name || '';
    const auth = /^mcp__(.+)__authenticate$/.exec(name);
    if (auth) {
      if (tool.status !== 'completed' || tool.signin || this.replaying) { return; }
      const url = (tool.output.match(/https?:\/\/[^\s<>"'`]+/) || [])[0];
      if (!url) { return; }
      tool.signin = true;
      this.append({ kind: 'signin', server: auth[1], prefix: `mcp__${auth[1]}__`, url, elicitationId: '', state: 'ask' });
      return;
    }
    if (!name.startsWith('mcp__')) { return; }
    for (const item of this.items) {
      if (item.kind === 'signin' && item.prefix && item.state === 'waiting' && name.startsWith(item.prefix)) { item.state = 'done'; this.touch(item); }
    }
  }

  /** The user's choice on a sign-in card: open the page (accept) or skip it (decline). */
  async answerSignIn(itemId, accept) {
    const item = this.items.find((i) => i.id === itemId && i.kind === 'signin');
    if (!item || item.state !== 'ask' || item.opening) { return; }
    if (accept) {
      // Where the page opens is asked first; the card stays as it was when that is left unanswered.
      item.opening = true;
      const opened = await Promise.resolve(this.onOpenUrl(item.url, item.server || '')).catch(() => false);
      item.opening = false;
      if (opened === false || item.state !== 'ask') { return; }
    }
    item.state = accept ? 'waiting' : 'skipped';
    this.touch(item);
    const resolve = this.waiters.get(itemId);
    this.waiters.delete(itemId);
    if (resolve) { resolve(accept ? 'accept' : 'decline'); }
  }

  /** The agent says a page handed over earlier is done with (the sign-in went through). */
  elicitationDone(elicitationId) {
    const item = elicitationId && this.items.find((i) => i.kind === 'signin' && i.elicitationId === elicitationId);
    if (item && item.state !== 'skipped') { item.state = 'done'; this.touch(item); }
  }

  /**
   * Turns automatic approval on or off for this chat. Turned on while the agent waits, the waiting
   * request is approved at once.
   */
  setAutoApprove(on) {
    this.autoApprove = !!on;
    this.append({ kind: 'notice', text: t(on ? 'autoApproveOn' : 'autoApproveOff') });
    if (on) {
      for (const item of this.items.filter((i) => i.kind === 'permission' && !i.decision)) {
        const pick = item.options.find((o) => o.kind === 'allow_once') || item.options.find((o) => o.kind === 'allow_always');
        if (pick) { this.decide(item.id, pick.id); }
      }
    }
    this.onChange();
  }

  /** Passes the choice made on a permission card to the agent. */
  decide(itemId, optionId) {
    const item = this.items.find((i) => i.id === itemId);
    if (!item || item.kind !== 'permission') { return; }
    const option = item.options.find((o) => o.id === optionId);
    item.decision = option ? option.label : optionId;
    if (option && option.key) { item.decisionKey = option.key; } else { delete item.decisionKey; }
    item.chosenId = optionId;
    this.touch(item);
    const resolve = this.waiters.get(itemId);
    this.waiters.delete(itemId);
    if (resolve) { resolve(optionId); }
    if (!this.waiters.size && this.state === 'permission') { this.setState('running'); }
  }

  /**
   * A turn of an OpenCode-based card failed because a provider refused the saved key ("Invalid
   * credential"): the chat says what to do, and the card's status is read again, so it shows as not
   * signed in. A key saved for OpenCode Zen is used even for its free models.
   */
  credentialRejected(text) {
    if (!['opencode', 'deepseek'].includes(this.account.tool) || !/invalid credential|authentication_error|invalid api key|\b401\b|unauthori[sz]ed/i.test(String(text || ''))) { return false; }
    const model = (this.options.find((o) => o.category === 'model') || {}).current || '';
    const zen = /^opencode\//i.test(model) || (this.account.tool === 'opencode' && !model);
    this.append({ kind: 'notice', text: t(zen ? 'ocKeyRejected' : this.account.tool === 'deepseek' ? 'dsKeyInvalid' : 'signInExpired') });
    AgentSession.log('credential refused', { chat: this.nickname, account: this.account.id, zen });
    try { AgentSession.onCredentialRejected(this.account); } catch { /* only a refresh */ }
    return true;
  }

  /** The logo the chat shows: its tool's, or for a router tool (OpenCode) its model's vendor's. */
  logo() {
    const model = (this.options.find((o) => o.category === 'model') || {}).current || '';
    return require('./vendors').logoFor(this.account.tool, model);
  }

  /** Changes one of the agent's settings (model, effort, mode). */
  async setOption(configId, value) {
    if (this.sleeping && !(await this.wake())) { return; }
    try {
      const result = await this.connection.request('session/set_config_option', { sessionId: this.sessionId, configId, value });
      this.options = parseOptions(result.configOptions);
      this.onChange();
    } catch { /* the agent rejected the setting; the current value stays */ }
  }

  // ---- From the agent ----

  handleNotification(method, params) {
    if (method === 'elicitation/complete') { this.elicitationDone(params && params.elicitationId); return; }
    if (method !== 'session/update' || !params.update) { return; }
    const u = params.update;
    // While a sleeping chat wakes through session/load, the playback is of what is already shown.
    if (this.muted && MUTED.has(u.sessionUpdate)) { return; }
    // Work while no prompt of ours runs: a turn the agent started on its own (sleep.js).
    if (WORK.has(u.sessionUpdate) && this.state === 'idle' && !this.replaying && !this.sleeping) {
      const now = Date.now();
      if (!this.selfTurnAt || now - this.selfTurnAt > 60000) { this.selfTurnStartedAt = now; }
      this.selfTurnAt = now;
      this.activeAt = now;
    }
    // The agent also sends updates of a subagent's own session. Its tool calls belong inside the
    // subagent's item; its settings, commands, plan, usage and text are its own, not the chat's (a
    // subagent may run on another model and without plan mode). Who started or ended, and the
    // messages between them, still count.
    const from = params.sessionId;
    if (from && this.sessionId && from !== this.sessionId) {
      if (u.sessionUpdate === 'tool_call' || u.sessionUpdate === 'tool_call_update') { this.mergeTool(u, from); return; }
      if (u.sessionUpdate !== 'subagent_update' && u.sessionUpdate !== 'session_message') { return; }
    }
    switch (u.sessionUpdate) {
      case 'user_message_chunk': this.appendChunk('user', textOf(u.content)); break;
      case 'agent_message_chunk': this.appendChunk('agent', textOf(u.content)); break;
      case 'agent_thought_chunk': this.appendChunk('thought', textOf(u.content)); break;
      case 'tool_call':
      case 'tool_call_update': this.mergeTool(u); break;
      case 'notice': this.notice(u); break;
      case 'compaction_update': this.compaction(u); break;
      case 'plan': {
        const entries = (u.entries || []).map((e) => ({ text: e.content || '', done: e.status === 'completed' }));
        const last = [...this.items].reverse().find((i) => i.kind === 'plan');
        if (last) { last.entries = entries; this.touch(last); } else { this.append({ kind: 'plan', entries }); }
        break;
      }
      case 'available_commands_update':
        // Sign-in commands are left out: accounts are managed in the Accounts panel only.
        this.commands = (u.availableCommands || []).filter((c) => !/^(login|logout)$/i.test(c.name)).map((c) => ({ name: c.name, description: c.description || '' }));
        this.onChange();
        break;
      case 'config_option_update':
        // With a parent tool call it only reports the model a subagent answered with.
        if (u._meta && u._meta.claudeCode && u._meta.claudeCode.parentToolUseId) { break; }
        this.options = parseOptions(u.configOptions);
        this.onChange();
        break;
      case 'subagent_update': this.mergeSubagent(u); break;
      case 'session_message': this.subagentMessage(u); break;
      case 'session_info_update':
        if (typeof u.title === 'string' && u.title.trim()) { this.title = u.title.trim(); this.onChange(); }
        break;
      case 'usage_update':
        if (u.cost && Number.isFinite(u.cost.amount)) { this.cost = { amount: u.cost.amount, currency: u.cost.currency || 'USD' }; }
        if (typeof u.used === 'number' && typeof u.size === 'number') { this.usage = { used: u.used, size: u.size }; this.onChange(); }
        break;
      default:
    }
  }

  async handleRequest(method, params) {
    switch (method) {
      case 'session/request_permission':
        return this.permission(params);
      case 'elicitation/create':
        return this.elicitation(params || {});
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
    // `key` names the string the label was taken from: a phone in another language than this
    // computer's shows the card in its own (media/chat.js).
    for (const o of options) {
      const key = options.filter((x) => x.kind === o.kind).length === 1 ? PERMISSION_LABELS[o.kind] : null;
      if (key) { o.key = key; }
      o.label = key ? t(key) : o.name;
    }
    // With automatic approval on, Faustian answers by itself: allow once, never "always", which the
    // agent would keep in its own settings beyond this chat.
    let auto = this.autoApprove && (options.find((o) => o.kind === 'allow_once') || options.find((o) => o.kind === 'allow_always'));
    let decision = auto ? t('autoApproved') : null;
    let decisionKey = auto ? 'autoApproved' : null;
    // A job's rules (jobs/runner.js) answer before a card waits: allow once or reject once, never
    // "always", which the agent would keep beyond the job. `null`: the card waits for a person.
    const ruled = !auto && this.policy ? this.policy(call, options) : null;
    let refused = false;
    if (ruled && ruled.answer === 'allow') { auto = options.find((o) => o.kind === 'allow_once') || null; }
    if (ruled && ruled.answer === 'reject') { auto = options.find((o) => o.kind === 'reject_once') || null; refused = !auto; }
    if (ruled && (auto || refused)) { decision = ruled.label || null; decisionKey = null; }
    const item = this.append({
      kind: 'permission',
      title: call.title || '',
      detail: INPUT_KEYS.map((k) => raw[k]).find((v) => typeof v === 'string') || '',
      toolKind: typeof call.kind === 'string' ? call.kind.slice(0, 20) : '',
      options,
      decision,
      ...(decisionKey ? { decisionKey } : {}),
    });
    if (refused) { return Promise.resolve({ outcome: { outcome: 'cancelled' } }); }
    if (auto) { return Promise.resolve({ outcome: { outcome: 'selected', optionId: auto.id } }); }
    this.setState('permission');
    this.onPermission(item, call);
    return new Promise((resolve) => {
      const answer = (chosen) => resolve(chosen ? { outcome: { outcome: 'selected', optionId: chosen } } : { outcome: { outcome: 'cancelled' } });
      // A decision made while the card was being added is honoured too.
      if (item.chosenId) { answer(item.chosenId); } else { this.waiters.set(item.id, answer); }
    });
  }

  /** The transcript item of a subagent, created on first sight. */
  subagent(subId) {
    return this.items.find((i) => i.kind === 'subagent' && i.subId === subId)
      || this.append({ kind: 'subagent', subId, title: '', agentType: '', state: 'running', stopReason: null, prompt: '', report: '', tools: [] });
  }

  /** A subagent started, changed state or finished. */
  mergeSubagent(u) {
    if (!u.sessionId) { return; }
    const sub = this.subagent(u.sessionId);
    if (typeof u.title === 'string') { sub.title = u.title; }
    if (typeof u.description === 'string') { sub.agentType = u.description; }
    if (u.state && typeof u.state.state === 'string') {
      sub.state = u.state.state;
      sub.stopReason = u.state.stopReason || null;
    }
    this.touch(sub);
  }

  /**
   * A message between the agent and one of its subagents: the task handed to the subagent, or the
   * report the subagent sent back. The task's message id is the tool call that launched the
   * subagent, which is how the subagent's own tool calls are matched to it.
   */
  subagentMessage(u) {
    const text = (u.content || []).map(textOf).join('\n').trim();
    if (u.recipientSessionId === this.sessionId) {
      if (!u.senderSessionId) { return; }
      const sub = this.subagent(u.senderSessionId);
      sub.report = text;
      this.touch(sub);
    } else if (u.recipientSessionId) {
      const sub = this.subagent(u.recipientSessionId);
      sub.prompt = text;
      if (u.messageId) { this.taskIds.set(u.messageId, u.recipientSessionId); }
      this.touch(sub);
    }
  }

  /** A top-level item, or a tool call nested inside a subagent. */
  findItem(id) {
    for (const item of this.items) {
      if (item.id === id) { return item; }
      const nested = item.kind === 'subagent' && item.tools.find((tool) => tool.id === id);
      if (nested) { return nested; }
    }
    return null;
  }

  /**
   * Finds the tool call or adds it, then overwrites the fields that arrived. A tool call made by a
   * subagent is kept inside that subagent's item instead of the main transcript.
   */
  mergeTool(u, subId) {
    if (!u.toolCallId) { return; }
    const parent = u._meta && u._meta.claudeCode && u._meta.claudeCode.parentToolUseId;
    const owner = parent && this.taskIds.has(parent)
      ? this.subagent(this.taskIds.get(parent))
      : this.items.find((i) => i.kind === 'subagent' && i.tools.some((x) => x.toolId === u.toolCallId)) || (subId ? this.subagent(subId) : null);
    let tool = owner ? owner.tools.find((x) => x.toolId === u.toolCallId) : this.items.find((i) => i.kind === 'tool' && i.toolId === u.toolCallId);
    if (!tool) {
      const fresh = { kind: 'tool', toolId: u.toolCallId, title: '', toolKind: 'other', status: 'pending', diffs: [], locations: [], output: '', input: '', note: '' };
      if (owner) {
        tool = { id: crypto.randomUUID(), time: Date.now(), ...fresh };
        owner.tools.push(tool);
      } else {
        tool = this.append(fresh);
      }
    }
    const toolName = u.name || (u._meta && u._meta.claudeCode && u._meta.claudeCode.toolName);
    if (typeof toolName === 'string' && toolName) { tool.name = toolName; }
    // What a scheduler tool asked for and answered tells how long the agent still has work in it.
    if (SCHEDULERS.has(tool.name)) {
      // When it was done (not when first reported: a call may wait for permission): timers count from there.
      if (u.status === 'completed' && !tool.doneAt) { tool.doneAt = Date.now(); }
      if (u.rawInput && typeof u.rawInput === 'object') { tool.rawInput = u.rawInput; }
      if (u.rawOutput !== undefined && u.rawOutput !== null) { tool.rawOutput = typeof u.rawOutput === 'string' ? u.rawOutput.slice(0, 4000) : u.rawOutput; }
    }
    if (typeof u.title === 'string') { tool.title = u.title; }
    if (typeof u.kind === 'string') { tool.toolKind = u.kind; }
    if (typeof u.status === 'string') { tool.status = u.status; }
    if (Array.isArray(u.locations)) { tool.locations = u.locations.filter((l) => l.path).map((l) => ({ path: l.path, line: l.line || null })); }
    if (u.rawInput && typeof u.rawInput === 'object') {
      const input = INPUT_KEYS.map((k) => u.rawInput[k]).find((v) => typeof v === 'string');
      if (input) { tool.input = input; }
      if (typeof u.rawInput.description === 'string') { tool.note = u.rawInput.description; }
      const target = u.rawInput.filePath || u.rawInput.file_path || u.rawInput.path;
      if (typeof target === 'string' && typeof u.rawInput.content === 'string') { this.writes.set(u.toolCallId, { path: target, content: u.rawInput.content }); }
    }
    if (Array.isArray(u.content)) {
      tool.diffs = u.content.filter((c) => c.type === 'diff').map((c) => ({ path: c.path || '', oldText: c.oldText || '', newText: c.newText || '' }));
      tool.output = u.content.filter((c) => c.type === 'content').map((c) => unfenced(textOf(c.content))).join('\n');
    }
    // Some agents (OpenCode) send no diff for a file they have just created: show what was written as one.
    const written = this.writes.get(u.toolCallId);
    if (written && tool.status === 'completed' && !tool.diffs.length && u.rawOutput && u.rawOutput.metadata && u.rawOutput.metadata.exists === false) {
      tool.diffs = [{ path: written.path, oldText: '', newText: written.content }];
    }
    if (['completed', 'failed'].includes(tool.status)) { this.writes.delete(u.toolCallId); }
    this.signInFromTool(tool);
    // Report a finished edit once, so the file can be previewed beside the chat.
    // During a playback the file is only noted (once, when its edit is complete), never announced.
    if (this.replaying && !tool.noted && tool.status === 'completed' && ['edit', 'move'].includes(tool.toolKind)) {
      const file = (tool.diffs[0] && tool.diffs[0].path) || (tool.locations[0] && tool.locations[0].path) || tool.input;
      if (file) { tool.noted = true; this.replayedFiles.push(path.isAbsolute(file) ? file : path.join(this.cwd, file)); }
    }
    if (this.replaying) { tool.reported = true; tool.shown = true; }
    // An image the agent looked at, or a document it opened in another app to show it, is shown
    // beside the chat too: the user then sees what the agent is talking about.
    if (tool.status === 'completed' && !tool.shown) {
      tool.shown = true;
      for (const file of shownFiles(tool, this.cwd)) { this.onFileShown(file); }
    }
    if (tool.status === 'completed' && !tool.reported && ['edit', 'move'].includes(tool.toolKind)) {
      const file = (tool.diffs[0] && tool.diffs[0].path) || (tool.locations[0] && tool.locations[0].path) || tool.input;
      if (file) {
        tool.reported = true;
        this.onFileTouched(path.isAbsolute(file) ? file : path.join(this.cwd, file), tool);
      }
    }
    this.touch(owner || tool);
  }

  /** Appends streamed text to the last agent/thought item, or opens a new item if the kind differs. */
  appendChunk(kind, text) {
    if (!text) { return; }
    const last = this.items[this.items.length - 1];
    if (last && last.kind === kind) {
      last.text += text;
      this.touch(last);
    } else {
      this.append(kind === 'user' ? { kind, text, label: null } : { kind, text });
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
    this.activeAt = Date.now();
    this.onChange();
  }

  setState(state) {
    this.state = state;
    this.activeAt = Date.now();
    this.onChange();
  }

  exited(code, stderr) {
    if (this.state === 'ended') { return; }
    const reason = stderr.trim().split('\n').pop() || '';
    this.append({ kind: 'notice', text: t('exited', code) + (reason ? `: ${reason}` : '') });
    // Its subagents died with it: none is left "running" in the composer, the Ajanlar list or for sleep.
    for (const sub of this.items) {
      if (sub.kind === 'subagent' && sub.state === 'running') { sub.state = 'failed'; sub.stopReason = 'exited'; this.touch(sub); }
    }
    this.endTools('exited');
    // An agent that quit for want of balance or credit: the same card, so the way on is offered.
    const lastUser = [...this.items].reverse().find((i) => i.kind === 'user');
    if (balance.isBalanceError(stderr)) { this.balanceFailed(reason || stderr, lastUser ? lastUser.text : '', { exited: true }); }
    // Mid-turn, the turn ended with the agent (chatoutcome.js: interrupted, or the limit in its last words).
    if (['running', 'permission', 'starting'].includes(this.state)) { this.lastStop = { reason: 'exited', at: Date.now(), why: reason.slice(-300) }; }
    this.setState('failed');
    // What waited for this agent will not go: handed back, never kept in silence.
    this.unsent(this.queued.splice(0), t('notSentChat'));
  }

  /** Name of the model in use, once the agent has reported its settings. */
  modelName() {
    const model = this.options.find((o) => o.category === 'model');
    return model ? model.currentName : '';
  }

  /**
   * What the chat is about: the agent's own session title when it reports one, otherwise the first
   * line of the first message the user typed; a work item's chat, whose first message Faustian wrote,
   * goes by that message's label ("▣ 1 Giriş ekranı"). Empty until there is something to go by.
   */
  topic() {
    if (this.title) { return this.title; }
    const opener = this.items.find((i) => i.kind === 'user');
    const item = opener && /^▣ ./.test(String(opener.label || '')) ? opener.label.slice(2).trim() : '';
    const first = item ? null : this.items.find((i) => i.kind === 'user' && !i.label);
    if (!first && !item) { return ''; }
    const line = item || first.text.trim().split('\n')[0];
    return line.length > 42 ? line.slice(0, 40).trimEnd() + '…' : line;
  }

  /** The update sent to the screen: header data, item order and only the items that changed. */
  /**
   * The chat's state for a viewer: every item (`full`) or only those changed since the chat's
   * update loop last cleared `dirty`. Building one forgets nothing, so several viewers (the chat's
   * tab, a phone) can be served from one round.
   */
  snapshot(full) {
    const items = full ? this.items : this.items.filter((i) => this.dirty.has(i.id));
    return {
      meta: {
        nickname: this.nickname,
        // `logo`: the model's vendor for a router tool's chat (vendors.js), so it follows a change of model.
        account: { id: this.account.id, tool: this.account.tool, label: this.account.label, color: this.account.color || null, logo: this.logo(), logoSvg: AgentSession.logoSvg(this.logo()) || this.account.logoSvg || null },
        sessionId: this.sessionId,
        cwd: this.cwd,
        // The project's name; empty in the free area (the home folder).
        project: this.cwd === os.homedir() ? '' : path.basename(this.cwd),
        state: this.state,
        options: this.options,
        commands: this.commands,
        queued: this.queued.map((q) => q.text),
        canSteer: !!this.canSteer,
        // Which queued messages can join the running turn now.
        steerable: this.canSteer && ['running', 'permission'].includes(this.state) ? this.queued.map((q) => !q.label && !q.onDone) : [],
        peers: this.peers,
        accounts: this.accounts || [],
        usage: this.usage,
        autoApprove: !!this.autoApprove,
        sleeping: !!this.sleeping && !this.waking,
        waking: !!this.waking,
        restartable: this.canRestart(),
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

/**
 * A tool's output without the code fence around it. Agents hand output over as Markdown: Claude
 * Code's adapter wraps a command's output in "```console" … "```" (in a longer fence when the
 * output has fence lines of its own). The output is shown as plain text, where those two lines
 * would be read as part of it. Only a fence around the whole text is taken off.
 */
function unfenced(text) {
  const lines = text.replace(/\s+$/, '').split('\n');
  const open = /^(`{3,}|~{3,})[^`\s]*$/.exec(lines[0]);
  if (!open || lines.length < 2) { return text; }
  const close = lines[lines.length - 1];
  if (close[0] !== open[1][0] || close.length < open[1].length || close !== close[0].repeat(close.length)) { return text; }
  return lines.slice(1, -1).join('\n');
}

/** Images and documents worth showing beside the chat when an agent opens them. */
const SHOWABLE = /\.(png|jpe?g|gif|webp|svg|pdf|xlsx|xlsm|csv|tsv|md|html?)$/i;
/** Of those, what an agent merely reading is worth showing: what it looks at, not what it studies. */
const SEEN = /\.(png|jpe?g|gif|webp|svg|pdf)$/i;

/**
 * The files a finished tool call showed: an image or PDF it read, or documents a shell command
 * opened with macOS `open` (following a `cd` before it). Only files that exist.
 */
function shownFiles(tool, cwd) {
  const home = os.homedir();
  const abs = (dir, file) => path.resolve(dir, require('./platform').expandHome(file, home));
  const out = [];
  if (tool.toolKind === 'read') {
    const file = (tool.locations[0] && tool.locations[0].path) || tool.input;
    if (file && SEEN.test(file)) { out.push(abs(cwd, file)); }
  } else if (tool.toolKind === 'execute' && /(^|[\s;&|(])(open|start|ii|invoke-item)\s/i.test(tool.input || '')) {
    let dir = cwd;
    for (const part of tool.input.replace(/\\ /g, '\u0000').split(/&&|\|\||;|\n/)) {
      const words = (part.trim().match(/"[^"]*"|'[^']*'|\S+/g) || []).map((w) => w.replace(/^(["'])(.*)\1$/, '$2').replace(/\u0000/g, ' '));
      if (words[0] === 'cd' && words[1]) { dir = abs(dir, words[1]); }
      // macOS `open`, and on Windows `start` (its first quoted word is a window title) and Invoke-Item.
      else if (words[0] === 'open' || /^(start|ii|invoke-item)$/i.test(words[0])) {
        for (const w of words.slice(1)) { if (!w.startsWith('-') && SHOWABLE.test(w)) { out.push(abs(dir, w)); } }
      }
    }
  }
  return out.filter((f) => { try { return fs.statSync(f).isFile(); } catch { return false; } });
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

/**
 * Picks the MCP servers of a chat: (account, folder, what the agent can connect to, the session)
 * → servers. Set by the extension; a session on its own gets none.
 */
AgentSession.mcpFor = () => [];

/**
 * The account's last read status (usage.js), for its balance (balance.js): a new chat of an account
 * whose balance is used up starts on a free model. Set by the extension and by a job's runner.
 * @type {(account: object) => object|null}
 */
AgentSession.balanceOf = () => null;

/** What Faustian adds to an agent's instructions when a chat opens (given the session); set by the extension. */
AgentSession.systemNote = () => '';

/** A logo's SVG by its name (media/tools); set by the extension. @type {(name: string) => string} */
AgentSession.logoSvg = () => '';

/** A provider refused an account's saved key (see credentialRejected); the extension reads its status again. */
AgentSession.onCredentialRejected = () => {};

/** Writes to the extension's log; set by the extension. */
AgentSession.log = () => {};

/** Awaited before an agent process starts (the extension waits there for a component update). */
AgentSession.beforeStart = async () => {};

module.exports = { AgentSession, shownFiles, unfenced };
