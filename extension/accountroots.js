// Where Faustian may sign in to or delete an account's folder: only inside a folder it keeps for
// accounts. `~/.faustian/accounts` is v2's own; `~/.faustian-preview/accounts` is where the
// Faustian Preview keeps the cards it makes, and a card made there may be signed in to or removed
// from here too. A folder anywhere else (a tool's usual one, a path typed by hand) is never touched.
const os = require('os');
const path = require('path');

/** The folders accounts are kept in, each ending with a separator. */
const roots = (home = os.homedir()) => ['.faustian', '.faustian-preview'].map((dir) => path.resolve(home, dir, 'accounts') + path.sep);

/** Whether `directory` is inside one of the roots (a plain prefix of the cleaned-up path, so `..` cannot step out). */
function inRoots(directory, home = os.homedir(), platform = process.platform) {
  if (typeof directory !== 'string' || !path.isAbsolute(directory)) { return false; }
  const norm = (p) => (platform === 'win32' ? p.toLowerCase() : p);
  const clean = norm(path.resolve(directory));
  return roots(home).some((root) => clean.startsWith(norm(root)) && clean.length > root.length);
}

module.exports = { roots, inRoots };
