// Who owns the data folder (~/.faustian). Faustian 3, when it takes the folder over, writes
// `owner.json` there (`{ v: 1, app: 'faustian3', version, since, slots, rollback_snapshot }`) and
// holds `run/faustiand.lock` while its hub runs. A Faustian 2 that finds it must not start, replace
// or stop a hub, and must not run on files that were converted: it stands down and says so.
//
// This is only a reader, and it fails safe: a file that is there but cannot be read or understood
// is taken as "someone else owns this", never as "nobody does". The lock itself cannot be probed
// from here (it is an advisory lock held by another program), so its file being there is only
// noted; an owner.json of Faustian 3 is enough to stand down, held lock or not, because a v3 that
// is not running right now has still converted the files.
const fs = require('fs');
const path = require('path');

const FILE = 'owner.json';

/**
 * What owner.json says.
 * - `none`: no file (v2's own folder, or a v3 that never took it).
 * - `v2`: the file hands the folder back to Faustian 2 (`app: 'faustian2'`, written by a rollback).
 * - `v3`: Faustian 3 owns it.
 * - `unknown`: the file is there but unreadable, not JSON, not an object, or names another app.
 * `why` says what is wrong with an `unknown` one (for the user's notice): the read error's code, `not JSON`,
 * `not an object` or `names another app`.
 * @returns {{state: 'none'|'v2'|'v3'|'unknown', owner: object|null, lock: boolean, snapshot: string, why: string}}
 */
function read(dataDir) {
  const lock = fs.existsSync(path.join(dataDir, 'run', 'faustiand.lock'));
  let text;
  try { text = fs.readFileSync(path.join(dataDir, FILE), 'utf8'); } catch (error) {
    const gone = error && error.code === 'ENOENT';
    return { state: gone ? 'none' : 'unknown', owner: null, lock, snapshot: '', why: gone ? '' : String((error && error.code) || 'cannot be read') };
  }
  let owner = null;
  let bad = 'not JSON';
  try { owner = JSON.parse(text); bad = 'not an object'; } catch { /* not JSON */ }
  if (!owner || typeof owner !== 'object' || Array.isArray(owner)) { return { state: 'unknown', owner: null, lock, snapshot: '', why: bad }; }
  const state = owner.app === 'faustian3' ? 'v3' : owner.app === 'faustian2' ? 'v2' : 'unknown';
  const snapshot = typeof owner.rollback_snapshot === 'string' ? owner.rollback_snapshot : '';
  return { state, owner, lock, snapshot, why: state === 'unknown' ? 'names another app' : '' };
}

/** Whether Faustian 2 must leave the hub and the data alone. */
const standsDown = (found) => found.state === 'v3' || found.state === 'unknown';

/**
 * The folder of the snapshot Faustian 3 made before it took over, if it names one that is inside the
 * data folder (`backups/pre-v3-…/`) and is there; else ''.
 */
function snapshotDir(dataDir, found) {
  if (!found.snapshot) { return ''; }
  const dir = path.resolve(dataDir, found.snapshot);
  const inside = dir.startsWith(path.resolve(dataDir) + path.sep);
  return inside && fs.existsSync(dir) ? dir : '';
}

module.exports = { read, standsDown, snapshotDir, FILE };
