// Account groups: the user puts accounts into groups (work, personal, a client) to keep their use
// apart. Agents of different groups message each other as before, but an agent starts agents only
// with accounts of its own group, so one group's work never runs on another group's tokens unless
// the user starts it. Accounts with no group are a group of their own.

/** A group's name as kept: trimmed, one line, at most 40 characters; '' is no group. */
const clean = (name) => String(name || '').replace(/\s+/g, ' ').trim().slice(0, 40);

/** What two names are compared by: case does not matter ("İş" is "iş"). */
const key = (name) => clean(name).toLocaleLowerCase('tr-TR');

/** Whether two accounts (or group names) are in the same group. */
const same = (a, b) => key(a && typeof a === 'object' ? a.group : a) === key(b && typeof b === 'object' ? b.group : b);

/** The groups in use, each once as first written, sorted. */
function names(accounts) {
  const seen = new Map();
  for (const a of accounts || []) { const g = clean(a.group); if (g && !seen.has(key(g))) { seen.set(key(g), g); } }
  return [...seen.values()].sort((x, y) => x.localeCompare(y, 'tr'));
}

/**
 * Why an agent of `mine` may not start an agent with `account`, for the agent to read; '' when it may.
 * @param {{group?: string}|string} mine the caller's account, or its group's name
 * @param {{group?: string, label?: string}} account the account asked for
 * @param {{group?: string, label?: string, toolName?: string}[]} [all] every account, to name the ones it may use
 */
function refusal(mine, account, all) {
  if (same(mine, account)) { return ''; }
  const said = (g) => (clean(g) ? `the group "${clean(g)}"` : 'no group');
  const own = clean(mine && typeof mine === 'object' ? mine.group : mine);
  const ok = (all || []).filter((a) => same(a, own)).map((a) => a.label).filter(Boolean);
  return `${account.label || 'That account'} is in ${said(account.group)} and your account is in ${said(own)}. An agent starts agents only with accounts of its own group, which the user set to keep their use apart; you can still message agents of other groups.${ok.length ? ` Accounts you may use: ${ok.join(', ')}.` : ''} Ask the user if the work needs another group's account.`;
}

module.exports = { clean, key, same, names, refusal };
