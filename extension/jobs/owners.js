// Who runs which job, when Faustian 2 and the Faustian Preview share the jobs folder. A job runs in
// one app only: `~/.faustian/jobs/owners.json` names the owner of a job that was moved,
//   { "v": 1, "jobs": { "morning": { "owner": "faustian-preview", "since": "…", "root": "…" } } }
// and `jobs/owners.lock` (created with O_EXCL, stale after 30 s) keeps the two from deciding at the
// same moment. Faustian 2 never writes owners.json; it only reads it and takes the lock while it
// decides what is due.
// Faustian 2 owns a job that has no entry, and every job when there is no file. Everything else fails
// safe: a file or an entry that cannot be understood means the job is NOT run here (a job that does
// not run shows in the history; one that runs twice costs tokens twice).
const fs = require('fs');
const path = require('path');
const crypto = require('crypto');

/** The owner name of Faustian 2. */
const V2 = 'faustian2';
const OWNERS = 'owners.json';
const LOCK = 'owners.lock';
/** A lock older than this is left over from a program that died, and is taken over. */
const STALE_MS = 30 * 1000;
/** The real clock, taken now: a lock's age is measured against file times, which are real whatever a test does to Date. */
const wall = Date.now.bind(Date);

/**
 * Reads owners.json from the jobs folder `dir`.
 * @returns {{state: 'none'|'ok'|'unreadable', jobs: object, why: string}}
 */
function read(dir) {
  let text;
  try { text = fs.readFileSync(path.join(dir, OWNERS), 'utf8'); } catch (error) {
    return error && error.code === 'ENOENT' ? { state: 'none', jobs: {}, why: '' } : { state: 'unreadable', jobs: {}, why: `cannot be read (${error && error.code})` };
  }
  let data;
  try { data = JSON.parse(text); } catch { return { state: 'unreadable', jobs: {}, why: 'is not JSON' }; }
  if (!data || typeof data !== 'object' || Array.isArray(data)) { return { state: 'unreadable', jobs: {}, why: 'is not an object' }; }
  if (data.v !== 1) { return { state: 'unreadable', jobs: {}, why: `has version ${JSON.stringify(data.v)}, not 1` }; }
  if (!data.jobs || typeof data.jobs !== 'object' || Array.isArray(data.jobs)) { return { state: 'unreadable', jobs: {}, why: 'has no jobs object' }; }
  return { state: 'ok', jobs: data.jobs, why: '' };
}

/**
 * Who owns a job: the owner's name, or null when it cannot be told (then nobody runs it here).
 * No file, or no entry for the job: Faustian 2.
 */
function ownerOf(found, id) {
  if (found.state === 'none') { return V2; }
  if (found.state !== 'ok') { return null; }
  if (!Object.prototype.hasOwnProperty.call(found.jobs, id)) { return V2; }
  const entry = found.jobs[id];
  return entry && typeof entry === 'object' && typeof entry.owner === 'string' && entry.owner ? entry.owner : null;
}

/** Whether Faustian 2 may run the job. */
const mine = (found, id) => ownerOf(found, id) === V2;

/**
 * Lets go of the lock if it is still ours: it is moved aside (one step, so nobody else's new lock is
 * unlinked by a look that came too early), read, and deleted when it carries our id; otherwise it is
 * put back for its holder. A lock that is empty, unreadable or carries no id is not ours either.
 */
function release(lock, id) {
  const aside = `${lock}.release-${process.pid}-${crypto.randomBytes(3).toString('hex')}`;
  try { fs.renameSync(lock, aside); } catch { return; } // already gone: taken over and released by someone else
  // Ours only when it says so: an empty, unreadable or id-less lock is someone else's (or a taken-over
  // one being written) and is put back; if it was really ours it goes stale after 30 s and is taken over.
  let ours = false;
  try { const held = JSON.parse(fs.readFileSync(aside, 'utf8')); ours = !!held && typeof held === 'object' && held.id === id; } catch { ours = false; }
  if (!ours) { try { fs.linkSync(aside, lock); } catch { /* someone made a lock meanwhile: known, see the pull request */ } }
  try { fs.unlinkSync(aside); } catch { /* ignore */ }
}

/**
 * Takes the lock. Returns `{ok: true, release}`; or `{ok: false, reason}` where `busy` is a lock
 * that someone holds (less than 30 s old) and `error` is anything else (a folder that cannot be
 * written): in both cases the caller does nothing.
 * A lock older than 30 s is taken over: it is renamed away first (one winner when two look at the
 * same time), and put back if it turns out to have been renewed after all.
 */
function acquire(dir, { now = wall } = {}) {
  const lock = path.join(dir, LOCK);
  const make = () => {
    // The lock says whose it is, so that a holder that was paused past the 30 s (a laptop asleep in the
    // middle of a decision) and finds its lock taken over does not delete the new holder's lock.
    const id = crypto.randomBytes(8).toString('hex');
    const fd = fs.openSync(lock, 'wx', 0o600);
    try { fs.writeSync(fd, JSON.stringify({ pid: process.pid, id, at: new Date(now()).toISOString() })); } finally { fs.closeSync(fd); }
    return { ok: true, release: () => release(lock, id) };
  };
  for (let attempt = 0; attempt < 2; attempt++) {
    try { return make(); } catch (error) {
      if (!error || error.code !== 'EEXIST') { return { ok: false, reason: 'error', error: String((error && error.code) || error) }; }
    }
    let age;
    try { age = now() - fs.statSync(lock).mtimeMs; } catch { continue; } // gone between the two: try again
    if (age <= STALE_MS) { return { ok: false, reason: 'busy' }; }
    const aside = `${lock}.stale-${process.pid}-${crypto.randomBytes(3).toString('hex')}`;
    try { fs.renameSync(lock, aside); } catch { continue; } // someone else took it over first
    let still = true;
    try { still = now() - fs.statSync(aside).mtimeMs > STALE_MS; } catch { /* gone: nothing to put back */ still = true; }
    if (still) { try { fs.unlinkSync(aside); } catch { /* ignore */ } } else {
      // It was renewed between the look and the rename: put it back; whoever holds it carries on.
      try { fs.linkSync(aside, lock); } catch { /* a new lock was made meanwhile */ }
      try { fs.unlinkSync(aside); } catch { /* ignore */ }
      return { ok: false, reason: 'busy' };
    }
  }
  return { ok: false, reason: 'busy' };
}

module.exports = { V2, OWNERS, LOCK, STALE_MS, read, ownerOf, mine, acquire };
