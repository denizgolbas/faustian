// A permission's headline in plain words (01-simdi.html: "Testleri çalıştırmak istiyor", and on the
// sheet "Testleri çalıştırsın mı?" with a one-line note such as "Yalnızca okur. Dosya
// değiştirmez."). Worked out on the phone from what the permission carries (session.js): the tool's
// kind (ACP `execute`, `read`, `edit`, `delete`, `fetch`, …), its title and the command. The rules
// are few and careful: a command is named only when every part of it is of that kind, and the
// note says "only reads" only for commands known not to write. Anything else keeps the generic
// headline.

/** What a permission does, as far as the phone can tell; '' when it cannot. */
export type PermKind = 'tests' | 'install' | 'read' | 'gitRead' | 'commit' | 'push' | 'network' | 'edit' | 'delete' | '';

export interface HeadlineWords {
  /** Şimdi's card: "Testleri çalıştırmak istiyor". */
  wants: Record<Exclude<PermKind, ''>, string>;
  /** The sheet's question: "Testleri çalıştırsın mı?". */
  ask: Record<Exclude<PermKind, ''>, string>;
  /** The note under the command: what it reads, writes or reaches. */
  note: { readOnly: string; install: string; push: string; network: string; delete: string };
}

export interface Headline {
  kind: PermKind;
  wants: string;
  ask: string;
  /** A one-line note, `safe` (green shield) or a caution; null when there is nothing sure to say. */
  note: { text: string; safe: boolean } | null;
}

// ---- Commands ----

/** Commands that only read: they print what is there and write nothing (with no redirection). */
const READERS = new Set(['ls', 'cat', 'head', 'tail', 'wc', 'pwd', 'grep', 'egrep', 'fgrep', 'rg', 'ag', 'tree', 'file', 'stat', 'du', 'df', 'which', 'whoami', 'date', 'uniq', 'cut', 'diff', 'basename', 'dirname', 'realpath', 'echo', 'printf', 'true', 'nl', 'less', 'more', 'uname', 'printenv', 'jq']);
/** `find` actions that change or write. */
const FIND_WRITES = /(^|\s)-(delete|exec|execdir|ok|okdir|fprint|fprint0|fprintf|fls)(\s|$)/;
/** git subcommands that only read the repository. */
const GIT_READS = new Set(['status', 'diff', 'log', 'show', 'blame', 'rev-parse', 'ls-files', 'shortlog', 'describe', 'reflog', 'grep', 'cat-file', 'merge-base', 'whatchanged']);
/** Commands that reach out over the network. */
const NETWORK = new Set(['curl', 'wget', 'ssh', 'scp', 'sftp', 'ping', 'dig', 'nslookup', 'host', 'http', 'https', 'nc', 'telnet', 'ftp']);
const PMS = new Set(['npm', 'yarn', 'pnpm', 'bun']);

