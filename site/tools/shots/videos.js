// The website's four short videos and its simulator screen, from the same scratch Faustian and demo
// data as the window screens (desktop.js), recorded and encoded by Chrome alone (video.js).
//
//   node site/tools/shots/videos.js [--app path/to/Faustian.app] [agents] [projects] [phone] [simulator]
//
// - agents     one agent asks another through the faustian MCP server; the reply comes into its chat.
// - projects   Start on a work item, its chat opens in a worktree of its own, the agent reports it
//              done, Review, Accept, and the parent turns green.
// - phone      a permission question answered on the phone (the real phone page, in Chrome as an
//              iPhone), and the window's card changing at the same moment, side by side.
// - simulator  one click on Run, the build, the app in the preview beside the chat, a tap. Also
//              saves the still `simulator`.
//
// Every chat runs the scripted agent (desktop/agent.js): no account, no model, no network. The
// simulator is a device of its own, made here and deleted at the end (demo/simulator.js); the app
// is the demo "Shop" (demo/ios). The leak check (check.js) runs at each step of a scene, on the
// window and on the phone page; a hit stops the scene before anything is encoded or saved.
// - A wait inside a recording (the scripted agent, a page, the build) is cut down to a moment, so
//   a video is as long on a busy computer as on an idle one; nothing else is edited.
// - A scene that comes out over 15 seconds or 2 MB saves nothing: run it again.
// macOS only; the simulator scene needs Xcode, and idb for the taps. FAUSTIAN_SHOTS_DEBUG=1
// prints where a scene failed.
const fs = require('fs');
const net = require('net');
const path = require('path');
const { execFileSync } = require('child_process');
const { playwright, chrome, saveWebp, IMAGES } = require('./capture');
const { assertClean, pageTexts } = require('./check');
const video = require('./video');
const demo = require('./desktop/demo');
const hubs = require('./demo/hubs');
const simulator = require('./demo/simulator');
const { DEMO_ADDRESS } = require('./demo/window');
const desktop = require('./desktop');

const { S, PORT, REPO } = desktop;
const WIDTH = 1120;
const HEIGHT = 660;
const ALL = ['agents', 'projects', 'phone', 'simulator'];
const SCENES = process.argv.slice(2).filter((a) => ALL.includes(a));
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const now = () => Date.now() / 1000;

/** Waits until `test` gives something true; throws with `what` when it never does. */
async function until(test, what, ms = 30000, every = 150) {
  const end = Date.now() + ms;
  for (;;) {
    const v = await test();
    if (v) { return v; }
    if (Date.now() > end) { throw new Error(`timed out waiting for ${what}`); }
    await sleep(every);
  }
}

/** The demo iOS app in the shop, and the run configuration a user would have saved for it. */
function addShopApp(shop, device) {
  fs.cpSync(path.join(__dirname, 'demo', 'ios'), path.join(shop, 'ios'), { recursive: true });
  fs.mkdirSync(path.join(shop, '.faustian'), { recursive: true });
  fs.writeFileSync(path.join(shop, '.faustian', 'runs.json'), `${JSON.stringify({ v: 1, runs: [{ name: 'Shop · Xcode', kind: 'xcode', platform: 'ios', folder: 'ios', project: 'Shop.xcodeproj', scheme: 'Shop', device: device.name }] }, null, 2)}\n`);
  const git = (...a) => execFileSync('git', ['-c', 'user.name=Demo', '-c', 'user.email=demo@example.com', ...a], { cwd: shop, stdio: 'ignore' });
  git('add', '.');
  git('commit', '-q', '-m', 'Shop for iOS');
}

/**
 * Joins the window's hub as a second window that lists no chats, to pair a phone the way the
 * pairing screen does: it asks for the link (the QR code's content) and approves the phone.
 */
