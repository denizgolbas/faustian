// Reads each account's sign-in, plan and usage. It never refreshes or writes a sign-in token: when a
// token has expired it only says so, because refreshing it here would invalidate the tool's own copy.
const fs = require('fs');
const os = require('os');
const path = require('path');
const crypto = require('crypto');
const { execFile, execFileSync } = require('child_process');
const platform = require('./platform');

/**
 * Runs a tool and gives what it wrote (its output, or on failure what it wrote anyway), without
 * holding the extension host: a tool that asks its service can take seconds, and usage is read each
 * time Hesaplar, the bell or ⌘K opens. On Windows the tool may be a `.cmd` (see platform.spawnSpec).
 */
function runTool(binary, args, options) {
  const spec = platform.spawnSpec(binary, args, { env: options.env || process.env });
  return new Promise((resolve) => {
    try {
      const child = execFile(spec.command, spec.args, { maxBuffer: 4 * 1024 * 1024, ...options, ...spec.options }, (err, stdout, stderr) => {
        resolve(err ? String(stdout || stderr || '') : String(stdout || ''));
      });
      if (child.stdin) { child.stdin.end(); }
    } catch { resolve(''); }
  });
}

const HOME = os.homedir();

function readJSON(file) {
  try { return JSON.parse(fs.readFileSync(file, 'utf8')); } catch { return null; }
}

/**
 * @typedef {{name: string, percent: number, resetsAt: number|null}} UsageWindow
 * @typedef {{auth: 'ok'|'missing'|'expired', email: string|null, plan: string|null, windows: UsageWindow[], note: string|null, updatedAt: number|null, empty?: boolean, balanceEmpty?: boolean, balance?: string}} AccountStatus
 * `empty`: the tool is usable but has no sign-in yet (a tool that also works without one).
 * `balanceEmpty`: the account's balance is used up (DeepSeek's `0.00 USD`, in `balance`). It is
 * information, not a block: the account stays usable on free models (see balance.js).
 */

/**
 * Claude usage readings, kept on disk so they survive a restart. The usage service refuses when it
 * is asked too often, so each account is asked at most once per `USAGE_INTERVAL`, never before the
 * time the service said to come back, and the last reading is shown in between.
 */
const USAGE_CACHE = path.join(HOME, '.faustian', 'usage-cache.json');
const USAGE_INTERVAL = 5 * 60000;
const USAGE_INTERVAL_FORCED = 60000;
let usageCache = null;

function cachedUsage(key) {
  // Read from disk every time: several windows share the readings and the waiting times.
  usageCache = readJSON(USAGE_CACHE) || usageCache || {};
  return usageCache[key] || null;
}

function storeUsage(key, entry) {
  usageCache[key] = { ...(usageCache[key] || {}), ...entry };
  if (!require('./ownerguard').allow('usageCache', { quiet: true })) { return; }
  try {
    fs.mkdirSync(path.dirname(USAGE_CACHE), { recursive: true });
    fs.writeFileSync(USAGE_CACHE, JSON.stringify(usageCache), { mode: 0o600 });
  } catch { /* the cache is only a convenience */ }
}

/**
 * @param {object} account
 * @param {{force?: boolean}} [opts] `force`: the user asked for a refresh, so a shorter interval applies.
 * @returns {Promise<AccountStatus>}
 */
async function readStatus(account, opts = {}) {
  // `identity` tells two sign-ins of the same underlying account apart from two different accounts.
  const status = { auth: 'missing', email: null, plan: null, identity: null, windows: [], note: null, updatedAt: null };
  try {
    if (account.tool === 'claude') { await claude(account, status, opts); }
    else if (account.tool === 'codex') { codex(account, status); }
    else if (account.tool === 'antigravity') { await antigravity(status, opts); }
    else if (account.tool === 'grok') { await grok(account, status, opts); }
    else if (account.tool === 'opencode') { await opencode(account, status, opts); }
    else if (account.tool === 'deepseek') { await deepseek(account, status, opts); }
    else { gemini(account, status); }
  } catch {
    status.note = 'usageUnreadable';
  }
  return status;
}

// ---- Claude ----

/**
 * Claude Code's sign-in. On macOS it lives in the Keychain: a fixed service name for the default
 * directory, with a hash of the directory appended when CLAUDE_CONFIG_DIR is used. Elsewhere (and as
 * a fallback) it is the `.credentials.json` file in the account directory.
 */
