'use strict';
// A guard for scripts that write or delete under a HOME the caller passes in.
// A scratch HOME must be a directory the script made itself (mkdtemp) or one that sits under the system
// temp dir, and it must never be the real home, inside the real `.faustian`, or a folder that contains
// either of them. Every path is resolved through symlinks first.
const fs = require('fs');
const os = require('os');
const path = require('path');

/** realpath for a path that may not exist yet: resolve the nearest existing ancestor, keep the rest. */
function resolveAll(p) {
  let cur = path.resolve(p);
  const rest = [];
  for (;;) {
    try { return path.join(fs.realpathSync.native(cur), ...rest.reverse()); } catch { /* not there yet */ }
    const up = path.dirname(cur);
    if (up === cur) { return path.join(cur, ...rest.reverse()); }
    rest.push(path.basename(cur));
    cur = up;
  }
}

const norm = (p) => (process.platform === 'win32' ? p.toLowerCase() : p);
function within(child, parent) {
  const rel = path.relative(norm(parent), norm(child));
  return rel === '' || (!rel.startsWith('..') && !path.isAbsolute(rel));
}

/** The homes that must never be touched: from the environment and from the account database. */
function realHomes() {
  const list = [os.homedir(), process.env.HOME, process.env.USERPROFILE];
  try { list.push(os.userInfo().homedir); } catch { /* no account entry */ }
  return [...new Set(list.filter(Boolean).map(resolveAll))];
}
function tempRoots() {
  const list = [os.tmpdir()];
  if (process.platform !== 'win32') { list.push('/tmp'); }
  return [...new Set(list.map(resolveAll))];
}

/**
 * Returns the resolved scratch home, or throws. `opts.realHomes` and `opts.tempRoots` exist for the tests.
 */
function assertScratchHome(dir, opts = {}) {
  if (!dir) { throw new Error('refusing: no scratch HOME given'); }
  const homes = (opts.realHomes || realHomes()).map(resolveAll);
  const temps = (opts.tempRoots || tempRoots()).map(resolveAll);
  const target = resolveAll(dir);
  for (const h of homes) {
    const state = path.join(h, '.faustian');
    if (within(h, target)) { throw new Error(`refusing ${target}: it is or contains the real home`); }
    if (within(target, state)) { throw new Error(`refusing ${target}: it is inside the real .faustian`); }
  }
  // Under the system temp dir (strictly below it). On Windows the temp dir itself lives inside the profile,
  // which is why "inside the real home" is only refused for a path that is not under the temp dir.
  const underTemp = temps.some((t) => target !== t && within(target, t));
  if (!underTemp) { throw new Error(`refusing ${target}: not under the system temp dir (use makeScratchHome)`); }
  return target;
}

/** A fresh scratch HOME made by mkdtemp under the system temp dir. */
function makeScratchHome(prefix = 'nf7h-') {
  return assertScratchHome(fs.mkdtempSync(path.join(fs.realpathSync.native(os.tmpdir()), prefix)));
}

module.exports = { assertScratchHome, makeScratchHome, resolveAll };