async function pairer(home) {
  const sock = await until(() => new Promise((r) => { const c = net.connect(path.join(home, '.faustian', 'remote', 'hub.sock')); c.once('connect', () => r(c)); c.once('error', () => r(null)); }), 'the window\'s hub');
  const state = { link: null, approve: null };
  const send = (m) => sock.write(`${JSON.stringify(m)}\n`);
  let buf = '';
  sock.on('data', (d) => {
    buf += d;
    let at;
    while ((at = buf.indexOf('\n')) >= 0) {
      const m = JSON.parse(buf.slice(0, at));
      buf = buf.slice(at + 1);
      if (m.t === 'pairing') { state.link = m.link; }
      if (m.t === 'approve') { state.approve = m; }
      if (m.t === 'request') { send({ t: 'reply', id: m.id, ok: false, error: 'not in the demo' }); }
    }
  });
  sock.on('error', () => {});
  send({ t: 'hello', role: 'window', label: 'MacBook Pro' });
  send({ t: 'chats', list: [] });
  return {
    async link() { send({ t: 'pairStart' }); return until(() => state.link, 'the pairing link'); },
    async approve() { const a = await until(() => state.approve, 'the phone asking to be approved'); send({ t: 'approveAnswer', id: a.id, ok: true }); },
    close() { sock.destroy(); },
  };
}

