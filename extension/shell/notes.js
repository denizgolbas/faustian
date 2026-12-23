// Notes and memory in the shell (docs/plans/redesign/16-notlar.html): the files agents read at the
// start of a session (CLAUDE.md, AGENTS.md, GEMINI.md), Claude's memory for the project, skills and
// commands; one of them open to read and edit; which tools and which open agents read it, and what it
// costs each session. A page of the shell (Shell.registerPage), opened from ⌘K or a project.
// The page names files only by the ids given here: a path never comes from the page.
const fs = require('fs');
const os = require('os');
const path = require('path');
const { execFileSync } = require('child_process');

const HOME = os.homedir();
const SKIP = new Set(['node_modules', 'vendor', '.git', '.trash', 'dist', 'build', '.work', 'out']);
const MAX_TEXT = 512 * 1024;
const RESCAN_MS = 5000;
const TOOL_NAMES = { claude: 'Claude', codex: 'Codex', gemini: 'Gemini', antigravity: 'Antigravity', grok: 'Grok', opencode: 'OpenCode', deepseek: 'DeepSeek' };
/**
 * Which tools read an instructions file by its name, on their own (their documented defaults).
 * Claude reads AGENTS.md only through CLAUDE.md (an @AGENTS.md line or a link).
 */
const READS = { 'CLAUDE.md': ['claude'], 'AGENTS.md': ['codex', 'opencode', 'antigravity'], 'GEMINI.md': ['gemini'] };
const MEMORY_TYPES = { user: 'us', feedback: 'fb', project: 'pj', reference: 'rf' };

const stat = (f) => { try { return fs.statSync(f); } catch { return null; } };
const lstat = (f) => { try { return fs.lstatSync(f); } catch { return null; } };
const read = (f) => { try { return fs.readFileSync(f, 'utf8'); } catch { return ''; } };
/** About how many tokens a text costs (four characters a token). */
const tokensOf = (text) => Math.round(String(text).length / 4);
/** Claude names a project's folder under projects/ after its path, every other character a dash. */
const claudeProjectDir = (dir) => dir.replace(/[^A-Za-z0-9]/g, '-');

/** `name`, `description` and `type` from a file's front matter. */
function frontMatter(text) {
  if (!text.startsWith('---')) { return {}; }
  const end = text.indexOf('\n---', 3);
  const block = text.slice(3, end > 0 ? end : Math.min(text.length, 900));
  const field = (key) => { const m = block.match(new RegExp(`^${key}:\\s*(.*)$`, 'm')); return m ? m[1].trim().replace(/^"(.*)"$/, '$1') : null; };
  return { name: field('name'), description: field('description'), type: field('type') };
}

/** Files named `name` under `dir`, below its top, at most `depth` levels down. */
function nested(dir, names, depth) {
  const out = [];
  const walk = (cur, level) => {
    let entries = [];
    try { entries = fs.readdirSync(cur, { withFileTypes: true }); } catch { return; }
    for (const e of entries) {
      if (e.isDirectory() && !e.name.startsWith('.') && !SKIP.has(e.name) && level < depth) { walk(path.join(cur, e.name), level + 1); }
      else if (level > 0 && e.isFile() && names.includes(e.name)) { out.push(path.join(cur, e.name)); }
    }
  };
  walk(dir, 0);
  return out.slice(0, 40);
}

/** The .md files right inside `dir` (or each sub-folder's `inner` file). */
function mdIn(dir, inner) {
  let entries = [];
  try { entries = fs.readdirSync(dir, { withFileTypes: true }); } catch { return []; }
  if (inner) { return entries.filter((e) => e.isDirectory()).map((e) => path.join(dir, e.name, inner)).filter((f) => stat(f)).slice(0, 100); }
  return entries.filter((e) => e.isFile() && e.name.endsWith('.md')).map((e) => path.join(dir, e.name)).slice(0, 200);
}

/**
 * Where `part` stands in `text`, when it is there exactly once (an edit whose new text is gone or
 * repeated cannot be told apart, so it is not undone); -1 otherwise. A whole file counts too.
 */
