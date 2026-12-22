// The usage report's totals per group of accounts: a scratch home with a token log of three
// accounts, two of them in one group. The report says what each group used, in the page and the
// workbook, and says nothing of groups when no chosen account is in one.
// Run: node test/report-groups.test.js
const fs = require('fs');
const os = require('os');
const path = require('path');

const HOME = fs.mkdtempSync(path.join(os.tmpdir(), 'faustian-reportgroups-'));
process.env.HOME = HOME; process.env.USERPROFILE = HOME;
const tokenlog = require('../tokenlog');
const report = require('../report');
const i18n = require('../i18n');

let failed = 0;
let passed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : (extra || '')); };

const turn = (account, total, cost) => tokenlog.record({ at: new Date(2026, 11, 20, 12).getTime(), account, accountName: account, chat: `c-${account}`, tokens: { total, input: total / 2, output: total / 2, cacheRead: 0, cacheWrite: 0 }, ...(cost ? { cost: { amount: cost, currency: 'USD' } } : {}) });
turn('work-a', 1000, 1);
turn('work-a', 500);
turn('work-b', 200, 2);
turn('home', 70);

const ctx = (accounts) => ({ accounts, chat: () => null, first: () => '' });
const filter = { from: '2026-12-01', to: '2026-12-31', accounts: ['work-a', 'work-b', 'home'], topics: false };
const grouped = report.build(filter, ctx([
  { id: 'work-a', name: 'Claude Code · Şirket', color: '#111111', group: 'İş' },
  { id: 'work-b', name: 'Codex · Şirket', color: '#222222', group: ' iş ' },
  { id: 'home', name: 'Claude Code · Ev', color: '#333333', group: '' },
]));
const work = grouped.byGroup.find((g) => g.name === 'İş');
const none = grouped.byGroup.find((g) => !g.name);
check('the turns were read', grouped.turns === 4 && grouped.totals.total === 1770, JSON.stringify(grouped.totals));
check('two rows: the group, then the accounts in none', grouped.byGroup.length === 2 && grouped.byGroup[0] === work && grouped.byGroup[1] === none, JSON.stringify(grouped.byGroup.map((g) => g.name)));
check('a group adds its accounts up, a name written another way included', !!work && work.total.total === 1700 && work.total.turns === 3 && work.total.input === 850 && work.accounts.join() === 'Claude Code · Şirket,Codex · Şirket', JSON.stringify(work));
check('...and their cost', !!work && work.total.cost.USD === 3);
check('the accounts in no group are counted apart', !!none && none.total.total === 70 && none.accounts.join() === 'Claude Code · Ev');
check('the groups add up to the whole', grouped.byGroup.reduce((n, g) => n + g.total.total, 0) === grouped.totals.total);

const opts = { T: i18n.t, locale: 'en-GB', measure: 'all', title: 'Usage' };
let page = '';
try { page = report.html(grouped, opts); } catch (e) { page = `ERROR ${e.message}`; }
check('the page has a table by group', /By Group/.test(page) && /<b>İş<\/b>/.test(page) && /No Group/.test(page), page.slice(0, 200));
let book = null;
try { book = report.sheets(grouped, opts); } catch (e) { book = e; }
check('the workbook is made with the groups in it', book && !(book instanceof Error), String(book && book.message));

const plain = report.build(filter, ctx([
  { id: 'work-a', name: 'A', color: '#111111' }, { id: 'work-b', name: 'B', color: '#222222' }, { id: 'home', name: 'C', color: '#333333' },
]));
check('with no account in a group, nothing is said of groups', plain.byGroup.length === 0 && !/By Group/.test(report.html(plain, opts)));

console.log(`\nreport groups: ${passed} passed, ${failed} failed`);
try { fs.rmSync(HOME, { recursive: true, force: true }); } catch { /* still in use */ }
process.exit(failed ? 1 : 0);
