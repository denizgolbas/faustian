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

// What the snap's electron-launch sets for the editor's own GTK and graphics. The editor puts most
// of them back before starting the extension host, but not all (GDK_PIXBUF_MODULEDIR stays), and
// programs the agents start (a GTK app, an image tool) would load the snap's modules with it.
const SET_BY_SNAP = [
  'GDK_PIXBUF_MODULEDIR', 'GDK_PIXBUF_MODULE_FILE', 'GIO_MODULE_DIR', 'GSETTINGS_SCHEMA_DIR', 'GTK_PATH',
  'GTK_EXE_PREFIX', 'GTK_IM_MODULE_FILE', 'LOCPATH', 'LIBGL_DRIVERS_PATH', 'GBM_BACKENDS_PATH',
  'VK_ADD_DRIVER_FILES', '__EGL_VENDOR_LIBRARY_FILENAMES', 'SPA_PLUGIN_DIR', 'PIPEWIRE_CONFIG_NAME',
  'PIPEWIRE_MODULE_DIR', 'XDG_DATA_DIRS', 'XDG_CONFIG_DIRS',
];

/**
 * Gives this process (and so everything it starts: agents, the hub, tools) the user's environment
 * instead of the snap's: a value saved by electron-launch as <NAME>_VSCODE_SNAP_ORIG comes back,
 * and otherwise the parts that point into the snap's folders are dropped. Nothing outside a snap.
 */
function restoreEnv(env = process.env) {
  if (!inSnap()) { return; }
  const dirs = [process.env.SNAP, process.env.SNAP_USER_DATA, process.env.SNAP_USER_COMMON].filter(Boolean);
  const snaps = (part) => dirs.some((dir) => part === dir || part.startsWith(dir + '/'));
  for (const key of SET_BY_SNAP) {
    const saved = env[`${key}_VSCODE_SNAP_ORIG`];
    if (saved !== undefined) {
      if (saved) { env[key] = saved; } else { delete env[key]; }
      delete env[`${key}_VSCODE_SNAP_ORIG`];
      continue;
    }
    if (env[key] === undefined) { continue; }
    const kept = env[key].split(':').filter((part) => part && !snaps(part));
    if (kept.length) { env[key] = kept.join(':'); } else { delete env[key]; }
  }
}

module.exports = { inSnap, lasting, restoreEnv };
