// Faustian extension: one shared chat screen for Claude, Codex, Gemini and Antigravity.
// Pick an account, the agent starts without a terminal (over ACP), and the chat opens in an editor tab.
const vscode = require('vscode');
const fs = require('fs');
const os = require('os');
const path = require('path');
const { execFileSync } = require('child_process');
const { AgentSession, shownFiles } = require('./session');
const { SidePanel } = require('./sidebar');
const usage = require('./usage');
const { readStatus } = usage;
const { NotesProvider } = require('./notes');
const { recentPreviews, roots: previewRoots } = require('./previews');
const { registerViewers, VIEWERS } = require('./viewers');
const projects = require('./projects');
const remote = require('./remote/client');
const jobsWindow = require('./jobs/window');
// Faustian across computers: its screens and the window's part (docs/plans/multi-machine.md).
const machinesui = require('./machinesui');
const { PreviewPanel } = require('./preview');
const { BrowserCards } = require('./previewbrowser');
const agentBrowser = require('./agentbrowser');
const devicesui = require('./devicesui');
const i18n = require('./i18n');
const tokenlog = require('./tokenlog');
const chats = require('./chats');
const chattree = require('./chattree');
const handover = require('./handover');
const chatoutcome = require('./chatoutcome');
const { HistoryPanel } = require('./history');
const report = require('./report');
const backup = require('./backup');
const browser = require('./browser');
const mcp = require('./mcp');
const agentLink = require('./mcp-server/window');
const mcpClients = require('./mcp-server/clients');
const dockerui = require('./dockerui');
const resourcesui = require('./resourcesui');
const agentmarks = require('./agentmarks');
const updates = require('./updates');
const names = require('./names');
const platform = require('./platform');
const accountRoots = require('./accountroots');
const ownerGuard = require('./ownerguard');
const notices = require('./notices');
const exporter = require('./exporter');
const workitems = require('./workitems/window');
const balance = require('./balance');
const procs = require('./resources/procs');
const { Sleeper, reasonText, claudeOwnServers, claudeJsonPath } = require('./sleep');
const { cleanView, withDraft, mergeDrafts } = require('./chatview');
const chatflags = require('./chatflags');
const { VoiceMode } = require('./voice');
const { Speaker } = require('./voice/speaker');
const { Listener } = require('./voice/stt');

const { t } = i18n;
const HOME = os.homedir();
const DATA_DIR = path.join(HOME, '.faustian');
// How agents are started, shared with a job's runner (see core/agents.js).
const { ACCOUNTS_FILE, ADAPTERS_DIR, ADAPTERS, SEARCH_PATH, PATH_VALUE, TOOLS, binaryOf, notInstalledText, which, accountEnv, commandFor, nativeMcp } = require('./core/agents');
const ADAPTER_PACKAGES = ['@agentclientprotocol/claude-agent-acp@0.116.0', '@agentclientprotocol/codex-acp@2.13.0'];

/** Each tool's own colour, used by the first account of that tool. */
const TOOL_COLORS = { claude: '#d97757', codex: '#10a37f', gemini: '#4f8cfa', antigravity: '#9a7bf7', grok: '#c2c8d0', opencode: '#fab283', deepseek: '#4d6bfe' };
/** Colours handed to further accounts, so two accounts of one tool can be told apart. */
const ACCOUNT_COLORS = ['#e5b93c', '#e06c9f', '#3fbfbf', '#a3c94a', '#c98b5e', '#7f8cf5', '#d95f5f', '#5fb0d9'];

/** Open sessions: session id → { session, panel }. */
const open = new Map();
/** Virtual document contents for the diff view. */
const diffTexts = new Map();
/** Who each agent may message: session id → set of session ids. One way: A → B does not imply B → A. */
const links = new Map();
/** Automatic agent-to-agent messages allowed between two messages from the user. */
const AUTO_RELAY_LIMIT = 8;
/** Last read status per account id (sign-in, plan, usage). */
const statuses = new Map();
/** Side panels, set in `activate`. @type {{accounts: SidePanel, previews: SidePanel}} */
let panels = null;
/** The Faustian shell (docs/plans/redesign/shell-architecture.md); set in `activate`. @type {import('./shell/window').Shell|null} */
let shell = null;
/** Ajanlar drawn by the shell (shell/areas/ajanlar.js): holds the chats while the shell is on; set in `activate`. */
let ajanlar = null;
/** What Pano's states do with one click (shell/fixes.js); set in `activate`. */
let shellFixes = null;

const HIDDEN_FILE = path.join(DATA_DIR, 'hidden.json');

/** Tools whose own (default) sign-in the user removed from the list; they are not added back by themselves. */
function hiddenDefaults() {
  try { return JSON.parse(fs.readFileSync(HIDDEN_FILE, 'utf8')); } catch { return []; }
}

function setHidden(tool, hidden) {
  if (!ownerGuard.allow('accounts')) { return; }
  const list = hiddenDefaults().filter((x) => x !== tool);
  if (hidden) { list.push(tool); }
  fs.mkdirSync(DATA_DIR, { recursive: true, mode: 0o700 });
  fs.writeFileSync(HIDDEN_FILE, JSON.stringify(list), { mode: 0o600 });
}

/** The ready colours offered when an account's colour is changed. */
const PALETTE = [...new Set([...Object.values(TOOL_COLORS), ...ACCOUNT_COLORS])];

/** The account entry for a tool's own sign-in. */
const defaultAccount = (id) => ({ id: `${id}-default`, tool: id, label: t('defaultLabel'), directory: path.resolve(HOME, TOOLS[id].home), isDefault: true });

/**
 * What a card's own folder shares with the tool's usual folder, through links: the settings,
 * instructions, commands and skills, so the agent behaves the same as in the terminal; with
 * `history`, the earlier chats too. Never the sign-in.
 */
const SHARED = {
  claude: { settings: ['settings.json', 'CLAUDE.md', 'commands', 'agents', 'skills', 'plugins', 'hooks', 'output-styles'], history: ['projects'] },
  codex: { settings: ['config.toml', 'AGENTS.md', 'prompts', 'skills'], history: ['sessions', 'archived_sessions'] },
};

/** Links the shared parts of the tool's usual folder into a card's own folder (see SHARED). */
function linkShared(tool, directory, history) {
  const shared = SHARED[tool];
  if (!shared) { return; }
  const from = path.resolve(HOME, TOOLS[tool].home);
  for (const name of [...shared.settings, ...(history ? shared.history : [])]) {
    const source = path.join(from, name);
    const target = path.join(directory, name);
    try {
      if (fs.existsSync(source) && !fs.existsSync(target) && !fs.lstatSync(target, { throwIfNoEntry: false })) { platform.linkPath(source, target); }
    } catch { /* a part that cannot be linked is simply not shared */ }
  }
}

/**
 * A card that used a tool's usual sign-in (shared with the terminal and other editors, so it
 * changed whenever that sign-in did) gets a folder of its own, keeping its id, name and colour.
 * Its earlier chats and the tool's settings stay reachable through links; it is signed in once.
 * @returns {boolean} True when the card was moved.
 */
function moveToOwnFolder(account) {
  if (!account.isDefault || TOOLS[account.tool].single) { return false; }
  const directory = path.join(DATA_DIR, 'accounts', account.id);
  fs.mkdirSync(directory, { recursive: true, mode: 0o700 });
  linkShared(account.tool, directory, true);
  account.sharedFrom = account.directory;
  account.directory = directory;
  account.isDefault = false;
  log('card moved to its own folder', { account: account.id });
  return true;
}

/** Cards moved to their own folder in this run, for the one-time notice. */
const movedCards = [];

/**
 * Reads the saved accounts. Cards on a tool's shared sign-in are moved to folders of their own; a
 * tool with a single sign-in (Antigravity) gets its card as soon as it is installed, since it has
 * no other way to be used.
 */
function loadAccounts() {
  let accounts = [];
  try { accounts = JSON.parse(fs.readFileSync(ACCOUNTS_FILE, 'utf8')); } catch { /* no accounts file yet */ }
  let added = false;
  for (const account of accounts) {
    if (!ownerGuard.blocked()) { if (moveToOwnFolder(account)) { movedCards.push(account); added = true; } }
  }
  const hidden = hiddenDefaults();
  for (const [id, tool] of Object.entries(TOOLS)) {
    if (hidden.includes(id) || !tool.single) { continue; }
    if (!accounts.some((a) => a.tool === id) && which(binaryOf(id))) {
      accounts.push(defaultAccount(id));
      added = true;
    }
  }
  // Every account has a colour of its own: its chat tab, its card and its chats are shown in it.
  for (const account of accounts) {
    if (account.color) { continue; }
    const taken = new Set(accounts.map((a) => a.color).filter(Boolean));
    account.color = !taken.has(TOOL_COLORS[account.tool]) ? TOOL_COLORS[account.tool] : ACCOUNT_COLORS.find((c) => !taken.has(c)) || TOOL_COLORS[account.tool];
    added = true;
  }
  if (added) { saveAccounts(accounts, { quiet: true }); }
  return accounts;
}

function saveAccounts(accounts, how) {
  if (!ownerGuard.allow('accounts', how)) { return; }
  fs.mkdirSync(DATA_DIR, { recursive: true, mode: 0o700 });
  fs.writeFileSync(ACCOUNTS_FILE, JSON.stringify(accounts, null, 2), { mode: 0o600 });
}

/** Turns a short name into a directory-safe slug: "İş Hesabı" → "is-hesabi". */
function slug(text) {
  const map = { ç: 'c', ğ: 'g', ı: 'i', ö: 'o', ş: 's', ü: 'u', İ: 'i' };
  return text.replace(/[çğıöşüİ]/g, (c) => map[c]).toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '') || 'account';
}

/**
 * Adds an account: asks for the tool and a short name, creates the account's own directory and runs
 * the tool's sign-in command in the editor's terminal (the sign-in itself happens in the browser).
 */
async function addAccount(preset) {
  if (!ownerGuard.allow('accounts', { always: true })) { return; }
  // The shell's Accounts page names the tool (its "Hesap ekle" tiles); the list asks otherwise.
  const tool = typeof preset === 'string' && TOOLS[preset] ? { label: TOOLS[preset].name, id: preset } : await vscode.window.showQuickPick(Object.entries(TOOLS).map(([id, def]) => ({ label: def.name, id, ...(def.via ? { description: t('viaTool', TOOLS[def.via].name) } : {}) })), { placeHolder: t('pickTool') });
  if (!tool) { return; }
  if (!which(binaryOf(tool.id))) { vscode.window.showErrorMessage(notInstalledText(tool.id)); return; }
  const wasHidden = hiddenDefaults().includes(tool.id);
  if (TOOLS[tool.id].single) {
    // One sign-in only: adding means having its card (back) and signing in to it.
    if (wasHidden) { restoreDefault(tool.id); }
    const account = loadAccounts().find((a) => a.tool === tool.id);
    if (panels) { panels.accounts.refresh(); }
    if (account && statuses.get(account.id)?.auth !== 'ok') { await signIn(account); }
    return;
  }
  const label = await vscode.window.showInputBox({ prompt: t('accountName'), placeHolder: t('accountNameHint') });
  if (!label) { return; }
  const accounts = loadAccounts();
  const id = `${tool.id}-${slug(label)}`;
  if (accounts.some((a) => a.id === id)) { vscode.window.showErrorMessage(t('accountExists')); return; }
  const directory = path.join(DATA_DIR, 'accounts', id);
  fs.mkdirSync(directory, { recursive: true, mode: 0o700 });
  // The new card uses the same settings and skills as the terminal; its sign-in is its own.
  linkShared(tool.id, directory, false);
  accounts.push({ id, tool: tool.id, label, directory, isDefault: false });
  saveAccounts(accounts);
  if (panels) { panels.accounts.refresh(); }
  await signIn({ id, tool: tool.id, label, directory, isDefault: false });
  vscode.window.showInformationMessage(t('accountAdded', tool.label, label));
}

/** Puts a tool's own sign-in back on the list after it was removed. */
function restoreDefault(tool) {
  setHidden(tool, false);
  const accounts = loadAccounts();
  // Not signed in at all: it is not added by itself, so add its card for signing in.
  if (TOOLS[tool].single && !accounts.some((a) => a.tool === tool && a.isDefault)) { saveAccounts([...accounts, defaultAccount(tool)]); }
  refreshUsage();
}

/** Installs the pinned components that let Claude and Codex speak ACP (downloads from npm). */
async function installAdapters() {
  const npm = which('npm');
  if (!npm) { vscode.window.showErrorMessage(t('npmMissing')); return false; }
  fs.mkdirSync(ADAPTERS_DIR, { recursive: true });
  const manifest = path.join(ADAPTERS_DIR, 'package.json');
  if (!fs.existsSync(manifest)) { fs.writeFileSync(manifest, '{"name":"faustian-adapters","private":true}'); }
  const code = await vscode.window.withProgress({ location: vscode.ProgressLocation.Notification, title: t('adaptersInstalling') }, () => new Promise((resolve) => {
    const child = platform.spawnProgram(npm, ['install', '--prefix', ADAPTERS_DIR, '--no-audit', '--no-fund', ...ADAPTER_PACKAGES], { env: platform.withPath(process.env, PATH_VALUE), stdio: 'ignore' });
    child.on('error', () => resolve(-1));
    child.on('exit', resolve);
  }));
  if (code !== 0) { vscode.window.showErrorMessage(t('adaptersFailed', code)); return false; }
  vscode.window.showInformationMessage(t('adaptersDone'));
  return true;
}

/** True when an installed component is older than the pinned one (a missing one is installed on demand). */
function adaptersOutdated() {
  return ADAPTER_PACKAGES.some((spec) => {
    const at = spec.lastIndexOf('@');
    const name = spec.slice(0, at);
    try { return JSON.parse(fs.readFileSync(path.join(ADAPTERS, ...name.split('/').slice(1), 'package.json'), 'utf8')).version !== spec.slice(at + 1); } catch { return false; }
  });
}

/**
 * Brings installed components up to the pinned versions when Faustian starts, before any agent
 * runs on them; agents wait for it (see AgentSession.beforeStart).
 */
async function updateAdapters() {
  if (!fs.existsSync(ADAPTERS_DIR) || !adaptersOutdated()) { return; }
  const npm = which('npm');
  if (!npm) { return; }
  const code = await vscode.window.withProgress({ location: vscode.ProgressLocation.Notification, title: t('adaptersUpdating') }, () => new Promise((resolve) => {
    const child = platform.spawnProgram(npm, ['install', '--prefix', ADAPTERS_DIR, '--no-audit', '--no-fund', ...ADAPTER_PACKAGES], { env: platform.withPath(process.env, PATH_VALUE), stdio: 'ignore' });
    child.on('error', () => resolve(-1));
    child.on('exit', resolve);
  }));
  log('components updated', { code, packages: ADAPTER_PACKAGES });
}

/** The bird nicknames of earlier versions: a chat brought back with one gets a new name. */
const OLD_NICKNAMES = new Set(['Eagle', 'Hawk', 'Falcon', 'Kestrel', 'Crane', 'Stork', 'Gull', 'Owl', 'Heron', 'Swift', 'Kartal', 'Şahin', 'Atmaca', 'Doğan', 'Turna', 'Leylek', 'Martı', 'Baykuş', 'Balaban', 'Ebabil']);
const oldNickname = (name) => !name || OLD_NICKNAMES.has(name) || /^(Bird|Kuş) \d+$/.test(name);

/** The first name of the chosen style (`faustian.agentNames`) that no open chat has; a numbered one when all are taken. */
function nextNickname() {
  const used = new Set([...open.values()].map((o) => o.session.nickname));
  return names.nextName(used, (n) => t('nameFallback', n));
}

/** What a chat's tab shows: the topic once it is known, the model before that. */
function titleOf(session) {
  return session.topic() || session.modelName() || TOOLS[session.account.tool].name;
}

const LOGOS_DIR = path.join(DATA_DIR, 'logos');
/** Bundled tool logos as SVG text, read once. */
const toolLogos = new Map();

/** The logo of a tool as inline SVG (from `media/tools`), or `null` when none is bundled. */
function toolLogo(tool) {
  if (!toolLogos.has(tool)) {
    let svg = null;
    try { svg = fs.readFileSync(path.join(__dirname, 'media', 'tools', `${tool}.svg`), 'utf8'); } catch { /* no logo for this tool */ }
    toolLogos.set(tool, svg);
  }
  return toolLogos.get(tool);
}

/**
 * A logo the user put in ~/.faustian/logos for a tool (`claude.svg`, `codex.png`…), as an address
 * the accounts panel can load. It takes the place of the bundled logo.
 */
function logoOf(tool) {
  for (const ext of ['.svg', '.png', '.webp', '.jpg']) {
    const file = path.join(LOGOS_DIR, tool + ext);
    if (fs.existsSync(file)) { return panels && panels.accounts.fileUri(file); }
  }
  return null;
}

/**
 * The account a card is signed in to, as the token log knows it ("claude:<account id>"), or null
 * before the card's sign-in has been read.
 */
function ownerKey(account) {
  const status = statuses.get(account.id);
  return status && status.identity ? `${account.tool}:${status.identity}` : null;
}

/**
 * Card id → owner, for log lines written without an owner (see tokenlog.ownerOf): what the cards
 * are signed in to now, over what removed cards were last seen signed in to.
 */
function owners() {
  const seen = tokenlog.db.cardOwners();
  return { ...seen, ...Object.fromEntries(loadAccounts().map((a) => [a.id, ownerKey(a) || seen[a.id] || a.id])) };
}

/** The accounts panel state: saved accounts with their last read status. */
function accountsState() {
  const accounts = loadAccounts();
  // What each account used in this Faustian; the bars above it are the whole account's, everyone's use.
  const mine = tokenlog.recentTotals(Date.now(), owners());
  return {
    palette: PALETTE,
    accounts: accounts.map((a, index) => {
      const status = statuses.get(a.id) || null;
      // An earlier account of the same tool that is signed in to the very same account.
      const twin = status && status.identity && accounts.slice(0, index).find((b) => b.tool === a.tool && statuses.get(b.id)?.identity === status.identity);
      return { id: a.id, tool: a.tool, label: a.label, color: a.color, group: a.group || '', logo: logoOf(a.tool), logoSvg: toolLogo(a.tool), isDefault: !!a.isDefault, single: !!TOOLS[a.tool].single, open: !!TOOLS[a.tool].open, status, mine: mine.get(ownerKey(a) || a.id) || null, sameAs: twin ? `${TOOLS[twin.tool].name} · ${twin.label}` : null };
    }),
  };
}

/** Folders whose .mcp.json is read: the open folders, the open chats' folders and the known projects. */
function mcpFolders() {
  return [...new Set([...workspacePaths(), ...[...open.values()].map((o) => o.session.cwd), ...projects.list().map((p) => p.path)])].filter((d) => d && d !== HOME);
}

/** A command or address as the MCP panel shows it: what looks like a key is hidden. */
function shownTarget(s) {
  if (s.type !== 'stdio') {
    try { const u = new URL(s.url); return `${u.origin}${u.pathname}`; } catch { return s.url ? '••••' : ''; }
  }
  const secret = (a) => /^(sk-|ghp_|gho_|xox|eyJ)/.test(a) || (a.length >= 24 && /^[A-Za-z0-9_\-.=+]+$/.test(a));
  return [s.command, ...s.args].map((a, i, all) => (secret(a) || /(token|key|secret|password)$/i.test(all[i - 1] || '') ? '••••' : a)).join(' ');
}

/** The MCP panel state: every server, where it comes from and which accounts get it. */
function mcpState() {
  const accounts = loadAccounts();
  const claudes = claudeSignIns(accounts);
  const native = new Map(accounts.map((a) => [a.id, nativeMcp(a)]));
  const name = (folder) => path.basename(folder);
  return {
    accounts: accounts.map((a) => ({ id: a.id, tool: a.tool, name: `${TOOLS[a.tool].name} · ${a.label}`, short: a.label, color: a.color || TOOL_COLORS[a.tool], logoSvg: toolLogo(a.tool) })),
    folders: [...new Set([...workspacePaths(), ...projects.list().filter((p) => p.lastUsed).map((p) => p.path)])].map((f) => ({ path: f, name: name(f) })),
    servers: mcp.all(mcpFolders()).map((s) => ({
      key: s.key, name: s.name, source: s.source, scope: s.scope, scopeShown: s.scope ? s.scope.replace(HOME, '~') : null, scopeName: s.scope ? name(s.scope) : null, type: s.type,
      target: shownTarget(s), envKeys: Object.keys(s.env), headerKeys: Object.keys(s.headers), enabled: s.enabled, allowed: accounts.filter((a) => mcp.gets(s, a)).map((a) => a.id),
      missing: !mcp.commandFound(s, s.scope, SEARCH_PATH), file: s.file.replace(HOME, '~'), native: accounts.filter((a) => native.get(a.id).includes(s.source)).map((a) => a.id),
      signIns: signInsOf(s, claudes),
    })),
  };
}

// ---- MCP sign-ins per account ----
// A server that signs in with OAuth is signed in to by each Claude account on its own; Claude keeps
// the sign-in with the account. Signing in from the MCP panel opens a chat-less session of that
// account with only that server: Claude asks for the sign-in as it would at a chat's start, the page
// opens in the account's own browser window, and the session closes once Claude says it went through.

/** Sign-ins under way, by `account|server`: the session waiting for it. @type {Map<string, {session: AgentSession, done: (ok: boolean) => void}>} */
const mcpSigningIn = new Map();

/** Claude accounts and what each has signed in to, read once per panel state. */
function claudeSignIns(accounts) {
  return accounts.filter((a) => a.tool === 'claude').map((a) => {
    let seen = new Map();
    try { seen = usage.claudeMcpSignIns(a); } catch { /* unreadable: shown as not signed in */ }
    let asked = {};
    try { asked = JSON.parse(fs.readFileSync(path.join(a.isDefault ? path.join(HOME, '.claude') : a.directory, 'mcp-needs-auth-cache.json'), 'utf8')) || {}; } catch { /* none */ }
    return { account: a, seen, asked: new Set(Object.keys(asked)) };
  });
}

/**
 * A server's sign-in per Claude account that gets it, or null for a server that does not sign in
 * (a command, or an address no account was ever asked to sign in to).
 */
function signInsOf(s, claudes) {
  if (s.type === 'stdio' || !claudes.some((c) => c.seen.has(s.name) || c.asked.has(s.name))) { return null; }
  return claudes.filter((c) => mcp.gets(s, c.account) || nativeMcp(c.account).includes(s.source)).map((c) => ({
    account: c.account.id,
    state: mcpSigningIn.has(`${c.account.id}|${s.name}`) ? 'busy' : c.seen.get(s.name) || 'out',
  }));
}

/**
 * Opens an MCP server's sign-in page where the user picks: the account's own browser window (which
 * remembers that account), their usual browser, or nowhere, with the address copied instead.
 * @returns {Promise<boolean>} False when the question was left unanswered.
 */
async function openSignInPage(account, url, server, from) {
  const choice = await vscode.window.showQuickPick([
    ...(browser.hasBrowser() ? [{ label: `$(window) ${t('mcpOpenOwn')}`, description: t('mcpOpenOwnHint', account.label), how: 'own' }] : []),
    { label: `$(globe) ${t('mcpOpenUsual')}`, description: t('mcpOpenUsualHint'), how: 'usual' },
    { label: `$(copy) ${t('mcpOpenCopy')}`, description: t('mcpOpenCopyHint'), how: 'copy' },
  ], { placeHolder: t('mcpOpenWhere', server || 'MCP', account.label), ignoreFocusOut: true });
  if (!choice) { return false; }
  if (choice.how === 'own') { browser.open(account.id, url); }
  else if (choice.how === 'usual') { browser.openUsual(url); }
  else { await vscode.env.clipboard.writeText(url); vscode.window.setStatusBarMessage(t('mcpOpenCopied'), 5000); }
  log('mcp sign-in opened', { account: account.id, server: server || null, from, how: choice.how });
  return true;
}

/**
 * Signs a Claude account in to one MCP server, from the MCP panel. `again` forgets the current
 * sign-in first, so Claude asks for a new one.
 */
async function mcpSignIn(account, server, again) {
  const key = `${account.id}|${server.name}`;
  if (mcpSigningIn.has(key)) { return; }
  if (again) { try { usage.forgetClaudeMcp(account, server.name); } catch (err) { log('mcp sign-out failed', { account: account.id, server: server.name, error: err.message }); } }
  let command;
  try { command = commandFor(account); } catch (err) { vscode.window.showErrorMessage(err.message); return; }
  const cwd = server.scope && fs.existsSync(server.scope) ? server.scope : HOME;
  const session = new AgentSession({ account, nickname: '', cwd, command });
  // Only this server, unless Claude reads it from its own settings (then it comes by itself).
  session.mcpServers = () => (nativeMcp(account).includes(server.source) ? [] : [mcp.entryOf(server)]);
  let finish;
  const done = new Promise((resolve) => { finish = resolve; });
  let asked = false;
  session.elicitation = (params) => {
    const name = (String(params.message || '').match(/MCP server (.+)$/) || [])[1] || '';
    if (params.mode !== 'url' || !params.url || name !== server.name) { return Promise.resolve({ action: 'cancel' }); }
    asked = true;
    return openSignInPage(account, params.url, server.name, 'panel').then((opened) => {
      if (opened) { return { action: 'accept' }; }
      finish('cancel');
      return { action: 'cancel' };
    });
  };
  session.elicitationDone = () => finish(true);
  mcpSigningIn.set(key, { session, done: finish });
  if (panels && panels.mcp) { panels.mcp.refresh(); }
  // Claude waits up to ten minutes for a sign-in; a server that asks for none is settled sooner.
  const timer = setTimeout(() => finish(false), 10 * 60 * 1000);
  const quiet = setTimeout(() => { if (!asked) { finish(null); } }, 45 * 1000);
  let ok = false;
  try {
    await session.connect();
    await session.open();
    ok = await done;
  } catch (err) {
    log('mcp sign-in failed', { account: account.id, server: server.name, error: err.message });
  } finally {
    clearTimeout(timer);
    clearTimeout(quiet);
    mcpSigningIn.delete(key);
    try { session.close(); } catch { /* already gone */ }
  }
  const now = (() => { try { return usage.claudeMcpSignIns(account).get(server.name); } catch { return null; } })();
  log('mcp sign-in finished', { account: account.id, server: server.name, ok, now });
  if (now === 'in') { vscode.window.setStatusBarMessage(t('mcpSignedInTo', server.name, account.label), 5000); }
  else if (ok === 'cancel') { /* the user stopped it */ }
  else if (ok !== null && ok !== undefined) { vscode.window.showWarningMessage(t('mcpSignInNotDone', server.name, account.label)); }
  else { vscode.window.showInformationMessage(t('mcpNoSignInAsked', server.name)); }
  if (panels && panels.mcp) { panels.mcp.refresh(); }
}

