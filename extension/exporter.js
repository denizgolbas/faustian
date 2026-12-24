// "Try Faustian 3": a consistent snapshot of Faustian's own files for the importer of Faustian 3
// (Preview). The copy is made into `~/.faustian/export/<time>/`, so the importer reads files that
// are not being written, and nothing of Faustian 2's own is changed.
//
// What goes in is a list (below), not "everything": only what the importer takes over. Left out on
// purpose: the agents' own folders (accounts/, which hold sign-ins), the hub's keys and paired
// phones (remote/), caches the importer rebuilds, the jobs' run folders (copied when a job is
// moved), everything that belongs to the machine (bin/, adapters/, browser/, devices/ but its state
// file), and older exports and backups. The tunnel token is not a file here: it is written, to
// `secrets.json`, only when the user agreed to it in the window.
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
  { file: 'mcp.json' },
  { tree: 'logos' },
  { tree: 'usage', skip: /^usage\.db(-wal|-shm|-journal)?$/ },
  // The job files and their state, settings and history; the runs' folders and the alarm's files stay.
  { tree: 'jobs', skip: /^(runs\/|quota\.json$|tick\.log$|alarm|owners\.|.*\.tmp$)/ },
  { tree: 'projects' },
  { file: 'docker/state.json' },
  { file: 'devices/state.json' },
];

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
 *   token?: () => (string|Promise<string>), consent?: () => (boolean|Promise<boolean>),
 * }} options `flush` writes `open-chats.json` now (it runs first). `token` gives the tunnel token
 *   ('' when none); `consent` asks the user, and is called only when there is a token.
 * @returns {Promise<{dir: string, files: number, bytes: number, secrets: 'included'|'declined'|'none', skipped: object[]}>}
 */
async function make({ dataDir, version = '', now = new Date(), flush, token, consent }) {
  if (flush) { await flush(); }
  const root = path.join(dataDir, 'export');
  fs.mkdirSync(root, { recursive: true, mode: 0o700 });
  // Never into a folder that is there: two exports in one second get -2, -3…
  let name = stamp(now);
  let dir = path.join(root, name);
  for (let n = 2; fs.existsSync(dir); n++) { dir = path.join(root, `${name}-${n}`); }
  // Made under another name and renamed when whole: the importer never sees half an export.
  const work = `${dir}.part`;
  fs.mkdirSync(work, { recursive: true, mode: 0o700 });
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
    let secrets = 'none';
    const value = token ? String((await token()) || '') : '';
    if (value) {
      if (consent && (await consent()) === true) {
        fs.writeFileSync(path.join(work, SECRETS), JSON.stringify({ v: 1, 'remote.namedTunnelToken': value }, null, 2) + '\n', { mode: 0o600 });
        fs.chmodSync(path.join(work, SECRETS), 0o600);
        secrets = 'included';
      } else { secrets = 'declined'; }
    }
    const manifest = { v: 1, app: 'faustian2', version, createdAt: now.toISOString(), files: entries, skipped, secrets };
    fs.writeFileSync(path.join(work, MANIFEST), JSON.stringify(manifest, null, 2) + '\n', { mode: 0o600 });
    fs.renameSync(work, dir);
    return { dir, files: entries.length, bytes, secrets, skipped };
  } catch (error) {
    fs.rmSync(work, { recursive: true, force: true });
    throw error;
  }
}

module.exports = { make, plan, INCLUDE, MANIFEST, SECRETS, stamp };
