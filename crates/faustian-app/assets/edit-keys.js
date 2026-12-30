
// Undo and redo on the keyboard, on Linux (v00xf5). WebKitGTK (GTK 3) binds no undo to Ctrl+Z
// in a page: the key reaches the page, no handler takes it, and the text box's own history (it
// has the cut, the paste, the typing: `document.queryCommandEnabled('undo')` is true) is left
// alone. So the page binds it, in the new agent dialog's box as in the chat's composer: Ctrl+Z
// undoes, Ctrl+Shift+Z and Ctrl+Y redo, in the text box or editable element with the focus.
// Not while an input method composes (the keys are its own then), not for a key a handler
// already took, not with Alt or Super, and not when there is nothing to undo or redo (the key
// is then left as it was). The letter is the one typed; a keyboard without Latin letters gives
// its place (`code`), as the chat's clipboard keys read it (v2's `shell/chat-clip.js`).
// The app puts this script in its pages on Linux only (`src/focus.rs`): macOS's and Windows'
// engines bind these keys themselves.
(() => {
  /** The editing command a key asks for: "undo", "redo" or null. */
  const command = (e) => {
    if (e.isComposing || e.keyCode === 229 || !e.ctrlKey || e.metaKey || e.altKey) return null;
    const key = String(e.key || "").toLowerCase();
    const latin = /\p{Script=Latin}/u.test(key);
    const code = String(e.code || "");
    const letter = /^[a-z]$/.test(key)
      ? key
      : !latin && /^Key[A-Z]$/.test(code)
        ? code.slice(3).toLowerCase()
        : "";
    if (letter === "z") return e.shiftKey ? "redo" : "undo";
    if (letter === "y" && !e.shiftKey) return "redo";
    return null;
  };
  /** Whether `el` is a box whose text the keyboard edits. */
  const editable = (el) => {
    if (!el) return false;
    if (el.isContentEditable) return true;
    if (el.disabled || el.readOnly) return false;
    if (el.tagName === "TEXTAREA") return true;
    return el.tagName === "INPUT" && /^(text|search|url|tel|email|password)$/i.test(el.type || "text");
  };
  document.addEventListener("keydown", (e) => {
    if (e.defaultPrevented) return;
    const what = command(e);
    if (!what || !editable(document.activeElement)) return;
    if (!document.queryCommandEnabled(what)) return;
    if (document.execCommand(what)) e.preventDefault();
  });
})();
