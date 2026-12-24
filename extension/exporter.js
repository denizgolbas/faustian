// "Try Faustian 3": a consistent snapshot of Faustian's own files for the importer of Faustian 3
// (Preview). The copy is made into `~/.faustian/export/<time>/`, so the importer reads files that
// are not being written, and nothing of Faustian 2's own is changed.
//
// What goes in is a list (below), not "everything": only what the importer takes over. Left out on
// purpose: the agents' own folders (accounts/, which hold sign-ins), the hub's keys and paired
// phones (remote/), caches the importer rebuilds, the jobs' run folders (copied when a job is
// moved), everything that belongs to the machine (bin/, adapters/, browser/, devices/ but its state
// file), and older exports and backups. The tunnel token is not a file here: it is written, to
// `secrets.json`, only when the user agreed to it in the window. So is `mcp.json`: its servers' `env`
// and `headers` can carry keys, so it is a secret like the token and is copied only into that file;
// without the user's yes it is named in `leftOut` instead.
const fs = require('fs');
const path = require('path');
const crypto = require('crypto');

/** Names of the export's own files. */
const MANIFEST = 'export.json';
const SECRETS = 'secrets.json';

/**
 * What is copied, relative to the data folder. `file`: that file if it is there. `tree`: a folder
 * with everything in it except what `skip` names (matched on the path inside the folder).
 */
const INCLUDE = [
  { file: 'accounts.json' },
  { file: 'hidden.json' },
  { file: 'defaults.json' },
  { file: 'open-chats.json' },
  { file: 'projects.json' },
  { tree: 'logos' },
  { tree: 'usage', skip: /^usage\.db(-wal|-shm|-journal)?$/ },
  // The job files and their state, settings and history; the runs' folders and the alarm's files stay.
  { tree: 'jobs', skip: /^(runs\/|quota\.json$|tick\.log$|alarm|owners\.|.*\.tmp$)/ },
  { tree: 'projects' },
  { file: 'docker/state.json' },
  { file: 'devices/state.json' },
];

/**
 * What is left out on purpose, named in export.json so that nothing is missing silently. `path` is
 * relative to the data folder; `present` says whether this home has it.
 */
const LEFT_OUT = [
  { path: 'accounts/', why: 'the agents\' own folders: sign-ins and chat transcripts stay where they are and are referenced, never copied' },
  { path: 'remote/key.json', why: 'the hub\'s private key; Faustian 3 Preview makes its own' },
  { path: 'remote/devices.json', why: 'paired phones (tied to the hub key)' },
  { path: 'remote/machines.json', why: 'linked computers (tied to the hub key)' },
  { path: 'remote/clients.json', why: 'outside MCP clients (their tokens are hashed and cannot be reused)' },
  { path: 'remote/hub.log', why: 'a log of this computer\'s hub, not data' },
  { path: 'usage/usage.db', why: 'derived from the usage JSON lines; rebuilt, and unsafe to copy while in use' },
  { path: 'usage-cache.json', why: 'cache: limit readings go stale in minutes' },
  { path: 'chatflags.json', why: 'the stars and importance marks of chats: Faustian 3\'s file inventory does not list this file yet, so it is not carried over by this export' },
  { path: 'mcp-always.json', why: 'folders always allowed for MCP: Faustian 3\'s file inventory does not list this file yet, so it is not carried over by this export' },
  { path: 'faustian.log', why: 'Faustian 2\'s own log (and faustian.log.old), not data' },
  { path: 'update.log', why: 'the updater\'s log, not data' },
  { path: 'chats.json', why: 'cache of the agents\' session lists; history comes from the agents' },
  { path: 'jobs/runs/', why: 'the jobs\' run records and transcripts; copied when a job is moved' },
  { path: 'jobs/quota.json', why: 'cache: usage readings' },
  { path: 'bin/', why: 'launchers and downloaded programs of this computer; made again' },
  { path: 'adapters/', why: 'installed agent adapters; installed again on demand' },
  { path: 'browser/', why: 'sign-in browser profiles: a profile can be open in one browser only' },
  { path: 'devices/shims/', why: 'PATH shims for this computer; made again' },
  { path: 'devices/runs/', why: 'simulator run logs: caches' },
  { path: 'devices/derived/', why: 'simulator build caches' },
  { path: 'devices/expo-go/', why: 'downloaded Expo Go builds: caches' },
  { path: 'devices/screenshots/', why: 'screenshots stay where they are' },
  { path: 'devices/recordings/', why: 'recordings stay where they are' },
  { path: 'worktrees/', why: 'git owns them; referenced in place' },
  { path: 'backups/', why: 'older backups and exports are not copied again' },
  { path: 'export/', why: 'earlier exports' },
];

