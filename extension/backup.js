// Backups of Faustian's own data as one zip file: the token log and chat topics, the account cards
// (names, colours, folders), the hidden default accounts and the user's logos. Sign-ins are not
// included. Restoring merges into what is there: nothing present is removed or overwritten.
const fs = require('fs');
const path = require('path');
const { zip, unzip } = require('./xlsx');

/** The files a backup may hold, by their name inside it; anything else in a zip is ignored. */
const ALLOWED = [/^usage\/\d{4}-\d{2}\.jsonl$/, /^usage\/chats\.jsonl$/, /^accounts\.json$/, /^hidden\.json$/, /^logos\/[\w.-]+\.(svg|png|webp|jpg)$/];
const allowed = (name) => ALLOWED.some((re) => re.test(name));

/**
 * The backup of a Faustian data folder as zip bytes.
 * @param {string} dataDir ~/.faustian
 * @param {object} info Written into the backup's manifest (version and the like).
 */
function make(dataDir, info) {
  const files = [];
  const add = (name) => {
    const file = path.join(dataDir, name);
    try { if (fs.statSync(file).isFile()) { files.push({ name, data: fs.readFileSync(file) }); } } catch { /* not there */ }
  };
  add('accounts.json');
  add('hidden.json');
  for (const dir of ['usage', 'logos']) {
    let names = [];
    try { names = fs.readdirSync(path.join(dataDir, dir)); } catch { /* none */ }
    for (const n of names) { if (allowed(`${dir}/${n}`)) { add(`${dir}/${n}`); } }
  }
  const turns = files.filter((f) => /^usage\/\d/.test(f.name)).reduce((n, f) => n + f.data.toString('utf8').split('\n').filter((l) => l.trim()).length, 0);
  const manifest = { app: 'faustian', kind: 'backup', format: 1, made: new Date().toISOString(), turns, files: files.map((f) => f.name), ...info };
  return { bytes: zip([{ name: 'manifest.json', data: JSON.stringify(manifest, null, 2) }, ...files]), manifest };
}

/** Lines of a JSON-lines text, without empty ones. */
const linesOf = (buf) => buf.toString('utf8').split('\n').filter((l) => l.trim());

/** Writes a file through a temporary one, so a crash cannot leave it half written. */
function writeSafely(file, data) {
  fs.mkdirSync(path.dirname(file), { recursive: true, mode: 0o700 });
  const tmp = `${file}.restore-${process.pid}`;
  fs.writeFileSync(tmp, data, { mode: 0o600 });
  fs.renameSync(tmp, file);
}

/**
 * Merges a backup into a Faustian data folder. With `dryRun` nothing is written and only the
 * counts are returned, for the confirmation.
 * @param {Buffer} bytes The backup file.
 * @param {string} dataDir ~/.faustian
 * @param {{dryRun?: boolean}} [opts]
 * @returns {{manifest: object, turns: number, chats: number, cards: number, logos: number}}
 */
function restore(bytes, dataDir, opts = {}) {
  const files = unzip(bytes);
  const manifestFile = files.find((f) => f.name === 'manifest.json');
  let manifest = null;
  try { manifest = manifestFile && JSON.parse(manifestFile.data.toString('utf8')); } catch { /* checked below */ }
  if (!manifest || manifest.app !== 'faustian' || manifest.kind !== 'backup') { throw Object.assign(new Error('not a Faustian backup'), { notBackup: true }); }
  const result = { manifest, turns: 0, chats: 0, cards: 0, logos: 0 };
  for (const f of files) {
    if (!allowed(f.name)) { continue; }
    const target = path.join(dataDir, f.name);
    if (f.name.startsWith('usage/')) {
      // Log lines are kept once each; a month's lines are put back in time order.
      let current = [];
      try { current = linesOf(fs.readFileSync(target)); } catch { /* new file */ }
      const have = new Set(current);
      const fresh = [...new Set(linesOf(f.data))].filter((l) => !have.has(l));
      if (!fresh.length) { continue; }
      if (f.name === 'usage/chats.jsonl') { result.chats += fresh.length; } else { result.turns += fresh.length; }
      if (opts.dryRun) { continue; }
      const all = [...current, ...fresh];
      if (f.name !== 'usage/chats.jsonl') {
        const at = (l) => { try { return JSON.parse(l).at || ''; } catch { return ''; } };
        all.sort((a, b) => at(a).localeCompare(at(b)));
      }
      writeSafely(target, all.join('\n') + '\n');
    } else if (f.name === 'accounts.json') {
      // Cards that are not here are added; the ones here stay as they are.
      let current = [];
      try { current = JSON.parse(fs.readFileSync(target, 'utf8')); } catch { /* none yet */ }
      let saved = [];
      try { saved = JSON.parse(f.data.toString('utf8')); } catch { continue; }
      const added = (Array.isArray(saved) ? saved : []).filter((a) => a && a.id && a.tool && !current.some((c) => c.id === a.id));
      result.cards += added.length;
      if (added.length && !opts.dryRun) { writeSafely(target, JSON.stringify([...current, ...added], null, 2)); }
    } else if (f.name === 'hidden.json') {
      let current = [];
      try { current = JSON.parse(fs.readFileSync(target, 'utf8')); } catch { /* none yet */ }
      let saved = [];
      try { saved = JSON.parse(f.data.toString('utf8')); } catch { continue; }
      const merged = [...new Set([...current, ...(Array.isArray(saved) ? saved : [])])];
      if (merged.length !== current.length && !opts.dryRun) { writeSafely(target, JSON.stringify(merged)); }
    } else if (!fs.existsSync(target)) {
      result.logos += 1;
      if (!opts.dryRun) { writeSafely(target, f.data); }
    }
  }
  return result;
}

module.exports = { make, restore };
