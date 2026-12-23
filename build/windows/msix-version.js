// Faustian's version as an MSIX package version: four numbers, each at most 65535, and the fourth
// is the Store's own (it must be 0). Faustian's versions are semver with a pre-release label
// (2.0.0-beta.4), which the package version cannot carry, and a Store update is offered only when
// the number grows. So the third number holds the patch and the pre-release together:
//
//   major.minor.(patch * 1000 + stage).0
//     stage   alpha.N → N        (1–299)
//             beta.N  → 300 + N  (1–299)
//             rc.N    → 600 + N  (1–299)
//             release → 999
//
//   2.0.0-beta.4 → 2.0.304.0    2.0.0-rc.1 → 2.0.601.0    2.0.0 → 2.0.999.0    2.0.1-beta.1 → 2.0.1301.0
//
// It grows in semver order, so every release published after another of a higher version maps
// higher (a stable 2.0.0 after 2.0.0-beta.9 too, which mapping beta.N to 2.0.N.0 would not allow).
// A release with a lower version than one already in the Store (as 0.2.0-alpha.1 came before
// 0.1.0-beta.20) cannot go to the Store: Partner Center refuses a package that is not newer.
// Usage: node msix-version.js <version>   (prints the package version, or fails)
'use strict';

const STAGES = { alpha: 0, beta: 300, rc: 600 };

/** @param {string} version e.g. "v2.0.0-beta.4" @returns {string} e.g. "2.0.304.0" */
function msixVersion(version) {
  const m = /^v?(\d+)\.(\d+)\.(\d+)(?:-([a-z]+)\.(\d+))?$/.exec(String(version || '').trim());
  if (!m) { throw new Error(`${version}: not a version the Store build knows (major.minor.patch, or with -alpha.N, -beta.N or -rc.N)`); }
  const [major, minor, patch] = [Number(m[1]), Number(m[2]), Number(m[3])];
  let stage = 999;
  if (m[4] !== undefined) {
    if (!(m[4] in STAGES)) { throw new Error(`${version}: the pre-release must be alpha, beta or rc`); }
    const n = Number(m[5]);
    if (n < 1 || n > 299) { throw new Error(`${version}: the pre-release number must be 1 to 299`); }
    stage = STAGES[m[4]] + n;
  }
  const build = patch * 1000 + stage;
  if (major > 65535 || minor > 65535 || build > 65535) { throw new Error(`${version}: too large for a package version (the patch can be at most 64)`); }
  if (major === 0 && minor === 0 && build === 0) { throw new Error(`${version}: a package version cannot be 0.0.0.0`); }
  return `${major}.${minor}.${build}.0`;
}

if (require.main === module) {
  try { process.stdout.write(msixVersion(process.argv[2]) + '\n'); } catch (err) { process.stderr.write(`msix-version: ${err.message}\n`); process.exit(1); }
}

module.exports = { msixVersion };
