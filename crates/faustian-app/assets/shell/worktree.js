"use strict";
// The worktrees the hub made, shown without touching v2's files (plan/13). A chat that works in
// one says its branch (the shell pane's row `branch`, "faustian/<repo>-<n>") on a line of its own
// under its row in v2's list, so the user sees where its work stands without opening it; its card
// says it already (v2's repository chip). Rows are matched to chats by name (the hub keeps names
// unique). v2 draws its list again only when what it shows changes, and the branch may come
// later than the row (places.list answers after chats.list): the line is put again on every state
// and every redraw.
// In the new agent dialog, a repository's folder (one that offers "Çalışma yeri") lists the
// worktrees the hub made of it that are still on the disk (the shell pane's place card
// `worktrees`, from places.list): each one's folder name and branch, whether it holds work not
// committed, how many commits only its branch has, how many open chats work in it. Only shown:
// nothing here removes one. v2 draws the dialog again on every pick, so the list is put again
// after each draw, under the picked folder's "Çalışma yeri" (cards are matched to places by the
// path v2 puts in their title). The dialog opens on what the hub said last; places.list is read
// again as it opens, and what it says then (`newPlaces`, the cards again) puts the list again
// (a file written in a worktree just before), v2's dialog left as it is.
(() => {
  let chats = [];
  let places = [];
  const tr = (document.documentElement.lang || "tr").toLowerCase().startsWith("tr");
  const W = tr
    ? {
        title: "Duran worktree'ler",
        uncommitted: "kaydedilmemiş iş var",
        clean: "kaydedilmemiş iş yok",
        unmerged: (n) => `${n} commit yalnız bu dalda`,
        chats: (n) => `${n} sohbet`,
      }
    : {
        title: "Worktrees still here",
        uncommitted: "uncommitted work",
        clean: "no uncommitted work",
        unmerged: (n) => `${n} commit${n === 1 ? "" : "s"} only on this branch`,
        chats: (n) => `${n} chat${n === 1 ? "" : "s"}`,
      };
  const el = (tag, cls, text) => {
    const e = document.createElement(tag);
    if (cls) e.className = cls;
    if (text != null) e.textContent = text;
    return e;
  };

  const standing = () => {
    const modal = document.querySelector(".na-modal");
    if (!modal) return;
    const wt = modal.querySelector(".opts > .wt");
    const card = modal.querySelector(".where .proj.on");
    const place = wt && card ? places.find((p) => p.shown === card.title) : null;
    const list = place && Array.isArray(place.worktrees) ? place.worktrees : [];
    let key = modal.querySelector(".opts > .fa-wts-k");
    let box = modal.querySelector(".opts > .fa-wts");
    if (!list.length) {
      if (key) key.remove();
      if (box) box.remove();
      return;
    }
    const sig = JSON.stringify(list);
    if (box && key && box.dataset.sig === sig && wt.nextElementSibling === key && key.nextElementSibling === box) return;
    if (key) key.remove();
    if (box) box.remove();
    key = el("span", "k fa-wts-k", "");
    box = el("div", "fa-wts");
    box.dataset.sig = sig;
    box.setAttribute("role", "group");
    box.setAttribute("aria-label", W.title);
    box.append(el("div", "fa-wts-t", W.title));
    for (const w of list) {
      const row = el("div", "fa-wt");
      row.title = typeof w.folder === "string" ? w.folder : "";
      row.append(el("span", "fa-wt-nm", w.name || ""), el("span", "fa-wt-br", w.branch || ""));
      const notes = [w.uncommitted ? W.uncommitted : W.clean];
      if (w.unmerged > 0) notes.push(W.unmerged(w.unmerged));
      if (w.chats > 0) notes.push(W.chats(w.chats));
      const s = el("span", `fa-wt-s${w.uncommitted ? " dirty" : ""}`, notes.join(" · "));
      row.append(s);
      box.append(row);
    }
    wt.after(key, box);
  };

  window.addEventListener("message", (e) => {
    const d = e.data;
    if (!d || d.type !== "areaMsg" || !d.msg) return;
    if (d.msg.op === "newAgent") {
      places = d.msg.data && Array.isArray(d.msg.data.places) ? d.msg.data.places : [];
    } else if (d.msg.op === "newPlace" && d.msg.place) {
      places = [d.msg.place, ...places.filter((p) => p.path !== d.msg.place.path)];
    } else if (d.msg.op === "newPlaces" && Array.isArray(d.msg.places)) {
      places = d.msg.places;
    } else return;
    standing();
  });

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

  // Only what differs is written, so this settles after one round. The dialog lies on the body,
  // outside v2's root.
  const watch = () => new MutationObserver(() => {
    put();
    standing();
  }).observe(document.body, { childList: true, subtree: true });
  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", watch, { once: true });
  else watch();
})();
