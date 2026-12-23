// VS Code's shortcuts and settings into Faustian (11-ilk-acilis, "VS Code · İçe al"): Faustian is a
// VS Code, so the user's keybindings.json and settings.json mean the same here. Only what Faustian
// does not have yet is added: Faustian's own settings and shortcuts are never changed, and the files
// it had are kept beside as .yedek first. Extensions are not installed (they come from another store).
const fs = require('fs');
const path = require('path');

/** Settings that are Faustian's look or window, not the user's habits: never taken over. */
const SKIP = new Set(['workbench.colorTheme', 'workbench.iconTheme', 'workbench.productIconTheme', 'window.titleBarStyle', 'workbench.preferredDarkColorTheme', 'workbench.preferredLightColorTheme', 'window.autoDetectColorScheme']);

/** VS Code's user folder on this computer: where keybindings.json and settings.json are. */
function userDirOf(home, platform = process.platform, env = process.env) {
  if (platform === 'darwin') { return path.join(home, 'Library', 'Application Support', 'Code', 'User'); }
  if (platform === 'win32') { return path.join(env.APPDATA || path.join(home, 'AppData', 'Roaming'), 'Code', 'User'); }
  return path.join(env.XDG_CONFIG_HOME || path.join(home, '.config'), 'Code', 'User');
}

/** JSON with comments and trailing commas (VS Code's own files): parsed, or null when it is not. */
function readJsonc(text) {
  if (text == null) { return undefined; }
  if (typeof text !== 'string') { return null; }
  let out = '';
  let i = 0;
  let str = false;
  while (i < text.length) {
    const c = text[i];
    if (str) {
      out += c;
      if (c === '\\') { out += text[i + 1] || ''; i += 2; continue; }
      if (c === '"') { str = false; }
      i++;
      continue;
    }
    if (c === '"') { str = true; out += c; i++; continue; }
    if (c === '/' && text[i + 1] === '/') { while (i < text.length && text[i] !== '\n') { i++; } continue; }
    if (c === '/' && text[i + 1] === '*') { const end = text.indexOf('*/', i + 2); i = end < 0 ? text.length : end + 2; continue; }
    out += c;
    i++;
  }
  out = out.replace(/,(\s*[}\]])/g, '$1');
  if (!out.trim()) { return undefined; }
  try { return JSON.parse(out); } catch { return null; }
}

const readFile = (f) => { try { return fs.readFileSync(f, 'utf8'); } catch { return null; } };

/**
 * What VS Code has on this computer: `null` when it has no user folder; else whether its shortcuts
 * and settings can be read, how many there are, and how many extensions it has.
 */
function findVsCode(home, platform, env) {
  const dir = userDirOf(home, platform, env);
  try { if (!fs.statSync(dir).isDirectory()) { return null; } } catch { return null; }
  const keys = readJsonc(readFile(path.join(dir, 'keybindings.json')));
  const settings = readJsonc(readFile(path.join(dir, 'settings.json')));
  let extensions = 0;
  try { extensions = fs.readdirSync(path.join(home, '.vscode', 'extensions'), { withFileTypes: true }).filter((e) => e.isDirectory() && !e.name.startsWith('.')).length; } catch { /* none */ }
  return {
    dir,
    keys: Array.isArray(keys) ? keys.length : 0,
    settings: settings && typeof settings === 'object' && !Array.isArray(settings) ? Object.keys(settings).filter((k) => !SKIP.has(k)).length : 0,
    extensions,
  };
}

const sameKey = (a, b) => a && b && a.key === b.key && a.command === b.command && (a.when || '') === (b.when || '');

/**
 * What an import would write: Faustian's settings with VS Code's added where Faustian has none, and
 * Faustian's shortcuts with VS Code's that it does not have. `null` when a file cannot be read.
 */
function plan(vs, mine) {
  const vSettings = vs.settings === undefined ? {} : vs.settings;
  const vKeys = vs.keys === undefined ? [] : vs.keys;
  const mSettings = mine.settings === undefined ? {} : mine.settings;
  const mKeys = mine.keys === undefined ? [] : mine.keys;
  if (!vSettings || typeof vSettings !== 'object' || Array.isArray(vSettings) || !Array.isArray(vKeys)) { return null; }
  if (!mSettings || typeof mSettings !== 'object' || Array.isArray(mSettings) || !Array.isArray(mKeys)) { return null; }
  const added = Object.keys(vSettings).filter((k) => !SKIP.has(k) && !Object.prototype.hasOwnProperty.call(mSettings, k));
  const settings = { ...mSettings };
  for (const k of added) { settings[k] = vSettings[k]; }
  const newKeys = vKeys.filter((k) => k && typeof k === 'object' && typeof k.key === 'string' && !mKeys.some((m) => sameKey(m, k)));
  return { settings, keys: [...mKeys, ...newKeys], addedSettings: added.length, addedKeys: newKeys.length };
}

/**
 * Imports from VS Code's user folder `from` into Faustian's `to`. `confirm(addedKeys, addedSettings)`
 * is asked before anything is written. Returns `{ ok, addedKeys, addedSettings }` or `{ ok: false, why }`.
 */
async function importInto(from, to, confirm) {
  const read = (dir, name) => readJsonc(readFile(path.join(dir, name)));
  const vs = { settings: read(from, 'settings.json'), keys: read(from, 'keybindings.json') };
  const mine = { settings: read(to, 'settings.json'), keys: read(to, 'keybindings.json') };
  const p = plan(vs, mine);
  if (!p) { return { ok: false, why: 'unreadable' }; }
  if (!p.addedKeys && !p.addedSettings) { return { ok: true, addedKeys: 0, addedSettings: 0 }; }
  if (!(await confirm(p.addedKeys, p.addedSettings))) { return { ok: false, why: 'declined' }; }
  fs.mkdirSync(to, { recursive: true });
  for (const [name, value, n] of [['settings.json', p.settings, p.addedSettings], ['keybindings.json', p.keys, p.addedKeys]]) {
    if (!n) { continue; }
    const file = path.join(to, name);
    if (fs.existsSync(file)) { fs.copyFileSync(file, `${file}.yedek`); }
    fs.writeFileSync(file, `${JSON.stringify(value, null, 2)}\n`);
  }
  return { ok: true, addedKeys: p.addedKeys, addedSettings: p.addedSettings };
}

module.exports = { userDirOf, readJsonc, findVsCode, plan, importInto, SKIP };
