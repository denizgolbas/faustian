// What a paired phone may read of the computer's files, for its previews (media/remote/previews.js):
// read only, and only files inside the chat's own folder (its working folder or the window's
// workspace folders) or files its agent pointed at in that chat. Real paths are compared, so a
// symbolic link cannot lead out, and secrets are never served wherever they are. Used by the
// window, which knows the chat, and again by the hub, which checks what it can (the denylist).
const fs = require('fs');
const os = require('os');
const path = require('path');

const HOME = os.homedir();

/** File names never served: environment files, keys and certificates, credentials. */
const DENY_NAMES = [
  /^\.env/i, // .env, .env.local, .envrc
  /\.(pem|key|p12|pfx|jks|keystore|kdbx|keychain|keychain-db|gpg|asc|ovpn)$/i,
  /^id_/i, // id_rsa, id_ed25519 and their .pub
  /^\.(netrc|pgpass|npmrc|pypirc|git-credentials|htpasswd)$/i,
  /^\.?credentials(\.json)?$/i, // ~/.aws/credentials, Claude's .credentials.json
  /^(auth|oauth_creds|secrets?)\.json$/i,
];
/** Folders whose contents are never served, wherever they are. */
// Lower case: names are compared without case, as macOS and Windows file systems ignore it
// (~/.SSH is ~/.ssh there).
const DENY_DIRS = new Set(['.ssh', '.aws', '.gnupg', '.git', '.kube', '.docker', '.azure', '.password-store', 'keychains', 'cookies', 'gcloud']);
/**
 * Folders never served from the home folder: Faustian's own (devices, keys, accounts) and the
 * agents' homes, where sign-ins are kept. The window adds each account's own folder.
 */
const DENY_HOME = ['.faustian', '.claude', '.claude.json', '.codex', '.gemini', '.grok', '.config/opencode', '.local/share/opencode', '.config/gh', '.cloudflared',
  // Windows keeps programs' sign-ins, browser profiles and tokens under AppData (gh, npm, Docker…).
  ...(process.platform === 'win32' ? ['AppData'] : [])];

/** Longest text shown; longer text is cut, with a note. */
const TEXT_MAX = 1024 * 1024;
/** Largest table (CSV, spreadsheet) read. */
const TABLE_MAX = 5 * 1024 * 1024;
/** Largest image or PDF sent; the hub streams them in chunks. */
const MEDIA_MAX = 20 * 1024 * 1024;

const IMAGES = { '.png': 'image/png', '.jpg': 'image/jpeg', '.jpeg': 'image/jpeg', '.gif': 'image/gif', '.webp': 'image/webp', '.svg': 'image/svg+xml', '.bmp': 'image/bmp', '.ico': 'image/x-icon', '.avif': 'image/avif', '.heic': 'image/heic' };
const TABLES = new Set(['.xlsx', '.xlsm', '.csv', '.tsv']);

/** How the phone shows a file. */
function kindOf(file) {
  const ext = path.extname(file).toLowerCase();
  if (IMAGES[ext]) { return 'image'; }
  if (ext === '.pdf') { return 'pdf'; }
  if (TABLES.has(ext)) { return 'table'; }
  if (ext === '.md' || ext === '.markdown') { return 'markdown'; }
  if (ext === '.html' || ext === '.htm') { return 'html'; }
  return 'text';
}

const inside = (file, dir) => file === dir || file.startsWith(dir.endsWith(path.sep) ? dir : dir + path.sep);
function real(p) { try { return fs.realpathSync.native(p); } catch { return null; } }
/** A path in lower case, for the denylist's comparisons, which must not depend on case. */
const fold = (p) => p.toLowerCase();

/**
 * True when a path is one the phone never gets, whether or not it exists.
 * @param {string} file An absolute path.
 * @param {string[]} [extra] More folders never served (the accounts' own).
 */
function denied(file, extra = []) {
  const abs = fold(path.resolve(file));
  const parts = abs.split(path.sep).filter(Boolean);
  const name = parts[parts.length - 1] || '';
  if (DENY_NAMES.some((re) => re.test(name))) { return true; }
  if (parts.slice(0, -1).some((p) => DENY_DIRS.has(p)) || DENY_DIRS.has(name)) { return true; }
  const roots = [...DENY_HOME.map((d) => path.join(HOME, d)), ...extra.filter(Boolean).map((d) => path.resolve(d))];
  // Folders compared both as given and by their real path (the home folder may be a link).
  return roots.some((d) => { const r = real(d); return inside(abs, fold(d)) || (!!r && inside(abs, fold(r))); });
}

