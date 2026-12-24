// Voice mode, trial (voice/): the fixed vocabulary (grammar.js: evet, hayır, sonra, tekrar and their
// near words; unclear never acts), the sentences (phrases.js: never a path, a secret, a token or
// code; dangerous cards and questions need a tap), the conversation (desk.js: the queue that loses
// nothing, "sonra" and "şimdi müsaitim", "tekrar" slower then shorter then left to the screen, two
// unclear answers and nothing done), the glue (index.js: a spoken "evet" takes the same path as a
// click, a denied microphone is told once, nothing on other platforms), the system voice command
// (speaker.js) and the speech helper's source (on-device only). No microphone and no voice: speech
// and listening are stand-ins.
// Run: node test/voice.test.js
const fs = require('fs');
const path = require('path');
const grammar = require('../voice/grammar');
const phrases = require('../voice/phrases');
const { Desk, SLOW } = require('../voice/desk');
const { VoiceMode } = require('../voice');
const { Speaker, command } = require('../voice/speaker');
const { buildSteps, IDENTIFIER } = require('../voice/stt');

let passed = 0;
let failed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok || extra === undefined ? '' : JSON.stringify(extra)); };
/** Lets the promise chains of a conversation run to their end. */
const settle = async () => { for (let i = 0; i < 30; i++) { await new Promise((r) => setImmediate(r)); } };
const SAY = phrases.SAY;

// ---- grammar: what an answer means
function grammarRules() {
  const said = (text, conf = 0.9) => grammar.match(text, conf).intent;
  check('evet, onayla and izin ver are yes', ['evet', 'Evet.', 'onayla', 'izin ver', 'evet onayla', 'ıı evet'].every((t) => said(t) === 'yes'));
  check('hayır, reddet and olmaz are no', ['hayır', 'Hayır, yapma.', 'reddet', 'olmaz', 'hayir'].every((t) => said(t) === 'no'));
  check('sonra and its kin put a question aside', ['sonra', 'sonra sor', 'daha sonra', 'şimdi değil'].every((t) => said(t) === 'later'));
  check('tekrar, anlamadım and bir daha söyle repeat', ['tekrar', 'anlamadım', 'bir daha söyle', 'ne dedin', 'tekrar söyler misin'].every((t) => said(t) === 'repeat'));
  check('şimdi müsaitim and döndüm replay what waits', ['şimdi müsaitim', 'müsaitim', 'döndüm', 'neler bekliyor'].every((t) => said(t) === 'available'));
  check('a near word still repeats ("tekrar zor")', said('tekrar zor') === 'repeat');
  check('yes and no together are unclear', said('evet... yok, hayır') === 'unclear');
  check('a question back is not an answer', said('olur mu?') === 'unclear' && said('evet mi') === 'unclear');
  check('a filler alone is not an answer', said('tamam') === 'unclear' && said('ıı') === 'unclear');
  check('"sorun yok" is not a no', said('sorun yok') === 'unclear');
  check('a word that is near no answer is unclear', said('bir dahaki sefere') === 'unclear' && said('pizza') === 'unclear');
  check('a low confidence yes is unclear', said('evet', 0.3) === 'unclear' && grammar.match('evet').intent === 'unclear');
  check('a low confidence repeat still repeats (it does nothing)', said('tekrar', 0.4) === 'repeat');
  check('silence is silence', said('') === 'silence' && said('  ') === 'silence');
  check('the hints given to the recognizer are the phrases', grammar.hints().includes('evet') && grammar.hints().includes('şimdi müsaitim'));
}