function claudeCredentials(account) {
  return claudeStore(account).data?.claudeAiOauth || null;
}

/** The Keychain item of a Claude account's sign-ins (macOS). */
const keychainService = (account) => (account.isDefault ? 'Claude Code-credentials' : 'Claude Code-credentials-' + crypto.createHash('sha256').update(account.directory.normalize('NFC')).digest('hex').slice(0, 8));

/**
 * Everything a Claude account keeps signed in: the account itself (`claudeAiOauth`) and its MCP
 * servers (`mcpOAuth`). From the Keychain on macOS, else from `.credentials.json`.
 * @returns {{data: object|null, where: 'keychain'|'file'|null}}
 */
function claudeStore(account) {
  if (process.platform === 'darwin') {
    try {
      const raw = execFileSync('/usr/bin/security', ['find-generic-password', '-s', keychainService(account), '-w'], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] });
      const parsed = JSON.parse(raw.trim());
      if (parsed && typeof parsed === 'object') { return { data: parsed, where: 'keychain' }; }
    } catch { /* not in the Keychain; try the file */ }
  }
  const file = readJSON(path.join(account.directory, '.credentials.json'));
  return file ? { data: file, where: 'file' } : { data: null, where: null };
}

/**
 * A Claude account's MCP sign-ins, by server name: `in` (signed in, or able to renew), `expired`
 * (the key ran out and cannot be renewed) or `out` (a sign-in was started but never finished).
 * Servers the account never signed in to are not listed.
 * @returns {Map<string, 'in'|'expired'|'out'>}
 */
function claudeMcpSignIns(account) {
  const found = new Map();
  for (const entry of Object.values(claudeStore(account).data?.mcpOAuth || {})) {
    if (!entry || !entry.serverName) { continue; }
    const state = entry.refreshToken || (entry.accessToken && !(typeof entry.expiresAt === 'number' && entry.expiresAt < Date.now())) ? 'in'
      : entry.accessToken ? 'expired' : 'out';
    // A server can have more than one entry (its address changed): the best one counts.
    const order = { in: 2, expired: 1, out: 0 };
    if (!found.has(entry.serverName) || order[state] > order[found.get(entry.serverName)]) { found.set(entry.serverName, state); }
  }
  return found;
}

/**
 * Forgets a Claude account's sign-in to one MCP server, as `claude mcp logout` does; the account's
 * own sign-in and its other servers are left as they are.
 * @returns {boolean} Whether there was one to forget.
 */
function forgetClaudeMcp(account, serverName) {
  const store = claudeStore(account);
  const all = store.data && store.data.mcpOAuth;
  if (!all) { return false; }
  const keys = Object.keys(all).filter((k) => all[k] && all[k].serverName === serverName);
  if (!keys.length) { return false; }
  for (const k of keys) { delete all[k]; }
  const text = JSON.stringify(store.data);
  if (store.where === 'keychain') {
    const service = keychainService(account);
    const info = execFileSync('/usr/bin/security', ['find-generic-password', '-s', service], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] });
    const owner = (info.match(/"acct"<blob>="([^"]*)"/) || [])[1] || os.userInfo().username;
    // Through standard input, as Claude Code itself writes it, so the keys never show in a process list.
    execFileSync('/usr/bin/security', ['-i'], { input: `add-generic-password -U -a "${owner.replace(/"/g, '')}" -s "${service}" -X "${Buffer.from(text, 'utf8').toString('hex')}"\n`, stdio: ['pipe', 'ignore', 'pipe'] });
  } else {
    fs.writeFileSync(path.join(account.directory, '.credentials.json'), text, { mode: 0o600 });
  }
  return true;
}

