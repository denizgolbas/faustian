// Faustian installed as a snap (the Snap Store, the Ubuntu App Center). snapd updates the snap by
// itself and puts the `faustian` command on PATH (/snap/bin), so the release notice and the command
// installer stand down there. A snap lives in a folder per revision (/snap/faustian/12), which goes
// away a few updates later, so paths written into files that outlive this run go through the
// snap's `current` link instead.
const fs = require('fs');
const path = require('path');

const real = (file) => { try { return fs.realpathSync(file); } catch { return null; } };

/**
 * The snap's folder when this Faustian runs from one, else null. SNAP alone is not enough: it is
 * also set for programs started from inside another snap, so this file must be in that folder.
 */
function root() {
  const snap = process.env.SNAP && real(process.env.SNAP);
  const here = real(__dirname);
  return snap && here && here.startsWith(snap + path.sep) ? snap : null;
}

const inSnap = () => root() !== null;

/** A path inside the snap, through /snap/<name>/current so it outlives this revision; others as they are. */
function lasting(file) {
  const snap = root();
  const full = snap && real(file);
  if (!full || !full.startsWith(snap + path.sep)) { return file; }
  return path.join(path.dirname(snap), 'current', path.relative(snap, full));
}

module.exports = { inSnap, lasting };