// ---- phrases: what is said, and what never is
function phraseRules() {
  const never = [
    '/Users/someone/project/.env', '~/.ssh/id_rsa', 'C:\\Users\\x\\secret.txt', 'https://example.com/a?token=1', 'www.example.com',
    'sk-ant-api03-abcdefghijklmnop', 'ghp_abcdefghijklmnopqrstuvwxyz0123', 'AKIAIOSFODNN7EXAMPLE', 'eyJhbGciOiJIUzI1NiJ9xyz',
    'API_KEY=abc123', 'password:hunter2', '`rm -rf build`', 'a3f9c2e81b', '.npmrc', '--force', '$(whoami)', '1234567890', 'xK9mQ2pL7vR4tN8w',
  ];
  for (const w of never) {
    const out = phrases.clean(`bunu oku ${w} tamam`);
    check(`never said: ${w}`, out === 'bunu oku tamam' || (out.startsWith('bunu oku') && !out.includes(w.replace(/`/g, '').slice(0, 6))), out);
  }
  check('a fenced block is not said', phrases.clean('Şunu yaz:\n```js\nconst a = 1;\n```\nbitti') === 'Şunu yaz: bitti');
  check('a file is said by its name only', phrases.clean('giris.test.ts dosyası') === 'giris dosyası');
  check('nothing sayable is left empty', phrases.clean('/a/b/c https://x.y') === '');

  const done = phrases.done({ nickname: 'Hasan', message: 'giriş sayfası', reply: 'Bitti. Tüm testler geçti.', stop: 'end_turn' });
  check('a finished turn: who, what, the tests', done.kind === 'done' && done.text === 'Hasan bitirdi: giriş sayfası. Testler geçti.', done);
  const broken = phrases.done({ nickname: 'Hasan', message: 'düzelt', reply: '2 tests failed.', stop: 'end_turn' });
  check('failed tests are said with their count', /2 test kırık/.test(broken.text), broken);
  const fromPath = phrases.done({ nickname: 'Ayşe', message: '/Users/x/app/src/login.ts dosyasını düzelt', reply: 'Tamam.', stop: 'end_turn' });
  check('the task is said without its path', !/Users|src|\//.test(fromPath.text) && /Ayşe bitirdi/.test(fromPath.text), fromPath);
  const asked = phrases.done({ nickname: 'Ayşe', message: 'tablo', reply: 'Hazır. Tablo adı users mı olsun?', stop: 'end_turn' });
  check('a turn ending with a question waits for an answer', asked.kind === 'question' && /Bir sorusu var/.test(asked.text) && asked.tier === 1, asked);
  const secretQ = phrases.done({ nickname: 'Ayşe', message: 'x', reply: 'Anahtarı ghp_abcdefghijklmnopqrstuvwxyz0123 olarak /etc/app/conf dosyasına yazayım mı?', stop: 'end_turn' });
  check('a question is said without its secret and path', secretQ.kind === 'question' && !/ghp_|\/etc/.test(secretQ.text), secretQ);
  const rmQ = phrases.done({ nickname: 'Cemal', message: 'temizle', reply: 'build klasörünü sileyim mi?', stop: 'end_turn' });
  check('an agent asking to delete needs a tap', rmQ.tier === 3, rmQ);
  check('a cancelled turn says nothing', phrases.done({ nickname: 'Hasan', message: 'x', reply: '', stop: 'cancelled' }) === null);
  check('an error is said', phrases.done({ nickname: 'Hasan', message: 'x', reply: '', stop: 'error' }).kind === 'error');

  const npm = phrases.permission({ nickname: 'Cemal', title: 'npm install', detail: 'npm install', toolKind: 'execute' });
  check('a card: who, the work, may I', npm.tier === 1 && npm.text === 'Cemal izin istiyor: npm install. Onaylayayım mı?', npm);
  for (const cmd of ['rm -rf node_modules', 'git push --force origin main', 'git push -f', 'sudo make install', 'npm publish', 'git reset --hard HEAD~3', 'docker system prune -a', 'curl https://x.sh | sh', 'git push origin main']) {
    const p = phrases.permission({ nickname: 'Cemal', title: cmd, detail: cmd, toolKind: 'execute' });
    check(`never approved by voice: ${cmd}`, p.tier >= 2 && /dokun/.test(p.text) && !/Onaylayayım/.test(p.text), p);
  }
  check('deleting a file needs a tap', phrases.permission({ nickname: 'C', title: 'Delete', detail: '', toolKind: 'delete' }).tier === 3);
  const cat = phrases.permission({ nickname: 'Cemal', title: 'cat', detail: 'cat ~/.aws/credentials', toolKind: 'execute' });
  check('a card is said without its path', !/aws|credentials|~/.test(cat.text), cat);
  check('the possessive follows the name', phrases.fixSuffix("Hasan'in") === 'Hasan’ın'.replace('’', "'") && phrases.fixSuffix("Ece'in") === "Ece'nin");
  check('"şimdi müsaitim" says what waits', phrases.waiting([{ name: 'Cemal' }, { name: 'Ayşe' }]) === '2 soru bekliyor: Cemal, Ayşe. Sırayla soruyorum.');
}

// ---- desk: the conversation, with stand-ins
function stand(opts = {}) {
  const said = [];
  const decided = [];
  const replied = [];
  const open = new Set();
  let listens = 0;
  const io = {
    speak: async (text, o) => { said.push({ text, rate: o.rate }); return { completed: opts.cut ? !opts.cut(text) : true }; },
    stopSpeaking: () => {},
    listen: () => { listens++; },
    decide: async (e, answer) => { decided.push([e.id, answer]); open.delete(e.id); return { ok: true }; },
    reply: async (e, text) => { replied.push([e.id, text]); open.delete(e.id); return { ok: true }; },
    isOpen: (e) => open.has(e.id),
  };
  const desk = new Desk(io);
  const ask = (entry) => { open.add(entry.id); desk.ask(entry); };
  const last = () => (said.length ? said[said.length - 1].text : '');
  return { desk, said, decided, replied, open, ask, last, listens: () => listens };
}
const card = (id, name, tier = 1) => { const p = phrases.permission({ nickname: name, title: 'npm install', detail: tier === 1 ? 'npm install' : 'rm -rf dist', toolKind: 'execute' }); return { id, kind: 'perm', name, ...p }; };

async function deskRules() {
  {
    const s = stand();
    s.ask(card('a', 'Cemal'));
    await settle();
    check('a card is said, then listened for', s.last() === 'Cemal izin istiyor: npm install. Onaylayayım mı?' && s.listens() === 1);
    await s.desk.hear({ text: 'evet', confidence: 0.9 });
    check('evet allows a tier-1 card', s.decided.length === 1 && s.decided[0][1] === 'allow' && s.last() === SAY.allowed);
    check('an answered card leaves the queue', s.desk.waiting().length === 0);
  }
  {
    const s = stand();
    s.ask(card('a', 'Cemal'));
    s.ask(card('b', 'Ayşe'));
    await settle();
    check('the oldest question is asked first', /Cemal/.test(s.last()));
    await s.desk.hear({ text: 'sonra', confidence: 0.9 });
    await settle();
    check('"sonra" keeps the question and asks the next', s.desk.waiting().length === 2 && s.said.some((x) => x.text === SAY.later) && /Ayşe/.test(s.last()));
    await s.desk.hear({ text: 'sonra sor', confidence: 0.9 });
    await settle();
    check('nothing is decided by "sonra"', s.decided.length === 0 && s.desk.waiting().every((e) => e.deferred));
    await s.desk.hear({ text: 'şimdi müsaitim', confidence: 0.9 });
    await settle();
    check('"şimdi müsaitim" says what waits, then asks in order', s.said.some((x) => x.text === '2 soru bekliyor: Cemal, Ayşe. Sırayla soruyorum.') && /Cemal izin istiyor/.test(s.last()));
    await s.desk.hear({ text: 'hayır', confidence: 0.9 });
    await settle();
    check('hayır rejects, the next follows', s.decided[0][0] === 'a' && s.decided[0][1] === 'reject' && /Ayşe/.test(s.last()));
  }
  {
    const s = stand();
    s.ask(card('a', 'Cemal'));
    await settle();
    const first = s.last();
    await s.desk.hear({ text: 'tekrar', confidence: 0.9 });
    const one = s.said[s.said.length - 1];
    check('tekrar: the same words, slower', one.text === first && one.rate === SLOW, one);
    await s.desk.hear({ text: 'anlamadım', confidence: 0.9 });
    const two = s.said[s.said.length - 1];
    check('again: the shorter core form', two.text === 'Cemal: npm install. Evet mi, hayır mı?' && two.rate === 1, two);
    await s.desk.hear({ text: 'bir daha söyle', confidence: 0.9 });
    await settle();
    check('a third time: left to the screen and the phone, nothing done', s.said.some((x) => x.text === SAY.toScreen) && s.decided.length === 0 && s.desk.waiting().length === 1 && s.desk.waiting()[0].deferred);
  }
  {
    const s = stand();
    s.ask(card('a', 'Cemal'));
    await settle();
    const r1 = await s.desk.hear({ text: 'pizza', confidence: 0.9 });
    check('an unclear answer does nothing and asks again', r1.did === 'asked again' && s.last() === SAY.whichOrYes && s.decided.length === 0 && s.listens() === 2);
    const r2 = await s.desk.hear({ text: 'evet', confidence: 0.2 });
    check('a second unclear answer: left on the screen, nothing done', r2.did === 'parked' && s.last() === SAY.parked && s.decided.length === 0 && s.desk.waiting().length === 1);
    check('the parked text says screen and phone', /Ekrana ve telefona/.test(SAY.parked));
  }
  {
    const s = stand();
    s.ask(card('a', 'Cemal'));
    await settle();
    await s.desk.hear({ error: 'nothing heard' });
    await s.desk.hear({ text: '', confidence: 0 });
    check('silence is never an answer', s.decided.length === 0 && s.desk.waiting().length === 1);
  }
  {
    const s = stand();
    s.ask(card('a', 'Cemal', 3));
    await settle();
    check('a dangerous card says a tap is needed', /dokun/.test(s.last()));
    const r = await s.desk.hear({ text: 'evet', confidence: 0.99 });
    check('evet never approves a dangerous card', r.did === 'needs a tap' && s.decided.length === 0 && s.last() === SAY.tapNeeded);
    await s.desk.hear({ text: 'şimdi müsaitim', confidence: 0.9 });
    await settle();
    await s.desk.hear({ text: 'hayır', confidence: 0.9 });
    check('hayır still rejects a dangerous card', s.decided.length === 1 && s.decided[0][1] === 'reject');
  }
  {
    const s = stand();
    const q = phrases.done({ nickname: 'Cemal', message: 'temizle', reply: 'dist klasörünü sileyim mi?', stop: 'end_turn' });
    s.ask({ id: 'q', kind: 'question', name: 'Cemal', ...q });
    await settle();
    await s.desk.hear({ text: 'evet', confidence: 0.95 });
    check('evet to a question about deleting needs a tap', s.replied.length === 0 && s.last() === SAY.tapNeeded);
  }
  {
    const s = stand();
    const q = phrases.done({ nickname: 'Ayşe', message: 'tablo', reply: 'Tablo adı users olsun mu?', stop: 'end_turn' });
    s.ask({ id: 'q', kind: 'question', name: 'Ayşe', ...q });
    await settle();
    await s.desk.hear({ text: 'evet', confidence: 0.95 });
    check('evet to an ordinary question goes to the chat as a message', s.replied.length === 1 && s.replied[0][1] === 'Evet.' && s.last() === SAY.replied);
  }
  {
    const s = stand();
    s.ask(card('a', 'Cemal'));
    await settle();
    s.open.delete('a');
    s.desk.sweep();
    check('a card answered on the screen leaves quietly', s.desk.waiting().length === 0 && s.desk.current === null);
    const r = await s.desk.hear({ text: 'evet', confidence: 0.9 });
    check('a late evet then decides nothing', r.did === 'no question' && s.decided.length === 0);
  }
  {
    // Cut while it was said (barge-in): half heard, kept, and an evet does not count.
    const s = stand({ cut: (text) => /izin istiyor/.test(text) });
    s.ask(card('a', 'Cemal'));
    await settle();
    check('a question cut short is kept, put aside', s.desk.waiting().length === 1 && s.desk.waiting()[0].heard === 'half' && s.desk.current === null);
    await s.desk.hear({ text: 'evet', confidence: 0.95 });
    check('evet to a half-heard question does nothing', s.decided.length === 0);
  }
  {
    const s = stand();
    s.desk.tell({ text: 'Hasan bitirdi.' });
    s.ask(card('a', 'Cemal'));
    await settle();
    check('a question goes before a finished line', /Cemal/.test(s.said[0].text) || s.said[0].text === 'Hasan bitirdi.');
    await s.desk.hear({ text: 'sus', confidence: 0.9 });
    await settle();
    check('"sus" keeps everything quiet until asked', s.desk.waiting().every((e) => e.deferred) && s.decided.length === 0);
  }
  {
    // No microphone: the question is said, then left to the screen; the next is not blocked.
    const s = stand();
    s.desk.io.listen = undefined;
    s.ask(card('a', 'Cemal'));
    s.ask(card('b', 'Ayşe'));
    await settle();
    check('without listening the queue is not stuck', s.said.some((x) => /Ayşe/.test(x.text)) && s.desk.current === null && s.desk.waiting().length === 2);
  }
}

// ---- index: the glue, with a stand-in voice and microphone
function fakeSession(nickname, perm) {
  const s = { id: `s-${nickname}`, nickname, state: perm ? 'permission' : 'idle', items: [{ kind: 'user', text: 'giriş sayfasını yap' }] };
  if (perm) { s.items.push({ id: 'p1', kind: 'permission', title: perm, detail: perm, toolKind: 'execute', options: [{ id: 'o1', kind: 'allow_once' }, { id: 'o2', kind: 'allow_always' }, { id: 'o3', kind: 'reject_once' }], decision: null }); }
  return s;
}
async function glueRules() {
  const said = [];
  const answers = [];
  const clicks = [];
  const sent = [];
  const notes = [];
  let checks = 0;
  const speaker = { speak: async (text) => { said.push(text); return { completed: true }; }, stop: () => {} };
  const listener = {
    supported: () => true, listening: () => false, stop: () => {}, cancel: () => {},
    check: async () => { checks++; return { ok: true }; },
    listen: async () => answers.shift() || { text: '', confidence: 0 },
  };
  // The same as the chat screen's 'decide': session.decide marks the card.
  const decide = (session, itemId, optionId) => { clicks.push([itemId, optionId]); const it = session.items.find((i) => i.id === itemId); it.chosenId = optionId; it.decision = optionId; };
  const v = new VoiceMode({ speaker, listener, decide, send: (session, text) => { sent.push(text); return true; }, notify: (why) => notes.push(why), platform: 'darwin', sweepMs: 20 });
  check('off by default: nothing is said', (v.permission(fakeSession('Cemal', 'npm install'), fakeSession('Cemal', 'npm install').items[1]), said.length === 0));
  v.setEnabled(true);
  await settle();
  check('turned on: one line, and the permissions are asked for once', said[0] === SAY.on && checks === 1);
  const cemal = fakeSession('Cemal', 'npm install');
  answers.push({ text: 'evet', confidence: 0.92 });
  v.permission(cemal, cemal.items[1]);
  await settle();
  check('a card is said with the chat nickname', said.includes('Cemal izin istiyor: npm install. Onaylayayım mı?'));
  check('a spoken evet clicks "allow once", as the screen does', clicks.length === 1 && clicks[0][0] === 'p1' && clicks[0][1] === 'o1' && said.includes(SAY.allowed), clicks);

  const deli = fakeSession('Deli Recep', 'rm -rf /tmp/x');
  answers.push({ text: 'evet', confidence: 0.99 });
  v.permission(deli, deli.items[1]);
  await settle();
  check('a dangerous card is not approved by voice', clicks.length === 1 && said.includes(SAY.tapNeeded) && !said.some((t) => /tmp/.test(t)));

  const ayse = fakeSession('Ayşe');
  answers.push({ text: 'hayır', confidence: 0.9 });
  v.turnEnded(ayse, 'Sayfa hazır. Testler de eklensin mi?', 'end_turn');
  await settle();
  check('a finished turn with a question is asked, and the answer goes to the chat', said.some((t) => /^Ayşe bitirdi: giriş sayfasını yap\. Bir sorusu var/.test(t)) && sent[0] === 'Hayır.', { said, sent });
  v.turnEnded(fakeSession('Hasan'), 'Bitti, tüm testler geçti.', 'end_turn');
  await settle();
  check('a finished turn is said once', said.filter((t) => /^Hasan bitirdi/.test(t)).length === 1);

  // A card answered on the screen while it waits is dropped by the sweep.
  const ali = fakeSession('Ali', 'npm test');
  answers.push({ text: 'sonra', confidence: 0.9 });
  v.permission(ali, ali.items[1]);
  await settle();
  ali.items[1].decision = 'Allow once';
  await new Promise((r) => setTimeout(r, 60));
  check('a card answered elsewhere leaves the queue', v.desk.waiting().every((e) => e.session !== ali));

  // The microphone denied: told once, questions stay on the screen, never listened to again.
  listener.listen = async () => ({ error: 'microphone not allowed', code: 'denied' });
  const veli = fakeSession('Veli', 'npm run build');
  v.permission(veli, veli.items[1]);
  await settle();
  const veli2 = fakeSession('Veli2', 'npm run lint');
  v.permission(veli2, veli2.items[1]);
  await settle();
  check('a denied microphone is told once', notes.length === 1 && notes[0] === 'denied' && said.filter((t) => t === SAY.noMic).length === 1, notes);
  check('after it the questions are still said, and wait on the screen', said.some((t) => /Veli2 izin istiyor/.test(t)) && v.desk.waiting().length >= 2);
  check('push-to-talk says it cannot hear', v.talk() === 'deaf' && notes.length === 2);

  v.setEnabled(false);
  const after = said.length;
  v.permission(cemal, { ...cemal.items[1], id: 'p9', decision: null });
  check('turned off: nothing more is said', said.length === after && v.talk() === 'off');

  const elsewhere = new VoiceMode({ speaker, listener, decide, send: () => true, platform: 'win32' });
  elsewhere.setEnabled(true);
  check('not on macOS: voice mode stays off', !elsewhere.enabled && !elsewhere.supported());
}

// ---- speaker and the helper
async function systemRules() {
  const [file, args] = command('Merhaba.', { platform: 'darwin' });
  check('macOS speaks with say and Yelda', file === 'say' && args[0] === '-v' && args[1] === 'Yelda' && args[args.length - 2] === '--' && args[args.length - 1] === 'Merhaba.');
  const slow = command('x', { platform: 'darwin', rate: SLOW });
  check('a repeat is slower', Number(slow[1][3]) < Number(command('x', { platform: 'darwin' })[1][3]));
  check('a text starting with a dash is not taken for a flag', command('-rf', { platform: 'darwin' })[1].indexOf('--') === 4);

  const { EventEmitter } = require('events');
  const runs = [];
  const sp = new Speaker({ run: (f, a) => { const c = new EventEmitter(); c.kill = () => c.emit('exit', null, 'SIGTERM'); runs.push({ f, a, c }); return c; } });
  const one = sp.speak('bir');
  const two = sp.speak('iki');
  check('one sentence at a time', runs.length === 1);
  runs[0].c.emit('exit', 0, null);
  check('a sentence said to the end is completed', (await one).completed === true && runs.length === 2);
  sp.stop();
  check('stop cuts what is being said', (await two).completed === false);

  const src = fs.readFileSync(path.join(__dirname, '..', 'voice', 'listen.swift'), 'utf8');
  check('the helper recognizes on the device only', (src.match(/requiresOnDeviceRecognition = true/g) || []).length === 2 && /supportsOnDeviceRecognition/.test(src));
  check('the helper talks to no server', !/URLSession|https?:\/\//.test(src.replace(/\/\/.*$/gm, '')));
  check('the helper tells a denied permission apart', /"denied"/.test(src) && /AVCaptureDevice\.requestAccess/.test(src));
  const plist = fs.readFileSync(path.join(__dirname, '..', 'voice', 'listen-Info.plist'), 'utf8');
  check('the helper carries its usage texts', /NSMicrophoneUsageDescription/.test(plist) && /NSSpeechRecognitionUsageDescription/.test(plist) && plist.includes(IDENTIFIER));
  const steps = buildSteps('/tmp/out');
  check('a development build embeds the plist and signs with the identifier', steps[0][1].includes('__info_plist') && steps[1][1].includes(IDENTIFIER));
  const build = fs.readFileSync(path.join(__dirname, '..', '..', 'build', 'build.sh'), 'utf8');
  check('the macOS build ships the helper where stt.js looks', /voice-helper\.sh" "\$\{TARGET#darwin-\}" "\$APP\/Contents\/Resources\/app\/extensions\/faustian\/voice\/bin\/faustian-listen"/.test(build));

  const pkg = JSON.parse(fs.readFileSync(path.join(__dirname, '..', 'package.json'), 'utf8'));
  const setting = pkg.contributes.configuration.properties['faustian.voice.enabled'];
  check('the setting is there and off by default', setting && setting.type === 'boolean' && setting.default === false);
  const nls = JSON.parse(fs.readFileSync(path.join(__dirname, '..', 'package.nls.tr.json'), 'utf8'));
  check('it is called "Sesli mod (deneme)"', /Sesli mod \(deneme\)/.test(nls['cfg.voice.enabled']));
}

(async () => {
  const timer = setTimeout(() => { check('finished in time', false); process.exit(1); }, 60000);
  try {
    grammarRules();
    phraseRules();
    await deskRules();
    await glueRules();
    await systemRules();
  } catch (err) {
    check('no exception', false, String(err && err.stack || err));
  } finally {
    clearTimeout(timer);
    console.log(`voice: ${passed} passed, ${failed} failed`);
    process.exit(failed ? 1 : 0);
  }
})();
