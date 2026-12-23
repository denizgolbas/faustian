// The git a project needs: worktrees and branches for items, the facts of a branch (files changed,
// commits) for review, and committing the project's own files when the user asks. Faustian never
// commits by itself.
const fs = require('fs');
const path = require('path');
const { execFile } = require('child_process');
const { samePath } = require('../platform');

/** Runs git in `cwd`; resolves with `{ code, stdout, stderr }`, never rejects. */
function git(cwd, args, { input, timeout = 60000 } = {}) {
  return new Promise((resolve) => {
    const child = execFile('git', args, { cwd, timeout, maxBuffer: 32 * 1024 * 1024, env: { ...process.env, GIT_TERMINAL_PROMPT: '0', LC_ALL: 'C' }, windowsHide: true }, (err, stdout, stderr) => {
      resolve({ code: err ? (typeof err.code === 'number' ? err.code : 1) : 0, stdout: String(stdout || ''), stderr: String(stderr || '') });
    });
    if (input !== undefined) { child.stdin.end(input); }
  });
}

async function ok(cwd, args) {
  const r = await git(cwd, args);
  if (r.code) { throw new Error(`git ${args[0]}: ${(r.stderr || r.stdout).trim().split('\n').pop()}`); }
  return r.stdout;
}

const isRepo = async (cwd) => (await git(cwd, ['rev-parse', '--is-inside-work-tree'])).stdout.trim() === 'true';
const currentBranch = async (cwd) => (await git(cwd, ['symbolic-ref', '--quiet', '--short', 'HEAD'])).stdout.trim();
const refExists = async (cwd, ref) => !(await git(cwd, ['rev-parse', '--verify', '--quiet', `${ref}^{commit}`])).code;

/** "login-page" from "Login Page!": ASCII, Turkish letters folded, at most 30 characters. */
function slug(title) {
  const folded = String(title || '').toLowerCase()
    .replace(/[çÇ]/g, 'c').replace(/[ğĞ]/g, 'g').replace(/[ıİ]/g, 'i').replace(/[öÖ]/g, 'o').replace(/[şŞ]/g, 's').replace(/[üÜ]/g, 'u')
    .normalize('NFKD').replace(/[̀-ͯ]/g, '');
  return folded.replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, '').slice(0, 30).replace(/-+$/, '') || 'item';
}

const branchName = (item) => `faustian/${slug(item.title)}-${item.id}`;

/** Keeps a folder under `.faustian/` out of git, as attachments are. */
function ignoreAll(dir) {
  fs.mkdirSync(dir, { recursive: true });
  const file = path.join(dir, '.gitignore');
  if (!fs.existsSync(file)) { fs.writeFileSync(file, '*\n'); }
}

/**
 * The item's worktree at `<home>/.faustian/worktrees/<id>` on `branch`, made from `base` when the
 * branch is new. An existing worktree or branch is reused.
 * @returns {Promise<{worktree: string, branch: string, base: string, reused: boolean}>}
 */
async function ensureWorktree(home, id, branch, base) {
  const root = path.join(home, '.faustian', 'worktrees');
  ignoreAll(root);
  const worktree = path.join(root, id);
  const list = await ok(home, ['worktree', 'list', '--porcelain']);
  // git lists real paths, and the home folder may be reached through a link (/var is /private/var on
  // macOS); on Windows it writes C:/Users/… where Node writes C:\Users\…, in either case, and long
  // names where a path may hold short ones (C:\Users\RUNNER~1): the native realpath expands those.
  const real = (p) => { try { return fs.realpathSync.native(p); } catch { return path.resolve(p); } };
  const there = list.split('\n\n').map((block) => ({
    path: (/^worktree (.*)$/m.exec(block) || [])[1],
    branch: ((/^branch refs\/heads\/(.*)$/m.exec(block) || [])[1]) || '',
  })).find((w) => w.path && samePath(real(w.path), real(worktree)));
  if (there && fs.existsSync(worktree)) { return { worktree, branch: there.branch || branch, base, reused: true }; }
  if (there) { await git(home, ['worktree', 'prune']); }
  if (await refExists(home, `refs/heads/${branch}`)) {
    await ok(home, ['worktree', 'add', worktree, branch]);
    return { worktree, branch, base, reused: true };
  }
  if (!(await refExists(home, base))) { throw new Error(`the base branch ${base} does not exist`); }
  await ok(home, ['worktree', 'add', '-b', branch, worktree, base]);
  return { worktree, branch, base, reused: false };
}

