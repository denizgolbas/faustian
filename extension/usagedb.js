// A SQLite copy of the token log, for queries: turns, what each chat was about, and which card
// belongs to which signed-in account. The JSON-lines files stay the record; this database is
// filled from them when it is missing, so deleting it loses nothing. Uses Node's built-in SQLite.
const fs = require('fs');
const path = require('path');

const SCHEMA = `
CREATE TABLE IF NOT EXISTS turns (
  id INTEGER PRIMARY KEY,
  at TEXT NOT NULL, week TEXT, month TEXT,
  account TEXT NOT NULL, owner TEXT NOT NULL, identity TEXT, email TEXT, account_name TEXT, tool TEXT,
  chat TEXT, tab TEXT, nickname TEXT, cwd TEXT, model TEXT, stop TEXT, ms INTEGER,
  total INTEGER, input INTEGER, output INTEGER, cache_read INTEGER, cache_write INTEGER, thought INTEGER, main INTEGER,
  cost_amount REAL, cost_currency TEXT, models TEXT
);
CREATE UNIQUE INDEX IF NOT EXISTS turns_once ON turns (at, account, IFNULL(chat, ''));
CREATE INDEX IF NOT EXISTS turns_owner_at ON turns (owner, at);
CREATE INDEX IF NOT EXISTS turns_chat ON turns (chat);
CREATE TABLE IF NOT EXISTS chats (
  chat TEXT PRIMARY KEY, account TEXT, owner TEXT, account_name TEXT, title TEXT, first_message TEXT, cwd TEXT,
  first_seen TEXT, last_seen TEXT
);
CREATE TABLE IF NOT EXISTS cards (
  account TEXT NOT NULL, owner TEXT NOT NULL, tool TEXT, name TEXT, email TEXT,
  first_seen TEXT, last_seen TEXT, PRIMARY KEY (account, owner)
);
`;

class UsageDb {
  /** @param {string} dir The token log folder; the database is `usage.db` in it. */
  constructor(dir) {
    this.dir = dir;
    this.db = null;
  }

  /** Opens the database, creating it when needed. False when SQLite is not available here. */
  open() {
    // usage.db is rebuilt by Faustian 3: this window leaves it alone, open or not.
    if (!require('./ownerguard').allow('usageDb', { quiet: true })) { return false; }
    if (this.db) { return true; }
    try {
      const { DatabaseSync } = require('node:sqlite');
      fs.mkdirSync(this.dir, { recursive: true, mode: 0o700 });
      this.db = new DatabaseSync(path.join(this.dir, 'usage.db'));
      this.db.exec('PRAGMA journal_mode = WAL;');
      this.db.exec(SCHEMA);
      return true;
    } catch {
      this.db = null;
      return false;
    }
  }

  /**
   * Adds one logged turn (the same object written to the JSON-lines file). A turn already there is
   * left as it is.
   * @param {object} r
   * @param {string} owner Whose use it is (see tokenlog.ownerOf).
   */
  addTurn(r, owner) {
    if (!this.open()) { return; }
    const k = r.tokens || {};
    try {
      this.db.prepare(`INSERT OR IGNORE INTO turns (at, week, month, account, owner, identity, email, account_name, tool, chat, tab, nickname, cwd, model, stop, ms,
        total, input, output, cache_read, cache_write, thought, main, cost_amount, cost_currency, models) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)`).run(
        r.at, r.week ?? null, r.month ?? null, r.account, owner, r.identity ?? null, r.email ?? null, r.accountName ?? null, r.tool ?? null,
        r.chat ?? null, r.tab ?? null, r.nickname ?? null, r.cwd ?? null, r.model ?? null, r.stop ?? null, Number.isFinite(r.ms) ? Math.round(r.ms) : null,
        k.total ?? null, k.input ?? null, k.output ?? null, k.cacheRead ?? null, k.cacheWrite ?? null, k.thought ?? null, k.main ?? null,
        r.cost ? r.cost.amount : null, r.cost ? r.cost.currency : null, k.models ? JSON.stringify(k.models) : null,
      );
      if (r.identity || owner !== r.account) { this.noteCard({ account: r.account, owner, tool: r.tool, name: r.accountName, email: r.email, at: r.at }); }
    } catch { /* the copy must never get in the way */ }
  }

  /** Keeps what a chat was about (see tokenlog.noteChat); the first message seen is kept. */
  noteChat(n, owner) {
    if (!this.open() || !n.chat) { return; }
    try {
      this.db.prepare(`INSERT INTO chats (chat, account, owner, account_name, title, first_message, cwd, first_seen, last_seen) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
        ON CONFLICT (chat) DO UPDATE SET title = COALESCE(NULLIF(excluded.title, ''), chats.title), first_message = COALESCE(NULLIF(chats.first_message, ''), excluded.first_message),
        owner = excluded.owner, account_name = COALESCE(excluded.account_name, chats.account_name), last_seen = excluded.last_seen`).run(
        n.chat, n.account ?? null, owner, n.accountName ?? null, n.title ?? '', n.first ?? '', n.cwd ?? null, n.at, n.at,
      );
    } catch { /* the copy must never get in the way */ }
  }

  /** Records that a card is signed in to an account: the link that keeps a re-added card's history. */
  noteCard(c) {
    if (!this.open()) { return; }
    try {
      this.db.prepare(`INSERT INTO cards (account, owner, tool, name, email, first_seen, last_seen) VALUES (?, ?, ?, ?, ?, ?, ?)
        ON CONFLICT (account, owner) DO UPDATE SET name = COALESCE(excluded.name, cards.name), email = COALESCE(excluded.email, cards.email), last_seen = excluded.last_seen`).run(
        c.account, c.owner, c.tool ?? null, c.name ?? null, c.email ?? null, c.at, c.at,
      );
    } catch { /* the copy must never get in the way */ }
  }

  /**
   * The account each card was last seen signed in to, including cards removed since: lets old lines
   * written before a card's sign-in was read join the right account.
   * @returns {Record<string, string>} Card id → owner.
   */
  cardOwners() {
    if (!this.open()) { return {}; }
    try {
      const map = {};
      for (const row of this.db.prepare('SELECT account, owner FROM cards ORDER BY last_seen').all()) { map[row.account] = row.owner; }
      return map;
    } catch { return {}; }
  }

  /**
   * Fills the database from the log files: every turn and chat note not in it yet. Cheap when they
   * are all there already.
   * @param {object[]} rows Every logged turn.
   * @param {Iterable<object>} notes Every chat note.
   * @param {(r: object) => string} ownerOf
   * @returns {number} Turns added.
   */
  sync(rows, notes, ownerOf) {
    if (!this.open()) { return 0; }
    let have = 0;
    try { have = this.db.prepare('SELECT COUNT(*) AS n FROM turns').get().n; } catch { return 0; }
    if (have >= rows.length) { return 0; }
    this.db.exec('BEGIN');
    try {
      for (const r of rows) { this.addTurn(r, ownerOf(r)); }
      for (const n of notes) { this.noteChat(n, n.owner || ownerOf(n)); }
      this.db.exec('COMMIT');
    } catch {
      try { this.db.exec('ROLLBACK'); } catch { /* nothing open */ }
    }
    return rows.length - have;
  }

  close() {
    try { if (this.db) { this.db.close(); } } catch { /* already closed */ }
    this.db = null;
  }
}

module.exports = { UsageDb };
