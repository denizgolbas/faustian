// What the shell keeps about account groups beside the accounts' own `group` field (accounts.json,
// see accountgroups.js): the order a group's accounts are tried in when one is full, whether that
// switch is offered at all, and whether the user said they use one group. Shared by the Hesaplar
// page (8-hesaplar), the bell's limit rows (15-bildirimler) and the first start (11-ilk-acilis).
// The proposal at the first start (work or personal, from the e-mail's domain) is made here too;
// it reads the e-mail only on this computer and gives the page none of it.
const groups = require('../accountgroups');

const KEY = 'faustian.groups.rules';
/** Mail services people use for themselves: an account signed in with one of these is personal. */
const PERSONAL_MAIL = ['gmail.com', 'googlemail.com', 'outlook.com', 'hotmail.com', 'live.com', 'msn.com', 'icloud.com', 'me.com', 'mac.com', 'yahoo.com', 'ymail.com', 'proton.me', 'protonmail.com', 'pm.me', 'yandex.com', 'yandex.ru', 'gmx.com', 'gmx.de', 'aol.com', 'mail.ru', 'hey.com', 'fastmail.com', 'zoho.com', 'tutanota.com', 'tuta.io'];
const WORK = 'İş';
const PERSONAL = 'Kişisel';

/** The rules as kept, checked: { order: { groupKey: [accountId] }, switchOnFull, oneGroup }. */
function read(store) {
  const raw = (store && store.get(KEY)) || {};
  const order = {};
  if (raw.order && typeof raw.order === 'object') {
    for (const [k, ids] of Object.entries(raw.order).slice(0, 50)) {
      if (Array.isArray(ids)) { order[k] = ids.filter((x) => typeof x === 'string').slice(0, 50); }
    }
  }
  return { order, switchOnFull: raw.switchOnFull !== false, oneGroup: raw.oneGroup === true };
}

function write(store, rules) {
  return store ? Promise.resolve(store.update(KEY, rules)) : Promise.resolve();
}

/** A group's accounts in the order they are tried: the kept order first, then the others as listed. */
function ordered(accounts, group, rules) {
  const mine = (accounts || []).filter((a) => groups.same(a, group));
  const kept = (rules.order[groups.key(group)] || []).map((id) => mine.find((a) => a.id === id)).filter(Boolean);
  return [...kept, ...mine.filter((a) => !kept.includes(a))];
}

/**
 * Where a full account's work goes next: the first account after it in its group's order that is
 * signed in and not full, one with credit before one with a zero balance; null when none is, or the
 * switch is turned off. `rows` carry the usage
 * (common.accountRows: signedIn, full) by id; `accounts` the stored ones (with `group`).
 */
function next(account, accounts, rows, rules) {
  if (!rules.switchOnFull || !account) { return null; }
  const list = ordered(accounts, account.group, rules);
  const at = list.findIndex((a) => a.id === account.id);
  const after = [...list.slice(at + 1), ...list.slice(0, Math.max(0, at))];
  // An account with a zero balance stays a place to go (free models), after those with credit.
  const ready = after.map((a) => ({ a, r: (rows || []).find((x) => x.id === a.id) })).filter((x) => x.r && x.r.signedIn && !x.r.full);
  const pick = ready.find((x) => !x.r.noCredit) || ready[0];
  return pick ? pick.a : null;
}

/** The domain of an e-mail address, lower case; '' when there is none. */
const domainOf = (email) => { const m = /@([^@\s]+)$/.exec(String(email || '').trim()); return m ? m[1].toLowerCase() : ''; };

/**
 * A group for each account that has none, from its e-mail's domain: a personal mail service is
 * Kişisel, any other domain İş; no e-mail, no proposal. With the reason, in counts only.
 * @param {{id: string, group?: string}[]} accounts
 * @param {(id: string) => {email?: string|null}} statusOf
 */
function propose(accounts, statusOf) {
  const out = {};
  let work = 0;
  let personal = 0;
  let unknown = 0;
  for (const a of accounts || []) {
    if (groups.clean(a.group)) { continue; }
    const d = domainOf((statusOf(a.id) || {}).email);
    if (!d) { unknown += 1; continue; }
    if (PERSONAL_MAIL.includes(d)) { out[a.id] = PERSONAL; personal += 1; } else { out[a.id] = WORK; work += 1; }
  }
  const parts = [];
  if (work) { parts.push(`${work === 1 ? 'bir' : work} hesabın e-postası şirket alan adında`); }
  if (personal) { parts.push(`${personal === 1 ? 'bir' : personal} hesabın e-postası kişisel bir posta servisinde`); }
  if (unknown) { parts.push(`${unknown === 1 ? 'bir' : unknown} hesabın e-postası okunamadı, o grupsuz kaldı`); }
  return { groups: out, why: parts.join(', ') };
}

module.exports = { KEY, read, write, ordered, next, propose, domainOf, PERSONAL_MAIL, WORK, PERSONAL };