/** Files changed on `branch` since it left `base`: `[{ status, path, from? }]`. */
async function changedFiles(home, base, branch) {
  const r = await git(home, ['diff', '--name-status', '-M', `${base}...${branch}`]);
  if (r.code) { return null; }
  return r.stdout.split('\n').filter(Boolean).map((line) => {
    const parts = line.split('\t');
    const status = parts[0][0];
    return status === 'R' || status === 'C' ? { status, from: parts[1], path: parts[2] } : { status, path: parts[1] };
  });
}

/** Commits on `branch` that are not on `base`, newest first: `[{ hash, subject, author, date }]`. */
async function commits(home, base, branch) {
  const r = await git(home, ['log', '--format=%H%x1f%s%x1f%an%x1f%aI', `${base}..${branch}`]);
  if (r.code) { return null; }
  return r.stdout.split('\n').filter(Boolean).map((line) => { const [hash, subject, author, date] = line.split('\x1f'); return { hash, subject, author, date }; });
}

/** A file's text at `ref`, or '' when it is not there. */
async function show(home, ref, file) {
  const r = await git(home, ['show', `${ref}:${file}`]);
  return r.code ? '' : r.stdout;
}

/** The whole branch as one unified diff. */
async function branchDiff(home, base, branch) {
  const r = await git(home, ['diff', '-M', `${base}...${branch}`]);
  return r.code ? '' : r.stdout;
}

/**
 * A unified diff (git diff base...branch) as files of numbered lines, cut to size:
 * `[{ path, from, status, add, del, lines: [{ m: ' '|'+'|'-'|'@', n, t }], more }]`.
 */
function parseDiff(text, maxFiles = 30, maxLines = 300) {
  const clip = (v, n) => String(v == null ? '' : v).slice(0, n);
  const files = [];
  let f = null;
  let n = 0;
  for (const line of String(text || '').split('\n')) {
    if (line.startsWith('diff --git ')) {
      const m = / b\/(.+)$/.exec(line);
      f = { path: m ? m[1] : '', from: '', status: 'M', add: 0, del: 0, lines: [], more: 0 };
      files.push(f);
      continue;
    }
    if (!f) { continue; }
    if (line.startsWith('new file')) { f.status = 'A'; continue; }
    if (line.startsWith('deleted file')) { f.status = 'D'; continue; }
    if (line.startsWith('rename from ')) { f.from = line.slice(12); f.status = 'R'; continue; }
    if (line.startsWith('+++ ') || line.startsWith('--- ') || line.startsWith('index ') || line.startsWith('similarity') || line.startsWith('rename to') || line.startsWith('Binary')) { continue; }
    const h = /^@@ -\d+(?:,\d+)? \+(\d+)(?:,\d+)? @@(.*)$/.exec(line);
    const keep = (row) => { if (f.lines.length < maxLines) { f.lines.push(row); } else { f.more++; } };
    if (h) { n = Number(h[1]); keep({ m: '@', n: null, t: clip(h[2].trim(), 200) }); continue; }
    if (line.startsWith('+')) { f.add++; keep({ m: '+', n: n++, t: clip(line.slice(1), 400) }); continue; }
    if (line.startsWith('-')) { f.del++; keep({ m: '-', n: null, t: clip(line.slice(1), 400) }); continue; }
    if (line.startsWith(' ')) { keep({ m: ' ', n: n++, t: clip(line.slice(1), 400) }); }
  }
  return files.slice(0, maxFiles).map((x) => ({ ...x, path: clip(x.path, 300), from: clip(x.from, 300) }));
}

/** Paths under `rel` with changes in the working tree or index: `[{ code, path }]`. */
async function status(home, rel) {
  const r = await git(home, ['status', '--porcelain=v1', '-z', '--untracked-files=all', '--', rel]);
  if (r.code) { return []; }
  const out = [];
  const parts = r.stdout.split('\0');
  for (let i = 0; i < parts.length; i++) {
    const entry = parts[i];
    if (!entry) { continue; }
    const code = entry.slice(0, 2);
    out.push({ code, path: entry.slice(3) });
    if (code[0] === 'R' || code[0] === 'C') { i++; }
  }
  return out;
}

/** Commits only `rel` (other staged changes stay staged), with `message`. */
async function commitOnly(home, rel, message) {
  await ok(home, ['add', '-A', '--', rel]);
  const staged = await git(home, ['diff', '--cached', '--quiet', '--', rel]);
  if (!staged.code) { return false; }
  await ok(home, ['commit', '-m', message, '--only', '--', rel]);
  return true;
}

module.exports = { git, isRepo, currentBranch, refExists, slug, branchName, ignoreAll, ensureWorktree, changedFiles, commits, show, branchDiff, parseDiff, status, commitOnly };