/** The words of one simple command, after `VAR=x` settings; null when it has things the phone does not read (subshells, `$(…)`). */
function words(part: string): string[] | null {
  if (/[`]|\$\(|<\(|>\(/.test(part)) { return null; }
  const w = part.trim().split(/\s+/).filter(Boolean).map((x) => x.replace(/^['"]|['"]$/g, ''));
  while (w.length && /^[A-Za-z_][A-Za-z0-9_]*=/.test(w[0])) { w.shift(); }
  return w;
}

/** Whether a command writes through redirection (`> file`, `>> file`, `tee`); `2>&1` and `> /dev/null` do not. */
function redirects(cmd: string): boolean {
  const rest = cmd.replace(/\d?>&\d/g, '').replace(/\d?>>?\s*\/dev\/null/g, '');
  return />/.test(rest);
}

function isTest(w: string[]): boolean {
  const [a, b, c] = w;
  const base = (a || '').split('/').pop() || '';
  if (PMS.has(base)) {
    if (b === 'test' || b === 't') { return true; }
    if (b === 'run' && /^test(:|$)/.test(c || '')) { return true; }
    if (base === 'bun' && b === 'test') { return true; }
    return false;
  }
  if (base === 'npx' || base === 'bunx' || (base === 'pnpm' && b === 'exec') || (base === 'yarn' && b === 'exec')) {
    const tool = base === 'npx' || base === 'bunx' ? b : c;
    return /^(jest|vitest|mocha|ava|tap|playwright|cypress)$/.test(tool || '') && (tool !== 'playwright' || w.includes('test')) && (tool !== 'cypress' || w.includes('run'));
  }
  if (/^(jest|vitest|mocha|pytest|py\.test|phpunit|pest|rspec|tox|nox)$/.test(base)) { return true; }
  if (/^python3?$/.test(base) && b === '-m' && /^(pytest|unittest)$/.test(c || '')) { return true; }
  if (/^(go|cargo|dotnet|swift|mix|mvn|gradle|gradlew|deno|flutter|dart|zig)$/.test(base) && b === 'test') { return true; }
  if (base === 'php' && b === 'artisan' && c === 'test') { return true; }
  if (base === 'bundle' && b === 'exec' && /^(rspec|rake)$/.test(c || '') && (c === 'rspec' || w.includes('test') || w.includes('spec'))) { return true; }
  if ((base === 'make' || base === 'just') && /^(test|tests|check)$/.test(b || '')) { return true; }
  if (base === 'node' && b && /(^|\/)(test|tests|__tests__)\/|\.(test|spec)\.[cm]?[jt]s$/.test(b)) { return true; }
  return false;
}

function isInstall(w: string[]): boolean {
  const [a, b, c] = w;
  const base = (a || '').split('/').pop() || '';
  if (base === 'npm') { return /^(install|i|ci|add|update|up)$/.test(b || ''); }
  if (base === 'yarn') { return !b || /^(add|install|upgrade)$/.test(b); }
  if (base === 'pnpm' || base === 'bun') { return /^(add|install|i|update|up)$/.test(b || ''); }
  if (base === 'npx' && b === 'expo' && c === 'install') { return true; }
  if (/^pip3?$/.test(base) || base === 'uv' || base === 'pipx') { return b === 'install' || (base === 'uv' && (b === 'add' || (b === 'pip' && c === 'install') || b === 'sync')); }
  if (/^python3?$/.test(base) && b === '-m' && c === 'pip') { return w[3] === 'install'; }
  if (base === 'poetry') { return /^(add|install)$/.test(b || ''); }
  if (base === 'composer') { return /^(install|require|update)$/.test(b || ''); }
  if (base === 'bundle') { return !b || b === 'install' || b === 'add'; }
  if (base === 'gem' || base === 'brew' || base === 'pod') { return b === 'install'; }
  if (base === 'cargo') { return b === 'add' || b === 'install'; }
  if (base === 'go') { return b === 'get' || b === 'install'; }
  if (base === 'apt' || base === 'apt-get') { return b === 'install'; }
  return false;
}

function isRead(w: string[]): boolean {
  const base = (w[0] || '').split('/').pop() || '';
  if (base === 'find') { return !FIND_WRITES.test(w.join(' ')); }
  if (base === 'sed') { return w[1] === '-n' && !w.some((x) => /^-i/.test(x) || x === '--in-place'); }
  return READERS.has(base);
}

function gitKind(w: string[]): 'gitRead' | 'commit' | 'push' | '' {
  if ((w[0] || '').split('/').pop() !== 'git') { return ''; }
  // `git -C dir status`: skip git's own options before the subcommand.
  let i = 1;
  while (i < w.length && w[i].startsWith('-')) { i += w[i] === '-C' || w[i] === '-c' ? 2 : 1; }
  const sub = w[i] || '';
  const args = w.slice(i + 1);
  if (GIT_READS.has(sub)) { return 'gitRead'; }
  if (sub === 'branch' && args.every((x) => /^(-a|-r|-v|-vv|--list|--all|--remotes|--show-current)$/.test(x))) { return 'gitRead'; }
  if (sub === 'remote' && args.every((x) => x === '-v')) { return 'gitRead'; }
  if (sub === 'add' || sub === 'commit') { return 'commit'; }
  if (sub === 'push') { return 'push'; }
  return '';
}

/**
 * What a shell command does, part by part (`&&`, `;`, `||`, `|`): one kind when every part is of
 * it (moving with `cd` and reading are allowed alongside), else ''.
 */
export function commandKind(cmd: string): PermKind {
  const text = String(cmd || '').trim().replace(/^\$\s*/, '');
  if (!text || text.includes('\n')) { return ''; }
  const parts = text.split(/&&|\|\||;|\|/).map((x) => x.trim()).filter(Boolean);
  const kinds = new Set<string>();
  for (const part of parts) {
    const w = words(part);
    if (!w || !w.length) { return ''; }
    const base = w[0].split('/').pop() || '';
    if (base === 'sudo' || base === 'rm' || base === 'eval' || base === 'sh' || base === 'bash' || base === 'zsh') { return ''; }
    if (base === 'cd' || base === 'pushd' || base === 'popd') { continue; }
    const git = gitKind(w);
    const k = isTest(w) ? 'tests' : isInstall(w) ? 'install' : git || (NETWORK.has(base) ? 'network' : isRead(w) ? 'read' : '');
    if (!k) { return ''; }
    kinds.add(k);
  }
  const reading = redirects(text) ? null : 'read';
  // `git add … && git commit …` is a commit; reading next to something else is that thing.
  const main = [...kinds].filter((k) => k !== 'read' && !(k === 'gitRead' && kinds.size > 1));
  if (!main.length) { return kinds.size && reading ? (kinds.has('gitRead') ? 'gitRead' : 'read') : ''; }
  if (main.length > 1) { return ''; }
  // Writing to a file next to a test or a git command is something the headline would hide.
  if (!reading && main[0] !== 'network' && main[0] !== 'install') { return ''; }
  return main[0] as PermKind;
}

/** What a permission does, from its tool kind and its command. */
export function permKind(item: { [k: string]: unknown } | null | undefined, command: string): PermKind {
  const tool = String((item && item.toolKind) || '');
  if (command) {
    const k = commandKind(command);
    if (k) { return k; }
  }
  if (tool === 'read' || tool === 'search') { return 'read'; }
  if (tool === 'edit') { return 'edit'; }
  if (tool === 'delete') { return 'delete'; }
  if (tool === 'fetch') { return 'network'; }
  return '';
}

/** The headline, the sheet's question and its note; null for the generic one. */
export function headlineOf(item: { [k: string]: unknown } | null | undefined, command: string, w: HeadlineWords): Headline | null {
  const kind = permKind(item, command);
  if (!kind) { return null; }
  const note = kind === 'read' || kind === 'gitRead' ? { text: w.note.readOnly, safe: true }
    : kind === 'install' ? { text: w.note.install, safe: false }
    : kind === 'push' ? { text: w.note.push, safe: false }
    : kind === 'network' ? { text: w.note.network, safe: false }
    : kind === 'delete' ? { text: w.note.delete, safe: false }
    : null;
  return { kind, wants: w.wants[kind], ask: w.ask[kind], note };
}