/**
 * The folders a chat's files may come from: its working folder and the window's workspace folders,
 * by their real paths. The home folder itself and the root are left out: a chat started there
 * (the free area) gets only the files its agent pointed at, not the whole home folder.
 */
function rootsOf(dirs) {
  const out = new Set();
  for (const d of dirs || []) {
    if (typeof d !== 'string' || !d) { continue; }
    const r = real(d);
    if (!r || r === path.parse(r).root || r === real(HOME)) { continue; }
    out.add(r);
  }
  return [...out];
}

/**
 * Whether the phone may read a file, and its real path.
 * @param {string} file An absolute path.
 * @param {{roots: string[], mentioned?: () => Iterable<string>, deny?: string[]}} rules `roots`
 *   from rootsOf; `mentioned` the files the chat's agent pointed at (asked only when the file is
 *   outside the roots); `deny` more folders never served.
 * @returns {{ok: true, real: string, size: number, mtime: number} | {ok: false, why: 'bad'|'denied'|'missing'|'outside'|'notFile'}}
 */
function check(file, rules) {
  if (typeof file !== 'string' || !file || file.includes('\u0000') || !path.isAbsolute(file)) { return { ok: false, why: 'bad' }; }
  const deny = rules.deny || [];
  if (denied(file, deny)) { return { ok: false, why: 'denied' }; }
  const r = real(file);
  if (!r) { return { ok: false, why: 'missing' }; }
  if (denied(r, deny)) { return { ok: false, why: 'denied' }; }
  let st;
  try { st = fs.statSync(r); } catch { return { ok: false, why: 'missing' }; }
  if (!st.isFile()) { return { ok: false, why: 'notFile' }; }
  let ok = (rules.roots || []).some((root) => inside(r, root));
  if (!ok && rules.mentioned) {
    for (const m of rules.mentioned()) {
      if (typeof m === 'string' && path.isAbsolute(m) && (m === file || m === r || real(m) === r)) { ok = true; break; }
    }
  }
  return ok ? { ok: true, real: r, size: st.size, mtime: st.mtimeMs } : { ok: false, why: 'outside' };
}

/**
 * Reads a file the phone may see (after `check`), as the phone shows it: text and Markdown cut
 * at TEXT_MAX, tables as rows, images and PDFs as base64 (sent in chunks by the hub).
 * @param {string} file The real path from `check`.
 * @param {(file: string) => object} [readTable] tables.js's reader (the window has it).
 */
function read(file, readTable) {
  const st = fs.statSync(file);
  const kind = kindOf(file);
  const base = { kind, name: path.basename(file), size: st.size, mtime: st.mtimeMs };
  if (kind === 'image' || kind === 'pdf') {
    if (st.size > MEDIA_MAX) { return { ...base, kind: 'tooBig', limit: MEDIA_MAX }; }
    return { ...base, mime: kind === 'pdf' ? 'application/pdf' : IMAGES[path.extname(file).toLowerCase()], data: fs.readFileSync(file).toString('base64') };
  }
  if (kind === 'table') {
    if (st.size > TABLE_MAX) { return { ...base, kind: 'tooBig', limit: TABLE_MAX }; }
    if (readTable) { return { ...base, table: readTable(file) }; }
  }
  // Text: only the first TEXT_MAX bytes are read, and a cut line at the end is dropped.
  const fd = fs.openSync(file, 'r');
  let buf;
  try {
    buf = Buffer.alloc(Math.min(st.size, TEXT_MAX));
    fs.readSync(fd, buf, 0, buf.length, 0);
  } finally { fs.closeSync(fd); }
  if (buf.includes(0)) { return { ...base, kind: 'binary' }; }
  let text = buf.toString('utf8');
  const cut = st.size > TEXT_MAX;
  if (cut) { text = text.slice(0, Math.max(text.lastIndexOf('\n'), 0) || text.length); }
  return { ...base, kind: kind === 'table' ? 'text' : kind, text, ...(cut ? { cut: { shown: Buffer.byteLength(text), total: st.size } } : {}) };
}

module.exports = { denied, check, read, rootsOf, kindOf, TEXT_MAX, TABLE_MAX, MEDIA_MAX, DENY_HOME };
