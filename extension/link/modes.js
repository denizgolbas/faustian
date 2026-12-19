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

module.exports = { isAutomatic, isModeOption };
