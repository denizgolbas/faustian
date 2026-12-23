// ⌘K, the command bar (docs/plans/redesign/14-komut.html): what is typed is searched in the open
// agents, earlier chats, the workspace's files, Faustian's commands, projects and jobs, and can be
// given to a new agent as its first message. The page (media/shell/panels/command.js) asks with
// `search` and gets `results`; it can only open what the last results offered (by their ref).
const fs = require('fs');
const os = require('os');
const path = require('path');
const vscode = require('vscode');
const c = require('./common');

const HOME = os.homedir();
const MAX_Q = 300;
const PER_GROUP = { agents: 4, chats: 4, files: 4, commands: 4, projects: 3, jobs: 3 };
const GROUPS = [['agents', 'Ajanlar'], ['chats', 'Sohbetler'], ['files', 'Dosyalar'], ['commands', 'Komutlar'], ['projects', 'Projeler'], ['jobs', 'İşler']];
const AREA_NAMES = [['pano', 'Pano'], ['ajanlar', 'Ajanlar'], ['projeler', 'Projeler'], ['isler', 'İşler'], ['kod', 'Kod']];
const REMEMBER = 'faustian.shell.giveAccount';
/**
 * Commands that only bring up one of the editor's views or terminals. Over the shell's drawn areas
 * those stay hidden, so the command would seem to do nothing: the shell's own place is opened
 * instead, or the window goes to Kod (where the views and the terminal show) before it runs.
 */
const SHELL_PLACE = { 'faustian.machines.show': { layer: 'computers' }, 'faustian.projects.reviewQueue': { area: 'projeler' } };
const IN_KOD = ['faustian.docker', 'faustian.resources', 'faustian.docker.showLogs', 'faustian.docker.openTerminal', 'faustian.docker.chooseEngine'];

/** One letter folded for matching: lower case in Turkish, without its marks; ı is i. Keeps the length. */
const foldChar = (ch) => { const l = ch.toLocaleLowerCase('tr'); const b = l.normalize('NFD')[0] || l; return b === 'ı' ? 'i' : b.length === 1 ? b : ch; };
const fold = (s) => Array.from(String(s || ''), foldChar).join('');

/**
 * The words searched for: each word of three letters or more, cut to a stem so that a Turkish word
 * with its endings still finds the bare word ("yuvarlamasını" finds "yuvarlama").
 */
function stems(q) {
  const parts = fold(q).split(/[^\p{L}\p{N}_.\-/]+/u).filter(Boolean);
  // A single short word is searched as it is; in a sentence, words under three letters ("de") are left out.
  const words = parts.length === 1 ? parts : parts.filter((w) => w.length >= 3);
  const out = words.map((w) => (w.length > 5 ? w.slice(0, Math.max(5, w.length - 4)) : w));
  return [...new Set(out)].slice(0, 12);
}

/** How well a row's text matches: 0 is no match; a word at a word's start counts more. */
function score(words, ...texts) {
  if (!words.length) { return 1; }
  const hay = fold(texts.filter(Boolean).join(' · '));
  let s = 0;
  for (const w of words) {
    const i = hay.indexOf(w);
    if (i < 0) { continue; }
    s += i === 0 || /[^\p{L}\p{N}]/u.test(hay[i - 1]) ? 3 : 1;
  }
  return s;
}

/** Faustian's own commands with their titles in the window's language, from package.json. */
function commandList(extensionPath, lang) {
  try {
    const pkg = JSON.parse(fs.readFileSync(path.join(extensionPath, 'package.json'), 'utf8'));
    const nlsFile = lang && lang.startsWith('tr') && fs.existsSync(path.join(extensionPath, 'package.nls.tr.json')) ? 'package.nls.tr.json' : 'package.nls.json';
    const nls = JSON.parse(fs.readFileSync(path.join(extensionPath, nlsFile), 'utf8'));
    const en = nlsFile === 'package.nls.json' ? nls : JSON.parse(fs.readFileSync(path.join(extensionPath, 'package.nls.json'), 'utf8'));
    const text = (s) => { const m = /^%(.+)%$/.exec(s || ''); return m ? nls[m[1]] || en[m[1]] || '' : s || ''; };
    const hidden = new Set(((pkg.contributes.menus || {}).commandPalette || []).filter((x) => x.when === 'false').map((x) => x.command));
    const keys = new Map(((pkg.contributes.keybindings) || []).map((k) => [k.command, process.platform === 'darwin' ? k.mac || k.key : k.key]));
    return (pkg.contributes.commands || [])
      .filter((x) => x.command.startsWith('faustian.') && !hidden.has(x.command) && x.command !== 'faustian.shell.commandBar')
      .map((x) => ({ id: x.command, title: c.str(text(x.title), 80), key: c.str(keys.get(x.command) || '', 20) }))
      .filter((x) => x.title);
  } catch {
    return [];
  }
}

