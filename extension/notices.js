// Things a process without a window has to tell the user. A job's runner is a process of its own: when
// Faustian 3 owns the data folder and a run that was still going ends, the runner writes nothing of the
// run into the folder (ownerguard.js) and has no window to say so. It leaves a line here; a window
// takes the lines at its next start and when it gets focus, shows them once, and they are gone.
//
// Where it lives: `~/.faustian/v2-notices.jsonl`. It is a file of Faustian 2's own that the Faustian 3
// inventory (migrate/v2-files.toml) does not list and Faustian 3 never reads or writes; the export names
// it as left out. Lines are small JSON objects; the file is owner-only and is kept to the last 50.
const fs = require('fs');
const os = require('os');
const path = require('path');
const crypto = require('crypto');

const NAME = 'v2-notices.jsonl';
const MAX = 50;
const file = (dataDir = path.join(os.homedir(), '.faustian')) => path.join(dataDir, NAME);

/** Adds a notice (`{kind, ...}`); never throws. Returns whether it was written. */
function add(entry, dataDir) {
  try {
    const target = file(dataDir);
    fs.mkdirSync(path.dirname(target), { recursive: true, mode: 0o700 });
    fs.appendFileSync(target, `${JSON.stringify({ at: new Date().toISOString(), ...entry })}\n`, { mode: 0o600 });
    return true;
  } catch { return false; }
}

/**
 * Takes the notices: the file is moved away first (one step, so of several windows exactly one gets
 * them), read, and deleted. Lines that are not JSON are dropped; at most the last 50 are given.
 * @returns {object[]}
 */
function take(dataDir) {
  const target = file(dataDir);
  const mine = `${target}.taken-${process.pid}-${crypto.randomBytes(3).toString('hex')}`;
  try { fs.renameSync(target, mine); } catch { return []; }
  let text = '';
  try { text = fs.readFileSync(mine, 'utf8'); } catch { /* unreadable: nothing to show */ }
  try { fs.unlinkSync(mine); } catch { /* ignore */ }
  const out = [];
  for (const line of text.split('\n')) {
    if (!line.trim()) { continue; }
    try { const e = JSON.parse(line); if (e && typeof e === 'object' && !Array.isArray(e)) { out.push(e); } } catch { /* a half line */ }
  }
  return out.slice(-MAX);
}

module.exports = { add, take, file, NAME, MAX };
