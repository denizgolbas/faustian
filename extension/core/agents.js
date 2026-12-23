// How Faustian starts an agent, with no editor: the tools it knows, where their programs are, the
// environment that points a tool at an account's own folder, and the ACP command. The editor
// (extension.js) and a job's runner (jobs/runner.js) both start agents through this file, so a job
// runs an agent exactly as a chat tab does. Only Node's own modules and i18n.js are used.
const fs = require('fs');
const os = require('os');
const path = require('path');
const platform = require('../platform');
const { t } = require('../i18n');
const shims = require('../devices/shims');

const HOME = os.homedir();
const DATA_DIR = path.join(HOME, '.faustian');
const ACCOUNTS_FILE = path.join(DATA_DIR, 'accounts.json');
const ADAPTERS_DIR = path.join(DATA_DIR, 'adapters');
const ADAPTERS = path.join(ADAPTERS_DIR, 'node_modules', '@agentclientprotocol');
// When the editor is launched from the desktop the PATH is short, so well-known install
// directories are searched too (each system's own, see platform.js).
const SEARCH_PATH = platform.searchPath(HOME);
const PATH_VALUE = SEARCH_PATH.join(path.delimiter);
/** Where programs keep their data by the XDG convention; the user's own setting wins. */
const XDG_DATA = process.env.XDG_DATA_HOME || path.join(HOME, '.local', 'share');
const TOOLS = {
  claude: { name: 'Claude Code', env: 'CLAUDE_CONFIG_DIR', home: '.claude', login: 'claude', adapter: 'claude-agent-acp', binaryEnv: 'CLAUDE_CODE_EXECUTABLE' },
  codex: { name: 'Codex', env: 'CODEX_HOME', home: '.codex', login: 'codex login', adapter: 'codex-acp', binaryEnv: 'CODEX_PATH' },
  gemini: { name: 'Gemini CLI', env: 'GEMINI_CLI_HOME', home: '.gemini', login: 'gemini', acpArgs: ['--acp'] },
  grok: { name: 'Grok', env: 'GROK_HOME', home: '.grok', login: 'grok login', acpArgs: ['agent', 'stdio'] },
  // OpenCode keeps its sign-ins (one per model provider) and its chats in its data folder, which follows
  // XDG_DATA_HOME; a separate account gets a data folder of its own. `open`: it also works with no
  // sign-in at all, on its free models.
  opencode: { name: 'OpenCode', env: 'XDG_DATA_HOME', home: path.join(XDG_DATA, 'opencode'), login: 'opencode auth login', acpArgs: ['acp'], open: true },
  // DeepSeek runs on OpenCode, which speaks ACP itself and has DeepSeek's API as one of its model
  // providers (DeepSeek's own documentation lists it). The card is an OpenCode data folder of its own
  // whose sign-in is a DeepSeek API key, entered in OpenCode's own prompt; `toolEnv` makes a DeepSeek
  // model the one a new chat starts with (OpenCode would otherwise pick one of its free models).
  // Every model OpenCode offers stays selectable in the composer. `via`: the program it runs on.
  deepseek: { name: 'DeepSeek', binary: 'opencode', via: 'opencode', env: 'XDG_DATA_HOME', home: path.join(XDG_DATA, 'opencode'), login: 'opencode auth login --provider deepseek', acpArgs: ['acp'], toolEnv: { OPENCODE_CONFIG_CONTENT: JSON.stringify({ model: 'deepseek/deepseek-flash' }) } },
  // Antigravity keeps one sign-in in the system keyring; there is no account directory to separate.
  antigravity: { name: 'Antigravity', binary: 'agy', home: '.gemini', login: 'agy acp --login', acpArgs: ['acp'], single: true },
};

/** Name of a tool's executable. */
const binaryOf = (tool) => TOOLS[tool].binary || tool;

/** The message for a tool whose program is missing; a tool that runs on another one names that one. */
function notInstalledText(id) {
  const tool = TOOLS[id];
  if (!tool) { return t('notInstalled', id); }
  return tool.via ? t('notInstalledVia', tool.name, TOOLS[tool.via].name) : t('notInstalled', tool.name);
}

/** Finds the full path of an executable, or `null`. */
function which(name) {
  return platform.which(name, SEARCH_PATH);
}

