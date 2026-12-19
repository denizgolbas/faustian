// The phone screens for the website: the real hub and phone page, a pretend window with demo
// chats (demo/window.js), and headless Chrome as an iPhone (390×844 at 2×). Pairs, opens the
// screens and saves them as WebP in site/images (LANG_UI=tr: site/images/tr).
//
//   node site/tools/shots/phone.js            English
//   LANG_UI=tr node site/tools/shots/phone.js  Turkish
//
// Needs only Node and Chrome (CHROME=… if it is not in the usual place) and playwright-core
// (npm install in this folder, or PLAYWRIGHT_CORE=…). Every page is leak-checked before a save.
const path = require('path');
const { scratchHome, startDemo, DEMO_ADDRESS } = require('./demo/window');
const { playwright, chrome, saveWebp, pngOf, IMAGES } = require('./capture');
const { assertClean, pageTexts } = require('./check');

const LANG = process.env.LANG_UI || 'en';
const OUT = LANG === 'en' ? IMAGES : path.join(IMAGES, LANG);

async function main() {
  const home = scratchHome(`phone-${LANG}`);
  const demo = await startDemo({ home, lang: LANG });
  const browser = await playwright().chromium.launch({ executablePath: chrome(), headless: true });
  try {
    const ctx = await browser.newContext({
      viewport: { width: 390, height: 844 }, deviceScaleFactor: 2, isMobile: true, hasTouch: true, colorScheme: 'dark',
      userAgent: 'Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Mobile/15E148 Safari/604.1',
      locale: LANG === 'tr' ? 'tr-TR' : 'en-US',
    });
    const page = await ctx.newPage();
    const errors = [];
    page.on('pageerror', (e) => errors.push(e.message));
    page.on('dialog', (d) => d.accept());
    const shot = async (name) => {
      await page.waitForTimeout(800);
      assertClean(await pageTexts(page), name);
      await saveWebp(page, await pngOf(page), OUT, name);
    };

    // The hub's address is the demo one (preload.js); the phone reaches it on this computer.
    const link = (await demo.pairing()).split(DEMO_ADDRESS).join('127.0.0.1');
    await page.goto(link);
    if (!await demo.approveNext()) { throw new Error('the phone never asked to be approved'); }
    await page.waitForSelector('.chat', { timeout: 20000 });
    await shot('phone-list');

    const open = async (nick) => {
      await page.click(`.chat:has-text("${nick}")`);
      const frame = await (await page.waitForSelector('#view iframe')).contentFrame();
      await frame.waitForSelector('#log > *', { timeout: 10000 }).catch(() => {});
    };
    await open('Deli Recep');
    await shot('phone-chat');
    await page.click('#back');
    await page.waitForSelector('.chat');
    await open('Varyemez Temel');
    await shot('phone-permission');
    console.log(`page errors: ${errors.join(' | ') || 'none'}`);
  } finally {
    await browser.close();
    demo.stop();
  }
}

main().then(() => process.exit(0), (e) => { console.error(e.message || e); process.exit(1); });
