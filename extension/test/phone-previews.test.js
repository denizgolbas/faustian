// The phone's previews: the path rules (remote/files.js) and the window's answers
// (remote/phonefiles.js). The denylist, symbolic links leading out, files outside the chat's
// folders, files its agent pointed at, the home folder as a chat's folder, and the size limits.
// Run: node test/phone-previews.test.js
const fs = require('fs');
const os = require('os');
const path = require('path');

const HOME = fs.realpathSync.native(fs.mkdtempSync(path.join(os.tmpdir(), 'faustian-previews-')));
process.env.HOME = HOME; process.env.USERPROFILE = HOME; // the rules deny folders of the home folder (~/.faustian, the agents' homes)
const files = require('../remote/files');
const phoneFiles = require('../remote/phonefiles');

let failed = 0;
let passed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : (extra || '')); };
const write = (file, data) => { fs.mkdirSync(path.dirname(file), { recursive: true }); fs.writeFileSync(file, data); return file; };

// ---- A project, an outside folder, secrets
const proj = path.join(HOME, 'Projects', 'shop');
const outside = path.join(HOME, 'elsewhere');
write(path.join(proj, 'src', 'app.js'), 'console.log(1);\n');
write(path.join(proj, 'README.md'), '# Shop\n');
write(path.join(proj, '.env'), 'TOKEN=secret\n');
write(path.join(proj, '.env.local'), 'TOKEN=secret\n');
write(path.join(proj, 'certs', 'server.pem'), 'pem');
write(path.join(proj, 'certs', 'server.key'), 'key');
write(path.join(proj, '.git', 'config'), '[core]\n');
write(path.join(proj, '.gitignore'), 'node_modules\n');
write(path.join(proj, 'environment.ts'), 'export {};\n');
write(path.join(HOME, '.ssh', 'id_ed25519'), 'key');
write(path.join(HOME, '.ssh', 'config'), 'Host x');
write(path.join(HOME, '.aws', 'config'), '[default]');
write(path.join(HOME, '.faustian', 'remote', 'key.json'), '{}');
write(path.join(HOME, '.claude', '.credentials.json'), '{}');
write(path.join(HOME, 'Library', 'Keychains', 'login.keychain-db'), 'x');
const report = write(path.join(outside, 'report.pdf'), '%PDF-1.4');
const notes = write(path.join(outside, 'notes.txt'), 'outside');
const secretOut = write(path.join(outside, 'id_rsa'), 'key');
// Links: one inside the project to a file outside, one to a secret under an innocent name, and a
// linked folder inside the project that leads out.
fs.symlinkSync(notes, path.join(proj, 'linked.txt'));
fs.symlinkSync(path.join(HOME, '.ssh', 'config'), path.join(proj, 'innocent.txt'));
fs.symlinkSync(outside, path.join(proj, 'docs'));
// A project reached through a linked folder: its real path is what counts.
fs.symlinkSync(proj, path.join(HOME, 'shop-link'));

// ---- The denylist
const deny = [
  [path.join(proj, '.env'), true], [path.join(proj, '.env.local'), true], [path.join(proj, 'certs', 'server.pem'), true],
  [path.join(proj, 'certs', 'server.key'), true], [path.join(HOME, '.ssh', 'id_ed25519'), true], [path.join(HOME, '.ssh', 'config'), true],
  [path.join(HOME, '.aws', 'config'), true], [path.join(proj, '.git', 'config'), true], [path.join(proj, '.git'), true],
  [path.join(HOME, '.faustian', 'remote', 'key.json'), true], [path.join(HOME, '.claude', '.credentials.json'), true],
  [path.join(HOME, 'Library', 'Keychains', 'login.keychain-db'), true], [secretOut, true], [path.join(proj, 'id_rsa.pub'), true],
  [path.join(proj, 'src', 'app.js'), false], [path.join(proj, '.gitignore'), false], [path.join(proj, 'environment.ts'), false], [report, false],
];
for (const [file, want] of deny) { check(`denylist: ${path.relative(HOME, file) || file} ${want ? 'denied' : 'allowed'}`, files.denied(file) === want); }
check('denylist: an account folder given by the window', files.denied(path.join(HOME, 'accounts', 'work', 'settings.json'), [path.join(HOME, 'accounts', 'work')]));

