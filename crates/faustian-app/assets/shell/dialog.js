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
