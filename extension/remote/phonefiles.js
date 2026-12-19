// The window's answers to a phone's previews (media/remote/previews.js): the list of what the
// preview panel would show for a chat, and the content of one file, read only. The path rules are
// in remote/files.js; the hub checks the denylist again (remote/hub.js).
const path = require('path');
const os = require('os');
const files = require('./files');
const { readTable } = require('../tables');
const { recentPreviews } = require('../previews');
const { shownFiles } = require('../session');

const HOME = os.homedir();
const FILE_KINDS = ['read', 'edit', 'delete', 'move'];

/**
 * @param {object} host From remote/client.js: `sessionOf`, `chatFiles(id)` (the preview panel's
 *   list of the chat), `workspaceRoots()`, `mentionedFiles(text, cwd)`, `accounts()`, `log`.
 */
function create(host) {
  const abs = (cwd, p) => path.resolve(cwd || HOME, String(p).replace(/^~(?=\/|$)/, HOME));
  /** The preview panel's list of a chat (none from a window that does not keep one). */
  const chatFiles = (id) => (host.chatFiles ? host.chatFiles(id) || [] : []).filter((f) => typeof f === 'string' && !/^https?:/i.test(f));

  /** Every file the chat's agent pointed at: its tool calls, its replies and the panel's list. */
  function* mentioned(session) {
    yield* chatFiles(session.id);
    const fromTool = function* (tool) {
      for (const l of tool.locations || []) { if (l && l.path) { yield abs(session.cwd, l.path); } }
      for (const d of tool.diffs || []) { if (d && d.path) { yield abs(session.cwd, d.path); } }
      if (FILE_KINDS.includes(tool.toolKind) && tool.input && !/\s/.test(tool.input.trim())) { yield abs(session.cwd, tool.input.trim()); }
      if (tool.status === 'completed') { yield* shownFiles(tool, session.cwd); }
    };
    for (const item of session.items || []) {
      if (item.kind === 'tool') { yield* fromTool(item); }
      else if (item.kind === 'subagent') { for (const tool of item.tools || []) { yield* fromTool(tool); } }
      else if (item.kind === 'agent' && host.mentionedFiles) { yield* host.mentionedFiles(item.text, session.cwd); }
    }
  }

  /** The rules for one chat: its folders, what its agent pointed at, and the accounts' folders. */
  function rules(session) {
    return {
      roots: files.rootsOf([session.cwd, ...(host.workspaceRoots ? host.workspaceRoots() : [])]),
      mentioned: () => mentioned(session),
      deny: (host.accounts ? host.accounts() : []).map((a) => a.directory).filter(Boolean),
    };
  }

  const where = (file) => { const d = path.dirname(file); return d === HOME ? '~' : d.startsWith(HOME + path.sep) ? '~' + d.slice(HOME.length) : d; };

  /** A card of the list: what the preview strip needs, and the first lines of a text. */
  function card(file, source) {
    const kind = files.kindOf(file);
    const c = { path: file, name: path.basename(file), ext: path.extname(file).toLowerCase(), where: where(file), kind: kind === 'html' ? 'text' : kind, source };
    if (kind === 'text' || kind === 'markdown' || kind === 'html') {
      try {
        const r = files.read(file);
        if (r.text !== undefined) { c.text = r.text.split('\n').slice(0, 14).map((l) => l.slice(0, 60)).join('\n'); }
      } catch { /* the card shows its type */ }
    }
    return c;
  }

  /** What the preview panel lists for the chat: its own files, then recent images and documents of its folders. */
  function list(session) {
    const r = rules(session);
    const seen = new Set();
    const out = [];
    const add = (file, source) => {
      if (out.length >= 60 || seen.has(file)) { return; }
      seen.add(file);
      const ok = files.check(file, r);
      if (ok.ok) { out.push(card(file, source)); }
    };
    for (const f of chatFiles(session.id)) { add(f, 'chat'); }
    // Recent previews from the chat's own folders only; the user's Downloads and Desktop are not offered.
    for (const f of recentPreviews(r.roots, 30, false, false)) { add(f.file, 'recent'); }
    return { chat: { id: session.id, title: host.titleOf ? host.titleOf(session) : session.nickname, color: session.account.color || '', cwd: session.cwd }, files: out };
  }

  /** One file's content, after the rules. */
  function content(session, file) {
    const full = abs(session.cwd, file);
    const ok = files.check(full, rules(session));
    if (!ok.ok) {
      host.log && host.log('phone preview refused', { chat: session.nickname, why: ok.why });
      return { ok: false, error: ok.why, code: ok.why };
    }
    const data = files.read(ok.real, readTable);
    host.log && host.log('phone preview', { chat: session.nickname, kind: data.kind, bytes: data.size });
    return { ok: true, data: { ...data, path: full, real: ok.real } };
  }

  /** A phone's `previews` or `file` request. */
  function answer(m) {
    const session = host.sessionOf(m.chat);
    if (!session) { return { ok: false, error: 'no such chat' }; }
    if (m.kind === 'previews') { return { ok: true, data: list(session) }; }
    if (m.kind === 'file') { return content(session, m.path); }
    return { ok: false, error: 'unknown request' };
  }

  return { answer, list, content, rules };
}

module.exports = { create };
