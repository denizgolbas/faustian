// HUB-01: runs ACP `initialize` on each of v2's seven agent tools and records what they say about
// MCP (`agentCapabilities.mcpCapabilities`) and their versions, as a Markdown table.
//   node probe/hub01-probe.js [--adapters=<dir with node_modules/@agentclientprotocol>] [--out=<file.md>]
//
// Safe by construction: every agent runs with a fresh, empty HOME and an empty account folder
// (CLAUDE_CONFIG_DIR, CODEX_HOME, GEMINI_CLI_HOME, GROK_HOME, XDG_*), only `initialize` is sent
// (no session, no prompt, no sign-in), and the process is killed right after.
// Codex and Antigravity are not started (owner's rules). Antigravity: its one sign-in lives in the system keyring (not in a folder we can
// swap), and the owner's rule is that agents never use the Antigravity account.
const fs = require('fs');
const os = require('os');
const path = require('path');
const { spawn, execFileSync } = require('child_process');

const opt = Object.fromEntries(process.argv.slice(2).map((a) => { const b = a.replace(/^--/, ''); const at = b.indexOf('='); return at < 0 ? [b, 'true'] : [b.slice(0, at), b.slice(at + 1)]; }));
const ADAPTERS = path.resolve(opt.adapters || '/tmp/nbhdjh-adapters');
const which = (b) => { try { return execFileSync('/bin/sh', ['-c', `command -v ${b}`], { encoding: 'utf8' }).trim(); } catch { return ''; } };
const version = (b, args = ['--version']) => { try { return execFileSync(which(b), args, { encoding: 'utf8', timeout: 20000, env: process.env }).trim().split('\n')[0]; } catch (e) { return `? (${e.code || 'error'})`; } };
const adapter = (name) => path.join(ADAPTERS, 'node_modules/@agentclientprotocol', name);
const adapterVersion = (name) => { try { return require(path.join(adapter(name), 'package.json')).version; } catch { return '?'; } };

// v2 extension/core/agents.js TOOLS, and commandFor(): how each tool is started in ACP mode.
const TOOLS = [
  { id: 'claude', name: 'Claude Code', cli: 'claude', via: `claude-agent-acp ${adapterVersion('claude-agent-acp')}`, cmd: () => [which('node'), [path.join(adapter('claude-agent-acp'), 'dist/index.js')]], env: (d) => ({ CLAUDE_CONFIG_DIR: d, CLAUDE_CODE_EXECUTABLE: which('claude') }) },
  // Not started again: the owner's rule is never to use Codex (one unsigned-in `initialize` was run on 2026-12-24; RAPOR §6).
  { id: 'codex', name: 'Codex', cli: 'codex', via: `codex-acp ${adapterVersion('codex-acp')}`, skip: 'not started: owner rule (never use Codex); the 2026-12-24 table row came from one unsigned-in initialize', cmd: () => [which('node'), [path.join(adapter('codex-acp'), 'dist/index.js')]], env: (d) => ({ CODEX_HOME: d, CODEX_PATH: which('codex') }) },
  { id: 'gemini', name: 'Gemini CLI', cli: 'gemini', via: 'native `--acp`', cmd: () => [which('gemini'), ['--acp']], env: (d) => ({ GEMINI_CLI_HOME: d }) },
  { id: 'grok', name: 'Grok', cli: 'grok', via: 'native `agent stdio`', cmd: () => [which('grok'), ['agent', 'stdio']], env: (d) => ({ GROK_HOME: d }) },
  { id: 'opencode', name: 'OpenCode', cli: 'opencode', via: 'native `acp`', cmd: () => [which('opencode'), ['acp']], env: (d) => ({ XDG_DATA_HOME: d }) },
  { id: 'deepseek', name: 'DeepSeek (on OpenCode)', cli: 'opencode', via: 'native `acp` + DeepSeek model', cmd: () => [which('opencode'), ['acp']], env: (d) => ({ XDG_DATA_HOME: d, OPENCODE_CONFIG_CONTENT: JSON.stringify({ model: 'deepseek/deepseek-flash' }) }) },
  { id: 'antigravity', name: 'Antigravity', cli: 'agy', via: 'native `acp`', skip: 'not started: owner rule (never use the Antigravity account; its sign-in is in the system keyring, which an empty HOME does not hide)' },
];

