// The leak check: run on the text of every page in sight before a capture is saved. It stops the
// capture if it finds this computer's real name, the real user name or home folder, or any string
// listed in FAUSTIAN_SHOTS_DENY (comma-separated: e-mails, project names; kept in the environment,
// never in the repository).
const os = require('os');

// Read once, when this file loads: preload.js must never be loaded into the process that checks.
const REAL = [os.hostname().replace(/\.local$/, ''), os.userInfo().username, os.homedir()];

function denied() {
  const list = [...REAL];
  for (const s of String(process.env.FAUSTIAN_SHOTS_DENY || '').split(',')) { if (s.trim()) { list.push(s.trim()); } }
  // A short or generic word would match everywhere ("demo", "admin"); those are not a leak.
  return [...new Set(list)].filter((s) => s.length >= 4 && !/^(demo|admin|user|root|runner)$/i.test(s));
}

/** Throws when any of the texts holds a denied string. `where` names the screen for the message. */
function assertClean(texts, where) {
  const words = denied();
  for (const text of [].concat(texts)) {
    const low = String(text).toLowerCase();
    const hit = words.find((w) => low.includes(w.toLowerCase()));
    if (hit && process.env.FAUSTIAN_SHOTS_DEBUG) {
      const at = low.indexOf(hit.toLowerCase());
      console.error(`  around it: ${JSON.stringify(String(text).slice(Math.max(0, at - 80), at + hit.length + 80).split(hit).join('<REAL>'))}`);
    }
    if (hit) { throw new Error(`leak check: ${where} shows "${hit.slice(0, 3)}…" (the real computer, user or a denied name); nothing was saved`); }
  }
}

/** The visible text of a Playwright page and all its frames, with titles and labels. */
async function pageTexts(page) {
  const out = [];
  for (const frame of page.frames()) {
    try {
      out.push(await frame.evaluate(() => `${document.title}\n${document.body ? document.body.innerText : ''}\n${[...document.querySelectorAll('[title],[alt],[aria-label]')].map((e) => e.getAttribute('title') || e.getAttribute('alt') || e.getAttribute('aria-label')).join('\n')}`));
    } catch { /* a frame that went away */ }
  }
  return out;
}

module.exports = { assertClean, pageTexts, denied };