/** What the MCP panel asks for: switch a server, choose its accounts, add or remove one, open its file. */
async function mcpAction(m) {
  const server = mcp.all(mcpFolders()).find((s) => s.key === m.key);
  if (m.type === 'mcpToggle' && server) { mcp.choose(server.key, { enabled: !server.enabled }); }
  else if (m.type === 'mcpAccount' && server) {
    const accounts = loadAccounts();
    const ids = accounts.map((a) => a.id);
    const now = new Set(accounts.filter((a) => mcp.gets(server, a)).map((a) => a.id));
    if (now.has(m.account)) { now.delete(m.account); } else { now.add(m.account); }
    mcp.choose(server.key, { accounts: ids.every((id) => now.has(id)) ? null : ids.filter((id) => now.has(id)) });
  }
  else if (m.type === 'mcpAdd') {
    const s = m.server || {};
    if (!/^[\w.-]+$/.test(s.name || '')) { vscode.window.showWarningMessage(t('mcpBadName')); return; }
    if (s.type === 'stdio' ? !s.command : !/^https?:\/\//.test(s.url || '')) { vscode.window.showWarningMessage(t(s.type === 'stdio' ? 'mcpNoCommand' : 'mcpBadUrl')); return; }
    mcp.add(s);
    log('mcp added', { name: s.name, type: s.type, scope: s.scope || null });
    if (panels && panels.mcp) { panels.mcp.post({ type: 'mcpAdded' }); }
  }
  else if (m.type === 'mcpRemove' && server && server.source === 'faustian') {
    const yes = await vscode.window.showWarningMessage(t('mcpRemoveAsk', server.name), { modal: true }, t('mcpRemoveDo'));
    if (yes !== t('mcpRemoveDo')) { return; }
    mcp.remove(server.key);
  }
  else if (['mcpSignIn', 'mcpSignInAgain', 'mcpSignOut', 'mcpSignInCancel'].includes(m.type) && server) {
    const account = loadAccounts().find((a) => a.id === m.account && a.tool === 'claude');
    if (!account) { return; }
    if (m.type === 'mcpSignInCancel') { const busy = mcpSigningIn.get(`${account.id}|${server.name}`); if (busy) { busy.done('cancel'); } return; }
    if (m.type === 'mcpSignOut') {
      const yes = await vscode.window.showWarningMessage(t('mcpSignOutAsk', server.name, account.label), { modal: true }, t('mcpSignOut'));
      if (yes !== t('mcpSignOut')) { return; }
      try { usage.forgetClaudeMcp(account, server.name); log('mcp signed out', { account: account.id, server: server.name }); }
      catch (err) { vscode.window.showErrorMessage(err.message); }
    } else {
      mcpSignIn(account, server, m.type === 'mcpSignInAgain');
      return;
    }
  }
  else if (m.type === 'mcpFile' && server && fs.existsSync(server.file)) { await vscode.window.showTextDocument(vscode.Uri.file(server.file), { preview: true }); return; }
  if (panels && panels.mcp) { panels.mcp.refresh(); }
}

function workspacePaths() {
  return (vscode.workspace.workspaceFolders || []).map((f) => f.uri.fsPath);
}

/** The previews panel state: recent images and PDFs, images with an address the panel can show. */
function previewsState(panel) {
  return {
    files: recentPreviews(workspacePaths()).map((f) => ({ id: f.file, name: f.name, kind: f.kind, source: f.source, mtime: f.mtime, src: f.kind === 'image' ? panel.fileUri(f.file) : null })),
  };
}

/** Opens a preview: images in the editor, PDFs in Quick Look on macOS and the system viewer elsewhere. */
function openPreview(file) {
  showFile(file, { preview: true }).then(undefined, () => vscode.window.showWarningMessage(t('pOpenFailed', file)));
}

const MEDIA = new Set(['.png', '.jpg', '.jpeg', '.gif', '.webp', '.svg']);

/**
 * Opens a file the way it reads best: PDFs and spreadsheets in Faustian's viewers, images as
 * images, Markdown rendered, everything else as text (SQL, code and the like get their colours).
 * @param {string} file
 * @param {object} options `viewColumn`, `preserveFocus`, `preview`; `selection` for text.
 */
async function showFile(file, options) {
  const uri = vscode.Uri.file(file);
  const ext = path.extname(file).toLowerCase();
  const { selection, ...editorOptions } = options;
  if (VIEWERS[ext]) { await vscode.commands.executeCommand('vscode.openWith', uri, VIEWERS[ext], editorOptions); }
  else if (ext === '.md') { await vscode.commands.executeCommand('vscode.openWith', uri, 'vscode.markdown.preview.editor', editorOptions); }
  else if (MEDIA.has(ext)) { await vscode.commands.executeCommand('vscode.open', uri, editorOptions); }
  else { await vscode.window.showTextDocument(uri, options); }
}
/** Auto preview mode: 'off', 'media' (images and Markdown) or 'all' (every file an agent writes). */
const autoPreviewMode = () => vscode.workspace.getConfiguration('faustian').get('autoPreview', 'all');

const LOG_FILE = path.join(DATA_DIR, 'faustian.log');

/** Appends a line to Faustian's own log (~/.faustian/faustian.log), for finding out what happened afterwards. */
function log(...parts) {
  try {
    fs.mkdirSync(DATA_DIR, { recursive: true });
    if (fs.existsSync(LOG_FILE) && fs.statSync(LOG_FILE).size > 512 * 1024) { fs.renameSync(LOG_FILE, LOG_FILE + '.old'); }
    fs.appendFileSync(LOG_FILE, `${new Date().toISOString()} ${parts.map((p) => (typeof p === 'string' ? p : JSON.stringify(p))).join(' ')}\n`);
  } catch { /* logging must never get in the way */ }
}

/** The editor's tabs as text, group by group (for the log). */
const tabsSummary = () => vscode.window.tabGroups.all.map((g) => `${g.viewColumn}:[${g.tabs.map((tab) => (tab.isActive ? '*' : '') + tab.label).join(', ')}]`).join(' ');

/** The preview panel shared by all chats; set in `activate`. */
let preview = null;

/** The chat in front: the focused one, or else the one showing in its editor group. */
function frontChat() {
  const entries = [...open.values()];
  return entries.find((o) => o.panel.active) || entries.find((o) => o.panel.visible) || null;
}

/**
 * Makes the preview panel show the files of the chat in front. Each chat has its own list, so
 * switching chats switches the previews with it.
 * @param {string} [select] File to show; the chat's newest when left out.
 */
function syncPreview(select) {
  const entry = frontChat();
  if (!entry || !preview) { return; }
  if (select) { entry.select = select; }
  // A chat in the shell shows its files in Ajanlar's right column (the preview is drawn there, see
  // preview.surface), not in a tab beside it.
  if (ajanlar && ajanlar.hosts.get(entry.session.id) === entry.panel) { shell.refresh(); }
  const color = entry.session.account.color || TOOL_COLORS[entry.session.account.tool];
  const sub = entry.sub ? entry.session.findItem(entry.sub) : null;
  const valid = entry.select && (entry.files.includes(entry.select) || /^(sim|run|dk|web):/.test(entry.select) || (sub && entry.select === subKey(sub.id)));
  preview.show({ id: entry.session.id, sessionId: entry.session.sessionId || '', title: titleOf(entry.session), color, cwd: entry.session.cwd }, entry.files, entry.panel.viewColumn, valid ? entry.select : null, sub);
}

/** The preview panel's name for a chat's subagent, next to the paths of its files. */
const subKey = (id) => `sub:${id}`;

/** True while the preview panel follows a running subagent of this chat. */
function watchingSubagent(entry) {
  const sub = entry.sub && entry.session.findItem(entry.sub);
  return !!sub && sub.state === 'running' && entry.select === subKey(sub.id);
}

/**
 * Shows a subagent of a chat in the preview panel beside it: its task, every tool call and its
 * report, kept up to date while it runs.
 */
function showSubagent(session, itemId) {
  const entry = open.get(session.id);
  if (!entry || !session.findItem(itemId)) { return; }
  entry.sub = itemId;
  syncPreview(subKey(itemId));
  if (preview) { preview.reveal(); }
}

/** What the preview panel asks of the chat it shows: open a file or a diff, or remember a pick. */
function previewAction(m) {
  const entry = [...open.values()].find((o) => o.session.id === m.chat);
  if (!entry) { return; }
  if (m.type === 'openFile') { openFile(entry.session, m.path, m.line); }
  else if (m.type === 'openDiff') { openDiff(entry.session, m.item, m.index); }
  else if (m.type === 'select') { entry.select = m.file; }
}

/**
 * Adds a file to the list of the chat whose agent produced it, and shows it when that chat is in
 * front. Only what a chat's own agent reports ends up here: an edit it made, or a file it points at
 * in its reply. Nothing is picked up from the disk, so other agents' files never appear.
 */
function addProduced(entry, file) {
  if (!entry) { return; }
  const mode = autoPreviewMode();
  const ext = path.extname(file).toLowerCase();
  const document = MEDIA.has(ext) || ext === '.md' || !!VIEWERS[ext];
  let exists = false;
  try { exists = fs.statSync(file).isFile(); } catch { /* not on disk */ }
  if (mode === 'off' || (mode === 'media' && !document) || !exists) {
    log('file skipped', { file, mode, exists, chat: entry.session.nickname });
    return;
  }
  entry.files = [file, ...entry.files.filter((f) => f !== file)].slice(0, 60);
  log('file added', { file, chat: entry.session.nickname, files: entry.files.length, front: frontChat() === entry });
  // A file a running subagent writes joins the list without taking the panel away from it.
  // Nor does it take the panel away from a simulator being watched.
  if (frontChat() === entry) { syncPreview(watchingSubagent(entry) || /^(sim|run|dk|web):/.test(String(entry.select || '')) ? undefined : file); }
}

/** Shows a Docker card (logs, compose output, inspect) in the preview beside the chat in front, or on its own. */
function showDockerCard(key) {
  if (!preview) { return; }
  const entry = frontChat();
  if (entry) { entry.select = key; syncPreview(); }
  else { preview.show({ id: 'docker', title: 'Docker', color: '' }, [], vscode.ViewColumn.One, key); }
  preview.reveal();
}

/**
 * A browser card's screenshot: kept in the chat's folder like a dropped file, and put into that
 * chat's message box. False when the chat is not open here (the preview saves it to the Desktop).
 */
function browserShotToChat(chatId, name, data) {
  const entry = open.get(chatId);
  if (!entry) { return false; }
  const saved = saveDropped(entry.session.cwd, name, 'image/png', data);
  if (!saved) { return true; }
  entry.panel.webview.postMessage({ type: 'insert', text: `@${saved} ` });
  entry.panel.reveal(entry.panel.viewColumn, false);
  vscode.window.setStatusBarMessage(t('browserShotAdded', path.basename(saved)), 5000);
  return true;
}

/**
 * Opens a new browser card in the preview, beside the chat in front; with no chat open, the
 * preview shows it on its own.
 */
function newBrowserCard(url) {
  if (!preview) { return; }
  const address = typeof url === 'string' && /^https?:\/\//i.test(url) ? url : '';
  const entry = frontChat();
  // On its own the preview keeps its cards as one more "chat" of its own.
  const chat = entry ? { id: entry.session.id, sessionId: entry.session.sessionId || '' } : { id: 'browser', sessionId: 'browser' };
  const key = address ? preview.openBrowser(chat, address) : preview.browsers.add(chat, '');
  if (!key) { if (!address) { vscode.window.showWarningMessage(t('browserTooMany')); } return; }
  if (entry) { entry.select = key; syncPreview(key); }
  else { preview.show({ id: 'browser', sessionId: 'browser', title: t('browserTitle'), color: '', cwd: (vscode.workspace.workspaceFolders || [])[0]?.uri.fsPath || '' }, [], vscode.ViewColumn.Active, key); }
  preview.reveal();
}

/**
 * Agents' own web pages in their chat's preview (agentbrowser.js, link/browser.js): set up in
 * activate, called by the faustian MCP server's browser tools through the hub.
 */
let agentPages = null;

function startAgentPages() {
  agentPages = agentBrowser.create({
    cards: preview.browsers,
    enabled: () => vscode.workspace.getConfiguration('faustian.browser').get('agents', true),
    // The page relays to the editor's browser: opened beside the chat in front when it is not open.
    bridge: () => { if (!preview.panel) { syncPreview(); } const f = frontChat(); return preview.browserBridge(f ? f.panel.viewColumn + 1 : vscode.ViewColumn.Beside); },
    relay: (step, timeout) => preview.relayAgent(step, timeout),
    // A page an agent opened shows at once when its chat is in front; behind, it waits in its strip.
    shown: (chat, key) => {
      const entry = open.get(chat.id);
      if (!entry) { return; }
      entry.select = key;
      if (frontChat() === entry) { syncPreview(key); preview.reveal(); }
    },
    changed: (chat) => { const f = frontChat(); if (f && f.session.id === chat.id) { preview.post(); } },
    log,
  });
  preview.onAgentStop = (chat, id) => {
    agentPages.stop(chat, id).then((done) => { if (done) { vscode.window.setStatusBarMessage(t('browserAgentReleased'), 5000); } });
  };
}

/** Puts text into the message box of the chat in front, for the user to add to and send; false when no chat is open. */
function toFrontComposer(text) {
  const entry = frontChat();
  if (!entry) { return false; }
  entry.panel.webview.postMessage({ type: 'insert', text });
  entry.panel.reveal(entry.panel.viewColumn, false);
  return true;
}

/** Each open chat's agent process, for the Resources view. */
function agentProcesses() {
  return [...open.values()].map((o) => {
    const s = o.session;
    const reason = s.sleepReason && !['state', 'recent', 'measuring'].includes(s.sleepReason.key) ? reasonText(s.sleepReason, t) : '';
    return {
      id: s.id, name: s.nickname, color: s.account.color || TOOL_COLORS[s.account.tool],
      pid: !s.sleeping && s.connection && s.connection.child ? s.connection.child.pid : 0, state: s.state,
      sleeping: !!s.sleeping && !s.waking, freed: s.sleeping ? s.freedBytes || 0 : 0, note: reason ? t('rsAwake', reason) : '',
    };
  });
}

/** Putting idle chats to sleep (sleep.js); set in `activate`. @type {Sleeper|null} */
let sleeper = null;

/**
 * The MCP servers a chat's agent was given: those Faustian handed it (`mcpList`), and for Claude
 * those it starts by itself from the account's own settings and the folder's approved `.mcp.json`
 * servers (sleep.js `claudeOwnServers`). Nothing else counts as a server: anything else under the
 * agent keeps the chat awake.
 */
function knownServers(session) {
  const list = (session.mcpList || []).filter((x) => x && x.command).map((x) => ({ name: x.name, command: x.command, args: x.args || [] }));
  if (session.account.tool === 'claude') {
    const read = (file) => { try { return JSON.parse(fs.readFileSync(file, 'utf8')); } catch { return null; } };
    const settings = claudeJsonPath(session.account, session.connection && session.connection.spec && session.connection.spec.env, process.env, HOME);
    list.push(...claudeOwnServers(read(settings), read(path.join(session.cwd, '.mcp.json')), session.cwd));
  }
  return list;
}

/** Starts the check that puts idle chats to sleep, every half minute. */
function startSleeper(context) {
  sleeper = new Sleeper({
    sessions: () => [...open.values()].map((o) => o.session),
    afterMs: () => Math.max(0, Number(vscode.workspace.getConfiguration('faustian.chats').get('sleepAfterMinutes', 15)) || 0) * 60000,
    list: () => procs.listWithCommands(),
    known: (s) => ({ agent: TOOLS[s.account.tool] && TOOLS[s.account.tool].binaryEnv ? (s.connection.spec.env || {})[TOOLS[s.account.tool].binaryEnv] : '', servers: knownServers(s) }),
    ctx: {
      followed: (s) => remote.followed(s.id),
      workItemRunning: (s) => workitems.running(s.sessionId),
    },
    kill: (pid) => platform.killOne(pid),
    log,
  });
  const timer = setInterval(() => { sleeper.check().catch((err) => log('sleep check failed', { error: String(err && err.message || err).slice(0, 200) })); }, Number(process.env.FAUSTIAN_SLEEP_TICK_MS) || 30000);
  context.subscriptions.push({ dispose: () => clearInterval(timer) });
}

/**
 * Shows a device's screen in the preview beside the chat in front, asking which when several are
 * there. Shut-down devices are listed too: picking one boots it (see devicesui.js).
 */
async function showSimulator() {
  if (!preview) { return; }
  let list;
  try { list = await devicesui.listForShow(); } catch (err) { vscode.window.showErrorMessage(t('devFailed', err.message)); return; }
  if (!list.length) { vscode.window.showInformationMessage(t('simNone')); return; }
  list.sort((a, b) => (b.state === 'booted') - (a.state === 'booted') || a.name.localeCompare(b.name));
  let device = list.length === 1 || (list[0].state === 'booted' && list[1].state !== 'booted') ? list[0] : null;
  if (!device) {
    const picked = await vscode.window.showQuickPick(list.map((d) => ({ label: `${d.state === 'booted' ? '$(circle-filled)' : '$(circle-outline)'} ${d.name}`, description: [d.runtime, t(`devState.${d.state}`)].filter(Boolean).join(' · '), d })), { placeHolder: t('simPick') });
    if (!picked) { return; }
    device = picked.d;
  }
  try { await devicesui.showDevice(device); } catch (err) { vscode.window.showErrorMessage(t('devFailed', err.message)); }
}

/**
 * Picks a card (`sim:<id>` or `run:<id>`) in the preview beside the chat in front. With no chat
 * open, the preview shows it on its own, for the workspace's folder.
 */
function showDeviceKey(key) {
  const entry = frontChat();
  if (!preview) { return; }
  if (entry) { entry.select = key; syncPreview(); }
  else { preview.show({ id: 'devices', title: t('devPreviewTitle'), color: '', cwd: (vscode.workspace.workspaceFolders || [])[0]?.uri.fsPath || '' }, [], vscode.ViewColumn.Active, key); }
  preview.reveal();
}

/** Shows a device's screen in the preview. */
function showDeviceCard(device) {
  if (!preview) { return; }
  preview.setSims([...preview.sims.filter((s) => s.udid !== device.id).map((s) => ({ ...s, id: s.udid, state: 'booted' })), device]);
  log('device shown', { name: device.name, runtime: device.runtime });
  showDeviceKey(`sim:${device.id}`);
}

/**
 * A command wanted a device on screen (faustian.devices.inPreview: the shims, devices/shims.js): it
 * shows in the preview beside the chat that ran the command, without taking the focus. A chat of
 * another window is that window's; a terminal's command (no chat) goes to the focused window. A
 * chat not in front keeps the device picked, so it is there when the chat comes to the front.
 */
function surfaceDevice(device, chatId) {
  if (!preview) { return; }
  const entry = chatId ? open.get(chatId) : null;
  if (chatId && !entry) { return; }
  if (!chatId && !vscode.window.state.focused) { return; }
  preview.setSims([...preview.sims.filter((s) => s.udid !== device.id).map((s) => ({ ...s, id: s.udid, state: 'booted' })), device]);
  log('device surfaced', { name: device.name, chat: entry ? entry.session.nickname : '' });
  const key = `sim:${device.id}`;
  // A run's card of the same device already shows its screen: it stays picked.
  const target = entry || frontChat();
  if (target && /^run:/.test(String(target.select || '')) && (preview.runs.get(String(target.select).slice(4)) || { device: {} }).device.id === device.id) { return; }
  if (entry && frontChat() !== entry) { entry.select = key; return; }
  showDeviceKey(key);
}

/** Shows a run's card in the preview, so its progress and then its screen show there. */
function showRunCard(run) {
  if (!preview) { return; }
  preview.runs.set(run.id, run);
  showDeviceKey(`run:${run.id}`);
}

/**
 * A web link clicked in a chat: opened in the usual browser, shown in the preview beside the chat
 * (where it joins the chat's list like a file), or copied.
 */
/** File endings for things dropped without a name (a pasted screenshot is only "image/png"). */
const DROP_EXT = { 'image/png': '.png', 'image/jpeg': '.jpg', 'image/gif': '.gif', 'image/webp': '.webp', 'image/heic': '.heic', 'image/tiff': '.tiff', 'application/pdf': '.pdf', 'text/plain': '.txt' };

/** True for HEIF/HEIC content (an ISO media file whose brand is an image one), whatever the file is called. */
function isHeic(bytes) {
  if (bytes.length < 12 || bytes.toString('latin1', 4, 8) !== 'ftyp') { return false; }
  return ['heic', 'heix', 'hevc', 'heim', 'heis', 'hevm', 'hevs', 'mif1', 'msf1'].includes(bytes.toString('latin1', 8, 12));
}

/**
 * Keeps a file dropped or pasted into a chat in the chat's folder, under .faustian/attachments
 * (which ignores itself in git), and returns its path from the folder; null when it failed.
 * Spaces and other marks become dashes, so the path stays one word after the "@".
 */
function saveDropped(cwd, name, mime, data) {
  try {
    if (typeof data !== 'string') { throw new Error('no content'); }
    const dir = path.join(cwd, '.faustian', 'attachments');
    fs.mkdirSync(dir, { recursive: true });
    const ignore = path.join(dir, '.gitignore');
    if (!fs.existsSync(ignore)) { fs.writeFileSync(ignore, '*\n'); }
    const given = path.basename(String(name || ''));
    const ext = (path.extname(given) || DROP_EXT[mime] || '').toLowerCase().replace(/[^.\w]/g, '');
    const d = new Date();
    const stamp = [d.getFullYear(), d.getMonth() + 1, d.getDate(), d.getHours(), d.getMinutes(), d.getSeconds()].map((v) => String(v).padStart(2, '0')).join('-');
    const base = path.basename(given, path.extname(given)).replace(/[^\p{L}\p{N}._-]+/gu, '-').replace(/^[-.]+|-+$/g, '').slice(0, 80) || `pasted-${stamp}`;
    const bytes = Buffer.from(data, 'base64');
    // macOS saves HDR screenshots as HEIC even when they are named .jpg; agents and the preview
    // cannot read HEIC, so on macOS it is turned into a real JPEG.
    const heic = isHeic(bytes) && process.platform === 'darwin';
    const finalExt = heic ? '.jpg' : ext === '.jpg' && isHeic(bytes) ? '.heic' : ext;
    let file = path.join(dir, base + finalExt);
    for (let n = 2; fs.existsSync(file); n++) { file = path.join(dir, `${base}-${n}${finalExt}`); }
    if (heic) {
      const raw = `${file}.heic`;
      fs.writeFileSync(raw, bytes);
      try { execFileSync('/usr/bin/sips', ['-s', 'format', 'jpeg', raw, '--out', file], { stdio: 'ignore', timeout: 30000 }); }
      catch { fs.renameSync(raw, (file = file.replace(/\.jpg$/, '.heic'))); }
      if (fs.existsSync(raw)) { fs.unlinkSync(raw); }
    } else {
      fs.writeFileSync(file, bytes);
    }
    log('file dropped into chat', { file: path.relative(cwd, file), bytes: fs.statSync(file).size });
    return path.relative(cwd, file);
  } catch (err) {
    vscode.window.showWarningMessage(t('dropFailed', name || '?', String(err && err.message || err)));
    return null;
  }
}

async function openLink(entry, url, how) {
  if (typeof url !== 'string' || !/^https?:\/\//i.test(url)) { return; }
  if (how === 'copy') { await vscode.env.clipboard.writeText(url); vscode.window.setStatusBarMessage(t('linkCopied'), 2000); return; }
  if (how !== 'preview' || !entry) { browser.openUsual(url); return; }
  // A browser card beside the chat (previewbrowser.js): the page is shown by the editor's own browser.
  const card = preview && preview.openBrowser({ id: entry.session.id, sessionId: entry.session.sessionId || '' }, url);
  if (card) {
    log('link previewed', { chat: entry.session.nickname, card: true });
    entry.select = card;
    if (frontChat() === entry) { syncPreview(card); }
    preview.reveal();
    return;
  }
  entry.files = [url, ...entry.files.filter((f) => f !== url)].slice(0, 60);
  log('link previewed', { chat: entry.session.nickname, host: (() => { try { return new URL(url).host; } catch { return ''; } })() });
  if (frontChat() === entry) { syncPreview(url); }
  if (preview) { preview.reveal(); }
}

/**
 * Self-check, run once when the file ~/.faustian/selftest exists: shows sample files of every kind
 * in the preview panel and logs what the panel reports, so the feature can be verified from the log.
 */
async function selfTest(context) {
  const trigger = path.join(DATA_DIR, 'selftest');
  if (!fs.existsSync(trigger)) { return; }
  fs.rmSync(trigger, { force: true });
  log('selftest start', { version: context.extension.packageJSON.version, mode: autoPreviewMode() }, tabsSummary());
  const dir = path.join(DATA_DIR, 'selftest-files');
  fs.mkdirSync(dir, { recursive: true });
  const write = (name, content) => { const file = path.join(dir, name); fs.writeFileSync(file, content); return file; };
  const files = [
    write('check.svg', '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 120 120"><circle cx="60" cy="60" r="44" fill="#d97757"/></svg>'),
    write('check.md', '# Preview Check\n\nThis file was opened by Faustian to check that previews work.\n\n- one\n- two\n'),
    write('check.csv', 'name,amount\nTea,12.5\nCoffee,30\n'),
    write('check.sql', 'SELECT id, name\nFROM customers\nWHERE active = true;\n'),
    // The smallest valid PDF: one empty page.
    write('check.pdf', '%PDF-1.4\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] >>\nendobj\ntrailer\n<< /Root 1 0 R >>\n%%EOF\n'),
  ];
  for (const file of files) {
    preview.show({ title: 'Preview Check', color: '#d97757' }, files, vscode.ViewColumn.One, file);
    await new Promise((resolve) => setTimeout(resolve, 2500));
  }
  log('selftest end', tabsSummary());
}

/**
 * Adds the documents an agent points at in its reply to its chat's files. Some agents make an image
 * or a report with a tool of their own and only say where they saved it.
 */
function previewMentionedFiles(reply, entry) {
  if (!reply || !entry || autoPreviewMode() === 'off') { return; }
  const found = mentionedFiles(reply, entry.session.cwd);
  log('reply mentions', found);
  // Added last to first, so the first one mentioned ends up newest and is the one shown.
  for (const file of found.slice(0, 12).reverse()) { addProduced(entry, file); }
}

/** The documents on disk a reply points at, in the order it mentions them. */
function mentionedFiles(reply, cwd) {
  // Documents worth showing when they are merely mentioned; source files named in passing are not.
  const documents = 'png|jpe?g|gif|webp|svg|pdf|xlsx|xlsm|csv|tsv|md|sql|html?';
  const pattern = new RegExp(`file:\\/\\/(\\/[^\\s)\\]>"'\`]+)|(?:^|[\\s(\`"'\\[])((?:\\/|~\\/|\\.{0,2}\\/)?[\\w.@%+\\-\\/]+\\.(?:${documents}))(?=$|[\\s)\`"'\\],.:;])`, 'gim');
  const found = new Set();
  for (const match of String(reply || '').matchAll(pattern)) {
    let file = match[1] ? decodeURIComponent(match[1]) : match[2];
    file = platform.expandHome(file, HOME);
    if (!path.isAbsolute(file)) { file = path.join(cwd || HOME, file); }
    try { if (fs.statSync(file).isFile()) { found.add(file); } } catch { /* not a file on disk */ }
  }
  return [...found];
}

/**
 * The files a reopened chat had put beside it, oldest first, found again in its played-back
 * transcript the way they were found while it ran: files its agent (or a subagent) edited, images
 * and documents it looked at or opened, and documents its replies point at.
 */
function replayedFiles(session) {
  const out = [];
  const fromTool = (tool) => {
    if (tool.status !== 'completed') { return; }
    if (['edit', 'move'].includes(tool.toolKind)) {
      const file = (tool.diffs[0] && tool.diffs[0].path) || (tool.locations[0] && tool.locations[0].path) || tool.input;
      if (file) { out.push(path.isAbsolute(file) ? file : path.join(session.cwd, file)); }
    }
    out.push(...shownFiles(tool, session.cwd));
  };
  for (const item of session.items) {
    if (item.kind === 'tool') { fromTool(item); }
    else if (item.kind === 'subagent') { item.tools.forEach(fromTool); }
    else if (item.kind === 'agent') { out.push(...mentionedFiles(item.text, session.cwd).reverse()); }
  }
  return out;
}

/** Switches auto preview between off, images and documents, and every file. */
async function toggleAutoPreview() {
  const next = { off: 'media', media: 'all', all: 'off' }[autoPreviewMode()] || 'media';
  await vscode.workspace.getConfiguration('faustian').update('autoPreview', next, vscode.ConfigurationTarget.Global);
  vscode.window.showInformationMessage(t({ off: 'autoOff', media: 'autoMedia', all: 'autoAll' }[next]));
}

/** Tells every open session which other agents it can message. */
function updatePeers() {
  const sessions = [...open.values()].map((o) => o.session);
  for (const session of sessions) {
    const mine = links.get(session.id) || new Set();
    // The other accounts this chat could be handed to: those with credit first; one whose balance is
    // used up stays on the list, marked (a zero balance is information, not a block).
    const others = loadAccounts().filter((a) => a.id !== session.account.id);
    session.accounts = balance.creditFirst(others, (a) => balance.isEmpty(statuses.get(a.id))).map((a) => ({ id: a.id, name: `${TOOLS[a.tool].name} · ${a.label}`, color: a.color || TOOL_COLORS[a.tool], ...(balance.isEmpty(statuses.get(a.id)) ? { noCredit: true } : {}) }));
    session.peers = sessions.filter((other) => other !== session).map((other) => ({ id: other.id, nickname: other.nickname, title: titleOf(other), label: `${TOOLS[other.account.tool].name} · ${other.account.label}`, linked: mine.has(other.id) }));
    session.onChange();
  }
}

const linkedTo = (session) => [...(links.get(session.id) || [])].map((id) => open.get(id)?.session).filter(Boolean);

/** Tells an agent, in front of its next prompt, which agents it is connected to and how to message them. */
function introduce(session) {
  const peers = linkedTo(session);
  // Before its agent has started, a chat is taken to get the `faustian` server when it would be offered.
  const mcpTools = session.mcpGiven !== undefined ? session.mcpGiven : !!agentLink.server(session);
  session.preface = peers.length ? t(mcpTools ? 'lIntroMcp' : 'lIntro', peers.map((p) => `${p.nickname} (${TOOLS[p.account.tool].name}, ${p.cwd.replace(HOME, '~')})`).join('; ')) : '';
}

/** Sets whether agent `aId` may message agent `bId`; toggles the current setting. */
function toggleLink(aId, bId) {
  const a = open.get(aId)?.session, b = open.get(bId)?.session;
  if (!a || !b || a === b) { return; }
  const set = links.get(aId) || new Set();
  const on = !set.has(bId);
  if (on) { set.add(bId); } else { set.delete(bId); }
  links.set(aId, set);
  a.append({ kind: 'notice', text: t(on ? 'lConnected' : 'lDisconnected', b.nickname) });
  log('talks with', { from: a.nickname, to: b.nickname, on, toState: b.state });
  saveOpenChats();
  introduce(a);
  if (!on) { a.preface = [t('lIntroGone', b.nickname), a.preface].filter(Boolean).join('\n\n'); }
  updatePeers();
}

/**
 * Looks for `@Name: message` lines in an agent's reply and delivers each to the connected agent of
 * that name. A counter stops two agents from talking forever without the user.
 */
async function autoRelay(session, reply) {
  const peers = linkedTo(session);
  if (!reply || !peers.length) { return; }
  for (const line of reply.split('\n')) {
    // A nickname can have two words ("Varyemez Temel"): the whole of it or its last word ("Temel") will do.
    const match = line.trim().match(/^@([^:\n]{1,40}):\s*(.+)$/);
    const said = match && match[1].trim().toLocaleLowerCase('tr-TR');
    const target = match && peers.find((p) => { const name = p.nickname.toLocaleLowerCase('tr-TR'); return name === said || name.split(' ').pop() === said; });
    if (!target) { continue; }
    // Linked agents work on the same thing: with faustian.mcp.sameWorkFree on, only the guard
    // against loops counts their lines, and the hop counter is left for agents of other work.
    if (agentLink.settings().sameWorkFree) {
      if (agentLink.sameWorkCharge(session, target.nickname)) { return; }
      log('relay sent', { from: session.nickname, to: target.nickname, toState: target.state, chars: match[2].length, sameWork: true });
      relay(session, target.id, match[2]);
      continue;
    }
    if (session.autoRelays >= AUTO_RELAY_LIMIT) {
      // Not a stop: the user is asked, and Allow starts the count again.
      if (!await agentLink.more(session, 'hops', t('mcpMoreHops', session.nickname, session.autoRelays))) {
        session.append({ kind: 'notice', text: t('lLimit', AUTO_RELAY_LIMIT) });
        return;
      }
      session.autoRelays = 0;
    }
    session.autoRelays += 1;
    log('relay sent', { from: session.nickname, to: target.nickname, toState: target.state, chars: match[2].length, count: session.autoRelays });
    relay(session, target.id, match[2]);
  }
}

/**
 * Delivers a message an agent wrote for another agent and brings the reply back: the target receives
 * it as a prompt, and when its turn ends the reply is sent to the origin agent as its next prompt.
 */
function relay(from, toId, text) {
  const target = open.get(toId)?.session;
  if (!target || !text) { return; }
  // A message the other agent cannot take now is not dropped in silence: the sender's chat says why
  // it waits (busy, or waiting for the user's permission in its own tab) or that it was not delivered.
  if (!['idle', 'running', 'permission', 'starting'].includes(target.state)) {
    from.append({ kind: 'notice', text: t('lUnreachable', target.nickname) });
    log('relay not delivered', { from: from.nickname, to: target.nickname, toState: target.state });
    return;
  }
  if (target.state === 'permission') { from.append({ kind: 'notice', text: t('lWaitsPermission', target.nickname) }); }
  else if (target.state !== 'idle') { from.append({ kind: 'notice', text: t('lQueued', target.nickname) }); }
  target.autoRelays = from.autoRelays;
  target.send(t('relayAsk', from.nickname, TOOLS[from.account.tool].name, text), {
    label: `${from.nickname} → ${target.nickname}`,
    onDone: (reply) => {
      log('relay answered', { from: target.nickname, to: from.nickname, chars: (reply || '').length, toState: from.state });
      if (reply) { from.send(t('relayReply', target.nickname, reply, text), { label: `${target.nickname} → ${from.nickname}` }); }
    },
    // The other chat could not take it after all (its agent did not come back): the sender learns.
    onFail: (why) => {
      log('relay not delivered', { from: from.nickname, to: target.nickname, why });
      from.append({ kind: 'notice', text: `${t('lUnreachable', target.nickname)} (${why})` });
    },
  });
}

/** Claude accounts whose sign-in key is being renewed ('busy'), or when that was last tried. */
const waking = new Map();

/**
 * Renews a Claude account's sign-in key, which runs out after a few hours without use and with it
 * the usage readings. Opening a chat session lets Claude Code renew the key itself, the way it does
 * for any chat; no message is sent and no chat is kept. Tried at most every half hour per account.
 * @returns {Promise<object|null>} The account's new reading when the key was renewed.
 */
async function wakeClaude(account) {
  const last = waking.get(account.id);
  if (last === 'busy' || (last && Date.now() - last < 30 * 60000)) { return null; }
  waking.set(account.id, 'busy');
  const started = Date.now();
  let waker = null;
  try {
    waker = new AgentSession({ account, nickname: '', cwd: HOME, command: commandFor(account) });
    waker.mcpServers = () => [];
    waker.elicitation = () => Promise.resolve({ action: 'cancel' });
    await Promise.race([
      waker.connect().then(() => waker.open()),
      new Promise((_, reject) => setTimeout(() => reject(new Error('timeout')), 45000)),
    ]);
    // The renewal is written while the session starts its connections; give it a moment.
    await new Promise((resolve) => setTimeout(resolve, 4000));
  } catch (err) {
    log('usage wake failed', { account: account.id, error: String(err && err.message || err).slice(0, 200) });
  } finally {
    try { if (waker) { waker.close(); } } catch { /* already gone */ }
    waking.set(account.id, Date.now());
  }
  const fresh = await readStatus(account, { force: true, binary: which(binaryOf(account.tool)) });
  const renewed = fresh.note !== 'usageAsleep';
  log('usage wake', { account: account.id, renewed, read: !!(fresh.windows && fresh.windows.length), ms: Date.now() - started });
  return renewed ? fresh : null;
}

/** Reads sign-in and usage for every account and redraws the accounts panel. */
async function refreshUsage(force) {
  await Promise.all(loadAccounts().map(async (a) => {
    const next = await readStatus(a, { force: force === true, binary: which(binaryOf(a.tool)) });
    const last = statuses.get(a.id);
    // The usage service limits how often it can be asked; keep the last good reading when it refuses.
    if (next.note === 'usageUnreadable' && last && last.windows.length) {
      next.windows = last.windows;
      next.updatedAt = last.updatedAt;
      next.note = null;
    }
    statuses.set(a.id, next);
    guardDefault(a, next);
    // Which account this card is signed in to: kept, so its use stays together if the card is added again.
    if (next.identity) { tokenlog.db.noteCard({ account: a.id, owner: `${a.tool}:${next.identity}`, tool: a.tool, name: `${TOOLS[a.tool].name} · ${a.label}`, email: next.email, at: new Date().toISOString() }); }
  }));
  // When the usage service asked us to wait, come back once shortly after instead of at the next tick.
  if (!refreshUsage.retry && [...statuses.values()].some((st) => st.note === 'usageLimited')) {
    refreshUsage.retry = setTimeout(() => { refreshUsage.retry = null; refreshUsage(); }, 75000);
  }
  if (panels) { panels.accounts.refresh(); }
  // The new agent dialog in the shell shows the same usage.
  if (ajanlar) { ajanlar.accountsChanged(); }
  // Jobs check an account's usage before a run starts (jobs/service.js).
  jobsWindow.quota(statuses);
  // A Claude account unused for hours shows its old reading until its key is renewed: renew it in
  // the background, then read it again.
  for (const a of loadAccounts()) {
    if (a.tool !== 'claude' || (statuses.get(a.id) || {}).note !== 'usageAsleep') { continue; }
    wakeClaude(a).then((fresh) => {
      if (!fresh || !fresh.windows || !fresh.windows.length) { return; }
      statuses.set(a.id, fresh);
      if (panels) { panels.accounts.refresh(); }
    }).catch(() => {});
  }
}

/**
 * Gives an account another colour. Its card, its open chats and their tabs take it right away.
 * @param {{id: string}} account The account.
 * @param {string} color The new colour as `#rrggbb`.
 */
function setAccountColor(account, color) {
  if (!/^#[0-9a-f]{6}$/i.test(color || '')) { return; }
  const accounts = loadAccounts();
  const stored = accounts.find((a) => a.id === account.id);
  if (!stored) { return; }
  stored.color = color.toLowerCase();
  saveAccounts(accounts);
  for (const { session } of open.values()) {
    if (session.account.id === account.id) { session.account.color = stored.color; }
  }
  // Redraws every open chat: this account's own, and the hand-over lists that name it.
  updatePeers();
  syncTabColor();
  syncPreview();
  panels.accounts.refresh();
  vscode.window.setStatusBarMessage(t('colorSaved', `${TOOLS[stored.tool].name} · ${stored.label}`), 4000);
  log('account colour', { account: stored.id, color: stored.color });
}

/**
 * Puts an account in the group named (see accountgroups.js), or in none for ''. Used where the group
 * is chosen (the quick pick, the shell's Hesaplar and first start); a name in use, written another way,
 * is that group. Open chats of the account follow at once.
 */
function putAccountInGroup(account, name) {
  const groups = require('./accountgroups');
  const accounts = loadAccounts();
  const stored = accounts.find((a) => a.id === account.id);
  if (!stored) { return false; }
  const group = groups.names(accounts).find((g) => groups.same(g, name)) || groups.clean(name);
  if (group === groups.clean(stored.group)) { return false; }
  if (group) { stored.group = group; } else { delete stored.group; }
  saveAccounts(accounts);
  for (const { session } of open.values()) {
    if (session.account.id === account.id) { session.account.group = group; }
  }
  if (remote && remote.chatsChanged) { remote.chatsChanged(); }
  panels.accounts.refresh();
  log('account group', { account: stored.id, grouped: !!group });
  return true;
}

/** Writes a turn to the token log and shows it on the account's card. */
function recordTurn(session, entry) {
  tokenlog.record(entry);
  // What the chat is about is kept with the log, for reports made after its files are gone.
  const first = session.items.find((i) => i.kind === 'user' && !i.label);
  tokenlog.noteChat({ chat: entry.chat, account: entry.account, owner: entry.identity || entry.account, accountName: entry.accountName, title: session.topic() || entry.tab, first: first ? first.text : '', cwd: entry.cwd });
  chats.touch(entry.account, { sessionId: entry.chat, cwd: entry.cwd, title: entry.tab, updatedAt: Date.now() });
  if (panels) { panels.accounts.refresh(); refreshChatViews(); }
}

/** Voice mode, trial (voice/index.js); set in `activate`. @type {VoiceMode|null} */
let voice = null;

/** The History tab; set in `activate`. @type {HistoryPanel} */
let history = null;

/** Redraws everything that lists chats: the Chats panel and the History tab. */
function refreshChatViews() {
  if (panels) { panels.chats.refresh(); }
  if (history) { history.refresh(); }
}

/** True while the agents are being asked for their chats. */
let listingChats = false;

/**
 * Asks each account's agent for its chats and keeps the answers, one account after another, in
 * the background. Accounts listed in the last minutes are skipped unless `force` is set.
 * @param {boolean} [force]
 */
async function refreshChats(force = false) {
  if (listingChats) { return; }
  listingChats = true;
  const accounts = loadAccounts();
  chats.prune(accounts.map((a) => a.id));
  refreshChatViews();
  try {
    for (const account of accounts) {
      if (!force && !chats.stale(account.id)) { continue; }
      let command;
      try { command = commandFor(account); } catch { continue; }
      const lister = new AgentSession({ account, nickname: '', cwd: HOME, command });
      try {
        const listed = await Promise.race([
          lister.connect().then(() => lister.listSessions()),
          new Promise((_, reject) => setTimeout(() => reject(new Error('timeout')), 30000)),
        ]);
        chats.put(account.id, listed);
        log('chats listed', { account: account.id, count: listed.length });
      } catch (err) {
        log('chats not listed', { account: account.id, error: err.message });
      } finally {
        try { lister.close(); } catch { /* already gone */ }
      }
      refreshChatViews();
    }
  } finally {
    listingChats = false;
    refreshChatViews();
  }
}

/** Who started an open chat (chattree.js): an agent, and its open chat here if it is one. */
const starterOf = (s) => chattree.starterOf(s, [...open.values()].map((o) => o.session), chats.parentOf);

/** How many sub-tasks of a chat still run: the chats started under it at work, and its own background work. */
const kidsRunning = (s) => chatoutcome.childrenRunning(s, [...open.values()].map((o) => o.session), (x) => starterOf(x).parent);

/** The open chats that started a chat, its starter first and up the chain (never round in a loop). */
function startersAbove(s) {
  const out = [];
  const seen = new Set([s.id]);
  for (let up = starterOf(s).parent; up && !seen.has(up) && open.has(up); up = starterOf(open.get(up).session).parent) {
    seen.add(up);
    out.push(open.get(up).session);
  }
  return out;
}

/** Draws again the chats above a chat (their sub-task counts changed). */
function redrawStarters(s) {
  for (const up of startersAbove(s)) { up.onChange(); }
}

/** When an account's full usage limit opens again (ms), or null. */
function resetsOf(accountId) {
  const wins = (statuses.get(accountId) || {}).windows || [];
  const full = wins.filter((w) => (Number(w.percent) || 0) >= 100 && w.resetsAt).map((w) => Number(new Date(w.resetsAt)) || Number(w.resetsAt) || 0).filter(Boolean);
  return full.length ? Math.max(...full) : null;
}

/** Where a chat's work stands (chatoutcome.js): "Bitti" only for work that finished. */
const outcomeHere = (s) => chatoutcome.outcomeOf(s, { children: kidsRunning(s), resetsAt: resetsOf(s.account && s.account.id) });

/**
 * The finished signal (voice mode's "bitirdi"): held while the chat's sub-tasks run, given once
 * when they are over (chatoutcome.js createSignals).
 */
const finishSignals = chatoutcome.createSignals({
  children: kidsRunning,
  isOpen: (s) => open.has(s.id),
  fire: (s, reply, stop) => { if (voice) { voice.turnEnded(s, reply, stop, outcomeHere(s)); } },
});

/**
 * "Devam et" on a chat that stopped half way: a message to go on, after reopening it from its id
 * when its agent died.
 */
async function continueChat(context, session) {
  const text = t('continueMsg');
  if (session.state === 'failed' && session.sessionId) {
    const { account, sessionId, cwd } = session;
    const entry = open.get(session.id);
    if (entry) { entry.panel.dispose(); }
    const next = await resumeChat(context, account.id, sessionId, cwd);
    if (next) { next.send(text); }
    return;
  }
  if (session.state === 'idle') { session.send(text); }
}

/** True when the user wants every chat as a row of its own, agents' chats too (faustian.chats.flatList). */
const flatChats = () => vscode.workspace.getConfiguration('faustian.chats').get('flatList', false) === true;

/**
 * Keeps who started a chat once both ids are known (chats.js noteParent), so the lists nest it
 * after a restart too: called when a chat gets its id, for it and for the chats it started.
 */
function noteStarts(session) {
  const sid = (x) => x.sessionId || x.reopening || '';
  const by = session.startedBy;
  if (by && sid(session)) {
    const up = by.chat ? (open.get(by.chat) || {}).session : null;
    if (up && sid(up)) { chats.noteParent(sid(session), sid(up), up.nickname); }
    else if (!by.chat) { chats.noteParent(sid(session), '', by.name); }
  }
  if (!sid(session)) { return; }
  for (const o of open.values()) {
    const kid = o.session;
    if (kid !== session && kid.startedBy && kid.startedBy.chat === session.id && sid(kid)) { chats.noteParent(sid(kid), sid(session), session.nickname); }
  }
}

/** The open chat tab showing the given chat, if any. */
const openChat = (sessionId) => [...open.values()].find((o) => o.session.sessionId === sessionId) || null;

/** The Chats panel state: every account's earlier chats with what they used in Faustian. */
function chatsState() {
  const accounts = loadAccounts();
  const used = tokenlog.byChat();
  const openIds = new Set([...open.values()].map((o) => o.session.sessionId).filter(Boolean));
  const sleepingIds = new Set([...open.values()].filter((o) => o.session.sleeping && !o.session.waking).map((o) => o.session.sessionId));
  return {
    loading: listingChats,
    machines: machinesui.forChats(),
    accounts: accounts.map((a) => ({ id: a.id, who: ownerKey(a) || a.id, name: `${TOOLS[a.tool].name} · ${a.label}`, short: a.label, color: a.color || TOOL_COLORS[a.tool], logoSvg: toolLogo(a.tool) })),
    // `parent`: the chat whose agent started it (chats.js parents), to fold it under that one; none when flat.
    flat: flatChats(),
    chats: chats.all(accounts.map((a) => a.id)).slice(0, 400).map((c) => {
      const mine = used.get(c.sessionId) || null;
      const kept = chats.parentOf(c.sessionId);
      return { ...c, home: c.cwd === HOME, cwdShown: c.cwd.replace(HOME, '~'), open: openIds.has(c.sessionId), sleeping: sleepingIds.has(c.sessionId), mine, ...(kept ? { parent: kept.parent, starter: kept.name } : {}) };
    }),
  };
}

/**
 * Continues an earlier chat in a new tab, or brings its tab to the front when it is already open.
 * @returns {Promise<AgentSession|null>} The chat's session once it has been played back.
 */
async function resumeChat(context, accountId, sessionId, cwd) {
  const already = openChat(sessionId);
  if (already) { already.panel.reveal(); return already.session; }
  const account = loadAccounts().find((a) => a.id === accountId);
  if (!account) { return null; }
  let command;
  try { command = commandFor(account); } catch (err) { vscode.window.showErrorMessage(err.message); return null; }
  const session = new AgentSession({ account, nickname: nextNickname(), cwd: cwd && fs.existsSync(cwd) ? cwd : HOME, command });
  session.reopening = sessionId;
  openPanel(context, session);
  log('chat resumed from history', { account: account.id });
  await session.start(undefined, sessionId);
  return session;
}

/** Continues an earlier chat with another account: it is opened, then handed over. */
async function resumeWithOther(context, accountId, sessionId, cwd) {
  const others = loadAccounts().filter((a) => a.id !== accountId);
  const target = await vscode.window.showQuickPick(others.map((a) => ({ label: `${TOOLS[a.tool].name} · ${a.label}`, id: a.id })), { placeHolder: t('chMoveAsk') });
  if (!target) { return; }
  const session = await resumeChat(context, accountId, sessionId, cwd);
  if (session) { await handOver(context, session, target.id); }
}

/**
 * Writes a usage report for the chosen accounts and days, as PDF (with charts) or Excel, where the
 * user chooses, then offers to open it.
 * @param {{format: 'pdf'|'xlsx', from: string, to: string, accounts: string[], topics: boolean, measure: 'total'|'output'}} m
 */
async function exportReport(m) {
  if (!/^\d{4}-\d{2}-\d{2}$/.test(m.from || '') || !/^\d{4}-\d{2}-\d{2}$/.test(m.to || '') || m.from > m.to) { vscode.window.showWarningMessage(t('rpBadRange')); return; }
  if (!Array.isArray(m.accounts) || !m.accounts.length) { vscode.window.showWarningMessage(t('rpNoAccount')); return; }
  const accounts = loadAccounts();
  const known = new Map(chats.all(accounts.map((a) => a.id)).map((c) => [c.sessionId, c]));
  // The log's own notes come first: they outlive the tool's chat files and removed accounts.
  const notes = tokenlog.chatNotes();
  const data = report.build({ from: m.from, to: m.to, accounts: m.accounts, topics: !!m.topics }, {
    // Chosen by owner: cards signed in to one account count as one, and a card added again keeps its past.
    accounts: [...new Map(accounts.map((a) => [ownerKey(a) || a.id, { id: ownerKey(a) || a.id, name: `${TOOLS[a.tool].name} · ${a.label}`, color: a.color || TOOL_COLORS[a.tool], group: a.group || '' }])).values()],
    aliases: owners(),
    chat: (id) => (notes.get(id) && notes.get(id).title ? { title: notes.get(id).title, cwd: notes.get(id).cwd } : known.get(id) || null),
    first: (accountId, id) => {
      if (notes.get(id) && notes.get(id).first) { return notes.get(id).first.replace(/\s+/g, ' ').trim().slice(0, 400); }
      const a = accounts.find((x) => x.id === accountId);
      return a ? chats.firstMessage(a, id) : '';
    },
  });
  chats.flush();
  if (!data.turns) { vscode.window.showInformationMessage(t('rpNoTurns')); return; }
  const pdf = m.format === 'pdf';
  const downloads = path.join(HOME, 'Downloads');
  const target = await vscode.window.showSaveDialog({
    defaultUri: vscode.Uri.file(path.join(fs.existsSync(downloads) ? downloads : HOME, `faustian-${t('rpFileName')}-${m.from}_${m.to}.${pdf ? 'pdf' : 'xlsx'}`)),
    filters: pdf ? { PDF: ['pdf'] } : { Excel: ['xlsx'] },
  });
  if (!target) { return; }
  const opts = { T: t, locale: i18n.language() === 'tr' ? 'tr-TR' : 'en-GB', measure: m.measure === 'output' ? 'output' : 'total' };
  try {
    if (pdf) {
      const page = path.join(os.tmpdir(), `faustian-report-${process.pid}.html`);
      fs.writeFileSync(page, report.html(data, opts));
      const ok = await vscode.window.withProgress({ location: vscode.ProgressLocation.Notification, title: t('rpMaking') }, () => report.toPdf(page, target.fsPath));
      if (!ok) {
        // No browser to print with: the page opens in the default browser, to be saved as PDF from there.
        const fallback = target.fsPath.replace(/\.pdf$/i, '') + '.html';
        fs.copyFileSync(page, fallback);
        vscode.env.openExternal(vscode.Uri.file(fallback));
        vscode.window.showWarningMessage(t('rpNoBrowser', path.basename(fallback)));
        return;
      }
    } else {
      fs.writeFileSync(target.fsPath, report.sheets(data, opts));
    }
  } catch (err) {
    vscode.window.showErrorMessage(t('rpFailed', err.message));
    return;
  }
  log('report written', { format: m.format, turns: data.turns, accounts: m.accounts.length, topics: !!m.topics });
  const answer = await vscode.window.showInformationMessage(t('rpDone', path.basename(target.fsPath)), t('rpOpen'), t('rpReveal'));
  if (answer === t('rpOpen')) { vscode.env.openExternal(target); }
  else if (answer === t('rpReveal')) { vscode.commands.executeCommand('revealFileInOS', target); }
}

/** Today as YYYY-MM-DD, for file names. */
const today = () => report.dayKey(new Date());

/**
 * "Try Faustian 3": writes a snapshot of Faustian's own files into ~/.faustian/export/<time>/ for
 * the importer of Faustian 3 (exporter.js). The open chats are written first. The tunnel token and mcp.json (which can
 * carry keys) are included only when the user says yes here, in a window of this editor, whoever asked.
 * @returns {Promise<{dir: string, files: number, bytes: number, secrets: string}>}
 */
async function exportForV3(context) {
  const done = await exporter.make({
    dataDir: DATA_DIR,
    version: context.extension.packageJSON.version,
    flush: () => { clearTimeout(openSaveTimer); openSaveTimer = null; if (chatsBack) { writeOpenChats(); } },
    token: () => remote.namedToken(),
    consent: async (what) => {
      const yes = t('exportSecretsYes');
      const named = [what.token ? t('exportSecretsToken') : '', what.mcp ? t('exportSecretsMcp') : ''].filter(Boolean).join(' · ');
      return (await vscode.window.showWarningMessage(t('exportSecretsAsk', named), { modal: true, detail: t('exportSecretsDetail') }, yes)) === yes;
    },
  });
  log('export for Faustian 3', { dir: done.dir, files: done.files, bytes: done.bytes, secrets: done.secrets });
  vscode.window.showInformationMessage(t('exportDone', done.files, done.dir), t('rpReveal')).then((pick) => { if (pick === t('rpReveal')) { vscode.commands.executeCommand('revealFileInOS', vscode.Uri.file(done.dir)); } }, () => {});
  return { dir: done.dir, files: done.files, bytes: done.bytes, secrets: done.secrets };
}

/** Saves a backup of Faustian's data (token log, chat topics, account cards, logos) where the user chooses. */
async function backupData(context) {
  const downloads = path.join(HOME, 'Downloads');
  const target = await vscode.window.showSaveDialog({
    defaultUri: vscode.Uri.file(path.join(fs.existsSync(downloads) ? downloads : HOME, `faustian-${t('bkFileName')}-${today()}.zip`)),
    filters: { [t('bkFilter')]: ['zip'] },
  });
  if (!target) { return; }
  try {
    const { bytes, manifest } = backup.make(DATA_DIR, { version: context.extension.packageJSON.version, host: os.hostname() });
    fs.writeFileSync(target.fsPath, bytes, { mode: 0o600 });
    log('backup written', { turns: manifest.turns, files: manifest.files.length });
    const answer = await vscode.window.showInformationMessage(t('bkDone', path.basename(target.fsPath), manifest.turns), t('rpReveal'));
    if (answer === t('rpReveal')) { vscode.commands.executeCommand('revealFileInOS', target); }
  } catch (err) {
    vscode.window.showErrorMessage(t('bkFailed', err.message));
  }
}

/**
 * Restores a backup by merging it into the current data, after showing what it adds. The current
 * data is backed up first, into ~/.faustian/backups.
 */
async function restoreData(context) {
  if (!ownerGuard.allow('restore', { always: true })) { return; }
  const picked = await vscode.window.showOpenDialog({ canSelectMany: false, filters: { [t('bkFilter')]: ['zip'] }, openLabel: t('bkRestoreDo') });
  if (!picked || !picked[0]) { return; }
  let bytes, preview;
  try {
    bytes = fs.readFileSync(picked[0].fsPath);
    preview = backup.restore(bytes, DATA_DIR, { dryRun: true });
  } catch (err) {
    vscode.window.showErrorMessage(err.notBackup ? t('bkNotBackup') : t('bkFailed', err.message));
    return;
  }
  const made = new Date(preview.manifest.made).toLocaleString(i18n.language() === 'tr' ? 'tr-TR' : 'en-GB', { day: 'numeric', month: 'long', year: 'numeric', hour: '2-digit', minute: '2-digit' });
  if (!preview.turns && !preview.chats && !preview.cards && !preview.logos) { vscode.window.showInformationMessage(t('bkNothing', made)); return; }
  const answer = await vscode.window.showWarningMessage(t('bkAsk', made, preview.turns, preview.chats, preview.cards), { modal: true }, t('bkRestoreDo'));
  if (answer !== t('bkRestoreDo')) { return; }
  try {
    const safety = path.join(DATA_DIR, 'backups', `before-restore-${new Date().toISOString().replace(/[:.]/g, '-')}.zip`);
    fs.mkdirSync(path.dirname(safety), { recursive: true, mode: 0o700 });
    fs.writeFileSync(safety, backup.make(DATA_DIR, { version: context.extension.packageJSON.version, reason: 'before-restore' }).bytes, { mode: 0o600 });
    const done = backup.restore(bytes, DATA_DIR);
    tokenlog.reload();
    tokenlog.syncDb(owners());
    log('backup restored', { turns: done.turns, chats: done.chats, cards: done.cards, logos: done.logos });
    if (panels) { panels.accounts.refresh(); }
    refreshChatViews();
    if (done.cards) { refreshUsage(true); }
    vscode.window.showInformationMessage(t('bkRestored', done.turns, done.chats, done.cards, path.basename(safety)));
  } catch (err) {
    vscode.window.showErrorMessage(t('bkFailed', err.message));
  }
}

/** Shows what the runners left in notices.js, once: the results of job runs that were not recorded. */
function showNotices() {
  let found = [];
  try { found = notices.take(DATA_DIR); } catch { return; }
  const runs = found.filter((n) => n.kind === 'jobRunNotRecorded');
  if (!runs.length) { return; }
  const names = [...new Set(runs.map((n) => `${n.name || n.job} (${n.outcome || '?'})`))].join(', ');
  log('job runs not recorded', { count: runs.length });
  vscode.window.showWarningMessage(t('noticeRunsNotRecorded', runs.length, names));
}

/** A day heading for a moment: today, yesterday, this week or earlier. */
function dayGroup(ms) {
  const now = new Date(), d = new Date(ms);
  const days = Math.round((new Date(now.getFullYear(), now.getMonth(), now.getDate()) - new Date(d.getFullYear(), d.getMonth(), d.getDate())) / 86400000);
  return days <= 0 ? t('chToday') : days === 1 ? t('chYesterday') : days < 7 ? t('chThisWeek') : t('chEarlier');
}

/** The chat search: every account's chats in the editor's own picker, newest first. */
async function searchChats(context) {
  if (chats.all(loadAccounts().map((a) => a.id)).length === 0 || loadAccounts().some((a) => chats.stale(a.id))) { refreshChats(); }
  const state = chatsState();
  const byId = new Map(state.accounts.map((a) => [a.id, a]));
  const other = { iconPath: new vscode.ThemeIcon('arrow-swap'), tooltip: t('chResumeOther') };
  const items = [{ label: `$(add) ${t('chNew')}`, alwaysShow: true, create: true }];
  let group = '';
  for (const c of state.chats) {
    const a = byId.get(c.account);
    if (!a) { continue; }
    const g = dayGroup(c.updatedAt);
    if (g !== group) { items.push({ label: g, kind: vscode.QuickPickItemKind.Separator }); group = g; }
    items.push({
      label: c.title || t('untitledChat'),
      description: [c.open ? t('chOpen') : '', when(c.updatedAt)].filter(Boolean).join(' · '),
      detail: [c.home ? t('freeArea') : path.basename(c.cwd), a.name, c.mine && c.mine.model].filter(Boolean).join(' · '),
      iconPath: tabIcon(a.color, 0),
      buttons: [other],
      chat: c,
    });
  }
  const pick = vscode.window.createQuickPick();
  pick.items = items;
  pick.placeholder = t('chSearch');
  pick.matchOnDescription = true;
  pick.matchOnDetail = true;
  pick.onDidTriggerItemButton((e) => { pick.hide(); resumeWithOther(context, e.item.chat.account, e.item.chat.sessionId, e.item.chat.cwd); });
  pick.onDidAccept(() => {
    const item = pick.selectedItems[0];
    pick.hide();
    if (!item) { return; }
    if (item.create) { newChat(context); } else { resumeChat(context, item.chat.account, item.chat.sessionId, item.chat.cwd); }
  });
  pick.onDidHide(() => pick.dispose());
  pick.show();
}

/** Renames an account's card. Only the display name changes; the account's directory stays. */
async function renameAccount(account) {
  const label = await vscode.window.showInputBox({ prompt: t('renameAsk'), value: account.label, validateInput: (v) => (v.trim() ? null : t('renameEmpty')) });
  if (label === undefined || label.trim() === account.label) { return; }
  const accounts = loadAccounts();
  const stored = accounts.find((a) => a.id === account.id);
  if (!stored) { return; }
  stored.label = label.trim();
  saveAccounts(accounts);
  // Open chats of this account show the new name too.
  for (const { session } of open.values()) {
    if (session.account.id === account.id) { session.account.label = stored.label; session.onChange(); }
  }
  updatePeers();
  panels.accounts.refresh();
}

/**
 * The model an account's new chats start on (accounts.json `defaultModel`): one of the models its
 * tool offers (seen in the open chats of the account, else of the same tool), one typed, or the
 * tool's own. An agent's start_agent may still pick another; a model the tool stops offering is
 * said in the chat and left.
 */
async function setAccountDefaultModel(account) {
  const accounts = loadAccounts();
  const stored = accounts.find((a) => a.id === account.id);
  if (!stored) { return; }
  const modes = require('./link/modes');
  const sessions = [...open.values()].map((o) => o.session);
  const from = sessions.filter((s) => s.account.id === stored.id).concat(sessions.filter((s) => s.account.tool === stored.tool));
  const option = from.map((s) => modes.optionOf(s.options, 'model')).find(Boolean);
  const now = stored.defaultModel || '';
  const TYPE = { label: `$(edit) ${t('dmType')}`, type: true };
  const NONE = { label: t('dmNone'), description: now ? '' : t('groupCurrent'), value: '' };
  const picks = [...(option ? option.choices.map((c) => ({ label: c.name || c.value, description: [c.value !== c.name ? c.value : '', c.value === now ? t('groupCurrent') : ''].filter(Boolean).join(' · '), value: c.value })) : []), NONE, TYPE];
  const pick = await vscode.window.showQuickPick(picks, { title: t('dmTitle', `${TOOLS[stored.tool].name} · ${stored.label}`), placeHolder: option ? t('dmHint') : t('dmHintNone') });
  if (!pick) { return; }
  let value = pick.value;
  if (pick.type) {
    const typed = await vscode.window.showInputBox({ prompt: t('dmAsk'), value: now, placeHolder: 'opencode/deepseek-v4.1-flash-free' });
    if (typed === undefined) { return; }
    value = typed.trim();
  }
  if ((value || '') === now) { return; }
  if (value) { stored.defaultModel = value.slice(0, 200); } else { delete stored.defaultModel; }
  saveAccounts(accounts);
  for (const s of sessions) { if (s.account.id === stored.id) { if (value) { s.account.defaultModel = stored.defaultModel; } else { delete s.account.defaultModel; } } }
  if (remote && remote.chatsChanged) { remote.chatsChanged(); }
  panels.accounts.refresh();
  log('account default model', { account: stored.id, set: !!value });
  vscode.window.setStatusBarMessage(value ? t('dmSaved', stored.label, value) : t('dmCleared', stored.label), 4000);
}

/**
 * Puts an account in a group (see accountgroups.js): one of the groups in use, a new one, or none.
 * Agents start agents only with accounts of their own group; open chats follow the change at once,
 * since the rule reads the account's group when an agent asks.
 */
async function setAccountGroup(account) {
  const groups = require('./accountgroups');
  const accounts = loadAccounts();
  const stored = accounts.find((a) => a.id === account.id);
  if (!stored) { return; }
  const now = groups.clean(stored.group);
  const NEW = { label: `$(add) ${t('groupNew')}`, make: true };
  const NONE = { label: t('groupNone'), description: now ? '' : t('groupCurrent'), group: '' };
  const picks = [...groups.names(accounts).map((g) => ({ label: g, description: [groups.same(g, now) ? t('groupCurrent') : '', accounts.filter((a) => groups.same(a, g)).map((a) => a.label).join(', ')].filter(Boolean).join(' · '), group: g })), NONE, NEW];
  const pick = await vscode.window.showQuickPick(picks, { title: t('groupTitle', `${TOOLS[stored.tool].name} · ${stored.label}`), placeHolder: t('groupHint') });
  if (!pick) { return; }
  let group = pick.group;
  if (pick.make) {
    const typed = await vscode.window.showInputBox({ prompt: t('groupAsk'), validateInput: (v) => (groups.clean(v) ? null : t('renameEmpty')) });
    if (typed === undefined) { return; }
    // A name already in use, written another way, is that group.
    group = groups.names(accounts).find((g) => groups.same(g, typed)) || groups.clean(typed);
  }
  if (groups.clean(group) === now) { return; }
  if (!putAccountInGroup(stored, group)) { return; }
  vscode.window.setStatusBarMessage(group ? t('groupSaved', stored.label, group) : t('groupCleared', stored.label), 4000);
}

/**
 * Removes an account after confirmation. The account leaves the list and its own directory (only
 * when it lives inside Faustian's data directory) is moved to the trash, so it can be restored.
 */
async function removeAccount(account) {
  if (!ownerGuard.allow('accounts', { always: true })) { return; }
  if ([...open.values()].some((o) => o.session.account.id === account.id)) {
    vscode.window.showWarningMessage(t('removeBusy'));
    return;
  }
  const name = `${TOOLS[account.tool].name} · ${account.label}`;
  // Removing a tool's own sign-in only takes its card off the list; the sign-in itself is the tool's.
  const answer = await vscode.window.showWarningMessage(t(account.isDefault ? 'removeAskDefault' : 'removeAsk', name), { modal: true }, t('removeDo'));
  if (answer !== t('removeDo')) { return; }
  if (account.isDefault) { setHidden(account.tool, true); }
  saveAccounts(loadAccounts().filter((a) => a.id !== account.id));
  statuses.delete(account.id);
  if (!account.isDefault && accountRoots.inRoots(account.directory, HOME) && fs.existsSync(account.directory)) {
    try { await vscode.workspace.fs.delete(vscode.Uri.file(account.directory), { recursive: true, useTrash: true }); } catch { /* the entry is gone from the list either way */ }
  }
  if (panels) { panels.accounts.refresh(); }
  vscode.window.showInformationMessage(t('removed', name));
}

/**
 * Opens the tool's sign-in command for an account in the editor's terminal. For Claude the email of
 * the account is asked first and passed to the sign-in page, because a browser that is already
 * signed in would otherwise approve with whatever account it has open.
 */
async function signIn(account) {
  if (!ownerGuard.allow('signIn', { always: true })) { return; }
  // The sign-in page opens in the account's own browser profile (see browser.js), never in the
  // everyday browser, which would approve with whatever account is open there.
  const BROWSER = browser.opener(account.id);
  if (TOOLS[account.tool].single) {
    // A tool with one sign-in has nowhere else to sign in: its own command, in the terminal.
    const terminal = vscode.window.createTerminal({ name: t('loginTerminal', TOOLS[account.tool].name), env: { BROWSER } });
    terminal.show();
    terminal.sendText(TOOLS[account.tool].login);
    watchSignIn(account);
    return;
  }
  // Faustian signs in only in a card's own folder, never in a tool's usual one.
  if (account.isDefault || !accountRoots.inRoots(account.directory, HOME)) {
    vscode.window.showWarningMessage(t('defaultSignIn', TOOLS[account.tool].name));
    return;
  }
  if (account.tool === 'claude' || account.tool === 'codex') { await signInWindow(account, BROWSER); return; }
  // Other tools ask questions while signing in (which provider, which method): the terminal.
  // The account directory is written into the command itself, so the sign-in cannot fall back to
  // the usual one if the terminal's environment is lost or overridden.
  // On Windows the terminal is PowerShell, whatever the user's default, so the line is written in its syntax.
  const win = process.platform === 'win32';
  const quoted = "'" + account.directory.replace(/'/g, win ? "''" : "'\\''") + "'";
  const terminal = vscode.window.createTerminal({ name: t('loginTerminal', account.label), env: { ...accountEnv(account), BROWSER }, ...(win ? { shellPath: 'powershell.exe' } : {}) });
  terminal.show();
  terminal.sendText(win ? `$env:${TOOLS[account.tool].env}=${quoted}; ${TOOLS[account.tool].login}` : `${TOOLS[account.tool].env}=${quoted} ${TOOLS[account.tool].login}`);
  watchSignIn(account);
  // OpenCode asks which provider: its free models need no key at all, and a DeepSeek key typed into
  // OpenCode Zen's slot makes every Zen model fail, so the way is said before anything is typed.
  if (account.tool === 'opencode') { vscode.window.showInformationMessage(t('ocLoginHint')); }
}

/**
 * Signs a Claude or Codex card in without a terminal: the tool's sign-in runs in the background and
 * its page opens in the account's own browser window. Claude hands the page to BROWSER and is sent
 * back by it. Codex would open the usual browser itself, so its device-code sign-in is used: it only
 * prints a link and a one-time code; the link opens in the account's window, the code is copied.
 */
async function signInWindow(account, BROWSER) {
  const args = account.tool === 'claude' ? ['auth', 'login'] : ['login', '--device-auth'];
  if (account.tool === 'claude') {
    const email = await vscode.window.showInputBox({ prompt: t('emailAsk'), placeHolder: t('emailHint') });
    if (email === undefined) { return; }
    if (/^[\w.+-]+@[\w.-]+$/.test(email.trim())) { args.push('--email', email.trim()); }
  }
  const binary = which(binaryOf(account.tool));
  if (!binary) { vscode.window.showErrorMessage(t('notInstalled', TOOLS[account.tool].name)); return; }
  if (!browser.hasBrowser()) { vscode.window.showWarningMessage(t('siNoBrowser')); }
  watchSignIn(account);
  const env = platform.withPath({ ...process.env, ...accountEnv(account), BROWSER }, PATH_VALUE);
  delete env.ELECTRON_RUN_AS_NODE;
  let run = await runSignIn(account, binary, args, env, t('siProgress', account.label));
  // Codex's device code is off in the ChatGPT account: its usual sign-in is used instead, which also
  // opens the everyday browser by itself. Turning the setting on (in the account's own window) avoids that.
  if (account.tool === 'codex' && !run.ok && /device[- ]?(code|auth)|cihaz kod/i.test(run.output) && /secur|güvenlik|enable|etkinle/i.test(run.output)) {
    log('codex device code off, usual sign-in', { account: account.id });
    vscode.window.showWarningMessage(t('siDeviceOff'), t('siDeviceOpen')).then((answer) => {
      if (answer === t('siDeviceOpen')) { browser.open(account.id, 'https://chatgpt.com/#settings/Security'); }
    });
    run = await runSignIn(account, binary, ['login'], env, t('siProgressUsual', account.label));
  }
  log('sign-in finished', { account: account.id, ok: run.ok });
  const status = await readStatus(account, { force: true, binary });
  statuses.set(account.id, status);
  if (panels) { panels.accounts.refresh(); }
  if (ajanlar) { ajanlar.accountsChanged(); }
  if (run.ok && status.auth === 'ok') { vscode.window.showInformationMessage(t('siDone', account.label, status.email ? ` · ${status.email}` : '')); }
  else if (!run.ok) { vscode.window.showWarningMessage(t('siFailed', account.label, run.output.trim().split('\n').filter(Boolean).slice(-2).join(' ').slice(0, 200) || '—')); }
}

/**
 * Runs a tool's sign-in command in the background under a cancellable notification. The page it
 * asks for opens in the account's own window (through BROWSER, or from the address it prints); a
 * one-time code it prints is copied and shown.
 * @returns {Promise<{ok: boolean, output: string}>}
 */
function runSignIn(account, binary, args, env, title) {
  const opened = browser.openedFile(account.id);
  try { fs.rmSync(opened, { force: true }); } catch { /* not there */ }
  let output = '';
  return vscode.window.withProgress({ location: vscode.ProgressLocation.Notification, title, cancellable: true }, (progress, cancel) => new Promise((resolve) => {
    const child = platform.spawnProgram(binary, args, { env, stdio: ['pipe', 'pipe', 'pipe'] });
    let shown = false;
    let coded = false;
    const timer = setTimeout(() => platform.killTree(child), 15 * 60 * 1000);
    const read = (chunk) => {
      output = (output + chunk.toString().replace(/\u001b\[[0-9;]*m/g, '')).slice(-4000);
      const code = !coded && (output.match(/one-time code[\s\S]*?\b([A-Z0-9]{4}-[A-Z0-9]{4,6})\b/) || [])[1];
      if (code) {
        coded = true;
        vscode.env.clipboard.writeText(code);
        progress.report({ message: t('siCode', code) });
      }
      const url = !shown && (output.match(/https:\/\/\S*(?:oauth|authorize|\/device)\S*/) || [])[0];
      if (!url) { return; }
      shown = true;
      // The tool may have opened it through BROWSER already; otherwise it is opened here.
      setTimeout(() => { if (!fs.existsSync(opened)) { browser.open(account.id, url); } }, 1500);
    };
    child.stdout.on('data', read);
    child.stderr.on('data', read);
    cancel.onCancellationRequested(() => platform.killTree(child));
    child.on('error', (err) => { output += err.message; clearTimeout(timer); resolve({ ok: false, output }); });
    child.on('close', (code) => { clearTimeout(timer); resolve({ ok: code === 0, output }); });
  }));
}

/** Sign-in watchers by account id, so starting a second sign-in replaces the first watcher. */
const signInWatchers = new Map();

/**
 * While a sign-in is under way in the terminal, re-reads the account every few seconds so its card
 * shows the new state by itself. Stops after three minutes, or shortly after the state changes.
 */
function watchSignIn(account) {
  clearInterval(signInWatchers.get(account.id));
  const key = (s) => JSON.stringify([s?.auth, s?.identity, s?.plan]);
  const before = key(statuses.get(account.id));
  let ticks = 0;
  const timer = setInterval(async () => {
    ticks += 1;
    const stored = loadAccounts().find((a) => a.id === account.id);
    if (!stored || ticks > 36) { clearInterval(timer); return; }
    const next = await readStatus(stored, { binary: which(binaryOf(stored.tool)) });
    statuses.set(stored.id, next);
    if (panels) { panels.accounts.refresh(); }
    // An open new agent dialog offers this card's start again once it is signed in.
    if (ajanlar) { ajanlar.accountsChanged(); }
    if (next.auth === 'ok' && key(next) !== before) { clearInterval(timer); }
  }, 5000);
  signInWatchers.set(account.id, timer);
}

/** Where the last seen identity of each tool's default sign-in is remembered. */
const DEFAULTS_FILE = path.join(DATA_DIR, 'defaults.json');
/** Changes already reported in this run, so the same one is not reported twice. */
const reportedChanges = new Set();

/**
 * Watches each tool's default sign-in. When the account behind it changes, says so right away with
 * the old and the new account, and offers the command that restores the old one.
 */
async function guardDefault(account, status) {
  if (!account.isDefault || !status.identity) { return; }
  let seen = {};
  try { seen = JSON.parse(fs.readFileSync(DEFAULTS_FILE, 'utf8')); } catch { /* nothing remembered yet */ }
  const before = seen[account.tool];
  const remember = () => {
    if (!ownerGuard.allow('defaults', { quiet: true })) { return; }
    seen[account.tool] = { identity: status.identity, email: status.email };
    fs.mkdirSync(DATA_DIR, { recursive: true, mode: 0o700 });
    fs.writeFileSync(DEFAULTS_FILE, JSON.stringify(seen, null, 2), { mode: 0o600 });
  };
  if (!before) { remember(); return; }
  const key = `${account.tool}:${before.identity}:${status.identity}`;
  if (before.identity === status.identity || reportedChanges.has(key)) { return; }
  reportedChanges.add(key);
  const restore = account.tool === 'claude' && before.email ? `claude auth login --email ${before.email}` : TOOLS[account.tool].login;
  // A change is reported once. The new sign-in becomes the remembered one right away, so the same
  // change is not reported again at every start.
  remember();
  const answer = await vscode.window.showWarningMessage(
    t('defaultChanged', TOOLS[account.tool].name, before.email || '?', status.email || '?', restore),
    { modal: true }, t('defaultCopy'),
  );
  if (answer === t('defaultCopy')) { await vscode.env.clipboard.writeText(restore); }
}

/**
 * Opens a new chat tab. Asks for the account unless one is given.
 * @param {vscode.ExtensionContext} context
 * @param {object} [account] Account to use without asking.
 */
async function newChat(context, account) {
  // With another computer linked: where the agent runs comes first (this computer by default).
  if (!account) {
    const where = await machinesui.pickWhere();
    if (!where) { return; }
    if (where !== 'here') { await machinesui.startThere(where); return; }
  }
  const accounts = loadAccounts();
  const picked = account ? { account } : await vscode.window.showQuickPick(
    [
      // A zero balance is said beside the account, which stays on the list (it runs free models).
      ...accounts.map((a) => ({ label: `${TOOLS[a.tool].name} · ${a.label}`, description: balance.line(statuses.get(a.id), { tool: a.tool }) || a.directory.replace(HOME, '~'), account: a })),
      { label: `$(add) ${t('addAccount')}`, add: true },
    ],
    { placeHolder: accounts.length ? t('pickAccount') : t('pickNoAccount') },
  );
  if (!picked) { return; }
  if (picked.add) { await addAccount(); return; }
  let command;
  try {
    command = commandFor(picked.account);
  } catch (err) {
    if (!err.missingAdapters) { vscode.window.showErrorMessage(err.message); return; }
    const answer = await vscode.window.showWarningMessage(t('adaptersAsk'), t('adaptersInstall'));
    if (answer !== t('adaptersInstall') || !(await installAdapters())) { return; }
    try { command = commandFor(picked.account); } catch (again) { vscode.window.showErrorMessage(again.message); return; }
  }
  // The folder picker opens at once; the agent starts behind it. Once it answers, the folders it has
  // worked in join the picker as projects, and a folder's chats can be continued.
  const session = new AgentSession({ account: picked.account, nickname: nextNickname(), cwd: HOME, command });
  const listing = session.connect()
    .then(() => session.listSessions().catch(() => []))
    .then((list) => ({ list }), (error) => ({ error }));
  const place = await pickPlace(listing);
  if (!place) { session.close(); return; }
  const { list: earlier, error } = await vscode.window.withProgress({ location: vscode.ProgressLocation.Window, title: t('connecting', TOOLS[picked.account.tool].name) }, () => listing);
  if (error) {
    session.close();
    vscode.window.showErrorMessage(t('startFailed', error.message));
    return;
  }
  let resumeId = null;
  const chats = earlier.filter((c) => c.cwd === place.cwd);
  if (chats.length) {
    const answer = await vscode.window.showQuickPick(
      [
        { label: `$(add) ${t('resumeNo')}` },
        { label: t('earlierChats'), kind: vscode.QuickPickItemKind.Separator },
        ...chats.slice(0, 40).map((c) => ({ label: c.title || t('untitledChat'), description: when(c.updatedAt), resume: c.sessionId })),
      ],
      { placeHolder: t('resumeAsk', place.project ? path.basename(place.cwd) : t('freeArea')), matchOnDescription: true },
    );
    if (!answer) { session.close(); return; }
    resumeId = answer.resume || null;
  }
  session.cwd = place.cwd;
  if (place.project) { projects.remember(place.cwd); }
  openPanel(context, session);
  session.open(undefined, resumeId);
}

/** A past moment in a few words: "today 14:05", "yesterday", "3 Dec". */
function when(ms) {
  if (!ms) { return ''; }
  const d = new Date(ms), now = new Date();
  const locale = i18n.language() === 'tr' ? 'tr-TR' : 'en-GB';
  const days = Math.round((new Date(now.getFullYear(), now.getMonth(), now.getDate()) - new Date(d.getFullYear(), d.getMonth(), d.getDate())) / 86400000);
  if (days === 0) { return `${t('sToday')} ${d.toLocaleTimeString(locale, { hour: '2-digit', minute: '2-digit' })}`; }
  if (days === 1) { return t('yesterday'); }
  return d.toLocaleDateString(locale, { day: 'numeric', month: 'short', ...(d.getFullYear() === now.getFullYear() ? {} : { year: 'numeric' }) });
}

/**
 * Asks where the agent should work: the free area (no project, the home folder) or a project
 * folder. Offered, in order: the folder open in the window, the folders this account already has
 * chats in (whatever program they were made in), folders used before, and repositories on disk.
 * The picker shows at once; the folders with chats are added when the agent has listed them.
 * @param {Promise<{list?: {cwd: string, updatedAt: number}[], error?: Error}>} listing The account's earlier chats, on their way.
 * @returns {Promise<{cwd: string, project: boolean} | undefined>}
 */
async function pickPlace(listing) {
  const open = workspacePaths();
  const item = (folder, note) => ({ label: `$(folder) ${path.basename(folder)}`, description: [note, path.dirname(folder).replace(HOME, '~')].filter(Boolean).join(' · '), cwd: folder, project: true });
  const chatNote = (c) => `${c.count === 1 ? t('chats1') : t('chats', c.count)} · ${when(c.last)}`;
  const itemsFor = (earlier) => {
    // Folders with chats, newest chat first, each with how many chats it has.
    const withChats = new Map();
    for (const chat of earlier) {
      if (chat.cwd === HOME || open.includes(chat.cwd) || !fs.existsSync(chat.cwd)) { continue; }
      const entry = withChats.get(chat.cwd) || { count: 0, last: 0 };
      entry.count += 1;
      entry.last = Math.max(entry.last, chat.updatedAt);
      withChats.set(chat.cwd, entry);
    }
    const listed = projects.list().filter((p) => !open.includes(p.path) && !withChats.has(p.path));
    return [
      { label: `$(comment) ${t('freeArea')}`, description: t('freeAreaHint'), cwd: HOME, project: false },
      { label: t('projects'), kind: vscode.QuickPickItemKind.Separator },
      ...open.map((f) => item(f, t('openHere'))),
      ...[...withChats.entries()].sort((x, y) => y[1].last - x[1].last).slice(0, 40).map(([folder, c]) => item(folder, chatNote(c))),
      ...listed.map((p) => item(p.path, p.lastUsed ? t('usedBefore') : '')),
      { label: `$(folder-opened) ${t('chooseFolder')}`, choose: true },
    ];
  };
  const quick = vscode.window.createQuickPick();
  quick.placeholder = t('pickPlace');
  quick.matchOnDescription = true;
  quick.items = itemsFor([]);
  quick.busy = true;
  const picked = await new Promise((resolve) => {
    let settled = false;
    const finish = (value) => { if (!settled) { settled = true; resolve(value); quick.dispose(); } };
    quick.onDidAccept(() => finish(quick.selectedItems[0]));
    quick.onDidHide(() => finish(undefined));
    listing.then(({ list, error }) => {
      if (settled) { return; }
      quick.busy = false;
      // A failed start is reported once a place is picked; the picker is left as it is.
      if (error || !list.length) { return; }
      const active = quick.activeItems[0];
      quick.items = itemsFor(list);
      const again = active && quick.items.find((i) => i.label === active.label && i.cwd === active.cwd && i.choose === active.choose);
      if (again) { quick.activeItems = [again]; }
    });
    quick.show();
  });
  if (!picked) { return undefined; }
  if (!picked.choose) { return { cwd: picked.cwd, project: picked.project }; }
  const chosen = await vscode.window.showOpenDialog({ canSelectFolders: true, canSelectFiles: false, canSelectMany: false, defaultUri: vscode.Uri.file(HOME), openLabel: t('chooseFolderDo') });
  return chosen && chosen[0] ? { cwd: chosen[0].fsPath, project: true } : undefined;
}

/** Starts a chat without asking anything: this account, this folder, this first message; or an earlier chat again (`resumeId`). */
function startChat(context, account, cwd, prompt, resumeId) {
  let command;
  try { command = commandFor(account); } catch (err) { vscode.window.showErrorMessage(err.message); return null; }
  const session = new AgentSession({ account, nickname: nextNickname(), cwd, command });
  openPanel(context, session);
  session.start(prompt, resumeId);
  return session;
}

/**
 * The chat so far as text for another agent: what the user asked, what the agent answered and
 * which files it changed. Long chats keep their beginning and their latest part.
 */
function transcriptOf(session) {
  const lines = [];
  const files = new Set();
  for (const item of session.items) {
    if (item.kind === 'user' && !item.label) { lines.push(`USER: ${item.text.slice(0, 2000)}`); }
    else if (item.kind === 'agent') { lines.push(`AGENT: ${item.text.slice(0, 2000)}`); }
    else if (item.kind === 'tool' && item.toolKind === 'edit') { for (const d of item.diffs) { files.add(d.path); } }
  }
  let text = lines.join('\n\n');
  const limit = 14000;
  if (text.length > limit) { text = `${text.slice(0, 3000)}\n\n[…]\n\n${text.slice(-(limit - 3000))}`; }
  return text + (files.size ? `\n\nFILES CHANGED:\n${[...files].map((f) => `- ${f}`).join('\n')}` : '');
}

/**
 * Chats handed over (handover.js): the old one closes once the new one has started and nothing of
 * the old one waits for the user (faustian.chats.closeHandedOver, on by default).
 */
const handovers = handover.create({
  isOpen: (s) => open.has(s.id),
  close: (s) => { const entry = open.get(s.id); if (entry) { entry.panel.dispose(); } },
  // What still keeps it: sub-tasks running under it, and a message typed in its box but not sent.
  children: (s) => kidsRunning(s),
  draft: (s) => { const entry = open.get(s.id); return !!(entry && entry.view && String(entry.view.draft || '').trim()); },
  failed: (old, next) => { if (open.has(old.id)) { old.append({ kind: 'notice', text: t('handoverKept', next.nickname) }); } },
  log,
  enabled: () => vscode.workspace.getConfiguration('faustian.chats').get('closeHandedOver', true) !== false,
});

/** A handover's new chat opened: it links to the old one at its top, and the old one is to close. */
function handedOver(old, next) {
  handovers.handedOver(old, next);
  // The new chat is the same work: it keeps the old one's follow and important marks.
  chatflags.carry(old, next);
  const from = next.handedFrom;
  next.append({ kind: 'notice', text: t('handedFrom', from.name, from.title || '—'), handedFrom: { name: from.name, title: from.title } });
}

/**
 * Hands a chat over to another account: a new chat opens in the same folder with that account and
 * starts from a handover. The handover is either written by the current agent (a summary, which
 * uses its account) or put together from the transcript (works even when that account is at its limit).
 */
async function handOver(context, session, accountId) {
  const account = loadAccounts().find((a) => a.id === accountId);
  if (!account) { return; }
  const target = `${TOOLS[account.tool].name} · ${account.label}`;
  const how = await vscode.window.showQuickPick(
    [
      { label: t('handoverSummary'), description: t('handoverSummaryHint', session.nickname), summary: true },
      { label: t('handoverTranscript'), description: t('handoverTranscriptHint') },
    ],
    { placeHolder: t('handoverAsk', target) },
  );
  if (!how) { return; }
  const begin = (handover) => {
    const next = startChat(context, account, session.cwd, t('handoverPrompt', TOOLS[session.account.tool].name, handover));
    if (next) { session.append({ kind: 'notice', text: t('handoverDone', target, next.nickname) }); handedOver(session, next); }
  };
  if (!how.summary) { begin(transcriptOf(session)); return; }
  session.append({ kind: 'notice', text: t('handoverWriting', target) });
  session.send(t('handoverRequest'), { label: t('handoverLabel'), onDone: (reply) => begin(reply || transcriptOf(session)) });
}

/**
 * A chat's turn failed for want of balance or credit (session.balanceFailed). The chat shows a card
 * with the way on; a work item's chat, or one whose tab is not in view, also says so here, with the
 * same two ways: the free model, or another account. Nothing is marked failed in silence.
 */
function balanceNotice(context, session, item) {
  const entry = open.get(session.id);
  const bound = workitems.bindingOf ? workitems.bindingOf(session.sessionId) : null;
  if (!bound && entry && entry.panel && entry.panel.visible) { return; }
  const name = `${(TOOLS[session.account.tool] || {}).name || session.account.tool} · ${session.account.label}`;
  const text = bound ? t('balanceItemStopped', bound.it.title, name) : t('balanceStopped', session.nickname, name);
  const free = item.free ? t('balanceContinueFree') : null;
  const other = t('balancePickOther');
  log('balance used up', { chat: session.nickname, item: bound ? bound.it.id : null, free: !!item.free });
  vscode.window.showWarningMessage(text, ...[free, other].filter(Boolean)).then(async (pick) => {
    if (!pick) { return; }
    if (pick === free) { await session.continueFree(item.id); return; }
    const to = await pickOtherAccount(session);
    if (to && handOverTranscript(context, session, to.id)) { session.balanceHandedOver(item.id); }
  }, () => {});
}

/** Another account for a chat whose balance ran out: its group first, accounts with credit before those without. */
async function pickOtherAccount(session) {
  const groups = require('./accountgroups');
  const others = loadAccounts().filter((a) => a.id !== session.account.id).sort((a, b) => Number(groups.same(b, session.account)) - Number(groups.same(a, session.account)));
  const list = balance.creditFirst(others, (a) => balance.isEmpty(statuses.get(a.id)));
  const pick = await vscode.window.showQuickPick(list.map((a) => ({ label: `${TOOLS[a.tool].name} · ${a.label}`, description: balance.line(statuses.get(a.id), { tool: a.tool }) || (groups.same(a, session.account) ? '' : groups.clean(a.group)), id: a.id })), { placeHolder: t('balanceOtherAsk') });
  return pick || null;
}

/** Hands a chat over to another account from its transcript, with no question (its own account may be signed out). */
function handOverTranscript(context, session, accountId) {
  const account = loadAccounts().find((a) => a.id === accountId);
  if (!account) { return false; }
  const next = startChat(context, account, session.cwd, t('handoverPrompt', TOOLS[session.account.tool].name, transcriptOf(session)));
  if (next) { session.append({ kind: 'notice', text: t('handoverDone', `${TOOLS[account.tool].name} · ${account.label}`, next.nickname) }); handedOver(session, next); }
  return !!next;
}

/**
 * A chat whose agent died, from Pano: continued where it left off (its tab is closed and the chat
 * reopened from its id), or with another account (picked first, accounts of its group on top; then
 * reopened and handed over).
 */
async function resumeFailed(context, session, other) {
  const { account, sessionId, cwd } = session;
  let target = null;
  if (other) {
    const groups = require('./accountgroups');
    const others = loadAccounts().filter((a) => a.id !== account.id).sort((a, b) => Number(groups.same(b, account)) - Number(groups.same(a, account)));
    target = await vscode.window.showQuickPick(others.map((a) => ({ label: `${TOOLS[a.tool].name} · ${a.label}`, description: groups.same(a, account) ? 'aynı grup' : groups.clean(a.group), id: a.id })), { placeHolder: t('chMoveAsk') });
    if (!target) { return; }
  }
  const entry = open.get(session.id);
  if (entry) { entry.panel.dispose(); }
  const next = await resumeChat(context, account.id, sessionId, cwd);
  if (next && target) { await handOver(context, next, target.id); }
}

/** Where generated tab icons are kept; set in `activate`. */
let iconDir = null;

/**
 * The chat tab's icon: a dot in the account's colour, with the number of running subagents inside
 * when there are any; a ring in that colour while the chat sleeps.
 */
function tabIcon(color, count, sleeping = false) {
  const file = path.join(iconDir, `tab-${color.replace('#', '')}-${sleeping ? 'z' : Math.min(count, 10)}.svg`);
  if (!fs.existsSync(file)) {
    const label = count > 9 ? '9+' : String(count);
    const svg = sleeping
      ? `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><circle cx="8" cy="8" r="4.25" fill="none" stroke="${color}" stroke-width="1.5"/></svg>`
      : count
      ? `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><rect x="0.5" y="1.5" width="15" height="13" rx="6.5" fill="${color}"/><text x="8" y="11.6" text-anchor="middle" font-family="-apple-system,Segoe UI,Ubuntu,sans-serif" font-size="${label.length > 1 ? 8 : 10}" font-weight="700" fill="#1b1b1b">${label}</text></svg>`
      : `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><circle cx="8" cy="8" r="5" fill="${color}"/></svg>`;
    fs.mkdirSync(iconDir, { recursive: true });
    fs.writeFileSync(file, svg);
  }
  return vscode.Uri.file(file);
}

const TAB_COLOR_KEYS = ['tab.activeForeground', 'tab.activeBorderTop'];
let tabColorTimer = null;

/**
 * Colours the focused tab's text and top line with the account colour of the chat in it. The editor
 * has no per-tab colour, so the two theme colours for "the active tab" are set whenever the focused
 * tab changes, and removed when the focused tab is not a chat.
 */
function syncTabColor() {
  clearTimeout(tabColorTimer);
  tabColorTimer = setTimeout(() => {
    const active = [...open.values()].find((o) => o.panel.active);
    const color = active ? active.session.account.color || TOOL_COLORS[active.session.account.tool] : null;
    const config = vscode.workspace.getConfiguration('workbench');
    const current = config.get('colorCustomizations') || {};
    const next = { ...current };
    for (const key of TAB_COLOR_KEYS) { if (color) { next[key] = color; } else { delete next[key]; } }
    if (JSON.stringify(next) !== JSON.stringify(current)) { config.update('colorCustomizations', next, vscode.ConfigurationTarget.Global); }
  }, 60);
}

/**
 * Where a new chat tab goes: in the group of the other chats, never in the preview's group beside
 * them, whichever group has the focus.
 */
function chatColumn() {
  const previewColumn = preview && preview.panel ? preview.panel.viewColumn : undefined;
  const entries = [...open.values()].filter((o) => o.panel.viewColumn && o.panel.viewColumn !== previewColumn);
  const shown = entries.find((o) => o.panel.active) || entries.find((o) => o.panel.visible) || entries[entries.length - 1];
  if (shown) { return shown.panel.viewColumn; }
  const active = vscode.window.tabGroups.activeTabGroup.viewColumn;
  if (previewColumn && active === previewColumn) { return previewColumn > 1 ? previewColumn - 1 : vscode.ViewColumn.Beside; }
  return vscode.ViewColumn.Active;
}

/** Opens the session's chat tab and wires the messages between the screen and the session. */
function openPanel(context, session) {
  // With the shell drawing Ajanlar, the chat is held there (shell/areas/ajanlar.js) instead of a tab.
  if (ajanlar && ajanlar.takesChat()) { attachPanel(context, session, ajanlar.host(session.id)); return; }
  // A hidden chat tab keeps no page (about 130 MB each): the page is made again when the tab shows,
  // and draws the chat as the extension keeps it (see attachPanel and chatview.js).
  const panel = vscode.window.createWebviewPanel('faustianChat', titleOf(session), chatColumn(), {});
  attachPanel(context, session, panel);
}

/**
 * The chats open in Faustian, kept so they come back when Faustian starts again: the editor does not
 * bring back the tabs of a window without a folder, which is how Faustian is mostly used. Each chat
 * keeps its account, folder, nickname, the messages waiting in its queue and the agents it talks with.
 */
const OPEN_FILE = path.join(DATA_DIR, 'open-chats.json');
/** Set while Faustian shuts down, when tabs close without the user closing them. */
let shuttingDown = false;
/** False until the chats of last time were brought back: before that, saving would lose them. */
let chatsBack = false;
let openSaveTimer = null;

/** Writes the open chats a moment after a change; a tab closed by shutting down is not counted. */
function saveOpenChats() {
  if (shuttingDown || !chatsBack || openSaveTimer) { return; }
  openSaveTimer = setTimeout(() => { openSaveTimer = null; writeOpenChats(); }, 1500);
}

/** Writes the open chats into OPEN_FILE now (saveOpenChats does it a moment after a change; the export does not wait). */
function writeOpenChats() {
  if (shuttingDown) { return; }
  // Faustian 3 converts this file: drafts typed here are not kept, and the user is told.
  if (!ownerGuard.allow('openChats')) { return; }
  // A chat still connecting has no id yet; the one it is reopening counts.
  const list = [...open.values()].map((o) => o.session).filter((x) => x.sessionId || x.reopening).map((x) => ({
    accountId: x.account.id, sessionId: x.sessionId || x.reopening, cwd: x.cwd, nickname: x.nickname,
    // A message from another agent waits for its answer to go back; that cannot outlive Faustian.
    queued: x.queued.filter((q) => !q.onDone).map((q) => ({ text: q.text, label: q.label || null })),
    links: linkedTo(x).map((peer) => peer.sessionId).filter(Boolean),
    autoApprove: !!x.autoApprove,
    // Its turn was open: brought back after a quit or a crash, it says the work stopped half way.
    ...(['running', 'permission'].includes(x.state) || (x.state === 'starting' && x.turnWasOpen) ? { turnOpen: true } : {}),
    ...((open.get(x.id) || {}).view && open.get(x.id).view.draft ? { draft: open.get(x.id).view.draft } : {}),
  }));
  try {
    const tmp = `${OPEN_FILE}.${process.pid}.tmp`;
    fs.writeFileSync(tmp, JSON.stringify(list, null, 2), { mode: 0o600 });
    fs.renameSync(tmp, OPEN_FILE);
  } catch { /* the list must never get in the way */ }
}

/**
 * Writes the open chats' drafts into the kept list now (on shutdown). Only drafts change: chats
 * are neither added nor removed here, as tabs may already be going away.
 */
function flushDrafts() {
  if (!chatsBack || shuttingDown) { return; }
  if (!ownerGuard.allow('openChats')) { return; }
  try {
    const list = mergeDrafts(JSON.parse(fs.readFileSync(OPEN_FILE, 'utf8')), (id) => {
      const o = [...open.values()].find((x) => (x.session.sessionId || x.session.reopening) === id);
      return o && o.view ? o.view.draft || '' : null;
    });
    if (!list) { return; }
    const tmp = `${OPEN_FILE}.${process.pid}.tmp`;
    fs.writeFileSync(tmp, JSON.stringify(list, null, 2), { mode: 0o600 });
    fs.renameSync(tmp, OPEN_FILE);
  } catch { /* nothing kept yet, or unreadable: the list must never get in the way */ }
}

/**
 * Closes the chat tabs the editor brought back as empty shells (ghosttabs.js): each is a second
 * tab of a chat that restoreOpenChats opens itself, and vanished when clicked. Only when the
 * list of open chats was read, since the chats come back from it.
 */
function closeGhostTabs(haveList) {
  if (!haveList) { return; }
  try {
    const isChat = (tab) => tab.input instanceof vscode.TabInputWebview && /faustianChat$/.test(String(tab.input.viewType));
    const filled = [...open.values()].map((o) => ({ column: o.panel.viewColumn, title: o.panel.title }));
    const tabs = require('./ghosttabs').ghosts(vscode.window.tabGroups.all, isChat, filled);
    if (!tabs.length) { return; }
    log('chat tabs left empty by the editor closed', { tabs: tabs.length });
    Promise.resolve(vscode.window.tabGroups.close(tabs, true)).catch((err) => log('closing empty chat tabs failed', { error: String(err && err.message || err) }));
  } catch (err) { log('closing empty chat tabs failed', { error: String(err && err.message || err) }); }
}

/**
 * A chat brought back whose turn was open when Faustian quit or crashed: its last turn never ended,
 * so it shows "Yarım kaldı" (chatoutcome.js), not done, until a new turn begins.
 */
function markInterrupted(session, e) {
  if (!e || !e.turnOpen) { return; }
  session.turnWasOpen = true;
  session.lastStop = { reason: 'quit', at: Date.now() };
  log('chat brought back half way', { nickname: session.nickname });
}

/**
 * Opens again the chats that were open when Faustian was closed, with their queues and the agents
 * they talked with. Chats the editor brought back itself are left as they are.
 */
function restoreOpenChats(context) {
  let list = [];
  try { list = JSON.parse(fs.readFileSync(OPEN_FILE, 'utf8')); } catch { /* nothing kept yet */ }
  chatsBack = true;
  closeGhostTabs(Array.isArray(list) && list.length > 0);
  const back = [];
  for (const e of Array.isArray(list) ? list : []) {
    const there = e && e.sessionId && (openChat(e.sessionId) || [...open.values()].find((o) => o.session.reopening === e.sessionId));
    // Brought back by the editor already: its draft still comes from here (the editor's own copy
    // may be older, or missing).
    if (there) { if (typeof e.draft === 'string') { giveDraft(there, e.draft); } markInterrupted(there.session, e); back.push([e, there.session]); continue; }
    const account = e && loadAccounts().find((a) => a.id === e.accountId);
    if (!account || !e.sessionId) { continue; }
    let command;
    try { command = commandFor(account); } catch { log('chat not brought back', { account: account.id }); continue; }
    const taken = new Set([...open.values()].map((o) => o.session.nickname));
    const session = new AgentSession({ account, nickname: !oldNickname(e.nickname) && !taken.has(e.nickname) ? e.nickname : nextNickname(), cwd: e.cwd && fs.existsSync(e.cwd) ? e.cwd : HOME, command });
    openPanel(context, session);
    session.reopening = e.sessionId;
    session.autoApprove = !!e.autoApprove;
    session.queued.push(...(Array.isArray(e.queued) ? e.queued.filter((q) => q && q.text) : []));
    if (typeof e.draft === 'string' && e.draft) { open.get(session.id).view = cleanView({ draft: e.draft, atBottom: true }); }
    log('chat brought back', { account: account.id, nickname: session.nickname, queued: session.queued.length });
    session.start(undefined, e.sessionId);
    markInterrupted(session, e);
    back.push([e, session]);
  }
  for (const [e, session] of back) {
    const peers = (e.links || []).map((id) => back.find(([x]) => x.sessionId === id)).filter(Boolean).map(([, peer]) => peer.id);
    if (!peers.length) { continue; }
    links.set(session.id, new Set(peers));
    introduce(session);
  }
  updatePeers();
  saveOpenChats();
}

/**
 * Reopens the chats that were open when the editor was closed. The editor brings their tabs back
 * and hands each one over with what its page saved: the account, the folder and the chat's id. The
 * agent is started again and plays the chat back.
 */
function restoreChats(context) {
  return vscode.window.registerWebviewPanelSerializer('faustianChat', {
    async deserializeWebviewPanel(panel, state) {
      const account = state && loadAccounts().find((a) => a.id === state.accountId);
      let command = null;
      try { command = account && state.sessionId ? commandFor(account) : null; } catch { /* tool or components gone */ }
      if (!command) {
        log('chat not restored', { account: state && state.accountId, hasSession: !!(state && state.sessionId) });
        panel.dispose();
        return;
      }
      if (openChat(state.sessionId) || [...open.values()].some((o) => o.session.reopening === state.sessionId)) { panel.dispose(); return; }
      // With the shell on, chats live in Ajanlar: the list of open chats brings this one back there.
      if (vscode.workspace.getConfiguration('faustian.shell').get('enabled')) { panel.dispose(); return; }
      const taken = new Set([...open.values()].map((o) => o.session.nickname));
      const session = new AgentSession({ account, nickname: !oldNickname(state.nickname) && !taken.has(state.nickname) ? state.nickname : nextNickname(), cwd: state.cwd || HOME, command });
      session.reopening = state.sessionId;
      attachPanel(context, session, panel);
      // What was being written, as the page kept it.
      if (typeof state.draft === 'string' && state.draft) { open.get(session.id).view = cleanView({ draft: state.draft, atBottom: true }); }
      log('chat restored', { account: account.id, cwd: session.cwd });
      session.start(undefined, state.sessionId);
    },
  });
}

/**
 * Puts text in a chat's composer: kept with the tab's view (a hidden or not yet drawn page gets it
 * when it is drawn), and given to the page now if it is there. `prepend`: before what is typed;
 * else only when the box is empty.
 */
function giveDraft(entry, text, prepend = false) {
  const view = entry ? withDraft(entry.view, text, prepend) : null;
  if (!view) { return; }
  entry.view = view;
  try { entry.panel.webview.postMessage({ type: 'draft', text, prepend }); } catch { /* the tab is gone */ }
  saveOpenChats();
}

/** Wires a chat tab (new, or brought back by the editor) to its session. */
function attachPanel(context, session, panel) {
  /** True while the tab's page is there and has said it is ready. */
  let ready = false;
  // The tab shows the model until the topic is known, then the topic.
  const tabTitle = () => titleOf(session);
  session.account = { ...session.account, logoSvg: toolLogo(session.account.tool) };
  panel.webview.options = { enableScripts: true, localResourceRoots: [vscode.Uri.joinPath(context.extensionUri, 'media')] };
  panel.title = tabTitle();
  // Read each time: the account's colour can be changed while the chat is open.
  const colorOf = () => session.account.color || TOOL_COLORS[session.account.tool];
  let shownColor = colorOf();
  const runningSubagents = () => session.items.filter((i) => i.kind === 'subagent' && i.state === 'running').length;
  let shownSubagents = 0;
  panel.iconPath = tabIcon(shownColor, 0);
  let shownSleeping = false;
  // Coming to the front brings this chat's own previews with it. A hidden tab's page is gone: what
  // happens meanwhile waits in the session, and the new page gets all of it when it is ready.
  // A chat held in the shell's Ajanlar keeps its page while hidden (panel.keepsPage): it stays ready.
  panel.onDidChangeViewState(() => { syncTabColor(); if (!panel.visible) { if (!panel.keepsPage) { ready = false; } saveOpenChats(); } if (panel.active) { syncPreview(); } });
  syncTabColor();
  panel.webview.html = html(panel.webview, context.extensionUri);
  // `files`: what this chat's agent has produced, newest first; shown in the preview panel.
  open.set(session.id, { session, panel, files: [] });
  session.autoRelays = 0;
  agentLink.attach(session);
  // The user's messages that could not be sent go back in the box, before what is typed there.
  session.onUnsent = (texts) => {
    giveDraft(open.get(session.id), texts.join('\n\n'), true);
    session.append({ kind: 'notice', text: t('notSentBack') });
  };
  session.onTurnEnd = (reply, stop) => {
    previewMentionedFiles(reply, open.get(session.id));
    autoRelay(session, reply).catch((err) => log('relay failed', { error: err.message }));
    workitems.turnEnded(session, reply);
    // A usage limit the agent told as an ordinary answer (Claude): the turn stopped on the limit.
    if (stop === 'end_turn' && chatoutcome.limitAtEnd(reply, resetsOf(session.account && session.account.id) !== null)) {
      session.lastStop = { reason: 'limit', at: Date.now(), why: String(reply || '').slice(0, 300) };
      stop = 'limit';
    }
    // "Bitti" waits for the sub-tasks still running under it.
    finishSignals.turnEnded(session, reply, stop);
  };
  // A card waiting for the owner is said and asked by voice when voice mode is on.
  session.onPermission = (item) => { if (voice) { voice.permission(session, item); } };
  session.onBalance = (item) => balanceNotice(context, session, item);
  // A chat started or reopened here goes to the top of the Chats panel.
  session.onSessionId = (id) => {
    chats.touch(session.account.id, { sessionId: id, cwd: session.cwd, title: session.topic() || '', updatedAt: Date.now() });
    noteStarts(session);
    handovers.changed(session);
    refreshChatViews();
    // A reopened chat finds its browser cards by its session (previewbrowser.js).
    if (preview && preview.browsers && frontChat() === open.get(session.id)) { syncPreview(); }
  };
  // Every turn goes into the token log with the account and the tab it ran in. A turn the agent
  // refused (a limit, a lost connection) used nothing and is left out.
  session.onTurnUsage = (turn) => turn.stop !== 'error' && recordTurn(session, {
    account: session.account.id,
    // The signed-in account behind the card, so its use stays together if the card is removed and added again.
    identity: ownerKey(session.account) || undefined,
    email: (statuses.get(session.account.id) || {}).email || undefined,
    accountName: `${TOOLS[session.account.tool].name} · ${session.account.label}`,
    tool: session.account.tool,
    tab: titleOf(session),
    nickname: session.nickname,
    chat: session.sessionId,
    cwd: session.cwd,
    model: session.modelName() || null,
    stop: turn.stop,
    ms: turn.ms,
    tokens: tokenlog.tokensOf(turn.usage, turn.quota),
    cost: turn.cost,
    // Started here by another computer (machinesui.js): its turns say which, for the usage report.
    ...(session.remoteBy ? { by: session.remoteBy } : {}),
  });
  session.onFileTouched = (file, tool) => {
    addProduced(open.get(session.id), file);
    agentmarks.noteEdit(file, tool && tool.diffs, { name: session.nickname, color: colorOf(), topic: session.topic() || '' });
  };
  session.onFileShown = (file) => addProduced(open.get(session.id), file);
  // A sign-in page the agent hands over opens in this account's own browser window, where it stays signed in.
  session.onOpenUrl = (url, server) => (/^https?:\/\//.test(url) ? openSignInPage(session.account, url, server, session.nickname) : false);
  // A reopened chat gets back the files it had put beside it, by the same rules as while it ran
  // (the auto preview setting), and the preview shows them if the chat is in front.
  session.onReplayed = () => {
    const entry = open.get(session.id);
    if (!entry) { return; }
    const mode = autoPreviewMode();
    const files = mode === 'off' ? [] : replayedFiles(session).filter((f) => {
      const ext = path.extname(f).toLowerCase();
      if (mode === 'media' && !(MEDIA.has(ext) || ext === '.md' || !!VIEWERS[ext])) { return false; }
      try { return fs.statSync(f).isFile(); } catch { return false; }
    });
    entry.files = [...new Set(files.reverse())].slice(0, 60);
    log('chat replayed', { chat: session.nickname, files: entry.files.length, front: frontChat() === entry });
    if (frontChat() === entry) { syncPreview(); }
  };

  let timer = null;
  let lastState = session.state;
  let lastOwn = 0;
  const flush = (full) => {
    timer = null;
    // An old chat of a handover waits for its own turn to end and for the new one to start.
    handovers.changed(session);
    // The chats that started this one, all the way up, count its work as their sub-tasks: they are
    // drawn again when it starts or stops (its state, or its own background work), and a held "bitti" may go.
    const own = chatoutcome.ownBackground(session);
    if (session.state !== lastState || own !== lastOwn) { redrawStarters(session); }
    lastOwn = own;
    finishSignals.changed();
    // One round of changes goes to the tab and to every phone following this chat.
    const update = session.snapshot(full);
    update.meta.machine = machinesui.chipHere();
    // Where its work stands once its turn is over (chatoutcome.js): sub-tasks, half way, the limit.
    { const o = outcomeHere(session); update.meta.outcome = { key: o.key, children: o.children, resetsAt: o.resetsAt, text: chatoutcome.words(o, i18n.language()) }; }
    session.dirty.clear();
    if (ready) {
      // A new page (first shown, or shown again) gets the view it had: scroll, draft, open boxes.
      const entry = open.get(session.id);
      const view = full && entry && entry.view ? { ...entry.view, ...(entry.sub ? { sub: entry.sub } : {}) } : null;
      panel.webview.postMessage({ type: 'update', full: !!full, ...update, ...(view ? { view } : {}) });
    }
    remote.chatUpdated(session, { type: 'update', full: !!full, ...update });
    const entry = open.get(session.id);
    if (entry && entry.sub && preview) { preview.updateSub(session.id, session.findItem(entry.sub)); }
    const subagents = runningSubagents();
    const sleeping = !!session.sleeping && !session.waking;
    if (subagents !== shownSubagents || colorOf() !== shownColor || sleeping !== shownSleeping) {
      if (sleeping !== shownSleeping) { refreshChatViews(); }
      shownSubagents = subagents;
      shownColor = colorOf();
      shownSleeping = sleeping;
      panel.iconPath = tabIcon(shownColor, subagents, sleeping);
    }
    const title = tabTitle();
    if (session.state !== lastState || panel.title !== title) {
      const renamed = panel.title !== title;
      if (session.state !== lastState && shell) { setTimeout(() => shell.refresh(), 0); }
      if (session.state !== lastState) { log('chat state', { chat: session.nickname, account: session.account.id, from: lastState, to: session.state, queued: session.queued.length }); }
      lastState = session.state;
      panel.title = title;
      // Other chats list this one by its tab title.
      if (renamed) { updatePeers(); }
    }
  };
  session.onChange = () => { saveOpenChats(); if (!timer) { timer = setTimeout(flush, 40); } };

  panel.webview.onDidReceiveMessage(async (m) => {
    if (m.type === 'ready') { ready = true; flush(true); return; }
    if (m.type === 'view') { const entry = open.get(session.id); if (entry) { const had = entry.view && entry.view.draft; entry.view = cleanView(m); if ((had || '') !== entry.view.draft) { saveOpenChats(); handovers.changed(session); } } return; }
    if (m.type === 'rendered') { log('chat drawn', { chat: session.nickname, items: Number(m.items) || 0, drawn: Number(m.drawn) || 0, ms: Number(m.ms) || 0 }); return; }
    await chatAction(context, session, m, (text) => panel.webview.postMessage({ type: 'insert', text }));
  });
  panel.onDidDispose(() => {
    // The chats above it count it no more: found before it leaves the open chats.
    const above = startersAbove(session);
    session.close();
    agentLink.detach(session);
    open.delete(session.id);
    // The preview showed this chat: it lets go of its files (the chat in front, if any, shows its own).
    if (preview) { preview.forgetChat(session.id); syncPreview(); }
    for (const up of above) { if (open.has(up.id)) { up.onChange(); } }
    finishSignals.changed();
    handovers.changed(session);
    remote.chatsChanged();
    saveOpenChats();
    syncTabColor();
    refreshChatViews();
    // Forget its settings and tell the agents that could message it.
    for (const [id, set] of links) {
      if (!set.delete(session.id)) { continue; }
      const other = open.get(id)?.session;
      if (other) { introduce(other); other.preface = [t('lIntroGone', session.nickname), other.preface].filter(Boolean).join('\n\n'); }
    }
    links.delete(session.id);
    updatePeers();
  });
  updatePeers();
}

/**
 * What a chat screen asks for, from the editor's tab or from a phone (remote/client.js, which lets
 * only some of these through). `insert` puts text into the screen's message box.
 */
async function chatAction(context, session, m, insert) {
  switch (m.type) {
    case 'send':
      if (typeof m.text !== 'string') { break; }
      // Signing in or out from a chat would change the account under every chat that shares it.
      if (/^\/(login|logout)\b/i.test(m.text.trim())) {
        session.append({ kind: 'notice', text: t('noLoginInChat') });
        break;
      }
      session.autoRelays = 0;
      agentLink.userWrote(session);
      // Not taken (its agent is not running): the text went back to the composer, and the sender is told.
      // From a phone or another computer (`viaRemote`): the sender is told; the text stays out of this composer.
      if (session.send(m.text, m.viaRemote ? { remote: true } : {}) === false) { return { notSent: true }; }
      break;
    case 'cancel': session.cancel(); break;
    case 'restart': session.restart(); break;
    case 'decide': session.decide(m.item, m.option); break;
    case 'option': session.setOption(m.id, m.value); break;
    case 'unqueue': if (Number.isInteger(m.index) && m.index >= 0) { session.queued.splice(m.index, 1); session.onChange(); } break;
    case 'steerQueued': session.steerQueued(m.index); break;
    case 'link': toggleLink(session.id, m.peer); break;
    // From a turn stopped on the limit: from the transcript at once (the summary would need the full account).
    case 'handover': if (m.transcript === true) { handOverTranscript(context, session, m.account); } else { handOver(context, session, m.account); } break;
    // The chat this one took the work over from: opened again (or brought forward while it is open).
    // "Devam et" on a turn cut off half way (chatoutcome.js).
    case 'continueTurn': continueChat(context, session); break;
    case 'openHandedFrom': { const f = session.handedFrom; if (f && f.sessionId) { resumeChat(context, f.accountId, f.sessionId, f.cwd); } break; }
    case 'openFile': openFile(session, m.path, m.line); break;
    case 'openDiff': openDiff(session, m.item, m.index); break;
    case 'showSubagent': showSubagent(session, m.item); break;
    case 'signin': session.answerSignIn(m.item, !!m.accept); break;
    // A balance card's way on: the free model the agent offers, or another account (from the transcript:
    // a summary would need the balance that ran out).
    case 'balanceFree': if (typeof m.item === 'string') { await session.continueFree(m.item); } break;
    case 'balanceOther': if (typeof m.item === 'string' && typeof m.account === 'string' && handOverTranscript(context, session, m.account)) { session.balanceHandedOver(m.item); } break;
    case 'openLink': openLink(open.get(session.id), m.url, m.how); break;
    case 'copy': if (typeof m.text === 'string') { await vscode.env.clipboard.writeText(m.text); vscode.window.setStatusBarMessage(t('copiedStatus'), 1500); } break;
    case 'autoApprove': session.setAutoApprove(!session.autoApprove); log('auto approve', { chat: session.nickname, on: session.autoApprove }); break;
    case 'attach': {
      const uris = await vscode.window.showOpenDialog({ canSelectMany: true, defaultUri: vscode.Uri.file(session.cwd), openLabel: t('attach') });
      if (uris) { insert(uris.map((u) => '@' + path.relative(session.cwd, u.fsPath)).join(' ') + ' '); }
      break;
    }
    case 'mcpRefresh': {
      // Reconnecting every server makes the agent fetch their tools again; a server that gained
      // tools after the chat started shows them from the next message on.
      const text = session.account.tool === 'codex' ? '/mcp reconnect' : '/mcp reconnect all';
      log('mcp refresh', { chat: session.nickname, state: session.state });
      session.send(text, { label: t('mcpRefreshLabel') });
      break;
    }
    case 'dropFile': {
      const saved = saveDropped(session.cwd, m.name, m.mime, m.data);
      if (saved) { insert('@' + saved + ' '); }
      break;
    }
    case 'dropFailed': vscode.window.showWarningMessage(t('dropFailed', m.name || '?', t(m.why === 'size' ? 'dropTooBig' : 'dropUnreadable'))); break;
    default:
  }
}

/** Opens a file path from the transcript in the editor, at `line` when given. */
async function openFile(session, file, line) {
  const full = path.isAbsolute(file) ? file : path.join(session.cwd, file);
  try {
    const pos = new vscode.Position(Math.max((line || 1) - 1, 0), 0);
    await showFile(full, { viewColumn: vscode.ViewColumn.Beside, selection: new vscode.Range(pos, pos), preview: true });
  } catch {
    vscode.window.showWarningMessage(t('fileOpenFailed', file));
  }
}

/** Opens the agent's change in the editor's own diff view. */
function openDiff(session, itemId, index) {
  const item = session.findItem(itemId);
  const diff = item && item.diffs && item.diffs[index];
  if (!diff) { return; }
  const key = `${itemId}-${index}`;
  diffTexts.set(`${key}/before`, diff.oldText);
  diffTexts.set(`${key}/after`, diff.newText);
  const name = path.basename(diff.path);
  const uri = (side) => vscode.Uri.from({ scheme: 'faustian-diff', path: `/${key}/${side}/${name}` });
  vscode.commands.executeCommand('vscode.diff', uri('before'), uri('after'), t('diffTitle', name, session.nickname), { viewColumn: vscode.ViewColumn.Beside, preview: true });
}

/** The chat screen's page. */
function html(webview, root) {
  const asset = (file) => webview.asWebviewUri(vscode.Uri.joinPath(root, 'media', file));
  const nonce = Math.random().toString(36).slice(2) + Date.now().toString(36);
  const strings = JSON.stringify({ lang: i18n.language(), ...i18n.all() }).replace(/</g, '\\u003c');
  return `<!DOCTYPE html>
<html lang="${i18n.language()}">
<head>
  <meta charset="utf-8">
  <meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src ${webview.cspSource} 'unsafe-inline'; script-src 'nonce-${nonce}';">
  <link rel="stylesheet" href="${asset('steps.css')}">
  <link rel="stylesheet" href="${asset('chat.css')}">
</head>
<body>
  <div id="log"></div>
  <div id="dock">
    <div id="queue"></div>
    <div id="composer">
      <textarea id="input" rows="1"></textarea>
      <div id="bar"></div>
    </div>
  </div>
  <div id="menu" hidden></div>
  <script nonce="${nonce}">window.STR = ${strings};</script>
  <script nonce="${nonce}" src="${asset('md.js')}"></script>
  <script nonce="${nonce}" src="${asset('steps.js')}"></script>
  <script nonce="${nonce}" src="${asset('chat.js')}"></script>
</body>
</html>`;
}

/**
 * Sets or clears a chat's mark (chatflags.js): followed ("Takip et") or important ("Önemli"), from
 * Ajanlar's list and head, the command bar, a phone, an agent or the terminal. The shell and the
 * phones' list are drawn again. Gives the chat's marks after it.
 */
function setChatFlag(session, flag, on) {
  const marks = chatflags.set(session, flag, on);
  log('chat flag', { chat: session.nickname, flag, on: !!on });
  if (shell) { shell.refresh(); }
  if (remote && remote.chatsChanged) { remote.chatsChanged(); }
  return marks;
}

/** The command bar's and the palette's "Sohbeti takip et / takibi bırak" (and the important flag): the chat in front. */
function toggleFrontFlag(flag) {
  const entry = frontChat();
  if (!entry) { vscode.window.showInformationMessage(t('flagNoChat')); return; }
  const on = !chatflags.of(entry.session)[flag];
  setChatFlag(entry.session, flag, on);
  vscode.window.setStatusBarMessage(t(flag === 'starred' ? (on ? 'flagStarredOn' : 'flagStarredOff') : (on ? 'flagImportantOn' : 'flagImportantOff'), entry.session.nickname), 3000);
}

/** What the shell shows: open chats, accounts with their fullest window, and the top bar's badges. */
function shellSummary() {
  const now = Date.now();
  const kindOf = (item) => {
    if (item.kind === 'permission') { return 'q'; }
    const k = item.toolKind || 'other';
    if (k === 'edit' || k === 'delete' || k === 'move') { return 'e'; }
    if (k === 'execute') { return 'x'; }
    return 'r';
  };
  const chatsNow = [...open.values()].map((o) => {
    const ss = o.session;
    const ask = ss.items.find((i) => i.kind === 'permission' && !i.decision);
    const tools = ss.items.filter((i) => i.kind === 'tool' || i.kind === 'permission');
    const lastTool = [...ss.items].reverse().find((i) => i.kind === 'tool');
    const first = ss.items[0];
    return {
      id: ss.id, sessionId: ss.sessionId, name: ss.nickname, title: ss.topic(), state: ss.sleeping ? 'sleeping' : ss.state, accountId: String(ss.account.id || ''),
      // A chat that can be reopened from its id (its agent got that far).
      resumable: !!ss.sessionId,
      // The owner's marks (chatflags.js): followed (the Takipte group on top) and important (first in its group).
      ...chatflags.of(ss),
      // Why a chat stopped (the agent's process ended or could not start): its last notice.
      failure: ss.state === 'failed' ? String(([...ss.items].reverse().find((i) => i.kind === 'notice') || {}).text || '').slice(0, 200) : null,
      tool: ss.account.tool, logo: require('./vendors').logoFor(ss.account.tool, ((ss.options || []).find((o) => o.category === 'model') || {}).current || ''), account: (ss.account.label || '').slice(0, 30), toolName: (TOOLS[ss.account.tool] || {}).name || String(ss.account.tool || ''),
      color: /^#[0-9a-f]{6}$/i.test(ss.account.color || '') ? ss.account.color : TOOL_COLORS[ss.account.tool] || '#ff6a3d',
      model: ss.modelName ? String(ss.modelName() || '').slice(0, 30) : '',
      project: ss.cwd && ss.cwd !== HOME ? path.basename(ss.cwd) : '',
      branch: ss.cwd && ss.cwd !== HOME ? shellBranch(ss.cwd) : '',
      summary: (() => { const said = [...ss.items].reverse().find((i) => i.kind === 'agent' && i.text && i.text.trim()); return said ? said.text.trim().split('\n')[0].replace(/[*_`#>]/g, '').slice(0, 100) : ''; })(),
      since: first ? first.time : null,
      last: ss.items.length ? ss.items[ss.items.length - 1].time || null : null,
      ctx: ss.usage && ss.usage.size ? Math.round((ss.usage.used * 100) / ss.usage.size) : null,
      links: linkedTo(ss).length,
      live: ask ? { verb: 'İzin istiyor', what: String(ask.title || '').slice(0, 80) } : lastTool && lastTool.status !== 'completed' ? shellLive(lastTool) : null,
      trail: tools.slice(-14).map(kindOf),
      subagents: ss.items.filter((i) => i.kind === 'subagent' && i.state === 'running').length,
      ask: ask ? { item: ask.id, title: String(ask.title || '').slice(0, 120), detail: String(ask.detail || '').slice(0, 200) } : null,
      // Where its work stands (chatoutcome.js): never "Bitti" while sub-tasks run, after a cut-off turn, or on the limit.
      ...(() => { const o = outcomeHere(ss); return { outcome: o.key, childrenRunning: o.children, resetsAt: o.resetsAt, outcomeText: chatoutcome.words(o, 'tr') }; })(),
      // Who started it (chattree.js): placed under its starter's row below.
      ...(() => { const by = starterOf(ss); return { parent: by.parent, agent: by.agent, starter: by.name.slice(0, 40) }; })(),
    };
  });
  // Questions agents asked on work items (ITEM: ask, item.ask): Pano's SORU cards. Each names the
  // item and the chat that asked; the chat's card shows it is waiting for the answer.
  const questions = [];
  for (const p of workitems.projects.values()) {
    for (const it of p.items || []) {
      const q = it.runtime && it.runtime.question;
      if (!q || !q.text || it.error) { continue; }
      const worker = (it.runtime.chats || []).filter((c) => c.role === 'worker').pop() || null;
      const chat = worker ? chatsNow.find((c) => c.sessionId === worker.sessionId) : null;
      questions.push({
        project: String(p.id), item: String(it.id), title: String(it.title || '').slice(0, 120), text: String(q.text).slice(0, 400), at: Number(q.at) || null,
        projectTitle: String(p.title || '').slice(0, 40), chat: chat ? chat.id : null, name: chat ? chat.name : String(worker && worker.nickname || '').slice(0, 40),
        tool: chat ? chat.tool : '', account: chat ? chat.account : '', toolName: chat ? chat.toolName : '', color: chat ? chat.color : TOOL_COLORS.claude,
      });
      if (chat) { chat.asking = true; }
    }
  }
  questions.sort((x, y) => (y.at || 0) - (x.at || 0));
  // The owner's chats are the list; an agent's chats fold under the chat that started them, or go
  // with the agents' chats whose starter is gone (chattree.js). The old flat list on request.
  const placed = chattree.place(chatsNow, { flat: flatChats() });
  chatsNow.forEach((c, i) => { const p = placed[i]; c.under = p.under; c.orphan = p.orphan; c.kids = p.kids || 0; c.kidsWaiting = p.kidsWaiting || 0; c.kidsRunning = p.kidsRunning || 0; c.starter = p.starter || c.starter; delete c.parent; });
  for (const c of chatsNow) { delete c.sessionId; }
  const accounts = loadAccounts().map((a) => {
    const status = statuses.get(a.id) || {};
    const wins = status.windows || [];
    const pct = (name) => { const w = wins.find((x) => x.name === name && !x.group); return w ? Math.min(100, Math.round(Number(w.percent) || 0)) : null; };
    const used = Math.max(0, ...wins.map((w) => Number(w.percent) || 0));
    const color = /^#[0-9a-f]{6}$/i.test(a.color || '') ? a.color : TOOL_COLORS[a.tool] || '#ff6a3d';
    const full = wins.find((w) => (Number(w.percent) || 0) >= 100 && w.resetsAt);
    return {
      tool: a.tool, label: `${(TOOLS[a.tool] || {}).name || a.tool} · ${a.label}`.slice(0, 40), plan: String(status.plan || '').slice(0, 30),
      used: Math.min(100, Math.round(used)), color, h5: pct('win5h'), week: pct('winWeek') ?? pct('win7d') ?? pct('weekly') ?? null,
      opens: full ? full.resetsAt : null, signedIn: status.auth === 'ok', expired: status.auth === 'expired', id: String(a.id || ''),
      // A zero balance (balance.js): said on Pano and in projects, never counted as a limit.
      noCredit: balance.isEmpty(status), balance: balance.line(status, { lang: 'tr', tool: a.tool }).slice(0, 80),
      // Its group (accountgroups.js): '' is no group; `groupKey` is what two groups are compared by.
      group: require('./accountgroups').clean(a.group), groupKey: require('./accountgroups').key(a.group),
    };
  }).slice(0, 8);
  // Today's turns and tokens, and turns per hour over the last eight hours (Pano's small charts).
  const dayStart = new Date(); dayStart.setHours(0, 0, 0, 0);
  const rows = tokenlog.readAll().filter((r) => Date.parse(r.at) >= dayStart.getTime());
  const hours = Array.from({ length: 8 }, (_, i) => rows.filter((r) => { const h = Math.floor((now - Date.parse(r.at)) / 3600000); return h === 7 - i; }).length);
  const tokens = rows.reduce((sum, r) => sum + ((r.tokens && Number(r.tokens.total)) || 0), 0);
  const tokenHours = Array.from({ length: 8 }, (_, i) => rows.filter((r) => Math.floor((now - Date.parse(r.at)) / 3600000) === 7 - i).reduce((sum, r) => sum + ((r.tokens && Number(r.tokens.total)) || 0), 0));
  const os = require('os');
  const machines = machinesui.forChats();
  // The computers' errors and outboxes (machinesui.state) for the state of one not seen.
  let machineState = null;
  if (machines) { try { machineState = machinesui.state(); } catch { /* not ready */ } }
  return {
    chats: chatsNow,
    accounts,
    questions: questions.slice(0, 6),
    badges: { ajanlar: chatsNow.filter((c) => c.state === 'permission').length + questions.length },
    stats: { turns: rows.length, tokens, accountsUsed: new Set(rows.map((r) => r.account)).size, hours, tokenHours, busyHours: shellHistory('busy', chatsNow.filter((c) => c.state === 'running' || c.state === 'permission').length), waitHours: shellHistory('wait', chatsNow.filter((c) => c.ask).length) },
    // This computer as the user named it (faustian.machines.name, as Bilgisayarlar and paired computers say it), else its host name.
    machines: { here: (String(vscode.workspace.getConfiguration('faustian.machines').get('name') || '').trim() || os.hostname().replace(/\.local$/, '')).slice(0, 40), others: machines ? machines.list.map((m) => {
      const full = (machineState ? machineState.list : []).find((x) => x.id === m.id) || {};
      return { id: String(m.id || '').slice(0, 80), name: String(m.name).slice(0, 40), online: !!m.online, chats: (m.chats || []).length, can: m.canThere, lastSeen: Number(m.lastSeen) || null, error: String(full.error || '').slice(0, 200), outbox: (full.outbox || []).length, address: String(full.address || '').slice(0, 80), last: (m.chats || [])[0] ? { name: String(m.chats[0].nickname || '').slice(0, 40), title: String(m.chats[0].title || '').slice(0, 80) } : null };
    }) : [] },
    later: shellFixes ? shellFixes.later() : [],
    // Pano's "Telefona da gönderildi": phone access is on and a phone is connected (questions go to it too).
    phones: (() => { try { const st = remote.statusNow ? remote.statusNow() || {} : {}; return !!st.on && (st.phones || 0) > 0; } catch { return false; } })(),
    memory: { total: os.totalmem(), free: os.freemem(), parts: resourcesui.breakdown() },
    jobs: shellJobs,
  };
}

/**
 * The branch a chat's folder is on, from its git HEAD (a worktree's too), when it is not the main
 * branch; '' on main or master, outside git, or detached. Read again at most every 10 seconds.
 */
const shellBranches = new Map();
function shellBranch(cwd) {
  const hit = shellBranches.get(cwd);
  if (hit && Date.now() - hit.at < 10000) { return hit.branch; }
  let branch = '';
  try {
    let dir = cwd;
    for (let i = 0; i < 30; i++) {
      const dotGit = path.join(dir, '.git');
      if (fs.existsSync(dotGit)) {
        let gitDir = dotGit;
        if (fs.statSync(dotGit).isFile()) { const m = /^gitdir:\s*(.+)$/m.exec(fs.readFileSync(dotGit, 'utf8')); if (m) { gitDir = path.resolve(dir, m[1].trim()); } }
        const m = /^ref: refs\/heads\/(.+)$/m.exec(fs.readFileSync(path.join(gitDir, 'HEAD'), 'utf8'));
        branch = m ? m[1].trim() : '';
        break;
      }
      const up = path.dirname(dir);
      if (up === dir) { break; }
      dir = up;
    }
  } catch { /* not a repository we can read */ }
  if (branch === 'main' || branch === 'master') { branch = ''; }
  branch = branch.slice(0, 60);
  shellBranches.set(cwd, { branch, at: Date.now() });
  return branch;
}

/**
 * What a running tool call is doing, as Pano's card says it: a verb for its kind, then the file's
 * name (edit, read, ...) or the command (execute), else its title.
 */
const LIVE_VERBS = { edit: 'Düzenliyor', delete: 'Siliyor', move: 'Taşıyor', read: 'Okuyor', search: 'Arıyor', execute: 'Çalıştırıyor', fetch: 'İndiriyor', think: 'Düşünüyor' };
function shellLive(tool) {
  const file = (tool.locations || []).map((l) => l && l.path).find(Boolean);
  const command = tool.toolKind === 'execute' ? String(tool.input || '').split('\n')[0] || String(tool.title || '') : '';
  const what = file && ['edit', 'delete', 'move', 'read'].includes(tool.toolKind) ? path.basename(file) : command || String(tool.title || '');
  return { verb: LIVE_VERBS[tool.toolKind] || 'Çalışıyor', what: what.slice(0, 80) };
}

/**
 * Pano's small charts of running and waiting agents: the highest count seen in each of the last eight
 * hours (kept while the window is open), the current hour ending on the count now.
 */
const shellCounts = { busy: new Map(), wait: new Map() };
function shellHistory(kind, now) {
  const hour = Math.floor(Date.now() / 3600000);
  const seen = shellCounts[kind];
  seen.set(hour, Math.max(now, seen.get(hour) || 0));
  for (const h of seen.keys()) { if (h <= hour - 8) { seen.delete(h); } }
  return Array.from({ length: 8 }, (_, i) => (i === 7 ? now : seen.get(hour - 7 + i) || 0));
}

/** The next jobs for Pano, asked from the hub now and then (it answers asynchronously). */
let shellJobs = [];
let shellJobsAt = 0;
async function refreshShellJobs() {
  if (Date.now() - shellJobsAt < 30000) { return; }
  shellJobsAt = Date.now();
  try {
    const r = await jobsWindow.request('jobs.list', {}, 10000);
    if (r && r.ok && Array.isArray(r.data)) {
      const accounts = new Map(loadAccounts().map((a) => [a.id, a]));
      // As drawn: the tool's short name (Claude, Codex), the folder, and how often in Turkish.
      const toolOf = (id) => { const a = accounts.get(id); return a ? String((TOOLS[a.tool] || {}).name || a.tool).split(' ')[0] : String(id || ''); };
      shellJobs = r.data.map((j) => ({ name: String(j.name).slice(0, 60), account: toolOf(j.account).slice(0, 40), folder: j.folder ? path.basename(j.folder) : '', schedule: String(j.scheduleTr || j.schedule || '').slice(0, 40), next: j.next || null, needsYou: !!j.needsYou, running: (j.running || []).length }))
        .sort((x, y) => (y.needsYou - x.needsYou) || ((x.next || Infinity) - (y.next || Infinity))).slice(0, 4);
      if (shell) { shell.refresh(); }
    }
  } catch { /* the hub is not up yet */ }
}

/**
 * Pano's "Bir kez izin ver": the first answer wins (multi-machine.md, *Several screens, one chat*), so a
 * card already answered elsewhere is left as it is and Pano is redrawn with that.
 */
function shellDecide(chatId, itemId, kind = 'allow_once') {
  const entry = [...open.values()].find((o) => o.session.id === chatId);
  const item = entry && entry.session.items.find((i) => i.id === itemId && i.kind === 'permission');
  if (!item || item.decision) { log('shell decide late', { chat: chatId }); if (shell) { shell.refresh(); } return; }
  const pick = item.options.find((o) => o.kind === kind);
  if (pick) { entry.session.decide(item.id, pick.id); }
}

/** "Sohbete git" from Pano: the chat's tab, which shows the workbench (Ajanlar's old view, §7 step 1). */
function shellOpenChat(chatId) {
  const entry = [...open.values()].find((o) => o.session.id === chatId);
  if (entry && entry.panel && entry.panel.reveal) { entry.panel.reveal(entry.panel.viewColumn, false); }
}

/** What Ajanlar in the shell (shell/areas/ajanlar.js) needs of the extension: the open chats and the actions on them. */
function shellAjanlarDeps(context) {
  let models = null;
  return {
    setChatFlag,
    log, strings: () => ({ lang: i18n.language(), ...i18n.all() }), entries: () => [...open.values()], topicOf: (ss) => ss.topic() || '',
    toolColor: (tool) => TOOL_COLORS[tool] || '#ff6a3d', accountName: (a) => `${(TOOLS[a.tool] || {}).name || a.tool} · ${a.label}`, loadAccounts,
    // The same reading the Accounts panel draws (shell/panels/common.js accountRows over statuses).
    usageOf: (a) => {
      const status = statuses.get(a.id) || null;
      const row = require('./shell/panels/common').accountRows({ accounts: () => [{ ...a, status }], toolName: (tool) => (TOOLS[tool] || {}).name || tool })[0] || { windows: [] };
      const h5 = row.windows.find((w) => w.key === 'win5h' && w.name === '5 saat');
      const week = row.windows.find((w) => w.weekly);
      return {
        plan: row.plan || '', h5: h5 ? h5.percent : null, week: week ? week.percent : null, windows: row.windows.slice(0, 2).map((w) => ({ name: w.name, percent: w.percent })),
        opens: row.opens || null, full: !!row.full, signedIn: !!row.signedIn, read: !!status, expired: !!(status && status.auth === 'expired'),
        noCredit: !!row.noCredit, balance: row.balance || '',
      };
    },
    // The tool's own default model, from its settings in the account's folder.
    defaultModel: (a) => toolDefaultModel(a),
    // Agents' team: the faustian MCP server for agents, and whether they may start agents.
    team: () => { const c = vscode.workspace.getConfiguration('faustian.mcp'); return { agents: c.get('agents', true), mayStart: c.get('agentsMayStart', true) }; },
    // Whom a chat's agent may message, by list_chats' canMessage rule (remote/agents.js canReach).
    reach: (ss) => {
      if (ss.noTeam || ss.mcpGiven === false || !vscode.workspace.getConfiguration('faustian.mcp').get('agents', true)) { return null; }
      const rule = vscode.workspace.getConfiguration('faustian.mcp').get('agentReach', 'ask');
      const linked = new Set(linkedTo(ss).map((x) => x.id));
      return [...open.values()].map((o) => o.session).filter((x) => x !== ss && ['idle', 'running', 'permission', 'starting'].includes(x.state))
        .map((x) => ({ name: x.nickname, can: linked.has(x.id) ? true : rule === 'all' ? true : rule === 'linked' ? false : 'ask' }));
    },
    // "telefonda da açık": phone access is on and a phone is connected.
    phonesOn: () => { const st = remote.statusNow ? remote.statusNow() || {} : {}; return !!st.on && (st.phones || 0) > 0; },
    lastModel: (accountId) => {
      if (!models || Date.now() - models.at > 60000) { const m = new Map(); for (const r of tokenlog.readAll()) { if (r.model) { m.set(r.account, r.model); } } models = { at: Date.now(), m }; }
      return models.m.get(accountId) || '';
    },
    // The Accounts panel's sign-in, for a signed-out card picked in the new agent dialog.
    signIn: (account) => signIn(account),
    turns: () => tokenlog.readAll(), chatNotes: () => tokenlog.chatNotes(), pastChats: (ids) => chats.all(ids),
    firstMessage: (accountId, id) => { const a = loadAccounts().find((x) => x.id === accountId); const text = a ? chats.firstMessage(a, id) : ''; chats.flush(); return text; },
    resumeChat: (accountId, sessionId, cwd) => resumeChat(context, accountId, sessionId, cwd),
    resumeWithOther: (accountId, sessionId, cwd) => resumeWithOther(context, accountId, sessionId, cwd),
    // Open folders first, then the remembered and found projects.
    places: () => {
      const open = (vscode.workspace.workspaceFolders || []).filter((f) => f.uri.scheme === 'file').map((f) => ({ path: f.uri.fsPath, lastUsed: Date.now() }));
      const seen = new Set(open.map((p) => p.path));
      return [...open, ...projects.list().filter((p) => !seen.has(p.path))];
    },
    remember: (dir) => projects.remember(dir), nextNickname,
    newSession: (account, nickname, cwd) => new AgentSession({ account, nickname, cwd, command: commandFor(account) }),
    openPanel: (session) => openPanel(context, session),
    machines: () => machinesui.forChats(), startThere: (id) => machinesui.startThere(id),
    workitems: () => workitems.projects, itemAct: (name, node) => workitems.act(name, node),
    continueChat: (session) => continueChat(context, session),
    pickHandOver: async (session) => {
      const pick = await vscode.window.showQuickPick(loadAccounts().filter((a) => a.id !== session.account.id).map((a) => ({ label: `${(TOOLS[a.tool] || {}).name || a.tool} · ${a.label}`, id: a.id })), { placeHolder: t('chMoveAsk') });
      if (pick) { handOver(context, session, pick.id); }
    },
    showFile: (file, line) => {
      const pos = line ? new vscode.Position(line - 1, 0) : null;
      return showFile(file, { preview: false, ...(pos ? { selection: new vscode.Range(pos, pos) } : {}) }).then(undefined, () => vscode.window.showWarningMessage(t('fileOpenFailed', file)));
    },
  };
}

/**
 * A chat's edits of files for the notes page: each diff of its last 40 edit calls, with the call it
 * belongs to (undone together) and what the user had said before it. Texts over 64 KB are left
 * out: such an edit is shown but not undone.
 */
function shellEdits(ss) {
  const out = [];
  let said = '';
  const calls = new Set(ss.items.filter((i) => i.kind === 'tool' && i.toolKind === 'edit' && i.diffs && i.diffs.length).slice(-40));
  for (const i of ss.items) {
    if (i.kind === 'user' && !i.label && i.text) { said = String(i.text).trim().split('\n')[0].slice(0, 200); continue; }
    if (!calls.has(i) || i.status === 'failed') { continue; }
    for (const d of i.diffs) {
      const big = String(d.newText).length > 65536 || String(d.oldText || '').length > 65536;
      out.push({
        path: d.path, time: i.time || 0, call: String(i.toolId || i.id || ''), said,
        added: String(d.newText).split('\n').length - (d.oldText ? String(d.oldText).split('\n').length : 0),
        // A file written whole (no old text) is not undone: its old content is not known.
        oldText: big || !d.oldText ? null : String(d.oldText), newText: big ? '' : String(d.newText || ''),
      });
    }
  }
  return out;
}

/**
 * The model a tool uses when none is picked, as its own settings in the account's folder say
 * (Claude's settings.json, Codex's config.toml, Gemini's settings.json); '' when they say none.
 */
function toolDefaultModel(account) {
  // The card's own default model (accounts.json `defaultModel`, set on Hesaplar or the accounts panel) comes first.
  if (account.defaultModel) { return String(account.defaultModel); }
  const home = account.isDefault || !account.directory ? path.join(HOME, { claude: '.claude', codex: '.codex', gemini: '.gemini', antigravity: '.gemini' }[account.tool] || '.none') : account.directory;
  const json = (f) => { try { return JSON.parse(fs.readFileSync(f, 'utf8')); } catch { return null; } };
  let model = '';
  if (account.tool === 'claude') { const j = json(path.join(home, 'settings.json')); model = j && typeof j.model === 'string' ? j.model : ''; }
  else if (account.tool === 'codex') {
    try {
      const top = fs.readFileSync(path.join(home, 'config.toml'), 'utf8').split(/^\s*\[/m)[0];
      const m = /^\s*model\s*=\s*"([^"]+)"/m.exec(top);
      model = m ? m[1] : '';
    } catch { /* no settings */ }
  } else if (account.tool === 'gemini' || account.tool === 'antigravity') {
    const j = json(path.join(home, account.isDefault || account.tool === 'antigravity' ? '' : '.gemini', 'settings.json'));
    model = j && j.model ? (typeof j.model === 'string' ? j.model : String(j.model.name || '')) : '';
  }
  // Claude's aliases as its own picker names them.
  if (/^(opus|sonnet|haiku|fable)$/i.test(model)) { model = model[0].toUpperCase() + model.slice(1).toLowerCase(); }
  return model.replace(/[^\w .:/-]/g, '').slice(0, 30);
}

/** The shell's pages over its areas: notes and memory (16-notlar), the first start (11-ilk-acilis). */
function registerShellPages(context) {
  const { NotesPage } = require('./shell/notes');
  const notes = new NotesPage({
    accounts: () => loadAccounts(),
    chats: () => [...open.values()].map(({ session: ss }) => ({
      id: ss.id, name: ss.nickname, tool: ss.account.tool, logo: require('./vendors').logoFor(ss.account.tool, ((ss.options || []).find((o) => o.category === 'model') || {}).current || ''), toolName: (TOOLS[ss.account.tool] || {}).name || String(ss.account.tool || ''),
      account: String(ss.account.label || '').slice(0, 30), color: /^#[0-9a-f]{6}$/i.test(ss.account.color || '') ? ss.account.color : TOOL_COLORS[ss.account.tool] || '#ff6a3d',
      cwd: ss.cwd, startedAt: ss.items.length ? ss.items[0].time || null : null,
      edits: shellEdits(ss),
    })),
    folders: () => workspacePaths(),
    ask: (prompt) => vscode.window.showInputBox({ prompt, ignoreFocusOut: true }),
    openChat: (id) => shellOpenChat(id),
    refresh: () => { if (shell) { shell.refresh(); } },
    log,
  });
  shell.registerPage('notlar', { label: 'Notlar ve hafıza', area: 'projeler', data: () => notes.data(), onMessage: (m) => notes.onMessage(m) });
  const { WelcomePage } = require('./shell/welcome');
  const welcome = new WelcomePage({
    state: context.globalState, tools: TOOLS, which, binaryOf,
    accounts: () => loadAccounts(), status: (id) => statuses.get(id) || {},
    machines: () => { const m = machinesui.forChats(); return m ? m.list.map((x) => ({ name: String(x.name).slice(0, 40), online: !!x.online })) : []; },
    folders: () => workspacePaths(),
    start: (accountId, cwd, prompt) => { const account = loadAccounts().find((a) => a.id === accountId); return !!(account && startChat(context, account, cwd, prompt)); },
    signIn: (accountId) => { const account = loadAccounts().find((a) => a.id === accountId); if (account) { signIn(account); } },
    addAccount: () => addAccount(), pair: () => vscode.commands.executeCommand('faustian.remote.pair'),
    putInGroup: (accountId, group) => { const account = loadAccounts().find((a) => a.id === accountId); if (account) { putAccountInGroup(account, group); } },
    ask: (prompt, placeHolder) => vscode.window.showInputBox({ prompt, placeHolder }),
    openExternal: (url) => vscode.env.openExternal(vscode.Uri.parse(url)),
    close: () => { if (shell && shell.page === 'ilk-acilis') { shell.page = null; shell.refresh(); } },
    // Faustian's own user folder (settings.json, keybindings.json): the extension's global storage is under it.
    userDir: path.dirname(path.dirname(context.globalStorageUri.fsPath)),
    confirm: async (text, yes) => (await vscode.window.showInformationMessage(text, { modal: true }, yes)) === yes,
    notify: (text) => vscode.window.showInformationMessage(text),
    createJob: async (job) => { const r = await jobsWindow.request('jobs.create', { job }, 15000); return r && r.ok ? { ok: true } : { ok: false, error: r && r.error }; },
    refresh: () => { if (shell) { shell.refresh(); } },
    log,
  });
  shell.registerPage('ilk-acilis', { label: 'İlk açılış: bulduklarım, gruplar, ilk iş', data: () => welcome.data(), onMessage: (m) => welcome.onMessage(m) });
  // The first start: once, with no chat open, after the shell is up.
  if (!welcome.seen()) { setTimeout(() => { if (shell && shell.panel && !open.size && !welcome.seen()) { shell.openPage('ilk-acilis'); } }, 6500); }
}

function activate(context) {
  // In the snap, what the agents and tools start with is the user's environment, not the snap's.
  require('./snap').restoreEnv();
  // Faustian's folder keeps sign-ins and keys: owner-only, also on Windows, where modes do nothing.
  platform.protectDir(DATA_DIR);
  // The chats open last time come back; the editor gets a few seconds to bring back its own tabs first.
  // With the shell on, they come back without taking the window away from Pano (shell/window.js quietly).
  setTimeout(() => { const run = () => restoreOpenChats(context); if (shell) { shell.quietly(run); } else { run(); } }, 4000);
  // Components are brought up to date before any agent starts on them.
  const adapterUpdate = updateAdapters().catch(() => {});
  AgentSession.beforeStart = () => adapterUpdate;
  AgentSession.log = log;
  // A new chat of an account whose balance is used up starts on a free model (balance.js).
  AgentSession.balanceOf = (account) => statuses.get(account.id) || null;
  // A provider refused a card's saved key in a chat: its status is read again (no longer signed in).
  AgentSession.onCredentialRejected = () => { refreshUsage(true); };
  // A chat's logo follows its model's vendor for router tools (vendors.js).
  AgentSession.logoSvg = (name) => toolLogo(name);
  // Agents learn that the user has a preview beside the chat, so that they point at files there
  // instead of opening them in another app.
  // Agents with the `faustian` server also learn that they can reach the other agents with it.
  AgentSession.systemNote = (session) => [autoPreviewMode() === 'off' ? '' : [
    'You are running inside Faustian, an editor that shows this chat in a tab. Beside the chat the user has a preview panel.',
    'To show the user an image, PDF, spreadsheet, CSV, Markdown or HTML file, write its full absolute path in your reply, one path per file and no wildcards; Faustian then shows it in that panel.',
    'Images and PDFs you read with your file reading tool are shown there as well.',
    'Do not open files with `open`, a browser or another app to show them to the user, unless the user asks for that app.',
  ].join(' '), agentLink.note(session)].filter(Boolean).join('\n\n');
  // Every chat gets the MCP servers that apply to its account and folder (see mcp.js and the MCP panel).
  // Faustian's own `faustian` server comes first, with the chat's token (see mcp-server/).
  mcp.setBuiltin({ name: 'faustian', command: process.execPath, args: [path.join(__dirname, 'mcp-server', 'server.js')] });
  AgentSession.mcpFor = (account, cwd, caps, session) => {
    const skipped = [];
    const builtin = agentLink.server(session);
    const servers = mcp.forSession(account, cwd, caps, nativeMcp(account), { path: SEARCH_PATH, skipped, builtin });
    if (session) { session.mcpGiven = !!builtin && servers.includes(builtin); }
    log('mcp given', { account: account.id, cwd, servers: servers.map((x) => x.name), missingCommand: skipped });
    return servers;
  };
  i18n.setLanguage(i18n.pickLanguage(vscode.env.language, process.env.VSCODE_NLS_CONFIG));
  iconDir = path.join(context.globalStorageUri.fsPath, 'tab-icons');
  log('activated', { version: context.extension.packageJSON.version, language: i18n.language(), editorLanguage: vscode.env.language });
  registerViewers(context, log);
  shell = new (require('./shell/window').Shell)(context, {
    summary: () => { refreshShellJobs(); return shellSummary(); }, log, newChat: () => (ajanlar && ajanlar.openNew()) || newChat(context), decide: shellDecide, openChat: shellOpenChat,
    answer: (project, item, text) => { const p = workitems.projects.get(project); const it = p && p.items.find((x) => x.id === item); if (it) { workitems.act('answer', { p, it, text }); } },
    strings: () => ({ lang: i18n.language(), ...i18n.all() }),
    fix: (m) => shellFixes && shellFixes.onMessage(m),
  });
  shellFixes = new (require('./shell/fixes').Fixes)({
    accounts: () => loadAccounts(), status: (id) => statuses.get(id) || {}, sessions: () => [...open.values()].map((o) => o.session),
    name: (a) => `${(TOOLS[a.tool] || {}).name || a.tool} · ${a.label}`,
    handOver: (session, accountId) => handOverTranscript(context, session, accountId),
    resume: (session) => resumeFailed(context, session, false), resumeWithOther: (session) => resumeFailed(context, session, true),
    start: (account, cwd, prompt) => !!startChat(context, account, cwd, prompt), folder: () => frontChat()?.session.cwd || workspacePaths()[0] || HOME,
    ask: (prompt) => vscode.window.showInputBox({ prompt, ignoreFocusOut: true }),
    confirm: async (text, yes) => (await vscode.window.showWarningMessage(text, { modal: true }, yes)) === yes,
    retryMachine: (id) => machinesui.onAction({ type: 'reconnect', id }), machines: () => { try { return machinesui.state().list; } catch { return []; } },
    refresh: () => { if (shell) { shell.refresh(); } }, log,
  });
  context.subscriptions.push({ dispose: () => shellFixes.dispose() });
  require('./shell/areas/isler').register(shell, { request: (...a) => jobsWindow.request(...a), onChange: jobsWindow.onChange, answer: jobsWindow.answerRun, runAgain: (job, free) => jobsWindow.runAgain(job, free), accounts: () => loadAccounts(), toolName: (tool) => (TOOLS[tool] ? TOOLS[tool].name : tool), command: (...a) => vscode.commands.executeCommand(...a), warn: (text) => vscode.window.showWarningMessage(text), log });
  // The shell's panels from the top bar: ⌘K, notifications, accounts, computers, pairing, settings (shell/panels/).
  require('./shell/panels').register(shell, {
    context, log, t, home: HOME,
    accounts: () => accountsState().accounts, loadAccounts, toolName: (tool) => (TOOLS[tool] || {}).name || tool, toolColor: (tool) => TOOL_COLORS[tool] || '',
    sessions: () => [...open.values()].map((o) => o.session), titleOf, nextName: nextNickname, summary: () => shellSummary(), starterOf, outcomeOf: outcomeHere, continueChat: (session) => continueChat(context, session),
    pickHandOver: (session) => shellAjanlarDeps(context).pickHandOver(session),
    earlierChats: () => chats.all(loadAccounts().map((a) => a.id)), folders: () => projects.list(), workProjects: () => [...workitems.projects.values()],
    frontFolder: () => frontChat()?.session.cwd || workspacePaths()[0] || '',
    jobs: async () => { const r = await jobsWindow.request('jobs.list', {}, 5000); return r && r.ok && Array.isArray(r.data) ? r.data : []; },
    startChat: (account, cwd, prompt) => { if (cwd !== HOME) { projects.remember(cwd); } return startChat(context, account, cwd, prompt); },
    resumeChat: (accountId, sessionId, cwd) => resumeChat(context, accountId, sessionId, cwd),
    openChat: shellOpenChat, decide: shellDecide, newChat: (account) => newChat(context, account),
    accountAction: { add: addAccount, signIn, rename: renameAccount, defaultModel: setAccountDefaultModel, remove: removeAccount, color: setAccountColor, group: putAccountInGroup, refresh: (force) => refreshUsage(force === true), palette: PALETTE },
    handOver: (sessionId, accountId) => { const o = [...open.values()].find((x) => x.session.id === sessionId); return o ? handOver(context, o.session, accountId) : undefined; },
    tokens: () => tokenlog.readAll(), remote, machinesui, mcpClientsList: () => remote.hubRequest({ t: 'mcpClients', op: 'list' }), mcpClientsUpdate: (client, grants) => remote.hubRequest({ t: 'mcpClients', op: 'update', client, grants }),
  });
  ajanlar = require('./shell/areas/ajanlar').register(shell, shellAjanlarDeps(context));
  // Kod's parts around the editor: the agent dock, the files, the ask box, Docker and the simulators (shell/kod.js).
  require('./shell/kod').register(context, shell, ajanlar, {
    log, topicOf: (ss) => ss.topic() || '',
    colorOf: (ss) => (/^#[0-9a-f]{6}$/i.test(ss.account.color || '') ? ss.account.color : TOOL_COLORS[ss.account.tool] || '#ff6a3d'),
    newChat: () => (ajanlar && ajanlar.openNew()) || newChat(context),
    startChat: (account, cwd, prompt) => startChat(context, account, cwd, prompt),
    dockerView: (view) => dockerui.kodView(view),
    devices: () => devicesui.listForShow(),
    showDevice: (d) => devicesui.showDevice(d).catch((err) => vscode.window.showErrorMessage(t('devFailed', err.message))),
  });
  registerShellPages(context);
  require('./shell/areas/projeler').register(shell, { workitems, sessions: () => [...open.values()].map((o) => o.session), accounts: () => loadAccounts(), usage: () => shellSummary().accounts, decide: shellDecide, toolName: (tool) => (TOOLS[tool] ? TOOLS[tool].name : tool), setGroup: (id) => { const a = loadAccounts().find((x) => x.id === id); return a ? setAccountGroup(a) : undefined; }, log });
  shell.activate();
  context.subscriptions.push(workitems.onChange(() => { if (shell) { shell.refresh(); } }));
  // A colour left over from a previous run (the editor closed with a chat focused) is cleared.
  syncTabColor();
  context.subscriptions.push(vscode.window.tabGroups.onDidChangeTabs(syncTabColor), vscode.window.tabGroups.onDidChangeTabGroups(syncTabColor));
  panels = {
    accounts: new SidePanel(context.extensionUri, 'accounts', accountsState, (m) => {
      const account = loadAccounts().find((a) => a.id === m.id);
      if (m.type === 'add') { addAccount(); }
      else if (!account) { return; }
      else if (m.type === 'start') { newChat(context, account); }
      else if (m.type === 'login') { signIn(account); }
      else if (m.type === 'remove') { removeAccount(account); }
      else if (m.type === 'rename') { renameAccount(account); }
      else if (m.type === 'color') { setAccountColor(account, m.color); }
      else if (m.type === 'group') { setAccountGroup(account); }
      else if (m.type === 'defaultModel') { setAccountDefaultModel(account); }
    }, () => [vscode.Uri.file(LOGOS_DIR)]),
    chats: new SidePanel(context.extensionUri, 'chats', chatsState, (m) => {
      if (m.type === 'resume') { resumeChat(context, m.account, m.id, m.cwd); }
      else if (m.type === 'resumeOther') { resumeWithOther(context, m.account, m.id, m.cwd); }
      else if (m.type === 'openRemote') { machinesui.openRemote(m.key); }
      else if (m.type === 'detail') {
        const account = loadAccounts().find((a) => a.id === m.account);
        panels.chats.post({ type: 'detail', id: m.id, first: account ? chats.firstMessage(account, m.id) : '' });
        chats.flush();
      }
    }),
  };
  // The list is kept on disk; the agents are asked again when the panel is opened and the list is old.
  panels.chats.onVisible = () => refreshChats();
  // Cards moved off a tool's shared sign-in are told about once.
  loadAccounts();
  if (movedCards.length) { vscode.window.showInformationMessage(t('movedCards', movedCards.map((a) => `${TOOLS[a.tool].name} · ${a.label}`).join(', '))); }
  // The SQLite copy is filled from the log files when it is new or was deleted.
  setTimeout(() => { const added = tokenlog.syncDb(owners()); if (added) { log('usage db filled', { turns: added }); } }, 4000);
  history = new HistoryPanel(context.extensionUri, () => ({ ...chatsState(), stats: tokenlog.stats(new Date(), owners()) }), (list) => {
    const accounts = loadAccounts();
    const firsts = {};
    for (const { id, account } of list.slice(0, 80)) {
      const a = accounts.find((x) => x.id === account);
      firsts[id] = a ? chats.firstMessage(a, id) : '';
    }
    chats.flush();
    return firsts;
  }, (m) => {
    if (m.type === 'resume') { resumeChat(context, m.account, m.id, m.cwd); }
    else if (m.type === 'resumeOther') { resumeWithOther(context, m.account, m.id, m.cwd); }
    else if (m.type === 'reveal' && m.cwd && fs.existsSync(m.cwd)) { vscode.commands.executeCommand('revealFileInOS', vscode.Uri.file(m.cwd)); }
    else if (m.type === 'export') { exportReport(m); }
  });
  panels.mcp = new SidePanel(context.extensionUri, 'mcp', mcpState, (m) => { mcpAction(m); });
  panels.previews = new SidePanel(context.extensionUri, 'previews', previewsState, (m) => { if (m.type === 'preview') { openPreview(m.id); } }, () => previewRoots(workspacePaths()).map(([dir]) => vscode.Uri.file(dir)));
  const notes = new NotesProvider();
  // New previews show up without a manual refresh while the panel is on screen.
  const previewTimer = setInterval(() => panels.previews.refresh(), 30000);
  preview = new PreviewPanel(context.extensionUri, (file, viewColumn) => showFile(file, { viewColumn, preview: true }).then(undefined, () => vscode.window.showWarningMessage(t('fileOpenFailed', file))), log, previewAction);
  preview.browsers = new BrowserCards(context.globalState);
  // With the shell holding the chats, the preview is drawn in Ajanlar's right column, never in a tab
  // of its own: agents' pages too (shell/preview.js).
  preview.surface = () => (ajanlar && ajanlar.takesChat() ? ajanlar.previewHost() : null);
  preview.onShot = browserShotToChat;
  startAgentPages();
  selfTest(context);
  // Docker and memory (docs/plans/docker.md) live in their own modules; their logs, compose output
  // and inspect views are cards of the preview panel.
  dockerui.activate(context, { log, searchPath: SEARCH_PATH, preview: () => preview, showCard: showDockerCard, toChat: toFrontComposer, openLink: (url, how) => openLink(frontChat(), url, how) });
  resourcesui.activate(context, { log, searchPath: SEARCH_PATH, sessions: agentProcesses, docker: dockerui.getService, wantStats: dockerui.wantStats });
  startSleeper(context);
  context.subscriptions.push(
    { dispose: () => clearInterval(previewTimer) },
    { dispose: () => preview.dispose() },
    vscode.commands.registerCommand('faustian.toggleAutoPreview', toggleAutoPreview),
    vscode.commands.registerCommand('faustian.showSimulator', showSimulator),
    vscode.commands.registerCommand('faustian.previewBrowser', (url) => newBrowserCard(url)),
    restoreChats(context),
    vscode.window.registerWebviewViewProvider('faustian.previews', panels.previews),
    vscode.window.registerWebviewViewProvider('faustian.mcp', panels.mcp),
    vscode.window.registerTreeDataProvider('faustian.notes', notes),
    vscode.commands.registerCommand('faustian.refreshNotes', () => notes.refresh()),
    vscode.commands.registerCommand('faustian.searchNotes', () => notes.search()),
    vscode.commands.registerCommand('faustian.editNote', (node) => node && vscode.commands.executeCommand('vscode.open', vscode.Uri.file(node.file))),
    vscode.commands.registerCommand('faustian.linkClaude', (node) => notes.linkClaude(node)),
    vscode.commands.registerCommand('faustian.refreshPreviews', () => panels.previews.refresh()),
    vscode.workspace.onDidChangeWorkspaceFolders(() => notes.refresh()),
  );
  panels.accounts.onVisible = () => refreshUsage();
  // Keep usage fresh while the accounts panel is on screen.
  const usageTimer = setInterval(() => { if (panels.accounts.view && panels.accounts.view.visible) { refreshUsage(); } }, 5 * 60000);
  context.subscriptions.push(
    { dispose: () => clearInterval(usageTimer) },
    vscode.window.registerWebviewViewProvider('faustian.accounts', panels.accounts),
    vscode.window.registerWebviewViewProvider('faustian.chats', panels.chats),
    vscode.commands.registerCommand('faustian.refreshUsage', () => refreshUsage(true)),
    vscode.commands.registerCommand('faustian.tokenUsage', () => { history.show('stats'); refreshChats(); }),
    vscode.commands.registerCommand('faustian.openHistory', () => { history.show('chats'); refreshChats(); }),
    vscode.commands.registerCommand('faustian.openMcp', () => { panels.mcp.openTab(t('mcpTabTitle')); }),
    vscode.commands.registerCommand('faustian.searchChats', () => searchChats(context)),
    vscode.commands.registerCommand('faustian.backup', () => backupData(context)),
    vscode.commands.registerCommand('faustian.exportForV3', () => exportForV3(context).catch((err) => { log('export for Faustian 3 failed', { error: err.message }); vscode.window.showErrorMessage(t('exportFailed', err.message)); })),
    vscode.commands.registerCommand('faustian.restore', () => restoreData(context)),
    vscode.commands.registerCommand('faustian.refreshChats', () => refreshChats(true)),
    vscode.commands.registerCommand('faustian.newChat', () => (ajanlar && shell.panel && shell.panel.active && ajanlar.openNew()) || newChat(context)),
    vscode.commands.registerCommand('faustian.addAccount', addAccount),
    vscode.commands.registerCommand('faustian.installAdapters', installAdapters),
    vscode.workspace.registerTextDocumentContentProvider('faustian-diff', {
      provideTextDocumentContent(uri) {
        const [, key, side] = uri.path.split('/');
        return diffTexts.get(`${key}/${side}`) || '';
      },
    }),
  );
  const status = vscode.window.createStatusBarItem(vscode.StatusBarAlignment.Right, 1000);
  status.text = `$(comment-discussion) ${t('statusNew')}`;
  status.tooltip = t('statusNewTip');
  status.command = 'faustian.newChat';
  status.show();
  context.subscriptions.push(status);
  agentmarks.activate(context);
  showRunning(context);
  reloadButton(context);
  updates.start(context, log);
  context.subscriptions.push(vscode.commands.registerCommand('faustian.chooseAgentNames', () => names.pickStyle(t)));
  // Agents and MCP clients reach this window's chats through the hub (mcp-server/).
  agentLink.init({
    t,
    log,
    sessionOf: (id) => open.get(id)?.session || null,
    sessions: () => [...open.values()].map((o) => o.session),
    links,
    link: (a, b) => { if (!(links.get(a) || new Set()).has(b)) { toggleLink(a, b); } },
    limit: AUTO_RELAY_LIMIT,
    toHub: (msg) => remote.toHub(msg),
    chatAction: (session, m) => chatAction(context, session, m, () => {}),
    accounts: () => loadAccounts(),
    statusOf: (id) => statuses.get(id) || null,
    toolName: (tool) => (TOOLS[tool] || {}).name || tool,
    projects: () => projects.list(),
    startChat: (account, cwd, resumeId) => { projects.remember(cwd); return startChat(context, account, cwd, undefined, resumeId); },
    browse: (session, op, args) => agentPages.run({ id: session.id, sessionId: session.sessionId || '' }, op, args),
    // faustian reveal and faustian close: as the user brings the tab forward, or closes it.
    revealChat: (session) => shellOpenChat(session.id),
    starterOf,
    noteStarts,
    flatChats,
    outcomeOf: outcomeHere,
    closeChat: (session) => { const entry = open.get(session.id); if (entry) { entry.panel.dispose(); } },
  });
  mcpClients.activate(context, { t, log, remote });
  // The faustian command in the terminal: Install / Uninstall 'faustian' Command.
  require('./cli/install').activate(context, t);
  // Other computers: their screens, and the window's part the hub's computer links talk to.
  const machines = machinesui.init(context, {
    t, log, remote: () => remote, accounts: () => loadAccounts(),
    toolName: (tool) => (TOOLS[tool] || {}).name || tool,
    statusOf: (id) => statuses.get(id) || null,
    sessionOf: (id) => open.get(id)?.session || null,
    chatHtml: html,
    chatsChanged: () => { if (panels && panels.chats) { panels.chats.refresh(); } },
    frontChat: () => { const f = frontChat(); return f ? { key: f.session.id, nickname: f.session.nickname } : null; },
  });
  // Phone access: this window joins the hub if one runs, and answers the phones through it.
  remote.init({
    machines,
    agentLink,
    context,
    t,
    log,
    strings: () => ({ lang: i18n.language(), ...i18n.all() }),
    languages: () => i18n.tables(),
    sessionOf: (id) => open.get(id)?.session || null,
    sessions: () => [...open.values()].map((o) => o.session),
    chatAction: (session, m) => chatAction(context, session, m, () => {}),
    setChatFlag,
    saveDropped,
    accounts: () => loadAccounts(),
    statusOf: (id) => statuses.get(id) || null,
    toolName: (tool) => (TOOLS[tool] ? TOOLS[tool].name : tool),
    titleOf,
    projects: () => projects.list(),
    docker: (op, args, grants) => dockerui.linkCall(op, args, grants),
    exportForV3: () => exportForV3(context),
    startChat: (account, cwd) => { projects.remember(cwd); return startChat(context, account, cwd); },
    // The phone's previews (remote/phonefiles.js): what the preview panel lists for a chat.
    chatFiles: (id) => open.get(id)?.files || [],
    workspaceRoots: workspacePaths,
    mentionedFiles,
  });
  // Jobs (jobs/window.js; the hub runs them, also with Faustian closed).
  jobsWindow.activate(context, {
    t, log, remote,
    lang: () => i18n.language(),
    accounts: () => loadAccounts(),
    statusOf: (id) => statuses.get(id) || null,
    toolName: (tool) => (TOOLS[tool] || {}).name || tool,
    folder: () => frontChat()?.session.cwd || workspacePaths()[0] || '',
    frontChat: () => {
      const s = frontChat()?.session;
      if (!s) { return null; }
      const last = [...s.items].reverse().find((i) => i.kind === 'user');
      return { accountId: s.account.id, cwd: s.cwd, nickname: s.nickname, prompt: last ? last.text : '' };
    },
    chatHtml: (webview) => html(webview, context.extensionUri),
    resumeChat: (accountId, sessionId, cwd) => resumeChat(context, accountId, sessionId, cwd),
  });
  // Devices and runs (devicesui.js; the work is done by the hub's device service).
  devicesui.init(context, { t, log, frontFolder: () => frontChat()?.session.cwd || '', preview: () => preview, showDevice: showDeviceCard, showRun: showRunCard });
  remote.devEvents.on('devEvent', (m) => { if (m.kind === 'show' && m.device) { surfaceDevice(m.device, m.chat || ''); } });
  context.subscriptions.push(
    vscode.commands.registerCommand('faustian.chat.toggleStar', () => toggleFrontFlag('starred')),
    vscode.commands.registerCommand('faustian.chat.toggleImportant', () => toggleFrontFlag('important')),
    vscode.commands.registerCommand('faustian.remote.pair', () => remote.pair()),
    vscode.commands.registerCommand('faustian.remote.menu', () => remote.menu()),
    vscode.commands.registerCommand('faustian.remote.devices', () => remote.showDevices()),
    vscode.commands.registerCommand('faustian.remote.turnOff', () => remote.turnOff()),
    vscode.commands.registerCommand('faustian.remote.namedTunnelToken', () => remote.setNamedToken()),
    vscode.workspace.onDidChangeConfiguration((e) => remote.settingsChanged(e)),
  );
  // Voice mode, trial: off by default, macOS only (voice/index.js). Its answers take the chat
  // screen's own path (chatAction), so a spoken "evet" is the same as a click.
  voice = new VoiceMode({
    speaker: new Speaker({ log }),
    listener: new Listener({ storage: context.globalStorageUri.fsPath, log }),
    decide: (session, item, option) => { chatAction(context, session, { type: 'decide', item, option }); },
    send: async (session, text) => { const r = await chatAction(context, session, { type: 'send', text }); return !(r && r.notSent); },
    notify: (why) => { vscode.window.showWarningMessage(t(why === 'denied' ? 'voiceDenied' : 'voiceUnavailable')); },
    log,
  });
  const voiceSetting = () => vscode.workspace.getConfiguration('faustian.voice').get('enabled', false);
  voice.setEnabled(voiceSetting(), { quiet: true });
  context.subscriptions.push(
    vscode.workspace.onDidChangeConfiguration((e) => { if (e.affectsConfiguration('faustian.voice.enabled')) { voice.setEnabled(voiceSetting()); } }),
    vscode.workspace.onDidChangeConfiguration((e) => { if (e.affectsConfiguration('faustian.chats.flatList')) { refreshChatViews(); if (shell) { shell.refresh(); } if (remote && remote.chatsChanged) { remote.chatsChanged(); } } }),
    vscode.commands.registerCommand('faustian.voice.talk', () => {
      const r = voice.talk();
      if (r === 'off') { vscode.window.showInformationMessage(t(voice.supported() ? 'voiceOff' : 'voiceNotHere')); }
    }),
    { dispose: () => voice.dispose() },
  );
  // What a process without a window left to say (notices.js: a job run whose result was not recorded):
  // shown at start and whenever this window gets focus, once, then gone.
  showNotices();
  context.subscriptions.push(vscode.window.onDidChangeWindowState((e) => { if (e.focused) { showNotices(); } }));
  // Faustian 3 owns the data folder: what this window would have written is refused (ownerguard.js), and said.
  context.subscriptions.push({
    dispose: ownerGuard.onRefuse(({ kind, state }) => {
      const key = `managedK_${kind}`;
      const what = t(key) === key ? t('managedK_other') : t(key);
      log(state === 'unknown' ? 'write refused: owner.json cannot be read' : 'write refused: the data folder is managed by Faustian 3', { kind, owner: state });
      vscode.window.showWarningMessage(t(state === 'unknown' ? 'managedRefusedUnreadable' : 'managedRefused', what));
    }),
  });
  // Projects: work items kept by the hub, started and continued in chats here.
  workitems.init({
    context,
    log,
    accounts: () => loadAccounts(),
    // The account's last read status: its balance is shown when the account is picked (balance.js).
    statusOf: (id) => statuses.get(id) || null,
    toolName: (tool) => (TOOLS[tool] || {}).name || tool,
    startChat: (account, cwd) => startChat(context, account, cwd),
    canStart: (account) => { try { commandFor(account); return ''; } catch (err) { return err.message; } },
    resumeChat: (accountId, sessionId, cwd) => resumeChat(context, accountId, sessionId, cwd),
    sessions: () => [...open.values()].map((o) => o.session),
    // A finished item's chat (faustian.projects.closeFinishedChats): closed as the user closes it, its tab or frame and its agent.
    closeChat: (session) => { const entry = open.get(session.id); if (entry) { entry.panel.dispose(); } },
    knownFolders: () => projects.list().map((p) => p.path),
  });
}

/**
 * A reload button in the status bar: reloading the window activates a newly installed Faustian.
 * It stops the agents' running turns, so it asks first while any agent is working.
 */
function reloadButton(context) {
  const item = vscode.window.createStatusBarItem(vscode.StatusBarAlignment.Right, 999);
  item.text = '$(refresh)';
  item.tooltip = t('reloadTip');
  item.command = 'faustian.reloadWindow';
  item.show();
  context.subscriptions.push(item, vscode.commands.registerCommand('faustian.reloadWindow', async () => {
    const busy = [...open.values()].filter((o) => ['running', 'permission'].includes(o.session.state)).map((o) => o.session.nickname);
    if (busy.length) {
      const yes = await vscode.window.showWarningMessage(t('reloadAsk', busy.join(', ')), { modal: true }, t('reloadDo'));
      if (yes !== t('reloadDo')) { return; }
    }
    log('window reload', { busy });
    vscode.commands.executeCommand('workbench.action.reloadWindow');
  }));
}

/** A status bar item that counts the agents at work; it opens the one that is working, or lets you pick one. */
function showRunning(context) {
  const item = vscode.window.createStatusBarItem(vscode.StatusBarAlignment.Right, 1001);
  item.command = 'faustian.showRunning';
  const busy = () => [...open.values()].filter((o) => ['running', 'permission'].includes(o.session.state));
  let shown = '';
  const update = () => {
    const list = busy();
    const waiting = list.filter((o) => o.session.state === 'permission').length;
    const text = !list.length ? '' : waiting ? `$(bell-dot) ${t('runningWaiting', list.length, waiting)}` : `$(loading~spin) ${list.length === 1 ? t('running1') : t('runningN', list.length)}`;
    if (text === shown) { return; }
    shown = text;
    item.text = text;
    item.tooltip = list.map((o) => `${o.session.nickname} · ${titleOf(o.session)}`).join('\n');
    item.backgroundColor = waiting ? new vscode.ThemeColor('statusBarItem.warningBackground') : undefined;
    if (text) { item.show(); } else { item.hide(); }
  };
  const timer = setInterval(update, 1000);
  context.subscriptions.push(item, { dispose: () => clearInterval(timer) }, vscode.commands.registerCommand('faustian.showRunning', async () => {
    const list = busy();
    if (!list.length) { return; }
    const pick = list.length === 1 ? list[0] : (await vscode.window.showQuickPick(list.map((o) => ({ label: o.session.nickname, description: titleOf(o.session), detail: o.session.state === 'permission' ? t('runningAsks') : undefined, o })), { placeHolder: t('runningPick') }) || {}).o;
    if (pick) { pick.panel.reveal(); }
  }));
}

function deactivate() {
  // A draft typed in the last moments is kept at once, not after the usual wait.
  flushDrafts();
  shuttingDown = true;
  for (const { session } of open.values()) { session.close(); }
  tokenlog.db.close();
}

module.exports = { activate, deactivate };