async function main() {
  const scenes = SCENES.length ? SCENES : ALL;
  const args = process.argv.slice(2);
  const appAt = args.indexOf('--app');
  if (appAt >= 0) { process.env.FAUSTIAN_APP = args[appAt + 1]; }
  let device = null;
  let app = null;
  let browser = null;
  let chromeBrowser = null;
  let pair = null;
  const made = [];
  const cleanup = async () => {
    if (pair) { pair.close(); }
    if (browser) { await browser.close().catch(() => {}); }
    if (chromeBrowser) { await chromeBrowser.close().catch(() => {}); }
    // The window is given time to go: a next run must not find this one still on the debugging port.
    if (app) {
      const gone = new Promise((r) => app.once('exit', r));
      app.kill('SIGTERM');
      await Promise.race([gone, sleep(10000)]);
      await sleep(1500);
    }
    desktop.stopLeftovers();
    if (device) { simulator.remove(); console.log(`deleted the simulator ${simulator.NAME}`); }
  };
  // Stopped from outside (Ctrl+C): the window, the hub and the simulator still go.
  for (const sig of ['SIGINT', 'SIGTERM']) { process.once(sig, () => cleanup().finally(() => process.exit(1))); }
  try {
    if (scenes.includes('simulator')) {
      console.log('making the simulator…');
      device = simulator.create();
      console.log(`  ${simulator.NAME}: ${device.name}, ${device.runtime}`);
    }
    const dirs = desktop.prepare();
    if (device) { addShopApp(dirs.shop, device); }
    // The stand-in xcrun in every scene: with no device of the capture's own, Faustian sees none
    // (a simulator that happens to be booted here would show by its name in the preview).
    const extra = simulator.shim(path.join(S, 'bin'), device ? device.udid : '');
    // Room for the capture's device whatever else runs on this computer: Faustian must not ask
    // to shut another simulator down.
    const settings = path.join(S, 'ud', 'User', 'settings.json');
    fs.writeFileSync(settings, JSON.stringify({ ...JSON.parse(fs.readFileSync(settings, 'utf8')), 'faustian.devices.memoryBudgetGB': 512, 'faustian.devices.maxBooted': 8 }, null, 2));
    // The hub is started first, in plain Node with preload.js, so the phone page names the computer
    // "MacBook Pro" and never this one; the window then joins it as it joins any running hub.
    const s = hubs.scratch(S, dirs.ext);
    await hubs.cli(s, dirs.home, ['jobs'], { timeout: 20000, extra });
    app = await desktop.launch(dirs, extra);
    const pw = playwright();
    chromeBrowser = await pw.chromium.launch({ executablePath: chrome(), headless: true });
    const encoder = await chromeBrowser.newPage();
    browser = await pw.chromium.connectOverCDP(`http://127.0.0.1:${PORT}`);
    const page = browser.contexts().flatMap((c) => c.pages()).find((p) => /workbench/.test(p.url()));
    if (!page) { throw new Error('the workbench page was not found over CDP'); }
    const cdp = await page.context().newCDPSession(page);
    await cdp.send('Emulation.setDeviceMetricsOverride', { width: WIDTH, height: HEIGHT, deviceScaleFactor: 2, mobile: false });
    // A development window says so in its title; a user's window does not. Taken out as it is
    // written, so no frame shows it.
    await page.evaluate(() => {
      const mark = '[Extension Development Host] ';
      const clean = () => {
        const walk = document.createTreeWalker(document.querySelector('.part.titlebar') || document.body, NodeFilter.SHOW_TEXT);
        for (let n = walk.nextNode(); n; n = walk.nextNode()) { if (n.nodeValue.includes(mark)) { n.nodeValue = n.nodeValue.replace(mark, ''); } }
      };
      new MutationObserver(clean).observe(document.body, { subtree: true, childList: true, characterData: true });
      clean();
    });
    await desktop.hubUp(dirs.home);
    await sleep(1500);

    let mouse = { x: WIDTH / 2, y: HEIGHT / 2 };
    const pages = [page];
    // The texts are read at each step, while the recording goes on; a scene's video is encoded only
    // after every one of its checks has passed (checked()).
    let checks = [];
    const check = (where) => { checks.push(Promise.all(pages.map((p) => pageTexts(p))).then((all) => { assertClean(all.flat(), where); return null; }).catch((e) => e)); };
    const checked = async () => { const all = checks; checks = []; const failed = (await Promise.all(all)).find(Boolean); if (failed) { throw failed; } };
    const box = async (target) => {
      const b = await (typeof target === 'string' ? page.locator(target).first() : target).boundingBox();
      if (!b) { throw new Error('something the scene clicks is not on the screen'); }
      return b;
    };
    const centre = (b, fx = 0.5, fy = 0.5) => ({ x: b.x + b.width * fx, y: b.y + b.height * fy });
    /** Moves the pointer to a place in the window and clicks, noting both for the video. */
    const click = async (rec, to, { hold = 180 } = {}) => {
      await video.glide(page, rec, mouse, to);
      mouse = to;
      await sleep(hold);
      await page.mouse.down();
      await video.press(rec, to);
      await page.mouse.up();
    };
    const hover = async (rec, to) => { await video.glide(page, rec, mouse, to); mouse = to; };
    const shot2x = async (p = cdp) => Buffer.from((await p.send('Page.captureScreenshot', { format: 'png' })).data, 'base64');
    const tidy = async () => {
      await page.evaluate(() => { for (const b of document.querySelectorAll('.notifications-toasts .codicon-notifications-clear, .notification-toast .codicon-close')) { b.click(); } });
    };
    const record = (width = WIDTH) => video.startRecording(cdp, { width, height: HEIGHT });
    const resize = (width) => cdp.send('Emulation.setDeviceMetricsOverride', { width, height: HEIGHT, deviceScaleFactor: 2, mobile: false });
    const save = async (name, parts, options) => {
      await checked();
      const out = await video.encode(encoder, parts, IMAGES, name, options);
      made.push(`${name}: ${out.width}×${out.height}, ${out.seconds.toFixed(1)} s`);
    };
    const whole = { size: { width: WIDTH, height: HEIGHT } };
    // A wait inside a recording (for the agent, a page, a build): what it takes beyond `keep`
    // seconds is cut out of the video, so a busy computer does not make a longer one.
    let cuts = [];
    const wait = async (test, what, keep, ms = 30000) => {
      const from = now();
      const v = await until(test, what, ms);
      const to = now();
      if (to - from > keep) { cuts.push([from + keep / 2, to - keep / 2]); }
      return v;
    };
    const row = (text) => page.locator('.part.sidebar .monaco-list-row', { hasText: text }).first();
    const chatFrame = async () => until(async () => {
      for (const f of page.frames()) { try { if (await f.evaluate(() => !!document.getElementById('log') && !!document.getElementById('composer') && document.visibilityState === 'visible')) { return f; } } catch { /* a frame that went away */ } }
      return null;
    }, 'the chat', 20000);
    const start = async (prompt) => {
      const out = await hubs.cli(s, dirs.home, ['start', '--account', 'Work', '--folder', dirs.shop, '--prompt', prompt]);
      console.log(`  faustian start: ${out.split('\n').pop()}`);
    };

    for (const name of scenes) {
      console.log(`${name}…`);
      cuts = [];
      mouse = { x: WIDTH * 0.55, y: HEIGHT * 0.6 };
      await page.mouse.move(mouse.x, mouse.y);

      if (name === 'agents') {
        await desktop.scene(dirs.ext, 'mcpVideo');
        await sleep(1500);
        check('agents, before');
        const rec = await record();
        await sleep(600);
        await desktop.scene(dirs.ext, 'mcpPlay');
        await sleep(1600);
        check('agents, after');
        const poster = await shot2x();
        await save('agents', [{ rec: await rec.stop(), poster }], whole);
      }

      if (name === 'projects') {
        // The demo project with one item of "Coupons" still to do: accepting it completes its parent.
        const status = { ...demo.project.status };
        delete status['One coupon per order'];
        console.log(`  project ${await desktop.makeProject(dirs.home, dirs.shop, status)}`);
        await desktop.scene(dirs.ext, 'projects');
        await sleep(2500);
        await tidy();
        check('projects, the tree');
        const rec = await record();
        await sleep(500);
        const item = row('One coupon per order');
        // A row's buttons show when the pointer is on it: at its right end, where they come up.
        await hover(rec, centre(await box(item), 0.93));
        await click(rec, centre(await box(item.locator('.action-label.codicon-play'))));
        const account = page.locator('.quick-input-widget .monaco-list-row', { hasText: 'Claude Code · Work' }).first();
        await wait(() => account.isVisible(), 'the accounts to choose from', 0.7);
        await click(rec, centre(await box(account), 0.3));
        // The scripted agent reads, edits, commits and reports the item done: it is then to review.
        await wait(async () => /to review/.test(await row('2 Coupons').textContent()), 'the item to be ready for review', 3.2);
        await sleep(500);
        check('projects, the chat');
        await hover(rec, centre(await box(item), 0.93));
        await click(rec, centre(await box(item.locator('.action-label.codicon-eye'))));
        const accept = await wait(async () => {
          for (const f of page.frames()) { const b = f.locator('button.pri', { hasText: 'Accept' }).first(); try { if (await b.isVisible()) { return b; } } catch { /* not this frame */ } }
          return null;
        }, 'the review page', 1.2);
        await sleep(500);
        check('projects, the review');
        await click(rec, centre(await box(accept)));
        await wait(async () => /2\/2/.test(await row('2 Coupons').textContent()), 'the parent to be complete', 0.9);
        await hover(rec, centre(await box(row('2 Coupons')), 0.8, 1.6));
        await sleep(1300);
        const poster = await shot2x();
        await save('projects', [{ rec: await rec.stop(), poster }], { ...whole, cuts });
      }

      if (name === 'phone') {
        // A narrower window, so its chat and the phone fit side by side at a readable size.
        const narrow = 780;
        await resize(narrow);
        await desktop.scene(dirs.ext, 'phoneOn');
        pair = await pairer(dirs.home);
        const ctx = await chromeBrowser.newContext({
          viewport: { width: 390, height: 844 }, deviceScaleFactor: 2, isMobile: true, hasTouch: true, colorScheme: 'dark', locale: 'en-US',
          userAgent: 'Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Mobile/15E148 Safari/604.1',
        });
        const phone = await ctx.newPage();
        phone.on('dialog', (d) => d.accept());
        // The hub's address is the demo one (preload.js); the phone reaches it on this computer.
        await phone.goto((await pair.link()).split(DEMO_ADDRESS).join('127.0.0.1'));
        await pair.approve();
        pages.push(phone);
        // A chat of the window that asks before it installs: the scripted agent's "dependencies" turn.
        await start('Update the outdated dependencies.');
        const chat = await chatFrame();
        await until(async () => /npm install/.test(await chat.locator('#log').innerText()), 'the permission question in the window');
        await desktop.scene(dirs.ext, 'tidy');
        await phone.waitForSelector('.chat', { timeout: 20000 });
        await sleep(1500);
        check('phone, the list');
        const phoneCdp = await ctx.newCDPSession(phone);
        const recWindow = await record(narrow);
        const recPhone = await video.startRecording(phoneCdp, { width: 390, height: 844 });
        let finger = { x: 300, y: 700 };
        const tap = async (locator) => {
          const b = await locator.boundingBox();
          const to = { x: b.x + b.width / 2, y: b.y + b.height / 2 };
          await video.glide(null, recPhone, finger, to, { ms: 450 });
          finger = to;
          await sleep(200);
          video.press(recPhone, to, 220);
          await phone.touchscreen.tap(to.x, to.y);
        };
        await sleep(900);
        await tap(phone.locator('.chat').first());
        const view = await (await phone.waitForSelector('#view iframe')).contentFrame();
        const allow = view.locator('button.pri:visible', { hasText: 'Allow Once' }).first();
        await allow.waitFor({ timeout: 10000 });
        await sleep(1400);
        check('phone, the question');
        await tap(allow);
        await until(async () => /Updated\./.test(await chat.locator('#log').innerText()), 'the window to show the answer');
        await sleep(2200);
        check('phone, answered');
        const [posterWindow, posterPhone] = [await shot2x(), await shot2x(phoneCdp)];
        const [w, p] = [await recWindow.stop(), await recPhone.stop()];
        // The window's chat (its editor area) beside the phone, on one canvas.
        const ed = await box('.part.editor');
        const height = 660;
        const phoneWidth = Math.round(height * 390 / 844 / 2) * 2;
        const crop = { x: Math.round(ed.x), y: Math.round(ed.y), width: Math.round(ed.width), height: Math.round(ed.height) };
        const chatWidth = Math.round(crop.width * height / crop.height / 2) * 2;
        const gap = 28;
        const pad = 20;
        await save('phone', [
          { rec: w, poster: posterWindow, crop, at: { x: pad, y: pad, width: chatWidth, height }, radius: 10 },
          { rec: p, poster: posterPhone, at: { x: pad + chatWidth + gap, y: pad, width: phoneWidth, height }, radius: 26 },
        ], { size: { width: pad * 2 + chatWidth + gap + phoneWidth, height: height + pad * 2 } });
        pages.pop();
        await ctx.close();
        await resize(WIDTH);
      }

      if (name === 'simulator') {
        await desktop.scene(dirs.ext, 'tidy');
        await start('Add a cart badge to the Shop app for iOS.');
        const chat = await chatFrame();
        await until(async () => /cart badge/.test(await chat.locator('#log').innerText()) && /Run it/.test(await chat.locator('#log').innerText()), 'the agent\'s reply');
        const runButton = page.locator('.statusbar-item', { hasText: /Run on/ }).first();
        await runButton.waitFor({ timeout: 30000 });
        await sleep(1000);
        await tidy();
        check('simulator, before');
        const button = centre(await box(runButton));
        const rec = await record();
        await sleep(600);
        await click(rec, button);
        const clicked = now();
        // The build is the long part: what is left of it after two seconds is cut out of the video.
        const screen = await until(async () => {
          // A question from Faustian here (about another device, say) is never answered by the script.
          if (await page.locator('.monaco-dialog-box').count()) { throw new Error(`Faustian asks: ${(await page.locator('.monaco-dialog-box').innerText()).split('\n')[0]}; the scene stops here`); }
          for (const f of page.frames()) { const img = f.locator('img.simimg').first(); try { if (await img.isVisible()) { return img; } } catch { /* not this frame */ } }
          return null;
        }, 'the app\'s screen in the preview', 300000, 250);
        // The device's own screen shows before the app is on it: the run must say it is running.
        await until(async () => {
          if (await page.locator('.monaco-dialog-box').count()) { throw new Error('Faustian asks something; the scene stops here'); }
          return /Running on/.test(await page.locator('.part.statusbar').innerText());
        }, 'the app to be running', 300000, 250);
        const shown = now();
        await sleep(1800);
        check('simulator, the app');
        // Two products added: a tap on each one's Add button, by its place on the app's screen.
        const at = await wait(() => box(screen), 'the screen\'s place', 0.2);
        await click(rec, centre(at, 0.84, 0.228));
        await sleep(900);
        await click(rec, centre(at, 0.84, 0.34));
        await sleep(1800);
        check('simulator, after the tap');
        const poster = await shot2x();
        if (shown - clicked > 2.6) { cuts.push([clicked + 1.8, shown - 0.8]); }
        await save('simulator', [{ rec: await rec.stop(), poster }], { ...whole, cuts });
        // The still: the preview alone, with the run's card and the app on the simulator.
        const pv = await box(page.locator('.editor-group-container').nth(1));
        const still = Buffer.from((await cdp.send('Page.captureScreenshot', { format: 'png', clip: { x: pv.x, y: pv.y, width: pv.width, height: pv.height, scale: 1 } })).data, 'base64');
        await saveWebp(encoder, still, IMAGES, 'simulator');
      }
    }
    console.log(`saved in ${path.relative(REPO, IMAGES)}:\n  ${made.join('\n  ')}`);
  } finally {
    await cleanup();
  }
}

main().then(() => process.exit(0), (e) => { console.error(process.env.FAUSTIAN_SHOTS_DEBUG ? e : e.message || e); process.exit(1); });