async function claude(account, s, opts) {
  const profile = readJSON(account.isDefault ? path.join(HOME, '.claude.json') : path.join(account.directory, '.claude.json'))?.oauthAccount;
  if (profile) {
    s.email = profile.emailAddress || null;
    s.plan = profile.planDisplayName || null;
    s.identity = profile.accountUuid || profile.emailAddress || null;
  }
  const cred = claudeCredentials(account);
  if (!cred || !cred.accessToken) { s.note = 'signInMissing'; return; }
  // A reading belongs to the account that is signed in, not to the card, so the key is the identity.
  const key = `claude:${s.identity || account.directory}`;
  const cached = cachedUsage(key);
  const useCached = (note) => {
    if (cached && cached.windows) {
      s.windows = cached.windows;
      s.updatedAt = cached.at;
    } else {
      s.note = note;
    }
  };
  if (typeof cred.expiresAt === 'number' && cred.expiresAt < Date.now()) {
    // The access key lasts a few hours. With a renewal key the account is still signed in: the tool
    // renews the access key itself the next time it runs. Until then usage cannot be asked for, so
    // the last reading is shown.
    if (!cred.refreshToken) {
      s.auth = 'expired';
      s.note = 'signInExpired';
      return;
    }
    s.auth = 'ok';
    useCached(null);
    s.note = 'usageAsleep';
    return;
  }
  s.auth = 'ok';
  const now = Date.now();
  const interval = opts.force ? USAGE_INTERVAL_FORCED : USAGE_INTERVAL;
  if (cached && (now < (cached.retryAt || 0) || now - (cached.askedAt || 0) < interval)) {
    useCached(now < (cached.retryAt || 0) ? 'usageLimited' : 'usageUnreadable');
    return;
  }
  // Undocumented endpoint behind Claude Code's own /usage screen.
  const response = await fetch('https://api.anthropic.com/api/oauth/usage', {
    headers: { Authorization: `Bearer ${cred.accessToken}`, 'anthropic-beta': 'oauth-2025-04-20' },
    signal: AbortSignal.timeout(15000),
  }).catch(() => null);
  if (response && response.status === 429) {
    // Come back when the service says, and not sooner than a minute.
    const wait = Math.max(Number(response.headers.get('retry-after')) || 0, 60);
    // Only the wait the service asked for applies after a refusal, not the regular interval.
    storeUsage(key, { askedAt: 0, retryAt: now + wait * 1000 });
    useCached('usageLimited');
    return;
  }
  if (!response || !response.ok) {
    storeUsage(key, { askedAt: now });
    useCached('usageUnreadable');
    return;
  }
  const json = await response.json();
  s.windows = claudeWindows(json);
  s.updatedAt = now;
  storeUsage(key, { askedAt: now, retryAt: 0, at: now, windows: s.windows });
}

/**
 * The limits of a Claude usage reading. The service lists them in `limits`: the overall ones and
 * those that apply to one model (Fable and the like), each named by the service. Older readings
 * only have the fixed fields, which are used when the list is missing.
 * @returns {{name: string, group?: string, percent: number, resetsAt: number|null}[]}
 */
function claudeWindows(json) {
  const windows = [];
  if (Array.isArray(json.limits) && json.limits.length) {
    for (const l of json.limits) {
      const percent = typeof l.percent_precise === 'number' ? l.percent_precise : l.percent;
      if (typeof percent !== 'number') { continue; }
      const kind = String(l.kind || '') + ' ' + String(l.group || '');
      const name = /five|5h|session|hour/i.test(kind) ? 'win5h' : 'winWeek';
      const scope = l.scope || {};
      const group = (scope.model && scope.model.display_name) || (scope.surface && (scope.surface.display_name || scope.surface)) || null;
      windows.push({ name, ...(group ? { group: String(group) } : {}), percent, resetsAt: l.resets_at ? Date.parse(l.resets_at) : null });
    }
    // The five-hour window, when the service still gives it only in its own field.
    if (!windows.some((w) => w.name === 'win5h' && !w.group) && json.five_hour && typeof json.five_hour.utilization === 'number') {
      windows.unshift({ name: 'win5h', percent: json.five_hour.utilization, resetsAt: json.five_hour.resets_at ? Date.parse(json.five_hour.resets_at) : null });
    }
    return windows;
  }
  for (const [field, name] of [['five_hour', 'win5h'], ['seven_day', 'winWeek'], ['seven_day_opus', 'winWeekOpus'], ['seven_day_sonnet', 'winWeekSonnet']]) {
    const w = json[field];
    if (!w || typeof w.utilization !== 'number') { continue; }
    windows.push({ name, percent: w.utilization, resetsAt: w.resets_at ? Date.parse(w.resets_at) : null });
  }
  return windows;
}

// ---- Codex ----

/** Decodes a JWT payload without verifying the signature (display only). */
function jwtClaims(jwt) {
  const part = String(jwt).split('.')[1];
  if (!part) { return null; }
  try { return JSON.parse(Buffer.from(part, 'base64url').toString('utf8')); } catch { return null; }
}

/** Finds `key` anywhere inside nested JSON. */
function findKey(key, obj) {
  if (!obj || typeof obj !== 'object') { return null; }
  if (!Array.isArray(obj) && obj[key] != null) { return obj[key]; }
  for (const v of Object.values(obj)) {
    const found = findKey(key, v);
    if (found) { return found; }
  }
  return null;
}