// ---- Roots
// Case: macOS and Windows ignore it, so ~/.SSH is ~/.ssh; the denylist must ignore it too.
check('denylist ignores case: a secret folder', files.denied(path.join(HOME, '.SSH', 'config')) && files.denied(path.join(proj, '.Git', 'config')));
check('denylist ignores case: Faustian\'s own folder', files.denied(path.join(HOME, '.Faustian', 'remote', 'x')) && files.denied(path.join(HOME, '.CLAUDE', 'settings.json')));
check('denylist ignores case: an account folder', files.denied(path.join(HOME, 'Accounts', 'WORK', 'a.json'), [path.join(HOME, 'accounts', 'work')]));
check('roots: the home folder itself is not a root', files.rootsOf([HOME]).length === 0);
check('roots: the root folder is not a root', files.rootsOf(['/']).length === 0);
check('roots: a linked folder counts by its real path', files.rootsOf([path.join(HOME, 'shop-link')])[0] === proj);

// ---- check()
const rules = (mentioned = []) => ({ roots: files.rootsOf([proj]), mentioned: () => mentioned });
const why = (file, r = rules()) => { const x = files.check(file, r); return x.ok ? 'ok' : x.why; };
check('check: a file in the chat\'s folder', why(path.join(proj, 'src', 'app.js')) === 'ok');
check('check: through the linked project folder', why(path.join(HOME, 'shop-link', 'README.md'), { roots: files.rootsOf([path.join(HOME, 'shop-link')]) }) === 'ok');
check('check: .env in the chat\'s folder is denied', why(path.join(proj, '.env')) === 'denied');
check('check: .git internals are denied', why(path.join(proj, '.git', 'config')) === 'denied');
check('check: a file outside the folder is refused', why(notes) === 'outside');
check('check: ../ out of the folder is refused', why(path.join(proj, '..', '..', 'elsewhere', 'notes.txt')) === 'outside');
check('check: a link inside the folder to a file outside is refused', why(path.join(proj, 'linked.txt')) === 'outside');
check('check: a linked folder inside leading out is refused', why(path.join(proj, 'docs', 'report.pdf')) === 'outside');
check('check: a link with an innocent name to a secret is denied', why(path.join(proj, 'innocent.txt')) === 'denied');
check('check: a file the agent pointed at, outside the folder', why(report, rules([report])) === 'ok');
check('check: pointed at through a link, by its real path', why(path.join(proj, 'docs', 'report.pdf'), rules([report])) === 'ok');
check('check: a secret the agent pointed at stays denied', why(secretOut, rules([secretOut])) === 'denied');
check('check: a folder is not a file', why(path.join(proj, 'src')) === 'notFile');
check('check: a missing file', why(path.join(proj, 'gone.txt')) === 'missing');
check('check: a relative path is refused', why('src/app.js') === 'bad');
check('check: a NUL in the path is refused', why(`${proj}/src/app.js\u0000.png`) === 'bad');
check('check: in the free area (home folder) only pointed-at files', why(path.join(HOME, 'Projects', 'shop', 'README.md'), { roots: files.rootsOf([HOME]), mentioned: () => [] }) === 'outside');

