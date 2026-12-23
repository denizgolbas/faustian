// Notes and memory in the shell (shell/notes.js): which files are listed, who reads them, and that
// the page can only name files by the ids it was given. Run: node test/shell-notes.test.js
const fs = require('fs');
const os = require('os');
const path = require('path');

let passed = 0;
let failed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : (extra === undefined ? '' : JSON.stringify(extra))); };

const tmp = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'fs-notes-')));
process.env.HOME = tmp;
// os.homedir() reads USERPROFILE on Windows.
process.env.USERPROFILE = tmp;
const { NotesPage, claudeProjectDir } = require('../shell/notes');

const P = path.join(tmp, 'proj');
const w = (f, text) => { fs.mkdirSync(path.dirname(f), { recursive: true }); fs.writeFileSync(f, text); };
w(path.join(P, 'AGENTS.md'), '# demo\n- Testler: `npm test`\n');
w(path.join(P, 'CLAUDE.md'), '# demo\n\n@AGENTS.md\n\n- Para yalnız `Money` ile.\n');
w(path.join(P, 'app', 'Money', 'CLAUDE.md'), '# Money\n');
w(path.join(P, 'node_modules', 'x', 'CLAUDE.md'), '# not listed\n');
w(path.join(P, '.claude', 'skills', 'fatura', 'SKILL.md'), '---\nname: fatura-kontrol\ndescription: Faturayı kontrol eder\n---\n');
w(path.join(P, '.claude', 'commands', 'test-fatura.md'), 'Testleri çalıştır.\n');
const accDir = path.join(tmp, 'acc', 'claude-is');
const mem = path.join(accDir, 'projects', claudeProjectDir(P), 'memory');
w(path.join(mem, 'MEMORY.md'), '- [a](a.md)\n');
w(path.join(mem, 'a.md'), '---\nname: A\ndescription: bir not\ntype: feedback\n---\nA\n');
w(path.join(tmp, '.claude', 'CLAUDE.md'), '# genel\n');

let refreshed = 0;
let opened = null;
const chats = [
  { id: 'c1', name: 'Old Ned', tool: 'claude', toolName: 'Claude Code', account: 'İş', color: '#a78bfa', cwd: P, startedAt: 1000, edits: [{ path: path.join(P, 'CLAUDE.md'), time: 2000, added: 2, call: 't1', said: 'para kuralını unutma', oldText: '@AGENTS.md\n', newText: '@AGENTS.md\n\n- Para yalnız `Money` ile.\n' }] },
  { id: 'c2', name: 'Chatty Kate', tool: 'codex', toolName: 'Codex', account: 'İş', color: '#2dd4bf', cwd: path.join(P, 'app'), startedAt: Date.now() + 60000, edits: [] },
  { id: 'c3', name: 'Elsewhere', tool: 'claude', toolName: 'Claude Code', account: 'İş', color: '#a78bfa', cwd: path.join(tmp, 'other'), startedAt: 1, edits: [] },
];
const page = new NotesPage({
  accounts: () => [{ tool: 'claude', directory: accDir }, { tool: 'codex' }, { tool: 'gemini' }],
  chats: () => chats, folders: () => [P], ask: async () => 'Sürüm çıkar', openChat: (id) => { opened = id; }, refresh: () => { refreshed++; }, log: () => {},
});

