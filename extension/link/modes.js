// Which chat options let an agent act without asking: its automatic modes (Claude's
// bypassPermissions, Codex's full access, Gemini's yolo and the like). The CLI asks for a typed
// confirmation before choosing one, and later voice will read the same warning back. The words are
// the ones the phone page warns about (media/remote/app.js), so every front end agrees.

const AUTOMATIC = /bypass|yolo|full|auto|accept|dont.?ask|never|danger/i;

/** Whether an option is the kind that decides how much the agent may do on its own. */
function isModeOption(option) {
  return !!option && (option.category === 'mode' || /mode|approval|permission/i.test(option.id || ''));
}

/** Whether choosing `value` for `option` lets the agent act without asking. */
function isAutomatic(option, value) {
  if (!isModeOption(option)) { return false; }
  const choice = (option.choices || []).find((c) => c.value === value) || { value, name: '' };
  return AUTOMATIC.test(`${choice.value} ${choice.name}`);
}

/** The words for a chat's options, as start_agent and set_chat_option take them: the ACP category first, else the option's id. */
const KINDS = { model: { category: 'model', id: /model/i }, effort: { category: 'thought_level', id: /effort|reason|thought/i }, mode: { category: 'mode', id: /mode|approval|permission/i } };

/** A chat's option of a kind (`model`, `effort` or `mode`), or null. */
function optionOf(options, kind) {
  const k = KINDS[kind];
  const list = Array.isArray(options) ? options : [];
  if (!k) { return list.find((o) => o.id === kind) || null; }
  return list.find((o) => o.category === k.category) || list.find((o) => o.category === kind) || list.find((o) => !o.category && k.id.test(o.id || '')) || null;
}

/** An option's choice for what was asked: its value exactly, else its value or name in any case; null when none. */
function choiceOf(option, wanted) {
  const choices = (option && (option.choices || option.options)) || [];
  const w = String(wanted || '').trim();
  const lower = w.toLowerCase();
  return choices.find((c) => c.value === w) || choices.find((c) => String(c.value).toLowerCase() === lower || String(c.name || '').toLowerCase() === lower) || null;
}

/** "a, b, c": an option's values, for an error that lists the valid ones. */
const valuesOf = (option) => ((option && (option.choices || option.options)) || []).map((c) => c.value).join(', ');

/**
 * Checks and sets a chat's model, effort and mode (in that order: the model decides which efforts
 * there are). `wanted`: `{model, effort, mode}`, any left out. `set(optionId, value)` applies one and
 * resolves; `options()` gives the chat's options as they are now. With `automatic: false`, a mode
 * that lets the agent act without asking is refused (only the user chooses one). Stops at the first
 * problem: `{ok: false, error}` with the valid values; else `{ok: true, applied: {kind: value}}`.
 */
async function applyChoices(wanted, { options, set, automatic = false }) {
  const applied = {};
  for (const kind of ['model', 'effort', 'mode']) {
    const asked = wanted && wanted[kind];
    if (asked === undefined || asked === null || asked === '') { continue; }
    const option = optionOf(options(), kind);
    if (!option) { return { ok: false, error: `this agent has no ${kind} to choose`, applied }; }
    const choice = choiceOf(option, asked);
    if (!choice) { return { ok: false, error: `${asked} is not a ${kind} of this agent; valid values: ${valuesOf(option)}`, applied }; }
    if (!automatic && isAutomatic({ ...option, choices: option.choices || option.options || [] }, choice.value)) {
      return { ok: false, error: `the ${kind} ${choice.value} lets the agent act without asking; only the user can choose it (in the chat, or faustian mode on the user's terminal)`, applied };
    }
    if (option.current !== choice.value) {
      await set(option.id, choice.value);
      const now = optionOf(options(), kind);
      if (!now || now.current !== choice.value) { return { ok: false, error: `the agent did not take the ${kind} ${choice.value}`, applied }; }
    }
    applied[kind] = choice.value;
  }
  return { ok: true, applied };
}

module.exports = { isAutomatic, isModeOption, optionOf, choiceOf, valuesOf, applyChoices, KINDS };