function located(text, part) {
  if (typeof part !== 'string' || !part) { return -1; }
  const at = text.indexOf(part);
  return at >= 0 && text.indexOf(part, at + 1) < 0 ? at : -1;
}

function git(dir, args) {
  try { return execFileSync('git', ['-C', dir, ...args], { encoding: 'utf8', timeout: 3000, stdio: ['ignore', 'pipe', 'ignore'] }); } catch { return null; }
}

class NotesPage {
  /**
   * @param {{ accounts: () => Array<{tool: string, directory?: string}>, chats: () => Array<{id: string, name: string, tool: string, toolName: string, account: string, color: string, cwd: string, startedAt: number|null, edits: Array<{path: string, time: number, added: number, call: string, oldText: string, newText: string, said?: string}>}>, folders: () => string[], ask: (prompt: string) => Promise<string|undefined>, openChat: (id: string) => void, refresh: () => void, log: (what: string, data?: object) => void }} deps
   */
  constructor(deps) {
    this.deps = deps;
    this.scope = 'project';
    /** id -> absolute path of every file listed now: the page names files only by these ids. */
    this.ids = new Map();
    this.selected = null;
    this.list = null;
    this.gitCache = new Map();
    /** Agents' edits the user kept (Tut) or undid: `<chat>:<tool call>`, not offered again. */
    this.kept = new Set();
  }

  /** The project shown: the first open folder, else the folder of the newest chat. */
  project() {
    const folders = this.deps.folders();
    if (folders.length) { return folders[0]; }
    const chat = this.deps.chats().filter((c) => c.cwd && c.cwd !== HOME).sort((a, b) => (b.startedAt || 0) - (a.startedAt || 0))[0];
    return chat ? chat.cwd : null;
  }

  /** Claude's folders: the default one and each Claude account's own. */
  claudeDirs() {
    const dirs = [path.join(HOME, '.claude')];
    for (const a of this.deps.accounts()) { if (a.tool === 'claude' && a.directory && !dirs.includes(a.directory)) { dirs.push(a.directory); } }
    return dirs.filter((d) => stat(d));
  }

