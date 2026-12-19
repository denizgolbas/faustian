// The link preview image (site/images/og.png, 1200×630): the icon, the name, the line from the top
// of the page and the overview screen, drawn by Chrome from local files only.
//
//   node site/tools/shots/og.js        (after desktop.js has made images/overview.webp)
const fs = require('fs');
const path = require('path');
const { playwright, chrome, IMAGES } = require('./capture');

const REPO = path.resolve(__dirname, '..', '..', '..');
const data = (file, type) => `data:${type};base64,${fs.readFileSync(file).toString('base64')}`;

async function main() {
  const icon = data(path.join(REPO, 'assets', 'icon-512.png'), 'image/png');
  const shot = data(path.join(IMAGES, 'overview.webp'), 'image/webp');
  const html = `<!DOCTYPE html><html><head><meta charset="utf-8"><style>
    html, body { margin: 0; width: 1200px; height: 630px; overflow: hidden; background: #0b0b0d; font-family: -apple-system, "Segoe UI", Inter, sans-serif; color: #ececf1; }
    body { background: radial-gradient(900px 500px at 15% 10%, rgba(255,106,61,.20), transparent 60%), #0b0b0d; }
    .text { position: absolute; left: 64px; top: 70px; width: 470px; }
    .name { display: flex; align-items: center; gap: 16px; font-size: 30px; font-weight: 700; letter-spacing: -.01em; }
    .name img { width: 64px; height: 64px; }
    h1 { font-size: 60px; line-height: 1.05; letter-spacing: -.03em; margin: 44px 0 22px; font-weight: 750; }
    h1 em { font-style: normal; color: #ff8f5e; }
    p { font-size: 23px; line-height: 1.4; color: #a3a3ae; margin: 0; }
    .shot { position: absolute; left: 580px; top: 86px; width: 900px; border-radius: 14px; border: 1px solid rgba(255,255,255,.14); box-shadow: 0 30px 80px rgba(0,0,0,.6); }
  </style></head><body>
    <div class="text">
      <div class="name"><img src="${icon}" alt="">Faustian</div>
      <h1>One editor for <em>every coding agent</em></h1>
      <p>Claude Code, Codex, Gemini, OpenCode and others in tabs, each with the account you choose.</p>
    </div>
    <img class="shot" src="${shot}" alt="">
  </body></html>`;
  const browser = await playwright().chromium.launch({ executablePath: chrome(), headless: true });
  try {
    const page = await browser.newPage({ viewport: { width: 1200, height: 630 }, deviceScaleFactor: 1 });
    await page.route('**/*', (r) => (r.request().url().startsWith('data:') ? r.continue() : r.abort()));
    await page.setContent(html);
    await page.waitForTimeout(300);
    const out = path.join(IMAGES, 'og.png');
    fs.writeFileSync(out, await page.screenshot({ type: 'png' }));
    console.log(`saved og.png (${Math.round(fs.statSync(out).size / 1024)} KB)`);
  } finally {
    await browser.close();
  }
}

main().catch((e) => { console.error(e.message || e); process.exit(1); });
