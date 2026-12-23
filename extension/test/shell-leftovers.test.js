// Leftovers of the new window's panels: a project taken off the list without deleting its files
// (workitems/service.js project.forget, and the phone's way to it), the page's own question that
// stands in for window.confirm (media/shell/states.js confirm: a webview answers window.confirm with
// false at once), and what Pano says of the accounts (no account, none signed in, a zero balance).
// Run: node test/shell-leftovers.test.js
const fs = require('fs');
const os = require('os');
const path = require('path');
const vm = require('vm');

let passed = 0;
let failed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : (extra === undefined ? '' : JSON.stringify(extra))); };
const ROOT = path.join(__dirname, '..');
// Line ends as on Unix: a Windows checkout has CRLF, which the patterns below do not expect.
const read = (...p) => fs.readFileSync(path.join(ROOT, ...p), 'utf8').replace(/\r\n/g, '\n');

const { ProjectsService } = require('../workitems/service');

/** A tiny DOM: enough for states.js to build its question and for a test to press its buttons. */
function fakeDom() {
  class Node {
    constructor(tag) { this.tagName = tag; this.childNodes = []; this.listeners = {}; this.attrs = {}; this.className = ''; this._text = ''; this.parent = null; this.checked = false; }
    set textContent(v) { this._text = String(v); this.childNodes = []; }
    get textContent() { return this._text + this.childNodes.map((c) => c.textContent || c.data || '').join(''); }
    append(...kids) { for (const k of kids) { if (k && typeof k === 'object') { k.parent = this; this.childNodes.push(k); } else { this.childNodes.push({ data: String(k), textContent: String(k) }); } } }
    remove() { if (this.parent) { this.parent.childNodes = this.parent.childNodes.filter((c) => c !== this); this.parent = null; } }
    setAttribute(k, v) { this.attrs[k] = String(v); }
    addEventListener(type, fn) { (this.listeners[type] = this.listeners[type] || []).push(fn); }
    focus() { doc.activeElement = this; }
    fire(type, e = {}) { for (const fn of this.listeners[type] || []) { fn({ target: this, preventDefault() {}, stopPropagation() {}, ...e }); } }
  }
  const all = (n, test, out = []) => { if (n && n.tagName && test(n)) { out.push(n); } (n && n.childNodes || []).forEach((k) => all(k, test, out)); return out; };
  const keys = [];
  const doc = {
    activeElement: null,
    body: new Node('body'),
    createElement: (tag) => new Node(tag),
    createElementNS: (ns, tag) => new Node(tag),
    createTextNode: (s) => ({ data: String(s), textContent: String(s) }),
    addEventListener: (type, fn, capture) => { if (type === 'keydown') { keys.push({ fn, capture }); } },
    removeEventListener: (type, fn) => { const i = keys.findIndex((k) => k.fn === fn); if (i >= 0) { keys.splice(i, 1); } },
    key: (key) => { let stopped = false; for (const k of keys.slice()) { k.fn({ key, preventDefault() {}, stopPropagation() { stopped = true; } }); } return stopped; },
    keys,
  };
  const win = {};
  vm.runInNewContext(read('media', 'shell', 'states.js'), { window: win, document: doc, navigator: { platform: 'MacIntel' } });
  return { S: win.FaustianStates, doc, all, button: (text) => all(doc.body, (n) => n.tagName === 'button' && n.textContent === text)[0] };
}

