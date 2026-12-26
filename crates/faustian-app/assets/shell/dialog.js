// The new agent dialog's error line, added to without touching v2's files. When "Başlat" fails
// (the shell pane's `newDone {ok: false, error}`, often a folder that is gone), v2 keeps the line
// until "Başlat" is pressed again, even after another folder is picked. Here the line goes once
// the dialog's folder (its picked card) is no longer the one the failed start was for: the error
// was about another try. v2's own lines ("Bir hesap seç." and the like) are left alone; the next
// "Başlat" says anything that still holds.
(() => {
  // The failed start's error, and the folder card picked when it came.
  let failed = null;
  const picked = () => {
    const nm = document.querySelector(".na-modal .where .proj.on .nm");
    return nm ? nm.textContent : null;
  };

  window.addEventListener("message", (e) => {
    const d = e.data;
    if (!d || d.type !== "areaMsg" || !d.msg || d.msg.op !== "newDone") return;
    failed = d.msg.ok ? null : { error: String(d.msg.error || ""), at: picked() };
  });

  const tidy = () => {
    if (!failed) return;
    if (!document.querySelector(".na-modal")) {
      failed = null;
      return;
    }
    const stale = picked() !== failed.at;
    for (const line of document.querySelectorAll(".na-modal .foot .err")) {
      if (line.textContent === failed.error) line.style.display = stale ? "none" : "";
    }
  };
  new MutationObserver(tidy).observe(document.body, { subtree: true, childList: true, attributes: true, attributeFilter: ["class"] });
})();

// The home's one card in the new agent dialog: v2's own "Ev klasörü" (no folder: a chat works in
// the home). The shell pane lists no other card of the home (`Shell::new_agent_with`), so v2,
// which opens on the first card it lists, would not open on it when the home comes first: the
// pane says so (`newAgent {data: {home: true}}`), and the home picked with "Klasör seç…" is said
// as `newPlace {home: true}` (no card), which v2 leaves alone. Either way "Ev klasörü" is picked
// here, as a click on it picks it. v2's own listener (shell.js, loaded first) has drawn the
// dialog by then.
(() => {
  const pickHome = () => {
    const card = [...document.querySelectorAll(".na-modal .where .proj")].find((c) => {
      const nm = c.querySelector(".nm");
      return nm && nm.textContent === "Ev klasörü";
    });
    if (card && !card.classList.contains("on")) card.click();
  };
  window.addEventListener("message", (e) => {
    const d = e.data;
    if (!d || d.type !== "areaMsg" || !d.msg) return;
    const m = d.msg;
    if ((m.op === "newAgent" && m.data && m.data.home === true) || (m.op === "newPlace" && m.home === true)) pickHome();
  });
})();

// The new agent dialog's command to install what is lacking (v2's ajanlar.js draws it with a
// "Kopyala", as a chat's notice has): copied as it is, the web view's own copy (a hidden text box
// selected, "copy" run within the click) with the async clipboard as the fallback, as the chat
// page's (chat-compat.js). The button says "Kopyalandı" for a moment, and a reader is told so
// (`#fa-live`, shell/a11y.js): focus is on the button, whose name stays "Komutu kopyala".
(() => {
  // (The box is put in the dialog, which keeps the focus in itself.)
  const copy = (text, at) => {
    const back = document.activeElement;
    const box = document.createElement("textarea");
    box.value = text;
    box.setAttribute("readonly", "");
    Object.assign(box.style, { position: "fixed", opacity: "0", pointerEvents: "none" });
    at.append(box);
    box.focus();
    box.select();
    let done = false;
    try {
      done = document.execCommand("copy");
    } catch (_) {
      done = false;
    }
    box.remove();
    if (back && typeof back.focus === "function") back.focus();
    if (!done && navigator.clipboard) navigator.clipboard.writeText(text).catch(() => {});
  };
  document.addEventListener("click", (e) => {
    const b = e.target instanceof Element && e.target.closest(".na-modal .fa-setup-step .fa-cmd-box > button.copy");
    if (!b) return;
    const pre = b.parentElement.querySelector(".fa-cmd");
    if (!pre || !pre.textContent) return;
    copy(pre.textContent, b.closest(".na-modal") || document.body);
    b.textContent = "Kopyalandı";
    const live = document.getElementById("fa-live");
    if (live) live.textContent = "Kopyalandı";
    setTimeout(() => {
      if (b.isConnected) b.textContent = "Kopyala";
    }, 1500);
  });
})();
