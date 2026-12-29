// What the v2 copy leaves under ~/Library for its bundle id (macOS writes these by bundle id, whatever
// HOME the app was given), and the one place that may remove them: prepare.sh and bench.mjs both call
// this.
//
// It removes them only on a GitHub-hosted runner, whose HOME is the runner's own (`onRunner`). On any
// other machine, the owner's included, it removes nothing and only lists what is there: the owner's
// ~/Library is never touched. Each name must sit right under <home>/Library; a name that resolves
// anywhere else is refused, not removed.
//
//   node bench/v2/leftovers.mjs            removes (runner) or lists (anywhere else); exit 0
import fs from 'fs';
import os from 'os';
import path from 'path';

export const BUNDLE = 'dev.faustian.s12bench';
export const NAMES = [`Preferences/${BUNDLE}.plist`, `Saved Application State/${BUNDLE}.savedState`, `Caches/${BUNDLE}`,
  `HTTPStorages/${BUNDLE}`, `HTTPStorages/${BUNDLE}.binarycookies`, `WebKit/${BUNDLE}`];

/** True only on a GitHub-hosted runner (both variables are set by GitHub; nobody sets them by hand). */
export const onRunner = (env = process.env) => env.GITHUB_ACTIONS === 'true' && env.RUNNER_ENVIRONMENT === 'github-hosted';

/**
 * Removes the copy's leftovers under `home`/Library on a runner; elsewhere removes nothing.
 * Returns { removed, kept, refused } (paths).
 */
export function cleanLeftovers(home = os.homedir(), env = process.env) {
  const out = { removed: [], kept: [], refused: [] };
  if (!home || !path.isAbsolute(home)) { return out; }
  const lib = path.join(home, 'Library');
  let libReal;
  try { libReal = fs.realpathSync(lib); } catch { return out; }
  const remove = onRunner(env);
  for (const name of NAMES) {
    const p = path.join(lib, name);
    if (!fs.existsSync(p) && !isLink(p)) { continue; }
    // The parent folder must resolve inside <home>/Library: a linked Caches (or the like) that points
    // elsewhere is not followed. The name itself is removed as a link if it is one, never its target.
    let parent;
    try { parent = fs.realpathSync(path.dirname(p)); } catch { out.refused.push(p); continue; }
    if (!(parent === libReal || parent.startsWith(libReal + path.sep))) { out.refused.push(p); continue; }
    if (!remove) { out.kept.push(p); continue; }
    fs.rmSync(path.join(parent, path.basename(p)), { recursive: true, force: true });
    out.removed.push(p);
  }
  return out;
}

function isLink(p) { try { return fs.lstatSync(p).isSymbolicLink(); } catch { return false; } }

if ((process.argv[1] || '').endsWith('leftovers.mjs')) {
  const r = cleanLeftovers();
  for (const p of r.removed) { console.error(`leftovers: removed ${p}`); }
  for (const p of r.kept) { console.error(`leftovers: not on a GitHub runner, left in place: ${p}`); }
  for (const p of r.refused) { console.error(`leftovers: refused (not under ~/Library): ${p}`); }
}