/** The last `rate_limits` object in the newest session logs, with the log's time as `at`. */
function latestCodexRateLimits(home) {
  const files = [];
  const walk = (dir, depth) => {
    let entries = [];
    try { entries = fs.readdirSync(dir, { withFileTypes: true }); } catch { return; }
    for (const e of entries) {
      const full = path.join(dir, e.name);
      if (e.isDirectory() && depth < 5) { walk(full, depth + 1); }
      else if (e.name.endsWith('.jsonl')) { try { files.push({ full, mtime: fs.statSync(full).mtimeMs }); } catch { /* vanished */ } }
    }
  };
  walk(path.join(home, 'sessions'), 0);
  files.sort((a, b) => b.mtime - a.mtime);
  for (const file of files.slice(0, 5)) {
    let lines = [];
    try { lines = fs.readFileSync(file.full, 'utf8').split('\n'); } catch { continue; }
    for (let i = lines.length - 1; i >= 0; i--) {
      if (!lines[i].includes('rate_limits')) { continue; }
      try {
        const limits = findKey('rate_limits', JSON.parse(lines[i]));
        if (limits) { return { limits, at: file.mtime }; }
      } catch { /* partial line */ }
    }
  }
  return null;
}

function codex(account, s) {
  const home = account.isDefault ? path.join(HOME, '.codex') : account.directory;
  const auth = readJSON(path.join(home, 'auth.json'));
  if (!auth) { s.note = 'signInMissing'; return; }
  s.auth = 'ok';
  const claims = auth.tokens && auth.tokens.id_token ? jwtClaims(auth.tokens.id_token) : null;
  if (claims) {
    s.email = claims.email || null;
    s.identity = claims.sub || claims.email || null;
    const plan = claims['https://api.openai.com/auth']?.chatgpt_plan_type;
    s.plan = plan ? `ChatGPT ${plan[0].toUpperCase()}${plan.slice(1)}` : null;
  } else if (typeof auth.OPENAI_API_KEY === 'string') {
    s.plan = 'API key';
  }
  const found = latestCodexRateLimits(home);
  if (!found) { s.note = 'usageNone'; return; }
  for (const [key, fallback] of [['primary', 'win5h'], ['secondary', 'winWeek']]) {
    const w = found.limits[key];
    if (!w || typeof w.used_percent !== 'number') { continue; }
    const resetsAt = typeof w.resets_at === 'number' ? w.resets_at * 1000 : typeof w.resets_in_seconds === 'number' ? found.at + w.resets_in_seconds * 1000 : null;
    const name = typeof w.window_minutes === 'number' ? (w.window_minutes >= 10000 ? 'winWeek' : w.window_minutes <= 300 ? 'win5h' : fallback) : fallback;
    s.windows.push({ name, percent: w.used_percent, resetsAt });
  }
  s.updatedAt = found.at;
}

// ---- Antigravity ----

/**
 * Antigravity keeps its sign-in in the system keyring, so the tool itself is asked: `agy usage --json`
 * answers with the quota when signed in and with a "sign in" message otherwise.
 */
async function antigravity(s, opts) {
  if (!opts.binary) { s.note = 'signInMissing'; return; }
  const out = await runTool(opts.binary, ['usage', '--json'], { encoding: 'utf8', timeout: 20000 });
  let data = null;
  try { data = JSON.parse(out.trim()); } catch { /* not signed in, or an error message */ }
  if (!data) { s.note = 'signInMissing'; return; }
  s.auth = 'ok';
  s.plan = 'Google';
  // The report lists model groups, each with a weekly and a five-hour bucket holding the share left.
  const groups = data.command && data.command.data && Array.isArray(data.command.data.groups) ? data.command.data.groups : [];
  for (const group of groups) {
    const buckets = (group.buckets || []).filter((b) => typeof b.remaining_fraction === 'number');
    // Shortest window first, as on the other cards.
    buckets.sort((a, b) => (a.window === '5h' ? 0 : 1) - (b.window === '5h' ? 0 : 1));
    for (const bucket of buckets) {
      s.windows.push({
        name: bucket.window === '5h' ? 'win5h' : 'winWeek',
        group: String(group.name || '').replace(/\s+models$/i, ''),
        percent: Math.round((1 - bucket.remaining_fraction) * 1000) / 10,
        resetsAt: bucket.reset_time ? Date.parse(bucket.reset_time) : null,
      });
    }
  }
  if (s.windows.length) { s.updatedAt = Date.now(); } else { s.note = 'usageNotAvailable'; }
}

