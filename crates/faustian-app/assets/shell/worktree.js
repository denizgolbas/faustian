"use strict";
// The worktrees the hub made, shown without touching v2's files (plan/13). A chat that works in
// one says its branch (the shell pane's row `branch`, "faustian/<repo>-<n>") on a line of its own
// under its row in v2's list, so the user sees where its work stands without opening it; its card
// says it already (v2's repository chip). Rows are matched to chats by name (the hub keeps names
// unique). v2 draws its list again only when what it shows changes, and the branch may come
// later than the row (places.list answers after chats.list): the line is put again on every state
// and every redraw.
(() => {
  let chats = [];

  const put = () => {
    for (const it of document.querySelectorAll("#root .ajan .list .it")) {
      const nm = it.querySelector(".l1 .nm");
      const c = nm ? chats.find((x) => x.name === nm.textContent) : null;
      const branch = c && typeof c.branch === "string" ? c.branch : "";
      let line = it.querySelector(":scope > .grow > .fa-branch");
      if (!branch) {
        if (line) line.remove();
        continue;
      }
      if (!line) {
        const g = it.querySelector(":scope > .grow");
        if (!g) continue;
        line = document.createElement("div");
        line.className = "l4 ell fa-branch";
        g.append(line);
      }
      if (line.textContent !== branch) line.textContent = branch;
      if (line.title !== branch) line.title = branch;
    }
  };

  window.addEventListener("message", (e) => {
    const d = e.data;
    if (!d || d.type !== "state" || !Array.isArray(d.chats)) return;
    chats = d.chats;
    put();
  });

  // Only what differs is written, so this settles after one round.
  const watch = () => new MutationObserver(put).observe(document.getElementById("root") || document.body, {
    childList: true,
    subtree: true,
  });
  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", watch, { once: true });
  else watch();
})();
