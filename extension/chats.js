// The list of earlier chats across every account, for the Chats panel and the chat search.
// Each agent is asked once for its chats (session/list) and the answer is kept in
// ~/.faustian/chats.json, so the list shows at once and is refreshed in the background.
const fs = require('fs');
const path = require('path');
const os = require('os');

const FILE = path.join(os.homedir(), '.faustian', 'chats.json');
/** How long an account's list is trusted before it is asked again. */
const FRESH_MS = 10 * 60 * 1000;

/** @typedef {{sessionId: string, cwd: string, title: string, updatedAt: number}} Chat */
/** @type {{accounts: Record<string, {listedAt: number, chats: Chat[]}>}} */
let store = null;

function load() {
  if (!store) {
    try { store = JSON.parse(fs.readFileSync(FILE, 'utf8')); } catch { store = null; }
    if (!store || typeof store.accounts !== 'object') { store = { accounts: {} }; }
  }
  return store;
}

function save() {
  if (!require('./ownerguard').allow('chatsCache', { quiet: true })) { return; }
  try {
    fs.mkdirSync(path.dirname(FILE), { recursive: true, mode: 0o700 });
    fs.writeFileSync(FILE, JSON.stringify(store), { mode: 0o600 });
  } catch { /* the list is a convenience: failing to keep it must not break anything */ }
}

/**
 * Every kept chat of the given accounts, newest first, each with its account id.
 * @param {string[]} accountIds Accounts that still exist.
 * @returns {(Chat & {account: string})[]}
 */
function all(accountIds) {
  const s = load();
  const rows = [];
  for (const id of accountIds) {
    for (const c of (s.accounts[id] || {}).chats || []) { rows.push({ ...c, account: id }); }
  }
  return rows.sort((a, b) => b.updatedAt - a.updatedAt);
}

/** True when the account's list is missing or older than {@link FRESH_MS}. */
function stale(accountId) {
  const entry = load().accounts[accountId];
  return !entry || Date.now() - entry.listedAt > FRESH_MS;
}

/**
 * Replaces an account's kept list with what its agent just listed. Chats that only Faustian knows of
 * so far (just started, not listed by the agent yet) are kept.
 * @param {string} accountId
 * @param {Chat[]} chats
 */
function put(accountId, chats) {
  const s = load();
  const listed = new Set(chats.map((c) => c.sessionId));
  const recent = ((s.accounts[accountId] || {}).chats || []).filter((c) => !listed.has(c.sessionId) && Date.now() - c.updatedAt < FRESH_MS * 3);
  s.accounts[accountId] = { listedAt: Date.now(), chats: [...recent, ...chats] };
  save();
}

/**
 * Notes a chat that is running in Faustian, so it shows at the top without asking the agent again.
 * @param {string} accountId
 * @param {Chat} chat
 */
function touch(accountId, chat) {
  if (!chat.sessionId) { return; }
  const s = load();
  const entry = s.accounts[accountId] || (s.accounts[accountId] = { listedAt: 0, chats: [] });
  const old = entry.chats.find((c) => c.sessionId === chat.sessionId);
  entry.chats = [{ ...old, ...chat, title: chat.title || (old && old.title) || '' }, ...entry.chats.filter((c) => c !== old)];
  save();
}

/** How many starts are kept (the oldest go first). */
const MAX_PARENTS = 2000;

/**
 * Keeps that an agent's chat started another (chattree.js): the child's and the starter's session
 * ids ('' for an agent from outside), and the starter's nickname. The lists then nest the child under its starter, also after a restart.
 */
function noteParent(childSessionId, parentSessionId, name) {
  // '' as the starter: an agent from outside (an MCP client, another computer's agent).
  parentSessionId = String(parentSessionId || '');
  if (!childSessionId || childSessionId === parentSessionId) { return; }
  const s = load();
  s.parents = s.parents && typeof s.parents === 'object' ? s.parents : {};
  const was = s.parents[childSessionId];
  if (was && was.parent === parentSessionId && was.name === (name || '')) { return; }
  delete s.parents[childSessionId];
  s.parents[childSessionId] = { parent: parentSessionId, name: String(name || '').slice(0, 60), at: Date.now() };
  const keys = Object.keys(s.parents);
  for (const k of keys.slice(0, Math.max(0, keys.length - MAX_PARENTS))) { delete s.parents[k]; }
  save();
}

/** The kept start of a chat: { parent: sessionId, name } or null. */
function parentOf(sessionId) {
  const p = sessionId && load().parents;
  const rec = p && Object.prototype.hasOwnProperty.call(p, sessionId) ? p[sessionId] : null;
  return rec && typeof rec.parent === 'string' ? { parent: rec.parent, name: String(rec.name || '') } : null;
}