// ---- Grok ----

/**
 * Grok keeps its sign-in in `auth.json` inside its home folder (GROK_HOME for a separate account).
 * The file can outlive the sign-in, so the tool itself is asked whether it is still signed in.
 */
async function grok(account, s, opts) {
  const home = account.isDefault ? path.join(HOME, '.grok') : account.directory;
  const entry = Object.values(readJSON(path.join(home, 'auth.json')) || {})[0];
  if (!entry || !opts.binary) { s.note = 'signInMissing'; return; }
  s.email = entry.email || null;
  s.identity = entry.user_id || entry.email || null;
  s.plan = 'Grok';
  const out = await runTool(opts.binary, ['models'], { encoding: 'utf8', timeout: 20000, env: { ...process.env, ...(account.isDefault ? {} : { GROK_HOME: home }) } });
  if (/not authenticated/i.test(out)) { s.note = 'signInMissing'; return; }
  s.auth = 'ok';
  // Grok does not report how much of a limit is used.
  s.note = 'usageNotAvailable';
}

// ---- OpenCode ----

/**
 * OpenCode keeps one sign-in per model provider in `auth.json` in its data folder (for a separate
 * account: the `opencode` folder inside the account directory, which is its XDG_DATA_HOME). It runs
 * without any sign-in too, on its free models, so with no key it counts as ready. A key saved for
 * OpenCode Zen (the `opencode` provider) is used for every Zen model, the free ones too: a key Zen
 * refuses makes every turn fail with "Invalid credential", so such a card is not signed in.
 * @param {{force?: boolean, fetch?: typeof fetch}} [opts] `fetch`: tests only.
 */
async function opencode(account, s, opts = {}) {
  const dir = account.isDefault ? account.directory : path.join(account.directory, 'opencode');
  const auth = readJSON(path.join(dir, 'auth.json')) || {};
  const providers = Object.keys(auth);
  // No provider signed in (a card whose sign-in never finished, or every key logged out): still usable
  // on the free models, so ready; the note says free models only. Only a key Zen refuses (below) is not.
  s.auth = 'ok';
  s.empty = providers.length === 0;
  s.plan = providers.length > 3 ? `${providers.slice(0, 3).join(', ')} +${providers.length - 3}` : providers.join(', ') || null;
  // Each provider bills on its own; OpenCode has no overall limit to show.
  s.note = s.empty ? 'freeModelsOnly' : 'usageNotAvailable';
  const zen = auth.opencode;
  const key = zen && zen.type === 'api' && typeof zen.key === 'string' ? zen.key : '';
  if (key && await zenRefuses(account, key, opts)) { s.auth = 'expired'; s.note = 'ocKeyRejected'; }
}

/** Last answer of OpenCode Zen per card and key, so a redraw of the panel does not ask again each time. */
const zenReads = new Map();
const ZEN_INTERVAL = 10 * 60 * 1000;

/**
 * Whether OpenCode Zen refuses a key. Asked with an empty request, which Zen turns down before any
 * model runs: 401 "Invalid credential" for a key it does not know, a 400 about the request for one
 * it takes. Nothing is spent. Offline or any other answer: not refused (the turn will say).
 */
async function zenRefuses(account, key, opts) {
  const fingerprint = crypto.createHash('sha256').update(key).digest('hex');
  const cached = zenReads.get(account.id);
  if (cached && cached.fingerprint === fingerprint && !opts.force && Date.now() - cached.at < ZEN_INTERVAL) { return cached.refused; }
  let refused = false;
  try {
    const response = await (opts.fetch || fetch)('https://opencode.ai/zen/v1/chat/completions', {
      method: 'POST',
      headers: { Authorization: `Bearer ${key}`, 'Content-Type': 'application/json', Accept: 'application/json' },
      body: '{}',
      signal: AbortSignal.timeout(15000),
    });
    refused = response.status === 401 || response.status === 403;
  } catch { /* offline: not known to be refused */ }
  zenReads.set(account.id, { fingerprint, at: Date.now(), refused });
  return refused;
}

// ---- DeepSeek ----

/** Last balance read per DeepSeek card, so a redraw of the panel does not ask again each time. */
const deepseekReads = new Map();
const DEEPSEEK_INTERVAL = 60000;

