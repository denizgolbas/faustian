// Which releases the updater may offer or install. A running v2 never crosses to another major
// version on its own: a 3.x build from the same repository would otherwise be offered (and, on
// macOS, accepted, because the developer team matches). A release is let through to another major
// only when its notes carry the cutover marker, which a release makes on purpose.
// Everything here fails safe: a version that cannot be read is not offered.
const fs = require('fs');
const path = require('path');

/** The marker a release carries in its notes when it is the one v2 may move to a new major. */
const CUTOVER = '<!-- faustian-cutover -->';

/** The major number of a version such as `2.0.0-beta.21` or `v3.0.0`, or null when it is not one. */
function majorOf(version) {
  const found = /^v?(\d+)\.\d+\.\d+(?:[-+].*)?$/.exec(String(version || '').trim());
  return found ? Number(found[1]) : null;
}

/** Whether the release's notes carry the cutover marker. */
const isCutover = (release) => !!release && typeof release.body === 'string' && release.body.includes(CUTOVER);

/**
 * Whether a build running `current` may be offered `release`. Same major: yes. Another major: only
 * a cutover release. Either version unreadable: no.
 */
function allowed(release, current) {
  const mine = majorOf(current);
  const theirs = majorOf(release && release.tag_name);
  if (mine === null || theirs === null) { return false; }
  return mine === theirs || isCutover(release);
}

/** Throws unless `allowed`; for the places that install, as a second check behind the offer. */
function assertAllowed(release, current) {
  if (!allowed(release, current)) {
    throw new Error(`the release ${release && release.tag_name} is not an update for version ${current || '?'}: it is another major version`);
  }
}

/**
 * The version this install was built as (product.json beside the app's resources), or '' when it
 * cannot be read: then nothing is allowed.
 */
function installedVersion(appRoot) {
  try { return String(JSON.parse(fs.readFileSync(path.join(appRoot, 'product.json'), 'utf8')).faustianVersion || ''); } catch { return ''; }
}

module.exports = { CUTOVER, majorOf, isCutover, allowed, assertAllowed, installedVersion };
