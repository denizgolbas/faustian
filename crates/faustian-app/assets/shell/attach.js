"use strict";
// Files in the new agent dialog's first message: one pasted into its text or dropped on the page
// while the dialog is open (any type) is handed to the host (attach-tray.js `upload`, bridge
// v1's attach.*). The shell pane then gives v2 the file as one of the dialog's files (`newFiles
// {files: [{name, path}]}`, its path the file's token), so v2 draws its chip, with ✕, and its
// `newStart {files}` carries the tokens, which the pane sends the hub with `agent.start`, their
// bytes with them. A line under the dialog's files says while one is being added, and when one
// could not be (too large, too many). A paste that also has text pastes the text. Files picked
// with v2's "+ Dosya ya da görsel ekle" (the window's file picker, by path) come to v2 from the
// shell pane as its files; the line says why one was not taken (attach.added's `refused`).
(() => {
  const T = window.faustianAttachTray;
  if (!T) return;
  const modal = () => document.querySelector(".na-modal");
  let said = "";
  let busy = 0;
  // The line, after v2's file chips; v2 draws the dialog anew on each change, so it is put back.
  const put = () => {
    const att = document.querySelector(".na-modal .na-task > .att");
    const line = document.querySelector(".na-modal .fa-attach-note");
    if (!said) {
      if (line) line.remove();
      return;
    }
    if (!att) return;
    if (line && line.parentNode === att) {
      if (line.textContent !== said) line.textContent = said;
      return;
    }
    if (line) line.remove();
    const el = document.createElement("span");
    el.className = "fa-attach-note";
    el.setAttribute("role", "status");
    el.textContent = said;
    att.append(el);
  };
  const say = (text) => {
    said = text;
    put();
  };
  let open = false;
  new MutationObserver(() => {
    const now = !!modal();
    // A dialog opened anew starts with no line.
    if (now && !open) said = "";
    open = now;
    if (now) put();
  }).observe(document.body, { childList: true, subtree: true });

  const W = T.words;
  async function add(f) {
    const no = T.check(f);
    if (no) return say(no);
    busy++;
    say(`${f.name || W().pasted}: ${W().loading}`);
    let token = null;
    try {
      await T.upload(f, (t) => (token = t), () => !modal());
      busy--;
      if (!busy) say("");
    } catch (e) {
      busy--;
      // The dialog closed on the way: the host drops the half.
      if (e && e.message === "gone") {
        if (token) T.cancel(token);
        return say("");
      }
      say(T.refusal(e && e.message) || `${f.name || W().pasted}: ${W().failed}`);
    }
  }
  const takeFiles = (list) => {
    for (const f of list) add(f);
  };

  window.faustianBridge.on("attach.added", (env) => {
    const why = T.refusal(env.b && env.b.refused);
    if (modal()) say(why || "");
  });

  // Before v2's handlers, and only while the dialog is open.
  const onDrag = (e) => {
    if (!modal() || !T.hasFiles(e.dataTransfer)) return;
    e.stopImmediatePropagation();
    e.preventDefault();
    if (e.dataTransfer) e.dataTransfer.dropEffect = "copy";
  };
  for (const kind of ["dragenter", "dragover"]) window.addEventListener(kind, onDrag, true);
  window.addEventListener(
    "drop",
    (e) => {
      if (!modal() || !T.hasFiles(e.dataTransfer)) return;
      e.stopImmediatePropagation();
      e.preventDefault();
      takeFiles(Array.from(e.dataTransfer.files || []));
    },
    true,
  );
  window.addEventListener(
    "paste",
    (e) => {
      const m = modal();
      const dt = e.clipboardData;
      if (!m || !m.contains(e.target) || !dt || !dt.files || !dt.files.length) return;
      e.stopImmediatePropagation();
      if (!dt.getData("text/plain")) e.preventDefault();
      takeFiles(Array.from(dt.files));
    },
    true,
  );
})();