  /** Builds the list of files for the scope shown; ids stay the same for the same file. */
  scan() {
    const P = this.scope === 'project' ? this.project() : null;
    const groups = [];
    const item = (file, o) => {
      let id = [...this.ids.entries()].find(([, f]) => f === file);
      id = id ? id[0] : `n${this.ids.size + 1}`;
      this.ids.set(id, file);
      return { id, ...o };
    };
    const instr = [];
    if (P) {
      for (const name of ['CLAUDE.md', 'AGENTS.md', 'GEMINI.md']) {
        const f = path.join(P, name);
        if (stat(f)) { instr.push(item(f, { name, kind: name === 'CLAUDE.md' ? 'claude' : name === 'AGENTS.md' ? 'agents' : 'gemini', x: '' })); }
      }
      for (const f of nested(P, ['CLAUDE.md', 'AGENTS.md', 'GEMINI.md'], 3)) { instr.push(item(f, { name: path.relative(P, f), kind: 'md', x: 'alt klasör' })); }
    } else {
      for (const d of this.claudeDirs()) { const f = path.join(d, 'CLAUDE.md'); if (stat(f)) { instr.push(item(f, { name: 'CLAUDE.md', kind: 'claude', x: d.replace(HOME, '~') })); } }
      for (const [dir, name, kind] of [['.codex', 'AGENTS.md', 'agents'], ['.gemini', 'GEMINI.md', 'gemini']]) { const f = path.join(HOME, dir, name); if (stat(f)) { instr.push(item(f, { name, kind, x: `~/${dir}` })); } }
    }
    groups.push({ id: 'instructions', label: 'Talimatlar', note: 'her oturumda okunur', items: instr });
    if (P) {
      const mem = [];
      for (const d of this.claudeDirs()) {
        const dir = path.join(d, 'projects', claudeProjectDir(P), 'memory');
        for (const f of mdIn(dir).sort((a, b) => (path.basename(a) === 'MEMORY.md' ? -1 : path.basename(b) === 'MEMORY.md' ? 1 : a.localeCompare(b)))) {
          const meta = frontMatter(read(f).slice(0, 900));
          mem.push(item(f, { name: path.basename(f), kind: 'memory', index: path.basename(f) === 'MEMORY.md', type: MEMORY_TYPES[meta.type] || null, x: meta.description ? meta.description.slice(0, 80) : '' }));
        }
      }
      groups.push({ id: 'memory', label: 'Claude hafızası', note: `${mem.filter((m) => !m.index).length} not`, items: mem });
    }
    const skills = [];
    const commands = [];
    const roots = [...(P ? [[path.join(P, '.claude'), 'proje']] : []), ...this.claudeDirs().map((d) => [d, 'genel'])];
    for (const [root, where] of roots) {
      for (const f of mdIn(path.join(root, 'skills'), 'SKILL.md')) {
        const meta = frontMatter(read(f).slice(0, 900));
        skills.push(item(f, { name: meta.name || path.basename(path.dirname(f)), kind: 'skill', x: where, description: (meta.description || '').slice(0, 200) }));
      }
      for (const f of mdIn(path.join(root, 'commands'))) { commands.push(item(f, { name: `/${path.basename(f, '.md')}`, kind: 'command', x: where })); }
    }
    groups.push({ id: 'skills', label: "Skill'ler", note: String(skills.length), items: skills });
    groups.push({ id: 'commands', label: 'Komutlar', note: String(commands.length), items: commands });
    this.list = { project: P, groups };
    this.scannedAt = Date.now();
    const all = groups.flatMap((g) => g.items);
    if (!this.selected || !all.some((i) => i.id === this.selected)) { this.selected = all.length ? all[0].id : null; }
    return this.list;
  }

  /** The tools this computer has accounts for, each once. */
  tools() { return [...new Set(this.deps.accounts().map((a) => a.tool))].filter((t) => TOOL_NAMES[t]); }

  /** Who reads the file: tool -> 'direct' | 'via AGENTS.md' | null. */
  readers(file, kind, text) {
    const base = path.basename(file);
    const out = {};
    const direct = kind === 'memory' || kind === 'skill' || kind === 'command' ? ['claude'] : READS[base] || [];
    for (const t of direct) { out[t] = 'direct'; }
    if (base === 'CLAUDE.md') {
      const agents = path.join(path.dirname(file), 'AGENTS.md');
      const link = lstat(file);
      let target = '';
      try { target = link && link.isSymbolicLink() ? path.basename(fs.readlinkSync(file)) : ''; } catch { /* gone */ }
      const imports = /^@AGENTS\.md\b/m.test(text) || target === 'AGENTS.md';
      if (imports && stat(agents)) { for (const t of READS['AGENTS.md']) { out[t] = out[t] || 'via'; } }
    }
    if (base === 'AGENTS.md') {
      const claude = path.join(path.dirname(file), 'CLAUDE.md');
      const link = lstat(claude);
      if (link && (link.isSymbolicLink() || /^@AGENTS\.md\b/m.test(read(claude)))) { out.claude = 'via'; }
    }
    return out;
  }