const TOKEN_KEY = 'remote.namedTunnelToken';
const MCP_KEY = 'mcp.json';

/** mcp.json as the export holds it: the text, and what it parses to ('' and no value when there is none or it cannot be read). */
function readMcp(dataDir) {
  let text = '';
  try { text = fs.readFileSync(path.join(dataDir, 'mcp.json'), 'utf8'); } catch { return { text: '', value: null, error: '' }; }
  try { return { text, value: JSON.parse(text), error: '' }; } catch (error) { return { text: '', value: null, error: String(error.message || error).slice(0, 80) }; }
}

/** The time in a folder name: 2026-12-24T17-36-25Z (sorts by time, safe on every file system). */
const stamp = (date) => date.toISOString().replace(/\.\d+Z$/, 'Z').replace(/:/g, '-');

/** SHA-256 of a file, as hex, read as a stream. */
function hashFile(file) {
  return new Promise((resolve, reject) => {
    const hash = crypto.createHash('sha256');
    fs.createReadStream(file).on('error', reject).on('data', (d) => hash.update(d)).on('end', () => resolve(hash.digest('hex')));
  });
}

/** Every file of a folder (relative paths with `/`), symlinks and other odd things listed apart. */
function walk(root, prefix = '') {
  const found = { files: [], skipped: [] };
  let names = [];
  try { names = fs.readdirSync(path.join(root, prefix)).sort(); } catch { return found; }
  for (const name of names) {
    const rel = prefix ? `${prefix}/${name}` : name;
    let st;
    try { st = fs.lstatSync(path.join(root, rel)); } catch { continue; }
    if (st.isSymbolicLink()) { found.skipped.push({ path: rel, why: 'a link: not followed' }); } else if (st.isDirectory()) {
      const inner = walk(root, rel);
      found.files.push(...inner.files); found.skipped.push(...inner.skipped);
    } else if (st.isFile()) { found.files.push(rel); } else { found.skipped.push({ path: rel, why: 'not a plain file' }); }
  }
  return found;
}

/** The files to copy, as paths relative to the data folder, and the ones passed over with why. */
function plan(dataDir) {
  const files = [];
  const skipped = [];
  for (const rule of INCLUDE) {
    if (rule.file) {
      let st = null;
      try { st = fs.lstatSync(path.join(dataDir, rule.file)); } catch { /* not there */ }
      if (!st) { continue; }
      if (st.isFile()) { files.push(rule.file); } else { skipped.push({ path: rule.file, why: 'not a plain file' }); }
    } else {
      const base = path.join(dataDir, rule.tree);
      let st = null;
      try { st = fs.lstatSync(base); } catch { /* not there */ }
      if (!st) { continue; }
      if (!st.isDirectory()) { skipped.push({ path: rule.tree, why: 'not a folder' }); continue; }
      const inside = walk(base);
      for (const f of inside.files) { if (rule.skip && rule.skip.test(f)) { continue; } files.push(`${rule.tree}/${f}`); }
      for (const s of inside.skipped) { skipped.push({ path: `${rule.tree}/${s.path}`, why: s.why }); }
    }
  }
  return { files, skipped };
}

/**
 * Makes the export.
 * @param {{
 *   dataDir: string, version?: string, now?: Date,
 *   flush?: () => (void|Promise<void>),
 *   token?: () => (string|Promise<string>), consent?: (what: {token: boolean, mcp: boolean}) => (boolean|Promise<boolean>),
 * }} options `flush` writes `open-chats.json` now (it runs first). `token` gives the tunnel token
 *   ('' when none); `consent` asks the user, once, about the secrets there are (the token, mcp.json); it is not called when there are none.
 * @returns {Promise<{dir: string, files: number, bytes: number, secrets: 'included'|'declined'|'none', skipped: object[]}>}
 */
