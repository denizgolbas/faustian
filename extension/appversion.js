// The version of Faustian itself, as `faustian --version` and the Computers page show it.
// In the app, the build writes it into product.json, two folders above this extension
// (app/extensions/faustian); a copy outside the app falls back to the extension's own version.
const fs = require('fs');
const path = require('path');

/**
 * @param {string} [here] The extension's folder (for tests).
 * @returns {string}
 */
function appVersion(here = __dirname) {
  try {
    const p = JSON.parse(fs.readFileSync(path.join(here, '..', '..', 'product.json'), 'utf8'));
    if (p.faustianVersion) { return String(p.faustianVersion); }
  } catch { /* not in the app */ }
  try { return String(JSON.parse(fs.readFileSync(path.join(here, 'package.json'), 'utf8')).version || ''); } catch { return ''; }
}

module.exports = { appVersion };