  /**
   * The open agents' edits of `file`: the newest one as the strip above the file (with whether it can
   * be undone: each of its new texts is in the file once), and the lines added by any of them that
   * are still in the file, by line number (1-based), the newest edit naming the line.
   */
  edits(file, text, chats) {
    const all = [];
    for (const c of chats) {
      for (const e of c.edits || []) { if (e.path === file) { all.push({ ...e, chat: c }); } }
    }
    all.sort((a, b) => (a.time || 0) - (b.time || 0));
    const marks = {};
    const lines = text.split('\n');
    for (const e of all) {
      const at = located(text, e.newText);
      if (at < 0) { continue; }
      const first = text.slice(0, at).split('\n').length - 1;
      const old = new Set(String(e.oldText || '').split('\n'));
      String(e.newText).split('\n').forEach((line, i) => { if (line.trim() && !old.has(line) && lines[first + i] === line) { marks[first + i + 1] = { name: e.chat.name, time: e.time || 0 }; } });
    }
    const last = all[all.length - 1];
    if (!last) { return { editedBy: null, marks: [] }; }
    const call = all.filter((e) => e.call === last.call && e.chat === last.chat);
    const kept = this.kept.has(`${last.chat.id}:${last.call}`);
    const undoable = call.every((e) => typeof e.oldText === 'string' && located(text, e.newText) >= 0);
    const editedBy = kept ? null : {
      chat: last.chat.id, name: last.chat.name, tool: last.chat.tool, color: last.chat.color, time: last.time, call: last.call,
      added: call.reduce((n, e) => n + e.added, 0), said: String(last.said || '').replace(/\s+/g, ' ').trim().slice(0, 80), undoable,
    };
    return { editedBy, marks: Object.entries(marks).slice(0, 400).map(([line, m]) => ({ line: Number(line), name: m.name, time: m.time })) };
  }

  /** Undoes an agent's edit of the open file: each of its new texts back to the old one. */
  undo(chatId, call) {
    const file = this.selected && this.ids.get(this.selected);
    if (!file) { return { ok: false }; }
    let text = read(file);
    const mine = [];
    for (const c of this.deps.chats()) { if (c.id === chatId) { for (const e of c.edits || []) { if (e.path === file && e.call === call) { mine.push(e); } } } }
    if (!mine.length) { return { ok: false, why: 'gone' }; }
    // Back to front, so an earlier diff's place is not moved by a later one.
    for (const e of mine.slice().reverse()) {
      const at = located(text, e.newText);
      if (at < 0 || typeof e.oldText !== 'string') { return { ok: false, why: 'changed' }; }
      text = text.slice(0, at) + e.oldText + text.slice(at + e.newText.length);
    }
    try { fs.writeFileSync(file, text); } catch (err) { this.deps.log('notes undo failed', { error: String(err.message || err) }); return { ok: false }; }
    this.kept.add(`${chatId}:${call}`);
    this.deps.log('notes agent edit undone', { file: path.basename(file), chat: chatId });
    return { ok: true };
  }

  gitInfo(file) {
    const st = stat(file);
    const key = `${file}:${st ? st.mtimeMs : 0}`;
    if (this.gitCache.has(key)) { return this.gitCache.get(key); }
    const dir = path.dirname(file);
    const tracked = git(dir, ['ls-files', '--error-unmatch', path.basename(file)]) != null;
    const log = tracked ? (git(dir, ['log', '-n', '30', '--format=%h%x09%ct%x09%an%x09%s', '--', path.basename(file)]) || '') : '';
    const history = log.split('\n').filter(Boolean).map((l) => { const [hash, ct, author, ...s] = l.split('\t'); return { hash, time: Number(ct) * 1000, author: String(author).slice(0, 40), subject: s.join('\t').slice(0, 120) }; });
    const info = { tracked, history };
    this.gitCache.set(key, info);
    if (this.gitCache.size > 200) { this.gitCache.delete(this.gitCache.keys().next().value); }
    return info;
  }