// ---- read()
const big = write(path.join(proj, 'big.log'), `${'line of text\n'.repeat(Math.ceil((files.TEXT_MAX + 5000) / 13))}`);
const r1 = files.read(big);
check('read: long text is cut, with a note', r1.kind === 'text' && !!r1.cut && r1.text.length <= files.TEXT_MAX && r1.cut.total === fs.statSync(big).size && r1.text.endsWith('text'));
const bin = write(path.join(proj, 'blob.bin'), Buffer.from([1, 2, 0, 3]));
check('read: binary is not sent as text', files.read(bin).kind === 'binary');
const png = write(path.join(proj, 'shot.png'), Buffer.from('89504e470d0a1a0a', 'hex'));
const r2 = files.read(png);
check('read: an image comes as base64 with its type', r2.kind === 'image' && r2.mime === 'image/png' && Buffer.from(r2.data, 'base64').length === 8);
const huge = path.join(proj, 'huge.png');
fs.writeFileSync(huge, '');
fs.truncateSync(huge, files.MEDIA_MAX + 1);
check('read: an image over the limit is not read', files.read(huge).kind === 'tooBig' && !('data' in files.read(huge)));
const csv = write(path.join(proj, 'data.csv'), 'a,b\n1,2\n');
const r3 = files.read(csv, require('../tables').readTable);
check('read: a CSV as a table', r3.kind === 'table' && r3.table.sheets[0].rows.length === 2);
check('read: HTML as html text', files.read(write(path.join(proj, 'page.html'), '<h1>Hi</h1>')).kind === 'html');

// ---- The window's answers
const session = {
  id: 'c1', nickname: 'Deli Recep', cwd: proj, account: { color: '#d97757' },
  items: [
    { kind: 'tool', toolKind: 'read', status: 'completed', input: '', locations: [{ path: report }], diffs: [] },
    { kind: 'agent', text: `See ${notes}` },
  ],
};
const host = {
  sessionOf: (id) => (id === 'c1' ? session : null),
  chatFiles: () => [path.join(proj, 'README.md'), 'https://example.com/', path.join(proj, '.env')],
  workspaceRoots: () => [],
  // As extension.js finds them: only documents and file:// links; .txt is named here to test it.
  mentionedFiles: (text) => (text.includes(notes) ? [notes] : []),
  accounts: () => [{ directory: path.join(HOME, 'accounts', 'work') }],
  titleOf: () => 'Fix the link',
  log: () => {},
};
const win = phoneFiles.create(host);
const list = win.answer({ kind: 'previews', chat: 'c1' });
const paths = list.ok ? list.data.files.map((f) => f.path) : [];
check('list: the chat\'s own files first', paths[0] === path.join(proj, 'README.md'), JSON.stringify(paths));
check('list: no web addresses and no denied files', !paths.some((p) => /^https?:|\.env$/.test(p)), JSON.stringify(paths));
check('list: recent images of the chat\'s folder', paths.includes(png), JSON.stringify(paths));
check('list: text cards carry their first lines', list.data.files[0].text.startsWith('# Shop'));
const read = (p) => win.answer({ kind: 'file', chat: 'c1', path: p });
check('file: relative to the chat\'s folder', read('src/app.js').ok && read('src/app.js').data.text.includes('console'));
check('file: a tool\'s location outside the folder', read(report).ok);
check('file: a file named in a reply, outside the folder', read(notes).ok);
check('file: .env refused as denied', read('.env').code === 'denied');
check('file: an unmentioned file outside refused', read(path.join(outside, 'id_rsa')).code === 'denied' && read(path.join(HOME, 'Projects', 'other.txt')).ok === false);
write(path.join(HOME, 'unrelated.txt'), 'x');
check('file: an unmentioned file outside the folder', read(path.join(HOME, 'unrelated.txt')).code === 'outside');
check('file: an unknown chat', win.answer({ kind: 'file', chat: 'nope', path: 'x' }).ok === false);
check('file: the real path is given for the hub to check again', read('linked.txt').data.real === notes && read('README.md').data.real === path.join(proj, 'README.md'));

fs.rmSync(HOME, { recursive: true, force: true });
console.log(`\n${passed}/${passed + failed} passed`);
process.exit(failed ? 1 : 0);