/** A key as the drawings write it: "cmd+shift+j" → "⌘⇧J". */
function keyText(k) {
  if (!k) { return ''; }
  const mac = process.platform === 'darwin';
  return k.split(' ')[0].split('+').map((p) => ({ cmd: '⌘', shift: '⇧', alt: mac ? '⌥' : 'Alt+', ctrl: mac ? '⌃' : 'Ctrl+' }[p] || p.toUpperCase())).join('');
}

function register(shell, deps) {
  const context = deps.context;
  /** What the last results offered, by ref: only these can be opened. */
  let offered = new Map();
  /** Read once per opening: the files of the workspace, the earlier chats, the jobs. */
  let cache = null;
  let commands = null;

  /** A project folder picked in the bar for the new agent (a "klasör" row); else the one in front. */
  let picked = null;
  const remembered = () => (context && context.globalState ? context.globalState.get(REMEMBER, {}) : {});
  const frontFolder = () => picked || (deps.frontFolder && deps.frontFolder()) || HOME;
  const folderShown = (folder) => ({ name: c.folderName(folder, HOME), shown: folder.replace(HOME, '~').slice(0, 120) });

  async function load() {
    const out = { files: [], chats: [], jobs: [] };
    cache = out;
    try { out.chats = (deps.earlierChats ? deps.earlierChats() : []).slice(0, 400); } catch { /* none */ }
    const folders = vscode.workspace.workspaceFolders || [];
    if (folders.length && vscode.workspace.findFiles) {
      try {
        const uris = await vscode.workspace.findFiles('**/*', '**/{node_modules,.git,dist,build,out,.work,.next,vendor,Pods}/**', 4000);
        out.files = uris.map((u) => {
          const ws = folders.find((f) => u.fsPath.startsWith(f.uri.fsPath + path.sep));
          return { path: u.fsPath, rel: ws ? path.relative(ws.uri.fsPath, u.fsPath) : path.basename(u.fsPath), root: ws ? ws.name : '' };
        });
      } catch { /* none */ }
    }
    try { out.jobs = deps.jobs ? (await deps.jobs()) || [] : []; } catch { /* the hub is not up */ }
  }

  /** The account chosen for a folder: the one used there last time, else the emptiest signed-in one. */
  function accountFor(folder, accounts = c.accountRows(deps)) {
    const pick = remembered()[folder];
    const usable = accounts.filter((a) => a.signedIn && !a.full);
    const chosen = usable.find((a) => a.id === pick) || usable.slice().sort((x, y) => x.used - y.used)[0] || null;
    return { chosen: chosen ? chosen.id : null, remembered: !!(chosen && chosen.id === pick) };
  }

  function data() {
    const rows = c.accountRows(deps);
    const accounts = rows.map((a) => ({ id: a.id, tool: a.tool, toolName: a.toolName, label: a.label, name: a.name, color: a.color, used: a.used, read: a.windows.length > 0, full: a.full, signedIn: a.signedIn, plan: a.plan }));
    const folder = frontFolder();
    return {
      accounts,
      ...accountFor(folder, rows),
      folder: folderShown(folder),
      here: c.str(os.hostname().replace(/\.local$/, ''), 40),
      nextName: c.str(deps.nextName ? deps.nextName() : '', 40),
      mac: process.platform === 'darwin',
    };
  }

  function search(q) {
    const raw = c.str(q, MAX_Q).trim();
    let scope = null;
    let text = raw;
    if (raw.startsWith('>')) { scope = 'commands'; text = raw.slice(1); }
    else if (raw.startsWith('@')) { scope = 'agents'; text = raw.slice(1); }
    const words = stems(text);
    const groups = {};
    const add = (key, s, item) => { if (s > 0) { (groups[key] = groups[key] || []).push({ s, item }); } };
    const sessions = deps.sessions ? deps.sessions() : [];
    const openIds = new Set();
    const toolName = (t) => (deps.toolName ? deps.toolName(t) : t);
    for (const ss of sessions) {
      if (ss.sessionId) { openIds.add(ss.sessionId); }
      const title = deps.titleOf ? c.str(deps.titleOf(ss), 120) : '';
      const ask = (ss.items || []).find((i) => i.kind === 'permission' && !i.decision);
      const project = c.folderName(ss.cwd, HOME);
      add('agents', score(words, ss.nickname, title, project) + (words.length ? 0 : (ask ? 2 : 0)), {
        kind: 'agent', id: ss.id, title: c.str(ss.nickname, 60), sub: [title, project].filter(Boolean).join(' · '),
        tag: ask ? 'İZİN' : ss.state === 'failed' ? 'HATA' : '', right: ask ? 'Sohbete git' : '',
        av: { name: c.str(ss.nickname, 40), tool: c.toolOf(ss.account && ss.account.tool), color: c.HEX.test((ss.account && ss.account.color) || '') ? ss.account.color : (deps.toolColor && deps.toolColor(ss.account && ss.account.tool)) || '' },
      });
    }
    const accounts = new Map((deps.accounts() || []).map((a) => [a.id, a]));
    for (const ch of (cache && cache.chats) || []) {
      if (openIds.has(ch.sessionId) || !accounts.has(ch.account)) { continue; }
      const a = accounts.get(ch.account);
      const project = c.folderName(ch.cwd, HOME);
      const s = score(words, ch.title, project);
      add('chats', words.length ? s : 1, {
        kind: 'chat', id: `${ch.account}\n${ch.sessionId}`, title: c.str(ch.title || 'Adsız sohbet', 100),
        sub: [`${toolName(a.tool)} · ${a.label}`, project, c.ago(ch.updatedAt)].filter(Boolean).join(' · '), right: c.ago(ch.updatedAt),
        cwd: ch.cwd, at: ch.updatedAt || 0,
      });
    }
    for (const f of (cache && cache.files) || []) {
      if (!words.length) { break; }
      add('files', score(words, f.rel), { kind: 'file', id: f.path, title: c.str(f.rel, 160), sub: f.root, right: f.root, mono: true });
    }
    if (!commands) { commands = commandList(context ? context.extensionPath || (context.extensionUri && context.extensionUri.fsPath) : path.join(__dirname, '..', '..'), require('../../i18n').language()); }
    for (const [area, name] of AREA_NAMES) {
      add('commands', words.length ? score(words, name, 'alan') : 1, { kind: 'area', id: area, title: `${name} alanına geç`, sub: 'alan', right: '' });
    }
    for (const cmd of commands) {
      add('commands', words.length ? score(words, cmd.title) : 0, { kind: 'command', id: cmd.id, title: cmd.title, sub: 'Faustian komutu', right: keyText(cmd.key), kbd: !!cmd.key });
    }
    const work = deps.workProjects ? deps.workProjects() : [];
    for (const p of work.slice(0, 200)) {
      const items = Array.isArray(p.items) ? p.items : [];
      const waiting = items.filter((i) => i.status === 'toReview').length;
      add('projects', score(words, p.name, ...items.slice(0, 50).map((i) => i.title)), {
        kind: 'project', id: c.str(p.id, 80), title: c.str(p.name || p.title || 'Proje', 80),
        sub: [`${items.length} öğe`, waiting ? `${waiting} seni bekliyor` : ''].filter(Boolean).join(' · '), right: 'proje',
      });
    }
    for (const f of (deps.folders ? deps.folders() : []).slice(0, 200)) {
      if (!f || !f.path || f.path === HOME) { continue; }
      add('projects', words.length ? score(words, path.basename(f.path)) : 0, { kind: 'folder', id: f.path, title: path.basename(f.path), sub: `klasör · ${f.path.replace(HOME, '~')} · burada iş ver`, right: 'klasör' });
    }
    for (const j of (cache && cache.jobs) || []) {
      add('jobs', score(words, j.name, j.account, j.schedule), {
        kind: 'job', id: c.str(j.id || j.name, 80), title: c.str(j.name, 80), sub: ['iş', c.str(j.schedule, 40), c.str(j.account, 40)].filter(Boolean).join(' · '),
        right: 'iş', tag: j.needsYou ? 'SENİ' : '',
      });
    }
    offered = new Map();
    const out = [];
    for (const [key, title] of GROUPS) {
      if (scope && key !== scope) { continue; }
      const rows = (groups[key] || []).sort((x, y) => (y.s - x.s) || ((y.item.at || 0) - (x.item.at || 0)));
      const shown = rows.slice(0, scope ? 12 : PER_GROUP[key]).map((r, i) => {
        const ref = `${key}:${i}`;
        offered.set(ref, r.item);
        const { cwd, at, ...item } = r.item;
        return { ...item, id: undefined, ref };
      });
      if (shown.length) { out.push({ key, title, count: rows.length, items: shown }); }
    }
    return { groups: out, marks: words, scope };
  }

  /** Opens a row of the last results. */
  async function openRow(ref) {
    const item = offered.get(ref);
    if (!item) { return; }
    // A folder is where the sentence will go: the bar stays open.
    if (item.kind === 'folder') { picked = item.id; shell.postPanel('command', { op: 'folder', folder: folderShown(picked), ...accountFor(picked) }); return; }
    shell.closeLayer();
    switch (item.kind) {
      case 'agent': deps.openChat(item.id); return;
      case 'chat': { const [account, sessionId] = item.id.split('\n'); deps.resumeChat(account, sessionId, item.cwd); return; }
      case 'file': await vscode.window.showTextDocument(vscode.Uri.file(item.id), { preview: true }); return;
      case 'command': {
        const place = SHELL_PLACE[item.id];
        if (place) { if (place.layer) { await shell.openLayer(place.layer); } else { await shell.setArea(place.area); } return; }
        if (IN_KOD.includes(item.id)) { await shell.setArea('kod'); }
        await vscode.commands.executeCommand(item.id);
        return;
      }
      case 'area': shell.setArea(item.id); return;
      case 'project': {
        // Projeler opens at the project picked, not at whichever was shown last.
        const area = shell.areas && shell.areas.get('projeler');
        if (area && area.onMessage) { area.onMessage({ op: 'ui', project: item.id }); }
        shell.setArea('projeler');
        return;
      }
      case 'job': shell.setArea('isler'); return;
      default:
    }
  }

  /** "Yeni bir ajana iş olarak ver": the sentence as the first message of a new agent. */
  function give(m) {
    const text = c.str(m.text, 4000).trim();
    if (!text) { return; }
    const rows = c.accountRows(deps);
    const row = rows.find((a) => a.id === m.account && a.signedIn && !a.full);
    const account = row && (deps.loadAccounts ? deps.loadAccounts() : []).find((a) => a.id === row.id);
    if (!account) { return; }
    // The folder in front, or the project folder picked from the bar's rows.
    const folder = frontFolder();
    if (context && context.globalState) { context.globalState.update(REMEMBER, { ...remembered(), [folder]: account.id }); }
    deps.log('shell command bar give', { account: account.id, chars: text.length });
    shell.closeLayer();
    // The window stays where it was; the agent shows on Pano as working.
    shell.quietly(() => deps.startChat(account, folder, text));
  }

  shell.registerPanel('command', {
    data,
    opened() { offered = new Map(); if (deps.readUsage) { deps.readUsage(false); } load().then(() => shell.postPanel('command', { op: 'ready' })); },
    closed() { cache = null; offered = new Map(); picked = null; },
    onMessage(m) {
      if (!m || typeof m !== 'object') { return; }
      if (m.op === 'search' && typeof m.q === 'string' && Number.isInteger(m.seq)) { shell.postPanel('command', { op: 'results', seq: m.seq, ...search(m.q) }); return; }
      if (m.op === 'open' && typeof m.ref === 'string') { openRow(m.ref).catch((err) => deps.log('shell command bar open failed', { error: String(err && err.message || err) })); return; }
      if (m.op === 'give' && typeof m.text === 'string' && typeof m.account === 'string') { give(m); return; }
      if (m.op === 'close') { shell.closeLayer(); }
    },
  });
  return { search, stems, score };
}

module.exports = { register, stems, score, fold, keyText, commandList, SHELL_PLACE, IN_KOD };