  /** The open file with what the page shows around it. */
  fileData() {
    const file = this.selected && this.ids.get(this.selected);
    if (!file) { return null; }
    const entry = this.list.groups.flatMap((g) => g.items).find((i) => i.id === this.selected) || {};
    const st = stat(file);
    const text = read(file);
    const P = this.list.project;
    const readers = this.readers(file, entry.kind, text);
    const tools = this.tools();
    const shownTools = [...new Set([...tools, ...Object.keys(readers).filter((t) => tools.includes(t))])].slice(0, 6)
      .map((t) => ({ tool: t, name: TOOL_NAMES[t], how: readers[t] === 'direct' ? 'doğrudan' : readers[t] === 'via' ? 'AGENTS.md' : 'okumaz' }));
    const inProject = (cwd) => !P || (cwd && (cwd === P || cwd.startsWith(P + path.sep)));
    const chats = this.deps.chats();
    const agents = chats.filter((c) => inProject(c.cwd)).slice(0, 8).map((c) => {
      const how = readers[c.tool];
      const state = !how ? 'no' : how === 'via' ? 'via' : st && c.startedAt && c.startedAt < st.mtimeMs ? 'old' : 'ok';
      return { id: c.id, name: c.name, tool: c.tool, color: c.color, sub: [c.toolName, c.account].filter(Boolean).join(' · '), startedAt: c.startedAt, state };
    });
    // The last change an open agent made to this file (one tool call, all its diffs of the file),
    // whether it can still be undone, and the lines agents added that are still there.
    const { editedBy, marks } = this.edits(file, text, chats);
    const g = this.gitInfo(file);
    const imports = [...text.matchAll(/^@([^\s]+)/gm)].map((m) => m[1]).slice(0, 6);
    // What enters every session: the instructions, the imported AGENTS.md, the skills' names and
    // descriptions and Claude's memory index.
    const cost = [];
    if (P || this.scope === 'general') {
      const instr = this.list.groups[0].items;
      const claude = instr.find((i) => i.kind === 'claude');
      const agentsMd = instr.find((i) => i.kind === 'agents');
      if (claude) { cost.push({ label: 'CLAUDE.md', tokens: tokensOf(read(this.ids.get(claude.id))), color: '--a-violet' }); }
      if (agentsMd) { cost.push({ label: 'AGENTS.md', tokens: tokensOf(read(this.ids.get(agentsMd.id))), color: '--a-teal' }); }
      const skills = (this.list.groups.find((x) => x.id === 'skills') || { items: [] }).items;
      if (skills.length) { cost.push({ label: 'skill adları', tokens: skills.reduce((n, s) => n + tokensOf(`${s.name}: ${s.description || ''}`), 0), color: '--a-amber' }); }
      const memIndex = ((this.list.groups.find((x) => x.id === 'memory') || { items: [] }).items).find((m) => m.index);
      if (memIndex) { cost.push({ label: 'MEMORY.md', tokens: tokensOf(read(this.ids.get(memIndex.id)).split('\n').slice(0, 200).join('\n')), color: '--a-pink' }); }
    }
    const rel = P && file.startsWith(P + path.sep) ? path.relative(P, path.dirname(file)) : path.dirname(file).replace(HOME, '~');
    return {
      id: this.selected, name: entry.name || path.basename(file), kind: entry.kind || 'md',
      crumb: [P ? path.basename(P) : 'Genel', rel === '' ? 'proje kökü' : rel].filter(Boolean),
      text: text.length > MAX_TEXT ? text.slice(0, MAX_TEXT) : text, tooBig: text.length > MAX_TEXT, mtime: st ? st.mtimeMs : 0,
      lines: text ? text.split('\n').length : 0, tokens: tokensOf(text), tracked: g.tracked, history: g.history, imports,
      tools: shownTools, agents, editedBy, marks, cost,
    };
  }

  data() {
    // Files come and go (an agent writes a memory note, a folder is opened): the list is read
    // again when its project changed, or when it is a few seconds old.
    const stale = !this.list || Date.now() - (this.scannedAt || 0) > RESCAN_MS || (this.scope === 'project' && this.project() !== this.list.project);
    if (stale) { this.scan(); }
    const P = this.list.project;
    const file = this.fileData();
    if (file && this.refused === file.id) { file.refused = true; }
    // The project scope's button is named (and usable) from the general scope too.
    const home = this.project();
    return { scope: this.scope, project: P ? path.basename(P) : null, home: home ? path.basename(home) : null, groups: this.list.groups, selected: this.selected, file };
  }

