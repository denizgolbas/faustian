// Removing a paired phone, over a real hub in a scratch home with one phone paired (devices.json)
// and a window made of the real window code: the phone list is asked of the hub again and again
// without a question getting lost, and a phone the user removes (the shell's Computers page, the
// classic Computers sidebar) leaves the list at once and does not come back.
// Run: node test/remove-phone.test.js
const fs = require('fs');
const os = require('os');
const path = require('path');

const HOME = fs.mkdtempSync(path.join(os.tmpdir(), 'faustian-remove-phone-'));
process.env.HOME = HOME; process.env.USERPROFILE = HOME;
const DIR = path.join(HOME, '.faustian', 'remote');
fs.mkdirSync(DIR, { recursive: true });
const PHONES = [{ id: 'dev-a', name: 'Test Phone A', created: 1, lastSeen: 2 }, { id: 'dev-b', name: 'Test Phone B', created: 3, lastSeen: 4 }];
fs.writeFileSync(path.join(DIR, 'devices.json'), JSON.stringify(PHONES));
const { check, counts, startHub, fakeWindow } = require('./fakes');

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const until = async (fn, ms = 3000) => { const end = Date.now() + ms; while (Date.now() < end) { if (fn()) { return true; } await sleep(20); } return !!fn(); };
const within = (p, ms) => Promise.race([p, sleep(ms).then(() => 'no answer')]);
const ids = (list) => (Array.isArray(list) ? list.map((p) => p.id).join(',') : String(list));
const onDisk = () => ids(JSON.parse(fs.readFileSync(path.join(DIR, 'devices.json'), 'utf8')));

async function main() {
  const hub = await startHub();
  process.on('exit', () => { try { hub.kill(); } catch { /* gone */ } try { fs.rmSync(HOME, { recursive: true, force: true }); } catch { /* the hub was still writing */ } });
  const win = await fakeWindow('One', {}, { ui: true });
  const i18n = require('../i18n');
  win.answer = (text, buttons) => buttons.find((b) => b === i18n.t('remoteRevokeYes'));

  // ---- asking the hub for the list: no question takes the place of a later one
  const t0 = Date.now();
  const first = await within(win.remote.phones(), 2000);
  check('the hub lists the paired phones', ids(first) === 'dev-a,dev-b', first);
  // The first question's 3 s run out while a later one waits for its answer (the event loop is
  // busy past that moment): before, the old timer took the later question's place, the later one
  // waited for good, and so did everyone who asked after it (the lists kept a removed phone).
  await sleep(Math.max(0, 3000 - (Date.now() - t0) - 10));
  const second = win.remote.phones();
  while (Date.now() - t0 < 3040) { /* busy */ }
  check('a question asked as an earlier one\'s time runs out is answered', ids(await within(second, 2000)) === 'dev-a,dev-b');
  check('...and so is the next one', ids(await within(win.remote.phones(), 2000)) === 'dev-a,dev-b');

  // ---- the shell's Computers page
  win.ui.refreshPhones();
  await until(() => ids(win.ui.phonesNow()) === 'dev-a,dev-b');
  check('the window knows both phones', ids(win.ui.phonesNow()) === 'dev-a,dev-b', win.ui.phonesNow());
  const computers = require('../shell/panels/computers');
  let provider = null;
  const shell = { layer: 'computers', refreshed: 0, registerPanel: (n, p) => { provider = p; }, refresh() { shell.refreshed++; }, openLayer: () => {}, closeLayer: () => {} };
  computers.register(shell, { machinesui: win.ui, remote: win.remote, sessions: () => [], log: () => {} });
  provider.opened();
  await sleep(50);
  check('the page lists both phones', ids(provider.data().phones) === 'dev-a,dev-b', provider.data().phones);
  // A reading of the list is under way when the user confirms: its answer still has the phone.
  win.ui.refreshPhones();
  const before = shell.refreshed;
  provider.onMessage({ op: 'removePhone', id: 'dev-a' });
  await sleep(0);
  await sleep(0);
  check('the user was asked before the phone was removed', win.warnings.some((w) => w.includes('Test Phone A')), win.warnings);
  check('right after confirming, the phone has left the page', ids(provider.data().phones) === 'dev-b', provider.data().phones);
  check('...and the page was drawn again at once', shell.refreshed > before, shell.refreshed);
  await sleep(1200);
  check('the hub removed it', onDisk() === 'dev-b', onDisk());
  check('it does not come back with a reading from before the removal', ids(provider.data().phones) === 'dev-b' && ids(win.ui.phonesNow()) === 'dev-b', win.ui.phonesNow());
  const asked = win.warnings.length;
  provider.onMessage({ op: 'removePhone', id: 'dev-a' });
  await sleep(50);
  check('a removed phone cannot be removed again (it is not on the page)', win.warnings.length === asked);

  // ---- the classic Computers sidebar
  const tree = win.trees.get('faustian.computers');
  check('the sidebar lists the phone left', (tree.getChildren().find((n) => n.kind === 'phones') || { children: [] }).children.map((n) => n.phone).join() === 'dev-b');
  const redrawn = win.redrawn.get('faustian.computers');
  const pageDrawn = shell.refreshed;
  const removing = win.commands.get('faustian.remote.removePhone')({ phone: 'dev-b', label: 'Test Phone B' });
  await removing;
  check('the sidebar\'s Remove: the phone leaves the list at once', ids(win.ui.phonesNow()) === '' && win.redrawn.get('faustian.computers') > redrawn, win.ui.phonesNow());
  const rows = (nodes) => nodes.flatMap((n) => [n, ...rows(tree.getChildren(n) || [])]);
  check('...the sidebar has no phone row left', !rows(tree.getChildren()).some((n) => n.kind === 'phone'), rows(tree.getChildren()).map((n) => n.label));
  await sleep(1200);
  check('...the hub removed it and it stays gone', onDisk() === '' && ids(win.ui.phonesNow()) === '', [onDisk(), win.ui.phonesNow()]);
  check('the open page was drawn again when the list changed elsewhere', shell.refreshed > pageDrawn && ids(provider.data().phones) === '', shell.refreshed);

  const { passed, failed } = counts();
  console.log(`\nremove phone: ${passed} passed, ${failed} failed`);
  process.exit(failed ? 1 : 0);
}

main().catch((err) => { console.error(err); process.exit(1); });