async function make({ dataDir, version = '', now = new Date(), flush, token, consent }) {
  if (flush) { await flush(); }
  const root = path.join(dataDir, 'export');
  fs.mkdirSync(root, { recursive: true, mode: 0o700 });
  // Never into a folder that is there, and never into one another export is making: the name is
  // claimed by creating `<name>.part` (it fails when it is there), so two exports in one second,
  // from the command and from the Link operation, get -2, -3… and do not share a folder.
  const name = stamp(now);
  const folderOf = (n) => path.join(root, n === 1 ? name : `${name}-${n}`);
  let n = 1;
  let dir = '';
  let work = '';
  for (; ; n++) {
    dir = folderOf(n);
    if (fs.existsSync(dir)) { continue; }
    work = `${dir}.part`;
    try { fs.mkdirSync(work, { mode: 0o700 }); } catch (error) { if (error && error.code === 'EEXIST') { continue; } throw error; }
    // A finished export may have taken the name between the look and the claim.
    if (!fs.existsSync(dir)) { break; }
    fs.rmSync(work, { recursive: true, force: true });
  }
  try {
    const { files, skipped } = plan(dataDir);
    const entries = [];
    let bytes = 0;
    for (const rel of files) {
      const from = path.join(dataDir, rel);
      const to = path.join(work, rel);
      fs.mkdirSync(path.dirname(to), { recursive: true, mode: 0o700 });
      fs.copyFileSync(from, to, fs.constants.COPYFILE_EXCL);
      fs.chmodSync(to, 0o600);
      const size = fs.statSync(to).size;
      bytes += size;
      entries.push({ path: rel, bytes: size, sha256: await hashFile(to) });
    }
    // The secrets: the tunnel token and mcp.json. The user is asked once, about what there is.
    let secrets = 'none';
    const inSecrets = [];
    const value = token ? String((await token()) || '') : '';
    const mcp = readMcp(dataDir);
    if (value || mcp.text) {
      if (consent && (await consent({ token: !!value, mcp: !!mcp.text })) === true) {
        const out = { v: 1 };
        if (value) { out[TOKEN_KEY] = value; inSecrets.push(TOKEN_KEY); }
        if (mcp.text) { out[MCP_KEY] = mcp.value; inSecrets.push(MCP_KEY); }
        fs.writeFileSync(path.join(work, SECRETS), JSON.stringify(out, null, 2) + '\n', { mode: 0o600 });
        fs.chmodSync(path.join(work, SECRETS), 0o600);
        secrets = 'included';
      } else { secrets = 'declined'; }
    }
    const leftOut = LEFT_OUT.map((l) => ({ ...l, present: fs.existsSync(path.join(dataDir, l.path)) }));
    // mcp.json is left out unless it went into secrets.json: said so, with the reason that applies.
    if (!inSecrets.includes(MCP_KEY)) {
      const why = mcp.error ? `could not be read as JSON (${mcp.error}); not exported`
        : 'its servers\' env and headers can carry keys: exported only into secrets.json after you say yes in the window, which was not given';
      leftOut.push({ path: 'mcp.json', why, present: fs.existsSync(path.join(dataDir, 'mcp.json')) });
    }
    const manifest = { v: 1, app: 'faustian2', version, createdAt: now.toISOString(), files: entries, skipped, leftOut, secrets, secretsIn: inSecrets };
    fs.writeFileSync(path.join(work, MANIFEST), JSON.stringify(manifest, null, 2) + '\n', { mode: 0o600 });
    // Moved into place whole; if another export took the name in the meantime, the next name is used.
    for (;;) {
      try { fs.renameSync(work, dir); break; } catch (error) {
        if (!fs.existsSync(dir) || !['ENOTEMPTY', 'EEXIST', 'EPERM', 'EISDIR'].includes(error && error.code)) { throw error; }
        do { n++; dir = folderOf(n); } while (fs.existsSync(dir));
      }
    }
    return { dir, files: entries.length, bytes, secrets, skipped };
  } catch (error) {
    fs.rmSync(work, { recursive: true, force: true });
    throw error;
  }
}

module.exports = { make, plan, INCLUDE, LEFT_OUT, MANIFEST, SECRETS, TOKEN_KEY, MCP_KEY, stamp };