/**
 * A DeepSeek card is an OpenCode data folder whose sign-in is a DeepSeek API key, kept by OpenCode
 * in `opencode/auth.json` inside the card's folder. The key is read only to ask DeepSeek for the
 * account's balance (DeepSeek bills per token from a topped-up balance; there is no usage window to
 * show). It is not copied or kept anywhere else.
 * @param {{force?: boolean, fetch?: typeof fetch}} [opts] `fetch`: tests only.
 */
async function deepseek(account, s, opts = {}) {
  const dir = account.isDefault ? account.directory : path.join(account.directory, 'opencode');
  const entry = (readJSON(path.join(dir, 'auth.json')) || {}).deepseek;
  const key = entry && typeof entry.key === 'string' ? entry.key : '';
  if (!key) { s.note = 'signInMissing'; return; }
  const fingerprint = crypto.createHash('sha256').update(key).digest('hex');
  const cached = deepseekReads.get(account.id);
  let read = cached && cached.fingerprint === fingerprint && !opts.force && Date.now() - cached.at < DEEPSEEK_INTERVAL ? cached : null;
  if (!read) {
    read = { fingerprint, at: Date.now(), status: 0, body: null };
    try {
      const response = await (opts.fetch || fetch)('https://api.deepseek.com/user/balance', {
        headers: { Authorization: `Bearer ${key}`, Accept: 'application/json' },
        signal: AbortSignal.timeout(15000),
      });
      read.status = response.status;
      read.body = response.ok ? await response.json() : null;
    } catch { /* offline or refused: said below */ }
    deepseekReads.set(account.id, read);
  }
  Object.assign(s, deepseekStatus(read));
}

/** What a balance answer from DeepSeek means for the card. */
function deepseekStatus(read) {
  if (read.status === 401 || read.status === 403) { return { auth: 'expired', note: 'dsKeyInvalid' }; }
  if (!read.body) { return { auth: 'ok', plan: 'DeepSeek API', note: 'usageUnreadable' }; }
  const infos = (Array.isArray(read.body.balance_infos) ? read.body.balance_infos : []).filter((b) => b && b.currency && b.total_balance !== undefined);
  const balances = infos.map((b) => `${b.total_balance} ${b.currency}`);
  // Used up when DeepSeek says so, or when every balance it lists is zero or less.
  const empty = read.body.is_available === false || (infos.length > 0 && infos.every((b) => !(Number(b.total_balance) > 0)));
  return {
    auth: 'ok',
    plan: balances.length ? balances.join(' · ') : 'DeepSeek API',
    note: empty ? 'dsBalanceEmpty' : 'dsBalance',
    ...(empty ? { balanceEmpty: true, balance: balances.join(' · ') || '0.00 USD' } : {}),
    updatedAt: read.at,
  };
}

// ---- Gemini ----

function gemini(account, s) {
  const dir = account.isDefault ? path.join(HOME, '.gemini') : path.join(account.directory, '.gemini');
  if (!fs.existsSync(path.join(dir, 'oauth_creds.json'))) { s.note = 'signInMissing'; return; }
  s.auth = 'ok';
  s.email = readJSON(path.join(dir, 'google_accounts.json'))?.active || null;
  s.identity = s.email;
  s.plan = 'Google';
  // Google does not expose the remaining quota, so only the sign-in state is shown.
  s.note = 'usageNotAvailable';
}

/**
 * An account's status as a phone or another computer is shown it: signed in, plan and limits, and
 * why there are none; never the email, the sign-in or a folder.
 * @param {AccountStatus|null} st
 */
function shownStatus(st) {
  return {
    signedIn: st ? st.auth === 'ok' : true,
    plan: st && st.plan ? String(st.plan) : '',
    note: st && st.note ? String(st.note) : '',
    // A zero balance, and its amount: shown as information; the account stays usable on free models.
    ...(st && st.balanceEmpty ? { balanceEmpty: true, balance: String(st.balance || st.plan || '').slice(0, 60) } : {}),
    updatedAt: st && st.updatedAt ? Number(st.updatedAt) : 0,
    usage: st && Array.isArray(st.windows) ? st.windows.slice(0, 8).map((w) => ({ name: String(w.name), ...(w.group ? { group: String(w.group) } : {}), percent: Number(w.percent) || 0, resetsAt: Number(w.resetsAt) || 0 })) : [],
  };
}

module.exports = { readStatus, shownStatus, claudeMcpSignIns, forgetClaudeMcp, runTool };