/** Forgets the lists of accounts that were removed. */
function prune(accountIds) {
  const s = load();
  let changed = false;
  for (const id of Object.keys(s.accounts)) { if (!accountIds.includes(id)) { delete s.accounts[id]; changed = true; } }
  if (changed) { save(); }
}

/**
 * The first text of a JSON-lines transcript that matches `pick`. The first message is near the top,
 * so 64 KB are read first and more (up to 1 MB) only when it is not there yet.
 */
function firstLine(file, pick) {
  let fd;
  try { fd = fs.openSync(file, 'r'); } catch { return ''; }
  try {
    for (const size of [64 * 1024, 1024 * 1024]) {
      const buf = Buffer.alloc(size);
      const n = fs.readSync(fd, buf, 0, size, 0);
      const lines = buf.toString('utf8', 0, n).split('\n');
      // The last line may be cut off by the read; it is read whole by the larger pass.
      if (n === size) { lines.pop(); }
      for (const line of lines) {
        let row;
        try { row = JSON.parse(line); } catch { continue; }
        const found = pick(row);
        if (found) { return found.replace(/\s+/g, ' ').trim().slice(0, 400); }
      }
      if (n < size) { break; }
    }
  } catch { /* unreadable: no first message */ } finally { fs.closeSync(fd); }
  return '';
}

/** A user message that is the person's own words, not a command wrapper or injected context. */
const ownWords = (s) => (typeof s === 'string' && s.trim() && !s.trimStart().startsWith('<') ? s : '');

/**
 * The first thing the user wrote in a chat, read from the tool's own files. Claude and Codex keep
 * them in a readable form; for the other tools it is not available and '' is returned.
 * @param {{tool: string, directory: string}} account
 * @param {string} sessionId
 */
function firstMessage(account, sessionId) {
  if (!/^[\w-]+$/.test(sessionId)) { return ''; }
  // A chat's first message never changes, so it is read once and kept with the list.
  const s = load();
  s.firsts = s.firsts || {};
  if (sessionId in s.firsts) { return s.firsts[sessionId]; }
  const first = readFirstMessage(account, sessionId);
  s.firsts[sessionId] = first;
  dirty = true;
  return first;
}

/** True when first messages were read since the list was last written. */
let dirty = false;

/** Writes the first messages read so far (called once after a batch of them). */
function flush() {
  if (dirty) { dirty = false; save(); }
}

/** Reads the first message of a chat from the tool's files; see {@link firstMessage}. */
function readFirstMessage(account, sessionId) {
  if (account.tool === 'claude') {
    const projects = path.join(account.directory, 'projects');
    let dirs = [];
    try { dirs = fs.readdirSync(projects); } catch { return ''; }
    for (const dir of dirs) {
      const file = path.join(projects, dir, `${sessionId}.jsonl`);
      if (!fs.existsSync(file)) { continue; }
      return firstLine(file, (r) => {
        if (r.type !== 'user' || !r.message) { return ''; }
        const c = r.message.content;
        return ownWords(Array.isArray(c) ? c.filter((x) => x && x.type === 'text').map((x) => x.text).join(' ') : c);
      });
    }
  }
  if (account.tool === 'codex') {
    const file = findCodexFile(path.join(account.directory, 'sessions'), sessionId);
    if (file) {
      return firstLine(file, (r) => {
        const p = r.payload || {};
        if (r.type !== 'response_item' || p.type !== 'message' || p.role !== 'user') { return ''; }
        const text = (p.content || []).map((c) => (c && c.text) || '').join(' ');
        return text.includes('AGENTS.md') && text.length > 2000 ? '' : ownWords(text);
      });
    }
  }
  return '';
}

/** Codex files sit in sessions/<year>/<month>/<day>/rollout-<time>-<id>.jsonl; newest days first. */
function findCodexFile(root, sessionId) {
  const list = (dir) => { try { return fs.readdirSync(dir).sort().reverse(); } catch { return []; } };
  for (const y of list(root)) {
    for (const m of list(path.join(root, y))) {
      for (const d of list(path.join(root, y, m))) {
        const name = list(path.join(root, y, m, d)).find((f) => f.endsWith(`${sessionId}.jsonl`));
        if (name) { return path.join(root, y, m, d, name); }
      }
    }
  }
  return null;
}

module.exports = { all, stale, put, touch, prune, firstMessage, flush, noteParent, parentOf };
