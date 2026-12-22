// Shared by the capture scripts: finding Chrome and playwright-core, and saving WebP stills at two
// sizes (2× for sharp screens, 1× for the rest), encoded by Chrome itself (no image tools needed).
const fs = require('fs');
const os = require('os');
const path = require('path');

/** playwright-core: this folder's dev dependency (npm install here), or PLAYWRIGHT_CORE. */
function playwright() {
  try { return require('playwright-core'); } catch { /* not installed here */ }
  if (process.env.PLAYWRIGHT_CORE) { return require(process.env.PLAYWRIGHT_CORE); }
  throw new Error('playwright-core is missing: run `npm install` in site/tools/shots, or set PLAYWRIGHT_CORE to its folder');
}

/** Chrome or Chromium: CHROME, or the usual places on macOS and Linux. */
function chrome() {
  const candidates = [
    process.env.CHROME,
    '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
    '/Applications/Chromium.app/Contents/MacOS/Chromium',
    '/usr/bin/google-chrome', '/usr/bin/google-chrome-stable', '/usr/bin/chromium', '/usr/bin/chromium-browser',
  ].filter(Boolean);
  const found = candidates.find((c) => fs.existsSync(c));
  if (!found) { throw new Error('Chrome not found: set CHROME to its executable'); }
  return found;
}

/** A PNG of the page (or of a clip of it, in CSS pixels), at the page's device scale. */
async function pngOf(page, clip) {
  return page.screenshot({ type: 'png', ...(clip ? { clip } : {}) });
}

/**
 * Saves a 2× PNG as name.webp, and a half-size copy as name-1x.webp, both encoded by Chrome's own
 * WebP encoder (a canvas in `page`, any Playwright page). Returns the two sizes in pixels.
 * `scales` are the two sizes against the PNG (a PNG that is not 2× is saved as it is, twice).
 */
async function saveWebp(page, png, dir, name, quality = 0.8, scales = [1, 0.5]) {
  fs.mkdirSync(dir, { recursive: true });
  const out = await page.evaluate(async ({ data, q, s }) => {
    const img = new Image();
    img.src = `data:image/png;base64,${data}`;
    await img.decode();
    const encode = (scale) => {
      const c = document.createElement('canvas');
      c.width = Math.round(img.naturalWidth * scale);
      c.height = Math.round(img.naturalHeight * scale);
      const g = c.getContext('2d');
      g.imageSmoothingQuality = 'high';
      g.drawImage(img, 0, 0, c.width, c.height);
      return { data: c.toDataURL('image/webp', q).split(',')[1], width: c.width, height: c.height };
    };
    return s.map(encode);
  }, { data: png.toString('base64'), q: quality, s: scales });
  const [two, one] = out;
  fs.writeFileSync(path.join(dir, `${name}.webp`), Buffer.from(two.data, 'base64'));
  fs.writeFileSync(path.join(dir, `${name}-1x.webp`), Buffer.from(one.data, 'base64'));
  console.log(`saved ${name}.webp ${two.width}×${two.height} (${Math.round(two.data.length * 0.75 / 1024)} KB) and ${name}-1x.webp (${Math.round(one.data.length * 0.75 / 1024)} KB)`);
  return { width: one.width, height: one.height };
}

/** Where the site's images live; a language's own images go in a folder named by its code. */
const IMAGES = path.resolve(__dirname, '..', '..', 'images');

module.exports = { playwright, chrome, saveWebp, pngOf, IMAGES, scratch: () => path.join(os.tmpdir(), 'faustian-demo') };