function probe(tool) {
  return new Promise((resolve) => {
    const home = fs.mkdtempSync(path.join(os.tmpdir(), `hub01-${tool.id}-`));
    const acct = path.join(home, 'account'); fs.mkdirSync(acct);
    const [exe, args] = tool.cmd();
    const env = { PATH: process.env.PATH, HOME: home, USERPROFILE: home, XDG_CONFIG_HOME: path.join(home, '.config'), XDG_CACHE_HOME: path.join(home, '.cache'), XDG_STATE_HOME: path.join(home, '.state'), TERM: 'dumb', ...tool.env(acct) };
    const started = Date.now();
    const child = spawn(exe, args, { env, cwd: home, stdio: ['pipe', 'pipe', 'pipe'] });
    let buf = ''; let err = ''; let done = false;
    const finish = (r) => { if (done) { return; } done = true; try { child.kill('SIGKILL'); } catch { /* gone */ } setTimeout(() => fs.rmSync(home, { recursive: true, force: true }), 500); resolve({ ...r, ms: Date.now() - started }); };
    const timer = setTimeout(() => finish({ error: `no answer in 120 s; stderr: ${err.slice(-200)}` }), 120000);
    child.on('error', (e) => { clearTimeout(timer); finish({ error: e.message }); });
    child.on('exit', (code) => { clearTimeout(timer); finish({ error: `exited ${code}; stderr: ${err.trim().slice(-200)}` }); });
    child.stderr.on('data', (d) => { err += d; });
    child.stdout.on('data', (d) => {
      buf += d;
      let at;
      while ((at = buf.indexOf('\n')) >= 0) {
        const line = buf.slice(0, at); buf = buf.slice(at + 1);
        let m; try { m = JSON.parse(line); } catch { continue; }
        if (m.id === 1) { clearTimeout(timer); finish(m.error ? { error: JSON.stringify(m.error) } : { result: m.result }); }
      }
    });
    child.stdin.write(JSON.stringify({ jsonrpc: '2.0', id: 1, method: 'initialize', params: { protocolVersion: 1, clientCapabilities: { fs: { readTextFile: false, writeTextFile: false }, terminal: false }, clientInfo: { name: 'faustian-hub01-probe', version: '0' } } }) + '\n');
  });
}

(async () => {
  const rows = [];
  for (const tool of TOOLS) {
    const cliVersion = !which(tool.cli) ? 'not installed' : tool.skip ? '(not run)' : version(tool.cli);
    if (tool.skip || !which(tool.cli)) { rows.push({ tool, cliVersion, skip: tool.skip || 'not installed' }); console.error(`${tool.id}: skipped`); continue; }
    const r = await probe(tool);
    console.error(`${tool.id}: ${r.error ? 'error ' + r.error : 'ok'} (${r.ms} ms)`);
    rows.push({ tool, cliVersion, ...r });
  }
  const cell = (v) => (v === undefined ? '—' : v === true ? '✓' : v === false ? '✗' : String(v));
  const lines = [
    '| Araç | CLI sürümü | ACP yolu | ACP sürümü | agentInfo | mcp `http` | mcp `sse` | mcp `acp` | `loadSession` | Not |',
    '|---|---|---|---|---|---|---|---|---|---|',
  ];
  for (const r of rows) {
    const c = (r.result && r.result.agentCapabilities) || {};
    const m = c.mcpCapabilities || {};
    const info = r.result && r.result.agentInfo ? `${r.result.agentInfo.name || ''} ${r.result.agentInfo.version || ''}`.trim() : '—';
    const note = r.skip ? r.skip : r.error ? `hata: ${r.error.replace(/\|/g, '/').replace(/\s+/g, ' ').slice(0, 160)}` : `${r.ms} ms; mcpCapabilities = \`${JSON.stringify(c.mcpCapabilities ?? null)}\``;
    lines.push(`| ${r.tool.name} | ${r.cliVersion.replace(/\|/g, '/')} | ${r.tool.via} | ${cell(r.result && r.result.protocolVersion)} | ${info} | ${r.result ? cell(!!m.http) : '—'} | ${r.result ? cell(!!m.sse) : '—'} | ${r.result ? cell(!!m.acp) : '—'} | ${r.result ? cell(!!c.loadSession) : '—'} | ${note} |`);
  }
  const md = lines.join('\n') + '\n';
  if (opt.out) { fs.writeFileSync(opt.out, md); }
  process.stdout.write(md);
  fs.writeFileSync(path.join(__dirname, 'hub01-raw.json'), JSON.stringify(rows.map((r) => ({ tool: r.tool.id, cliVersion: r.cliVersion, via: r.tool.via, skip: r.skip, error: r.error, ms: r.ms, result: r.result })), null, 2) + '\n');
})();
