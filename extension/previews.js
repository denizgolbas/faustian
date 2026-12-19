// Recent images and PDFs: what agents produced or what you just downloaded, ready to preview.
const fs = require('fs');
const os = require('os');
const path = require('path');

const HOME = os.homedir();
const KINDS = { '.png': 'image', '.jpg': 'image', '.jpeg': 'image', '.gif': 'image', '.webp': 'image', '.svg': 'image', '.pdf': 'pdf', '.xlsx': 'sheet', '.xlsm': 'sheet', '.csv': 'sheet' };
const SKIP = new Set(['node_modules', 'vendor', '.git', 'dist', 'build', '.cache', '.work', 'Library']);
const MAX_AGE = 14 * 86400000;

/** Directories scanned for previews: `[directory, label, depth]`. */
/**
 * @param {string[]} workspaceFolders
 * @param {boolean} [personal] Also the user's own Downloads and Desktop (left out when looking for
 *   what agents produce).
 * @param {boolean} [others] Also the agents' own scratch folders (left out for a phone, which sees
 *   only a chat's own folders).
 */
function roots(workspaceFolders, personal = true, others = true) {
  if (!others) { return workspaceFolders.map((f) => [f, path.basename(f), 4]); }
  const uid = typeof process.getuid === 'function' ? process.getuid() : '';
  // Claude Code keeps its scratch files in a per-user temp directory.
  const temp = process.platform === 'darwin' ? `/private/tmp/claude-${uid}` : path.join(os.tmpdir(), `claude-${uid}`);
  return [
    ...workspaceFolders.map((f) => [f, path.basename(f), 4]),
    [temp, 'Claude', 6],
    // Antigravity saves the images it generates next to each conversation.
    [path.join(HOME, '.gemini', 'antigravity-cli', 'brain'), 'Antigravity', 2],
    ...(personal ? [[path.join(HOME, 'Downloads'), 'Downloads', 1], [path.join(HOME, 'Desktop'), 'Desktop', 1]] : []),
  ];
}

/**
 * The newest images and PDFs of the last 14 days.
 * @returns {{file: string, name: string, kind: 'image'|'pdf', mtime: number, source: string}[]}
 */
function recentPreviews(workspaceFolders, limit = 60, personal = true, others = true) {
  const now = Date.now();
  const found = new Map();
  for (const [root, source, depth] of roots(workspaceFolders, personal, others)) {
    const walk = (dir, level) => {
      let entries = [];
      try { entries = fs.readdirSync(dir, { withFileTypes: true }); } catch { return; }
      for (const e of entries) {
        const full = path.join(dir, e.name);
        if (e.isDirectory()) {
          if (level < depth && !SKIP.has(e.name) && !e.name.startsWith('.')) { walk(full, level + 1); }
          continue;
        }
        const kind = KINDS[path.extname(e.name).toLowerCase()];
        if (!kind || found.has(full)) { continue; }
        let mtime = 0;
        try { mtime = fs.statSync(full).mtimeMs; } catch { continue; }
        if (now - mtime <= MAX_AGE) { found.set(full, { file: full, name: e.name, kind, mtime, source }); }
      }
    };
    walk(root, 0);
  }
  return [...found.values()].sort((a, b) => b.mtime - a.mtime).slice(0, limit);
}

module.exports = { recentPreviews, roots };
