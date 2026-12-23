// An ended job run as a page (jobs/runview.js): Turkish words, the account's label, no raw
// trigger word or empty "› " heading, and skip reasons in the interface language.
// Run: node test/jobs-runview.test.js
const fs = require('fs');
const path = require('path');
const i18n = require('../i18n');
const { runHtml, skipReason, reasonWords } = require('../jobs/runview');

let passed = 0;
let failed = 0;
function check(name, ok, detail) {
  if (ok) { passed++; console.log(`PASS ${name}`); } else { failed++; console.log(`FAIL ${name}`, detail === undefined ? '' : JSON.stringify(detail)); }
}

i18n.setLanguage('tr');
const t = i18n.t;
const when = (ms) => (ms ? `t${ms}` : '');
const accounts = [{ id: 'codex-ev', label: 'Ev', tool: 'codex' }];
const toolName = (x) => ({ codex: 'Codex' }[x] || x);
const rec = {
  run: 'r1', name: 'Gece raporu', outcome: 'done', reason: '', trigger: 'launch', account: 'codex-ev', start: 1, end: 2, turns: 2, tokens: 1500,
  decisions: [{ what: 'execute: git status', answer: 'allow_once', by: 'editor' }],
  transcript: { items: [{ kind: 'user', label: null, text: 'Testleri çalıştır' }, { kind: 'agent', text: 'Tamam <b>bitti</b>' }, { kind: 'tool', title: 'npm test', status: 'completed' }] },
};
const html = runHtml(rec, { t, when, accounts, toolName, cspSource: 'vscode-resource:' });
const body = html.slice(html.indexOf('<body>'));
check('no empty "› " heading for a prompt with no label', !/›/.test(body) && body.includes('İstem'), body);
check('the trigger is words, not "launch"', !/\blaunch\b/.test(body) && body.includes('Elle başlatıldı'));
check('the account by its label, not its id', body.includes('Codex · Ev') && !body.includes('codex-ev'));
check('turns and tokens in Turkish', body.includes('2 tur · 1500 token') && !/turns|tokens/.test(body));
check('a decision in words', body.includes('izin verildi') && body.includes('(sen)') && !body.includes('allow_once'));
check('the agent\'s text is escaped', body.includes('Tamam &lt;b&gt;bitti&lt;/b&gt;'));
check('the page runs no scripts', !/<script/i.test(html) && /default-src 'none'/.test(html));
check('a gone account shows nothing rather than its id', !runHtml({ ...rec, account: 'old-id' }, { t, when, accounts, toolName }).includes('old-id'));
check('no transcript says so', runHtml({ ...rec, transcript: { items: [] } }, { t, when, accounts, toolName }).includes('saklanmadı'));

check('skip reasons in Turkish', skipReason('runsPerDay: 3 today', t) === 'günlük sınır doldu' && skipReason('missed', t) === 'bilgisayar uykudaydı' && skipReason('automatic approval is not confirmed in the editor', t) === 'otomatik onay onaylanmadı');
check('an unknown skip reason is still Turkish', skipReason('something new', t) === 'başlatılamadı');
check('a stop names who stopped it', reasonWords('cancelled', 'by Ada before it started', t) === 'Ada durdurdu');
check('a lost runner is Faustian\'s words', reasonWords('failed', 'the runner ended unexpectedly', t) === 'Faustian çalışmayı bitiremedi');
check('a balance failure is said in words, the provider reason kept', reasonWords('failed', 'balance: Insufficient Balance', t) === 'hesabın bakiyesi yetmedi (Insufficient Balance)');
check('a skipped page says why in Turkish', runHtml({ ...rec, outcome: 'skipped', reason: 'paused', transcript: null }, { t, when, accounts, toolName }).includes('atlandı: görev duraklatılmış'));

i18n.setLanguage('en');
check('English has the same words', skipReason('paused', i18n.t) === 'the job is paused' && i18n.t('jobRunStats', 1, 2) === '1 turns · 2 tokens');

const win = fs.readFileSync(path.join(__dirname, '..', 'jobs', 'window.js'), 'utf8');
check('the transcript is a page, not an Untitled document', !/openTextDocument\(\{ language: 'markdown'/.test(win) && /createWebviewPanel\('faustianRunRecord'/.test(win));
check('skip notices pass the reason through skipReason', (win.match(/jobSkippedMsg', [^)]*skipReason\(/g) || []).length === 2, win.match(/jobSkippedMsg[^;]*/g));

console.log(`\njobs run view: ${passed} passed, ${failed} failed`);
process.exit(failed ? 1 : 0);