async function main() {
  // ---- Projeyi kaldır: off Faustian's list, the files kept; brought back by a project in the same folder
  {
    const HOME = fs.mkdtempSync(path.join(os.tmpdir(), 'faustian-forget-'));
    const repo = path.join(HOME, 'code', 'shop');
    fs.mkdirSync(repo, { recursive: true });
    const removedIds = [];
    const svc = new ProjectsService({ home: HOME, pollMs: 0, onRemove: (id) => removedIds.push(id) });
    const user = { kind: 'user' };
    const made = await svc.run(user, 'project.create', { folder: repo, title: 'Dükkan', goal: 'Sepet' });
    check('a project is made in the folder', made.ok && made.data.title === 'Dükkan', made);
    const id = made.data.id;
    const kid = await svc.run(user, 'items.create', { project: id, parent: made.data.rootId, items: [{ title: 'Ödeme sayfası' }] });
    check('… with an item', kid.ok, kid);
    const files = path.join(repo, '.faustian', 'project');
    const before = fs.readdirSync(path.join(files, 'items')).sort();

    const agent = await svc.run({ kind: 'agent', sessionId: 'nobody' }, 'project.forget', { project: id });
    check('an agent may not take a project off the list', !agent.ok && /not allowed/.test(agent.error), agent);

    const gone = await svc.run(user, 'project.forget', { project: id });
    check('the user takes it off the list', gone.ok && gone.data.id === id && gone.data.kept === true, gone);
    check('… the windows and phones are told it is gone', removedIds.includes(id));
    check('… it is not listed any more', (await svc.run(user, 'project.list', {})).data.length === 0);
    check('… no file is deleted: the project, its items and their logs stay', fs.existsSync(path.join(files, 'project.json')) && JSON.stringify(fs.readdirSync(path.join(files, 'items')).sort()) === JSON.stringify(before), before);
    check('… its runtime file says it is hidden', JSON.parse(fs.readFileSync(path.join(HOME, '.faustian', 'projects', id, 'runtime.json'), 'utf8')).hidden === true);

    const again = await svc.run(user, 'project.list', { folders: [repo] });
    check('a window that has the folder open does not bring it back', again.ok && again.data.length === 0, again.data && again.data.map((p) => p.id));
    const fresh = new ProjectsService({ home: HOME, pollMs: 0 });
    check('… nor does a hub started again', (await fresh.run(user, 'project.list', { folders: [repo] })).data.length === 0);
    fresh.close();

    let refused = null;
    try { svc.create({ folder: repo, title: 'Başka' }, { by: 'agent Ajan', createdBy: 'Ajan', chat: 'k' }); } catch (err) { refused = err.message; }
    check('an agent cannot bring it back by making a project there', /only the user brings it back/.test(refused || ''), refused);

    const back = await svc.run(user, 'project.create', { folder: repo, title: 'Yeni ad', goal: '' });
    check('a project made in the same folder brings the old one back, never written over', back.ok && back.data.restored === true && back.data.id === id && back.data.title === 'Dükkan', back);
    check('… with its items', back.ok && back.data.items.some((i) => i.title === 'Ödeme sayfası'));
    check('… listed again, and no longer hidden', (await svc.run(user, 'project.list', {})).data.length === 1 && !JSON.parse(fs.readFileSync(path.join(HOME, '.faustian', 'projects', id, 'runtime.json'), 'utf8')).hidden);

    // A personal project: its files are in ~/.faustian/projects/<id>, kept too.
    const other = path.join(HOME, 'code', 'blog');
    fs.mkdirSync(other, { recursive: true });
    const mine = await svc.run(user, 'project.create', { folder: other, title: 'Blog', personal: true });
    const mineDir = path.join(HOME, '.faustian', 'projects', mine.data.id);
    await svc.run(user, 'project.forget', { project: mine.data.id });
    check('a personal project taken off the list keeps its files', fs.existsSync(path.join(mineDir, 'project.json')) && !(await svc.run(user, 'project.list', {})).data.some((p) => p.id === mine.data.id));
    // "Dosyaları da sil" is the window's project.delete: the item files go, the folder and its code stay.
    fs.writeFileSync(path.join(repo, 'index.js'), 'console.log(1);\n');
    const del = await svc.run(user, 'project.delete', { project: id });
    check('with the files: the project\'s files are deleted, the code in the folder stays', del.ok && !fs.existsSync(files) && fs.existsSync(path.join(repo, 'index.js')), del);
    svc.close();
    fs.rmSync(HOME, { recursive: true, force: true });
  }

  // ---- the hub: a window and a phone may take a project off the list; no Link client, no file deleted from a phone
  {
    const remote = require('../remote/projects');
    check('the hub answers project.forget from a window', remote.PHONE_OPS && read('remote', 'projects.js').includes("'project.delete', 'project.forget', 'project.commit'"));
    check('a phone may do it, at the manage level, with only the project', remote.PHONE_OPS['project.forget'] === 'manage' && /'project\.forget': \['project'\]/.test(read('remote', 'projects.js')));
    check('a phone still cannot delete a project\'s files', !('project.delete' in remote.PHONE_OPS));
    check('no Link client reaches project.forget or project.delete', !remote.handles('project.forget') && !remote.handles('project.delete') && remote.handles('project.list'));
    const win = read('workitems', 'window.js');
    check('the window removes with project.forget, and project.delete only with the files', /call\(files \? 'project\.delete' : 'project\.forget', \{ project: id \}\)/.test(win));
    check('the window says when a new project brought back the old one', /r\.data\.restored\) \{[^\n]*t\('wiRestored'/.test(win));
    const i18n = require('../i18n');
    check('… in both languages', /geri geldi/.test(i18n.tables().tr.wiRestored) && /back as it was/.test(i18n.tables().en.wiRestored));
  }

  // ---- the page's question (states.js confirm): what window.confirm could not do in a webview
  {
    const { S, doc, button, all } = fakeDom();
    check('the states have confirm', typeof S.confirm === 'function');
    let p = S.confirm({ title: 'Ajan çalışıyor, kapatılsın mı?', text: 'Yarıda kalır.', yes: { text: 'Durdur ve kapat', danger: true }, no: 'Vazgeç' });
    check('it is shown over the page, with both answers', !!button('Durdur ve kapat') && !!button('Vazgeç') && all(doc.body, (n) => n.attrs.role === 'alertdialog').length === 1);
    check('the safe answer has the focus (Enter does not stop an agent)', doc.activeElement === button('Vazgeç'));
    check('the dangerous answer looks so', /danger/.test(button('Durdur ve kapat').className));
    button('Vazgeç').fire('click');
    check('Vazgeç answers null and the question goes', (await p) === null && !button('Vazgeç'));
    p = S.confirm({ title: 'Sil?', check: { label: 'Dosyaları da sil', hint: 'Geri alınamaz.' }, yes: { text: 'Projeyi kaldır' } });
    const box = all(doc.body, (n) => n.tagName === 'input')[0];
    check('the box starts unticked', box && box.type === 'checkbox' && box.checked === false);
    button('Projeyi kaldır').fire('click');
    check('yes with the box left: checked false', JSON.stringify(await p) === '{"checked":false}');
    p = S.confirm({ title: 'Sil?', check: { label: 'Dosyaları da sil' }, yes: { text: 'Projeyi kaldır' } });
    all(doc.body, (n) => n.tagName === 'input')[0].checked = true;
    button('Projeyi kaldır').fire('click');
    check('yes with the box ticked: checked true', JSON.stringify(await p) === '{"checked":true}');
    p = S.confirm({ title: 'X?', yes: { text: 'Evet' } });
    const stopped = doc.key('Escape');
    check('Escape answers null, before the shell\'s own Escape sees it', (await p) === null && stopped && doc.keys.length === 0);
    p = S.confirm({ title: 'X?', yes: { text: 'Evet' } });
    const scrim = all(doc.body, (n) => n.className === 'st-scrim')[0];
    scrim.fire('mousedown', { target: scrim });
    check('a click outside answers null', (await p) === null);
    const first = S.confirm({ title: 'Bir', yes: { text: 'Evet' } });
    const second = S.confirm({ title: 'İki', yes: { text: 'Tamam' } });
    check('a second question answers the first with null; one is shown', (await first) === null && all(doc.body, (n) => n.attrs.role === 'alertdialog').length === 1);
    button('Tamam').fire('click');
    await second;
    // Nothing in the shell's pages asks with window.confirm any more.
    const pages = ['shell.js', 'areas/ajanlar.js', 'areas/projeler.js', 'areas/isler.js', 'pages/notlar.js', 'pages/ilk-acilis.js', 'panels/accounts.js', 'panels/computers.js', 'panels/settings.js', 'panels/bell.js', 'panels/pair.js', 'panels/command.js', 'kod/dock.js'];
    const asking = pages.filter((f) => /window\.confirm\(|[^.\w]confirm\(['`]|window\.alert\(|window\.prompt\(/.test(read('media', 'shell', ...f.split('/')).replace(/\/\/[^\n]*|\/\*[\s\S]*?\*\/|^\s*\*[^\n]*/gm, '')));
    check('no shell page calls window.confirm, alert or prompt (a webview answers them without showing)', asking.length === 0, asking);
    const shell = read('media', 'shell', 'shell.js');
    check('Pano: a queued job is taken off the queue after the page asked', /onClick: async \(\) => \{ if \(await S\.confirm\(\{ title: 'Bu iş sıradan çıkarılsın mı\?'[^\n]*fix\(\{ op: 'cancelLater', id: q\.id \}\)/.test(shell));
    const notes = read('media', 'shell', 'pages', 'notlar.js');
    check('Notlar: another file opens, and Geri al runs, after the page asked about unsaved edits', /await loseEdits\('Bu dosya yine de açılsın mı\?'\)/.test(notes) && /await loseEdits\('Yine de geri alınsın mı\?'\)/.test(notes));
  }

  // ---- Pano: what it says of the accounts ("Hesapların boş" said "your accounts are empty")
  {
    const shell = read('media', 'shell', 'shell.js');
    const body = /function accountsLine\(accounts\) \{[\s\S]*?\n  \}\n/.exec(shell)[0];
    const line = new Function(`${body}; return accountsLine;`)();
    const acc = (label, extra = {}) => ({ label, signedIn: true, opens: null, used: 12, h5: 12, week: 30, ...extra });
    check('the confusing words are gone', !/Hesapların boş/.test(shell));
    const none = line([]);
    check('no account: "Henüz hesap yok — ekle", with a button to Hesaplar', /^Henüz hesap yok — ekle\./.test(none.text) && none.add === 'Hesap ekle', none);
    const out = line([acc('Claude · İş', { signedIn: false }), acc('Codex · Ev', { signedIn: false })]);
    check('accounts, none signed in: says so, with the way to Hesaplar', /Hiçbir hesapta oturum açık değil/.test(out.text) && out.add === 'Hesaplar', out);
    const free = line([acc('Claude · İş'), acc('Codex · Ev', { used: 0, h5: 0, week: 0 })]);
    check('accounts with room: "Kullanılabilir hesaplar" and how full each is', free.text === 'Kullanılabilir hesaplar: Claude · İş (%12 dolu), Codex · Ev (%0 dolu).' && free.add === '', free);
    const unread = line([acc('Grok · Ev', { used: 0, h5: null, week: null })]);
    check('an account whose usage is not read gets no made-up %0', unread.text === 'Kullanılabilir hesaplar: Grok · Ev.', unread);
    const zero = line([acc('DeepSeek · API', { used: 0, h5: null, week: null, noCredit: true })]);
    check('a zero balance with free models: no alarm, free models said', zero.text === 'DeepSeek · API: bakiye 0 · ücretsiz modeller kullanılabilir.' && !/boş|dolu|limit/i.test(zero.text) && zero.add === '', zero);
    const both = line([acc('DeepSeek · API', { noCredit: true }), acc('Claude · İş')]);
    check('an account with credit comes first, the zero balance after', /^Kullanılabilir hesaplar: Claude · İş \(%12 dolu\)\. DeepSeek · API: bakiye 0/.test(both.text), both);
    const withLine = line([acc('DeepSeek · API', { noCredit: true, balance: 'Bakiye 0,00 USD · ücretsiz modeller kullanılabilir' })]);
    check('the balance line from the extension is used when it has one (fix/zero-balance)', withLine.text === 'DeepSeek · API: Bakiye 0,00 USD · ücretsiz modeller kullanılabilir.', withLine);
    const full = line([acc('Claude · İş', { opens: Date.now() + 3600e3 })]);
    check('all at their limit: nothing here (their own state says it)', full.text === '' && full.add === '', full);
    check('Pano\'s tile offers Hesaplar when there is no account or none signed in', /actions: acc\.add \? \[\{ text: acc\.add,[^\n]*openPart\('accounts'\)/.test(shell));
    check('Pano\'s Hesaplar column: "Henüz hesap yok — ekle" opens Hesaplar', /linkbtn faint', 'Henüz hesap yok — ekle'\); add\.type = 'button'; add\.addEventListener\('click', \(\) => openPart\('accounts'\)\)/.test(shell));
    const ext = read('extension.js');
    check('the extension tells Pano of a zero balance with balance.js, and its words', /noCredit: balance\.isEmpty\(status\), balance: balance\.line\(status, \{ lang: 'tr', tool: a\.tool \}\)/.test(ext));
    check('Pano names this computer as the user did (faustian.machines.name), not by its host name only', /here: \(String\(vscode\.workspace\.getConfiguration\('faustian\.machines'\)\.get\('name'\) \|\| ''\)\.trim\(\) \|\| os\.hostname\(\)/.test(ext));
    const ajanlar = read('media', 'shell', 'areas', 'ajanlar.js');
    check('the new agent dialog with no account has the way to Hesaplar', /Henüz hesap yok — ekle\. '\), add\)/.test(ajanlar) && /closeNew\(\); FS\.openPanel\('accounts'\)/.test(ajanlar));
  }

  console.log(`\nshell-leftovers: ${passed} passed, ${failed} failed`);
  process.exit(failed ? 1 : 0);
}

main().catch((err) => { console.error(err); process.exit(1); });
