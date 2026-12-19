// Sign-in pages in a browser profile of their own per account. A sign-in opened in the everyday
// browser is approved with whatever account is already open there; a profile per account keeps
// each account's cookies apart, so the page always shows that account and remembers it next time.
const fs = require('fs');
const os = require('os');
const path = require('path');
const { spawn } = require('child_process');
const { findBrowser } = require('./report');

const DIR = path.join(os.homedir(), '.faustian', 'browser');

/** The browser profile folder of an account. */
const profileOf = (accountId) => path.join(DIR, accountId.replace(/[^\w.-]/g, '_'));

/** The file the opener writes each address it opened to, so the caller knows it was opened. */
const openedFile = (accountId) => path.join(DIR, `${accountId.replace(/[^\w.-]/g, '_')}.opened`);

/**
 * Opens an address in the account's own browser window. Without a Chromium-family browser it
 * opens in the default browser and returns false.
 * @returns {boolean} True when the account's own profile was used.
 */
function open(accountId, url) {
  const browser = findBrowser();
  if (!browser) {
    require('./platform').openDefault(url);
    return false;
  }
  fs.mkdirSync(profileOf(accountId), { recursive: true, mode: 0o700 });
  spawn(browser, [`--user-data-dir=${profileOf(accountId)}`, '--no-first-run', '--no-default-browser-check', `--app=${url}`], { detached: true, stdio: 'ignore' }).unref();
  return true;
}

/**
 * A small program to hand to a tool as its BROWSER: it opens the address it is given in the
 * account's own window (the default browser without a Chromium-family one) and notes it.
 * @returns {string} Its path.
 */
function opener(accountId) {
  fs.mkdirSync(DIR, { recursive: true, mode: 0o700 });
  const browser = findBrowser();
  if (process.platform === 'win32') { return windowsOpener(accountId, browser); }
  const q = (s) => `'${String(s).replace(/'/g, "'\\''")}'`;
  const file = path.join(DIR, `open-${accountId.replace(/[^\w.-]/g, '_')}.sh`);
  const launch = browser
    ? `mkdir -p ${q(profileOf(accountId))}\n${q(browser)} --user-data-dir=${q(profileOf(accountId))} --no-first-run --no-default-browser-check --app="$1" >/dev/null 2>&1 &`
    : `${process.platform === 'darwin' ? 'open' : 'xdg-open'} "$1" >/dev/null 2>&1 &`;
  fs.writeFileSync(file, `#!/bin/sh\n# Opens a sign-in page for one Faustian account in its own browser profile.\nprintf '%s\\n' "$1" >> ${q(openedFile(accountId))}\n${launch}\nexit 0\n`, { mode: 0o700 });
  return file;
}

/**
 * The opener on Windows: a batch file. The address comes in quoted (%1 keeps the quotes), so an `&`
 * in it stays part of it; `start` returns at once, as the shell script's `&` does.
 */
function windowsOpener(accountId, browser) {
  const file = path.join(DIR, `open-${accountId.replace(/[^\w.-]/g, '_')}.cmd`);
  const launch = browser
    ? `if not exist "${profileOf(accountId)}" mkdir "${profileOf(accountId)}"\r\nstart "" "${browser}" "--user-data-dir=${profileOf(accountId)}" --no-first-run --no-default-browser-check --app=%1`
    : 'start "" %1';
  fs.writeFileSync(file, `@echo off\r\nrem Opens a sign-in page for one Faustian account in its own browser profile.\r\n>> "${openedFile(accountId)}" echo %1\r\n${launch}\r\nexit /b 0\r\n`);
  return file;
}

/** Opens an address in the user's usual browser, exactly as given. */
function openUsual(url) {
  require('./platform').openDefault(url);
}

module.exports = { open, openUsual, opener, openedFile, profileOf, hasBrowser: () => !!findBrowser() };