  async onMessage(m) {
    if (!m || typeof m !== 'object') { return; }
    if (m.op === 'scope' && (m.scope === 'project' || m.scope === 'general')) { this.scope = m.scope; this.selected = null; this.scan(); this.deps.refresh(); return; }
    if (m.op === 'open' && typeof m.id === 'string' && this.ids.has(m.id)) { this.selected = m.id; this.refused = null; this.deps.refresh(); return; }
    if (m.op === 'dropRefused') { this.refused = null; this.deps.refresh(); return; }
    if (m.op === 'rescan') { this.scan(); this.deps.refresh(); return; }
    if (m.op === 'openChat' && typeof m.chat === 'string') { this.deps.openChat(m.chat); return; }
    if (m.op === 'keep' && typeof m.chat === 'string' && typeof m.call === 'string') { this.kept.add(`${m.chat}:${m.call}`); this.deps.refresh(); return; }
    if (m.op === 'undo' && typeof m.chat === 'string' && typeof m.call === 'string' && typeof m.id === 'string' && m.id === this.selected) { const r = this.undo(m.chat, m.call); this.deps.refresh(); return r; }
    if (m.op === 'save' && typeof m.id === 'string' && this.ids.has(m.id) && typeof m.text === 'string' && m.text.length <= MAX_TEXT) {
      const file = this.ids.get(m.id);
      // The page may hold an older copy: a file changed meanwhile on disk is not overwritten.
      const st = stat(file);
      // Unless the user, told so, saves anyway (force).
      if (!m.force && st && Number.isFinite(m.mtime) && m.mtime && Math.abs(st.mtimeMs - m.mtime) > 1) { this.deps.log('notes save refused: changed on disk', { file: path.basename(file) }); this.refused = m.id; this.deps.refresh(); return { ok: false, why: 'changed' }; }
      this.refused = null;
      try { fs.writeFileSync(file, m.text); } catch (err) { this.deps.log('notes save failed', { error: String(err.message || err) }); return { ok: false }; }
      this.scan();
      this.deps.refresh();
      return { ok: true };
    }
    if (m.op === 'new' && ['note', 'skill', 'command'].includes(m.kind)) { await this.create(m.kind); }
  }

  /** A new memory note, skill or command, named by the user, in the project (or the general folder). */
  async create(kind) {
    const P = this.scope === 'project' ? this.project() : null;
    const what = { note: 'Notun adı', skill: "Skill'in adı", command: 'Komutun adı (/ olmadan)' }[kind];
    const name = await this.deps.ask(what);
    const slug = String(name || '').trim().toLocaleLowerCase('tr').replace(/[ı]/g, 'i').replace(/[ğ]/g, 'g').replace(/[ü]/g, 'u').replace(/[ş]/g, 's').replace(/[ö]/g, 'o').replace(/[ç]/g, 'c').replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '').slice(0, 60);
    if (!slug) { return; }
    const claude = P ? path.join(P, '.claude') : path.join(HOME, '.claude');
    let file;
    let body;
    if (kind === 'note') {
      if (!P) { return; }
      file = path.join(this.claudeDirs()[0] || path.join(HOME, '.claude'), 'projects', claudeProjectDir(P), 'memory', `${slug}.md`);
      body = `---\nname: ${name.trim()}\ndescription: \ntype: project\n---\n\n`;
    } else if (kind === 'skill') {
      file = path.join(claude, 'skills', slug, 'SKILL.md');
      body = `---\nname: ${slug}\ndescription: \n---\n\n# ${name.trim()}\n\n`;
    } else {
      file = path.join(claude, 'commands', `${slug}.md`);
      body = `${name.trim()}\n`;
    }
    if (stat(file)) { this.scan(); } else {
      try { fs.mkdirSync(path.dirname(file), { recursive: true }); fs.writeFileSync(file, body, { flag: 'wx' }); } catch (err) { this.deps.log('notes new failed', { error: String(err.message || err) }); return; }
      this.scan();
    }
    const id = [...this.ids.entries()].find(([, f]) => f === file);
    if (id) { this.selected = id[0]; }
    this.deps.refresh();
  }
}

module.exports = { NotesPage, frontMatter, claudeProjectDir, READS, located };
