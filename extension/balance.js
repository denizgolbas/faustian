// An account with a zero balance is information, not a block. DeepSeek reports its balance; OpenCode
// (which DeepSeek runs on) also offers free models that need none, so such an account stays usable:
// it is never skipped, disabled or counted as "at its limit". It may rank below accounts that have
// credit. This file says when a status means a zero balance, how to word it, which of an agent's
// models are free, and whether an error from a provider is about money (balance or credit) rather
// than a usage limit. Only Node's own modules and i18n.js are used: the hub and a job's runner use it too.
const i18n = require('./i18n');

/** Tools that offer free models (OpenCode Zen's), so a zero balance still leaves them usable. */
const FREE_TOOLS = new Set(['opencode', 'deepseek']);

/** Whether an account's status (usage.js AccountStatus, or a summary carrying its fields) says the balance is used up. */
function isEmpty(st) {
  return !!st && (st.balanceEmpty === true || st.note === 'dsBalanceEmpty');
}

/** "0.00 USD" as written in a language ("0,00 USD" in Turkish); several currencies joined with " · ". */
function amountText(st, lang = i18n.language()) {
  const raw = String((st && (st.balance || st.plan)) || '');
  const parts = raw.split('·').map((p) => p.trim()).filter((p) => /^-?\d+(?:\.\d+)?\s+[A-Z]{3}$/.test(p));
  const shown = parts.length ? parts : ['0.00 USD'];
  return shown.map((p) => (lang === 'tr' ? p.replace('.', ',') : p)).join(' · ');
}

/** A table of strings for a language, whatever the editor's language is. */
const words = (lang) => { const all = i18n.tables(); return all[lang] || all.en; };

/**
 * The account's balance line: "Bakiye 0,00 USD · ücretsiz modeller kullanılabilir" (Turkish) or
 * "Balance 0.00 USD · free models available". '' when the balance is not used up.
 * @param {object} st The account's status.
 * @param {{lang?: string, tool?: string}} [opts] `tool`: a tool without free models gets only the amount.
 */
function line(st, opts = {}) {
  if (!isEmpty(st)) { return ''; }
  const lang = opts.lang || i18n.language();
  const free = !opts.tool || FREE_TOOLS.has(opts.tool);
  return words(lang)[free ? 'balanceZeroFree' : 'balanceZero'].replace('{0}', amountText(st, lang));
}

/** Whether a model choice of an agent is free: OpenCode Zen's free models ("…-free", "… Free", Big Pickle). */
function isFreeModel(choice) {
  if (!choice) { return false; }
  const text = `${choice.value || ''} ${choice.name || ''}`;
  return /(?:^|[\s/(_-])free\b/i.test(text) || /\bbig[\s-]?pickle\b/i.test(text);
}

/** Whether a session option is the agent's model. */
const isModelOption = (o) => !!o && (o.category === 'model' || (!o.category && /model/i.test(o.id || '')));

/**
 * The free model an agent offers (from its ACP config options, session.js parseOptions), OpenCode's
 * own first (for a DeepSeek card, `tool` 'deepseek', its free DeepSeek model): `{id, value, name, current}`, where `current` says it is already the one in use; null
 * when the agent offers none.
 */
function freeModel(options, tool) {
  const opt = (Array.isArray(options) ? options : []).find(isModelOption);
  if (!opt || !Array.isArray(opt.choices)) { return null; }
  const free = opt.choices.filter(isFreeModel);
  if (!free.length) { return null; }
  // A DeepSeek card keeps to DeepSeek: OpenCode Zen's free DeepSeek model before any other free one.
  const own = tool === 'deepseek' ? free.find((c) => /^opencode\/deepseek/i.test(c.value)) : null;
  // Never another vendor's free model for a DeepSeek card, even when that one is the agent's current.
  const pick = own || free.find((c) => c.value === opt.current) || free.find((c) => /^opencode\//i.test(c.value)) || free[0];
  return { id: opt.id, value: pick.value, name: pick.name || pick.value, current: pick.value === opt.current };
}

/**
 * Whether an error from an agent or its provider is about money: a used-up balance, too little
 * credit, a payment needed. A usage limit or rate limit (429, "usage limit reached") is not.
 */
const BALANCE_ERROR = /insufficient[\s_]+(?:account[\s_]+)?(?:balance|credits?|funds|quota)|credit balance (?:is )?too low|out of credits?|no (?:remaining )?credits?\b|not enough (?:credits?|balance)|balance (?:is )?(?:insufficient|exhausted|too low|empty|used up|zero)|zero balance|payment required|\b402\b|exceeded your current quota|billing (?:hard limit|details)|top ?up your (?:balance|account|credits?)/i;
function isBalanceError(text) {
  return BALANCE_ERROR.test(String(text || ''));
}

/** A provider's error cut to its first useful line, for a notice or a run's reason. */
function shortError(text, max = 200) {
  const s = String(text || '').replace(/\s+/g, ' ').trim();
  return s.length > max ? `${s.slice(0, max - 1)}…` : s;
}

/**
 * Orders accounts so the ones with credit come first and those with a zero balance after them;
 * otherwise the order stays as it was. `emptyOf(account)` says whether one has a zero balance.
 */
function creditFirst(list, emptyOf) {
  return list.map((a, i) => ({ a, i, e: emptyOf(a) ? 1 : 0 })).sort((x, y) => x.e - y.e || x.i - y.i).map((x) => x.a);
}

module.exports = { FREE_TOOLS, isEmpty, amountText, line, isFreeModel, isModelOption, freeModel, isBalanceError, shortError, creditFirst };