(async () => {
  const d = page.data();
  const names = (g) => d.groups.find((x) => x.id === g).items.map((i) => i.name);
  check('instructions: the project\'s CLAUDE.md and AGENTS.md, then a sub-folder\'s', names('instructions').join() === `CLAUDE.md,AGENTS.md,${path.join('app', 'Money', 'CLAUDE.md')}`, names('instructions'));
  check('node_modules is not searched', !names('instructions').some((n) => n.includes('node_modules')));
  check('Claude\'s memory of the project, from the account\'s own folder, index first', names('memory').join() === 'MEMORY.md,a.md', names('memory'));
  check('a memory note carries its type', d.groups.find((x) => x.id === 'memory').items[1].type === 'fb');
  check('skills by their name, commands with a slash', names('skills').includes('fatura-kontrol') && names('commands').includes('/test-fatura'), [names('skills'), names('commands')]);
  check('the first file is open', d.file && d.file.name === 'CLAUDE.md' && /@AGENTS\.md/.test(d.file.text));
  const how = Object.fromEntries(d.file.tools.map((t) => [t.tool, t.how]));
  check('CLAUDE.md: Claude reads it, Codex through AGENTS.md, Gemini not', how.claude === 'doğrudan' && how.codex === 'AGENTS.md' && how.gemini === 'okumaz', how);
  const ag = Object.fromEntries(d.file.agents.map((a) => [a.name, a.state]));
  check('agents of the project: an old session is behind, Codex reads it through AGENTS.md, others are not listed', ag['Old Ned'] === 'old' && ag['Chatty Kate'] === 'via' && !('Elsewhere' in ag), ag);
  check('the last change an open agent made is shown', d.file.editedBy && d.file.editedBy.name === 'Old Ned' && d.file.editedBy.added === 2);
  check('it costs about a token every four characters, and AGENTS.md comes with it', d.file.cost.some((c) => c.label === 'AGENTS.md') && d.file.tokens === Math.round(d.file.text.length / 4));
  check('the imports are named', d.file.imports.includes('AGENTS.md'));
  check('the strip says what the user had said and that it can be undone', d.file.editedBy.said === 'para kuralını unutma' && d.file.editedBy.undoable === true && d.file.editedBy.call === 't1', d.file.editedBy);
  check('the line the agent added is named at its end', d.file.marks.length === 1 && d.file.marks[0].line === 5 && d.file.marks[0].name === 'Old Ned', d.file.marks);

  // The page names files by id only.
  const before = fs.readFileSync(path.join(P, 'CLAUDE.md'), 'utf8');
  await page.onMessage({ op: 'save', id: '../../etc/passwd', text: 'x' });
  await page.onMessage({ op: 'save', id: path.join(P, 'CLAUDE.md'), text: 'x' });
  await page.onMessage({ op: 'open', id: '/etc/hosts' });
  check('a path or unknown id from the page is ignored', fs.readFileSync(path.join(P, 'CLAUDE.md'), 'utf8') === before && page.data().file.name === 'CLAUDE.md');
  await page.onMessage({ op: 'save', id: d.file.id, text: 42 });
  check('a text that is not a string is not saved', fs.readFileSync(path.join(P, 'CLAUDE.md'), 'utf8') === before);
  const r = await page.onMessage({ op: 'save', id: d.file.id, text: `${before}- yeni\n`, mtime: d.file.mtime });
  check('a known id is saved', r && r.ok && fs.readFileSync(path.join(P, 'CLAUDE.md'), 'utf8').endsWith('- yeni\n'));
  const stale = await page.onMessage({ op: 'save', id: d.file.id, text: 'eski kopya', mtime: d.file.mtime - 5000 });
  check('a file changed on disk since the page read it is not overwritten', stale && stale.ok === false && !fs.readFileSync(path.join(P, 'CLAUDE.md'), 'utf8').startsWith('eski'));
  check('the refused save is said on the page, not dropped silently', page.data().file.refused === true);
  const forced = await page.onMessage({ op: 'save', id: d.file.id, text: `${before}- yine de\n`, mtime: d.file.mtime - 5000, force: true });
  check('"Yine de kaydet" writes it, and the notice goes', forced && forced.ok && fs.readFileSync(path.join(P, 'CLAUDE.md'), 'utf8').endsWith('- yine de\n') && !page.data().file.refused);
  fs.writeFileSync(path.join(P, 'CLAUDE.md'), `${before}- yeni\n`);
  await page.onMessage({ op: 'save', id: d.file.id, text: 'eski kopya', mtime: d.file.mtime - 5000 });
  await page.onMessage({ op: 'dropRefused' });
  check('"Diskteki sürümü aç" drops the notice', !page.data().file.refused);
  // A file made outside the page (an agent's new memory note) shows without switching scope.
  w(path.join(mem, 'yeni.md'), '---\nname: Yeni\ntype: project\n---\nx\n');
  page.scannedAt = 0;
  check('a new file shows once the list is a few seconds old', page.data().groups.find((x) => x.id === 'memory').items.some((i) => i.name === 'yeni.md'));
  fs.rmSync(path.join(mem, 'yeni.md'));
  page.scannedAt = 0;
  page.data();
  const npage = require('fs').readFileSync(path.join(__dirname, '..', 'media', 'shell', 'pages', 'notlar.js'), 'utf8');
  check('the page shows the refused save with both ways out', /Yine de kaydet/.test(npage) && /Diskteki sürümü aç/.test(npage) && /op: 'dropRefused'/.test(npage));
  check('the preview shows a note\'s front matter as fields, not paragraphs', /const fm = \/\^---/.test(npage));
  const agentsId = page.data().groups[0].items.find((i) => i.name === 'AGENTS.md').id;
  await page.onMessage({ op: 'open', id: agentsId });
  check('another file opens by its id', page.data().file.name === 'AGENTS.md' && Object.fromEntries(page.data().file.tools.map((t) => [t.tool, t.how])).claude === 'AGENTS.md');

  await page.onMessage({ op: 'scope', scope: 'general' });
  const g = page.data();
  check('general: the project button keeps its name, so the way back is open', g.home === path.basename(P) && g.project === null);
  check('and the page names it by home, not only by the scope\'s project', /data\.home \|\| data\.project \|\| 'Proje'/.test(require('fs').readFileSync(path.join(__dirname, '..', 'media', 'shell', 'pages', 'notlar.js'), 'utf8')));
  check('general: the user\'s own instruction files, no project memory', g.groups[0].items.some((i) => i.name === 'CLAUDE.md') && !g.groups.some((x) => x.id === 'memory'));
  await page.onMessage({ op: 'scope', scope: 'evil' });
  check('an unknown scope is ignored', page.data().scope === 'general');
  await page.onMessage({ op: 'scope', scope: 'project' });

  await page.onMessage({ op: 'new', kind: 'skill' });
  const made = path.join(P, '.claude', 'skills', 'surum-cikar', 'SKILL.md');
  check('a new skill is made in the project, named as the user typed it, and opened', fs.existsSync(made) && page.data().file.name === 'surum-cikar', page.data().file && page.data().file.name);
  await page.onMessage({ op: 'new', kind: '../x' });
  check('an unknown kind makes nothing', !fs.existsSync(path.join(P, '.claude', '..', 'x')));
  await page.onMessage({ op: 'openChat', chat: 'c1' });
  check('an agent opens its chat', opened === 'c1');
  check('changes redraw the page', refreshed > 3);

  // An agent's edit undone from the strip, and kept.
  const claudeId = page.data().groups[0].items.find((i) => i.name === 'CLAUDE.md').id;
  await page.onMessage({ op: 'open', id: claudeId });
  const withEdit = fs.readFileSync(path.join(P, 'CLAUDE.md'), 'utf8');
  await page.onMessage({ op: 'undo', id: claudeId, chat: 'c2', call: 't1' });
  check('an edit of another chat is not undone', fs.readFileSync(path.join(P, 'CLAUDE.md'), 'utf8') === withEdit);
  await page.onMessage({ op: 'undo', id: 'n999', chat: 'c1', call: 't1' });
  check('undo names the open file only', fs.readFileSync(path.join(P, 'CLAUDE.md'), 'utf8') === withEdit);
  const undone = await page.onMessage({ op: 'undo', id: claudeId, chat: 'c1', call: 't1' });
  const after = fs.readFileSync(path.join(P, 'CLAUDE.md'), 'utf8');
  check('Geri al puts the old text back and keeps what came after', undone && undone.ok && !after.includes('Para yalnız') && after.includes('@AGENTS.md\n') && after.endsWith('- yeni\n'), after);
  check('an undone edit is no longer offered, nor its lines named', page.data().file.editedBy === null && page.data().file.marks.length === 0);
  chats[0].edits.push({ path: path.join(P, 'CLAUDE.md'), time: 3000, added: 1, call: 't2', oldText: 'yok olan metin', newText: 'burada olmayan metin' });
  check('an edit whose text is gone cannot be undone', page.data().file.editedBy.undoable === false);
  const refused = await page.onMessage({ op: 'undo', id: claudeId, chat: 'c1', call: 't2' });
  check('and undoing it changes nothing', refused && refused.ok === false && fs.readFileSync(path.join(P, 'CLAUDE.md'), 'utf8') === after);
  await page.onMessage({ op: 'keep', chat: 'c1', call: 't2' });
  check('Tut closes the strip', page.data().file.editedBy === null);

  fs.rmSync(tmp, { recursive: true, force: true });
  console.log(`\nshell-notes: ${passed} passed, ${failed} failed`);
  process.exit(failed ? 1 : 0);
})().catch((err) => { console.error(err); process.exit(1); });