/** The saved account cards, as they are on disk (read only: the editor adds and moves them). */
function readAccounts() {
  try { const list = JSON.parse(fs.readFileSync(ACCOUNTS_FILE, 'utf8')); return Array.isArray(list) ? list : []; } catch { return []; }
}

/**
 * The environment variables that make a tool use a separate account's directory; none for a tool's own sign-in.
 * @returns {Record<string,string>}
 */
function accountEnv(account) {
  const tool = TOOLS[account.tool];
  if (account.isDefault || !tool.env) { return {}; }
  const env = { [tool.env]: account.directory };
  // XDG_DATA_HOME is read by other programs too, and the agent's commands inherit it. mise keeps its
  // installed tools there, so it is pointed back at its real folder.
  const mise = path.join(XDG_DATA, 'mise');
  if (tool.env === 'XDG_DATA_HOME' && !process.env.MISE_DATA_DIR && fs.existsSync(mise)) { env.MISE_DATA_DIR = mise; }
  return env;
}

/**
 * The command that starts the agent in ACP mode. The account directory is passed as an environment variable.
 * @returns {{executable: string, args: string[], env: object}}
 */
function commandFor(account) {
  const tool = TOOLS[account.tool];
  if (!tool) { throw new Error(notInstalledText(account.tool)); }
  // Tests and measurements only: every chat runs the stand-in agent (test/stub-agent.js) on the
  // editor's own Node. Ignored unless the variable is set.
  // With faustian.devices.inPreview the device shims come first on the agent's PATH (devices/shims.js).
  const PATH = shims.prependTo(PATH_VALUE);
  if (process.env.FAUSTIAN_TEST_AGENT) { return { executable: process.execPath, args: [process.env.FAUSTIAN_TEST_AGENT], env: { ELECTRON_RUN_AS_NODE: '1', PATH, STUB_AGENT_TOOL: account.tool, ...accountEnv(account) } }; }
  const binary = which(binaryOf(account.tool));
  if (!binary) { throw new Error(notInstalledText(account.tool)); }
  const env = { PATH, ...(tool.toolEnv || {}), ...accountEnv(account) };
  // Tools that speak ACP themselves need no adapter.
  if (tool.acpArgs) { return { executable: binary, args: tool.acpArgs, env }; }
  const node = which('node');
  if (!node) { throw new Error(t('nodeMissing')); }
  const entry = path.join(ADAPTERS, tool.adapter, 'dist', 'index.js');
  if (!fs.existsSync(entry)) { throw Object.assign(new Error(t('adaptersMissing')), { missingAdapters: true }); }
  // Make the adapter use the agent installed on this machine instead of its bundled copy. On Windows
  // an npm-installed Claude is a `.cmd` the adapter cannot start; its script runs on Node instead.
  const shim = account.tool === 'claude' && /\.cmd$/i.test(binary) ? platform.readShim(binary) : null;
  env[tool.binaryEnv] = shim && shim.js ? shim.target : binary;
  return { executable: node, args: [entry], env };
}

/** The MCP sources (see mcp.js) an account's tool already reads by itself, so they are not given twice. */
function nativeMcp(account) {
  const tool = TOOLS[account.tool];
  const home = account.isDefault || !tool.env ? (path.isAbsolute(tool.home) ? tool.home : path.join(HOME, tool.home)) : account.directory;
  const same = (a, b) => { try { return fs.realpathSync(a) === fs.realpathSync(b); } catch { return false; } };
  const native = [];
  if (account.tool === 'claude' && (account.isDefault || same(path.join(home, '.claude.json'), path.join(HOME, '.claude.json')))) { native.push('claude'); }
  if (account.tool === 'codex' && same(path.join(home, 'config.toml'), path.join(HOME, '.codex', 'config.toml'))) { native.push('codex'); }
  if (account.tool === 'antigravity' || (account.tool === 'gemini' && account.isDefault)) { native.push('gemini'); }
  return native;
}

module.exports = { HOME, DATA_DIR, ACCOUNTS_FILE, ADAPTERS_DIR, ADAPTERS, SEARCH_PATH, PATH_VALUE, XDG_DATA, TOOLS, binaryOf, notInstalledText, which, readAccounts, accountEnv, commandFor, nativeMcp };
