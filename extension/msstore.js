// Faustian from the Microsoft Store: an MSIX package (build/windows/msix.ps1, which alone sets
// `faustianStore` in product.json). The Store updates it, so Faustian's own updater and the
// "Install 'faustian' Command" stand down there. Each version is installed in a folder of its own
// under C:\Program Files\WindowsApps that goes away with the next update, so files that outlive
// this run (the jobs' alarm clock, the MCP command for outside clients) start Faustian through its
// app execution alias instead, %LOCALAPPDATA%\Microsoft\WindowsApps\faustian.exe, which Windows
// keeps pointing at the installed version. The alias runs bin\faustian.exe in the package, which
// hands everything to cli/launch.js. See build/windows/STORE.md.
const fs = require('fs');
const path = require('path');

/** The alias as a batch file writes it: expanded when it runs, so it follows the user's profile. */
const ALIAS = '%LOCALAPPDATA%\\Microsoft\\WindowsApps\\faustian.exe';

/**
 * Whether this Faustian is the Store build. product.json is two folders above the extension
 * (resources/app/extensions/faustian), as appversion.js reads it.
 * @param {string} [here] The extension's folder (for tests).
 */
function inStore(here = __dirname) {
  try { return JSON.parse(fs.readFileSync(path.join(here, '..', '..', 'product.json'), 'utf8')).faustianStore === 'microsoft'; } catch { return false; }
}

/**
 * Batch-file lines that run one of launch.js's entries (`__jobs-tick`, `__mcp-server`) with the
 * file's own arguments: through the alias when it is there, else this build directly (until the
 * next update, or when the user turned the alias off in Settings). `missing` are the lines for
 * when neither is there (the app was uninstalled), `failed` the lines after the direct way (an
 * uninstalled package's folder can stay a while after its alias went, and refuse to run).
 * @param {string} entry The launch.js entry.
 * @param {string} exe This build's Faustian.exe.
 * @param {string} script The script the entry runs, for the direct way.
 * @param {string[]} missing
 * @param {string[]} [failed]
 */
function cmdLines(entry, exe, script, missing, failed = []) {
  return [
    `if not exist "${ALIAS}" goto direct`,
    `"${ALIAS}" ${entry} %*`,
    'exit /b %ERRORLEVEL%',
    ':direct',
    `if exist "${exe}" goto run`,
    ...missing,
    ':run',
    'set ELECTRON_RUN_AS_NODE=1',
    `"${exe}" "${script}" %*`,
    ...failed,
  ];
}

module.exports = { ALIAS, inStore, cmdLines };
