// ACP (Agent Client Protocol) connection: runs the agent as a child process and exchanges
// one JSON-RPC 2.0 message per line over stdio. No terminal is involved.
const platform = require('./platform');

class ACPConnection {
  /**
   * @param {string} executable Full path of the program to run.
   * @param {string[]} args Arguments.
   * @param {Record<string,string>} env Extra environment variables (such as the account directory).
   * @param {string} cwd Working directory.
   */
  constructor(executable, args, env, cwd) {
    this.spec = { executable, args, env, cwd };
    this.nextId = 1;
    this.pending = new Map();
    this.buffer = '';
    this.stderrTail = '';
    /** @type {(method: string, params: any) => void} */
    this.onNotification = () => {};
    /** Request from the agent; returning `undefined` answers "method not found". @type {(method: string, params: any) => Promise<any>} */
    this.onRequest = async () => undefined;
    /** @type {(code: number|null, stderr: string) => void} */
    this.onExit = () => {};
  }

  start() {
    const { executable, args, env, cwd } = this.spec;
    // PATH is set under the one name the system uses (Windows has `Path`); a `.cmd` agent starts
    // without a shell (see platform.spawnSpec).
    const merged = { ...process.env, ...env };
    this.child = platform.spawnProgram(executable, args, { cwd, env: env && env.PATH ? platform.withPath(merged, env.PATH) : merged, stdio: ['pipe', 'pipe', 'pipe'] });
    this.child.stdout.setEncoding('utf8');
    this.child.stdout.on('data', (chunk) => this.consume(chunk));
    this.child.stderr.setEncoding('utf8');
    this.child.stderr.on('data', (chunk) => { this.stderrTail = (this.stderrTail + chunk).slice(-2000); });
    this.child.on('error', (err) => this.finish(null, String(err.message)));
    this.child.on('exit', (code) => this.finish(code, this.stderrTail));
  }

  /** Sends a request and resolves with the `result` of the response. */
  request(method, params) {
    return new Promise((resolve, reject) => {
      // A process that has exited answers nothing: the request fails at once instead of waiting for good.
      if (this.finished) { reject(Object.assign(new Error('The agent process exited'), { code: 'AGENT_EXITED' })); return; }
      const id = this.nextId++;
      this.pending.set(id, { resolve, reject });
      this.write({ jsonrpc: '2.0', id, method, params });
    });
  }

  /** Sends a notification (no response expected). */
  notify(method, params) {
    this.write({ jsonrpc: '2.0', method, params });
  }

  stop() {
    // The agent and everything it started (on Windows a kill would end only the first process).
    if (this.child && this.child.exitCode === null) { platform.killTree(this.child); }
  }

  write(message) {
    if (this.child && this.child.stdin.writable) { this.child.stdin.write(JSON.stringify(message) + '\n'); }
  }

  finish(code, stderr) {
    if (this.finished) { return; }
    this.finished = true;
    for (const p of this.pending.values()) { p.reject(Object.assign(new Error('The agent process exited'), { code: 'AGENT_EXITED' })); }
    this.pending.clear();
    this.onExit(code, stderr);
  }

  /** Splits incoming text into lines; every complete line is one message. */
  consume(chunk) {
    this.buffer += chunk;
    let nl;
    while ((nl = this.buffer.indexOf('\n')) >= 0) {
      const line = this.buffer.slice(0, nl);
      this.buffer = this.buffer.slice(nl + 1);
      if (!line.trim()) { continue; }
      let message;
      try { message = JSON.parse(line); } catch { continue; }
      this.dispatch(message);
    }
  }

  /** Routes a message by kind: request from the agent, notification, or response. */
  dispatch(message) {
    const { method, id } = message;
    const params = message.params || {};
    if (method && id !== undefined) {
      this.onRequest(method, params).then(
        (result) => this.write(result === undefined
          ? { jsonrpc: '2.0', id, error: { code: -32601, message: `Method not found: ${method}` } }
          : { jsonrpc: '2.0', id, result }),
        (err) => this.write({ jsonrpc: '2.0', id, error: { code: -32603, message: String(err && err.message || err) } }),
      );
    } else if (method) {
      this.onNotification(method, params);
    } else if (id !== undefined) {
      const p = this.pending.get(id);
      this.pending.delete(id);
      if (!p) { return; }
      if (message.error) { p.reject(new Error(message.error.message || 'Unknown error')); } else { p.resolve(message.result || {}); }
    }
  }
}

module.exports = { ACPConnection };
