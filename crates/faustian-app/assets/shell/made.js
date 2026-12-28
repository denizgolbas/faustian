// The projects agents made (the hub's `projects.created`, while the user lets agents make
// projects): each told as v2 tells it, "{agent}, {folder} klasöründe {title} projesini
// oluşturdu.", with "Aç" (`madeOpen {project}`: the projects view on it) and "Kapat"
// (`madeClose {project}`). They stay at the page's foot, on every page, until opened or
// closed; the shell pane keeps them (its state's `made`, the last few). A toast, as the design
// draws one (`design/ui.css` `.toast`): over the page, closed by the user. The chat lies over
// the page where it is shown (`.slot`), so they keep out of its place: right of it, else left
// of it (over the rail). Built with
// el()/textContent; its words are in the page's language (`<html lang>`).
(() => {
  const F = window.faustianShell;
  if (!F) return;
  const W = (document.documentElement.lang || "tr").toLowerCase().startsWith("tr")
    ? {
        said: (by, title, folder) => `${by || "Bir ajan"}, ${folder} klasöründe ${title} projesini oluşturdu.`,
        open: "Aç",
        close: "Kapat",
        list: "Ajanların açtığı projeler",
      }
    : {
        said: (by, title, folder) => `${by || "An agent"} created the project ${title} in ${folder}.`,
        open: "Open",
        close: "Close",
        list: "Projects agents made",
      };
  const post = (op, project) => F.post({ type: "areaMsg", area: "ajanlar", msg: { op, project } });

  function el(tag, cls, text) {
    const e = document.createElement(tag);
    if (cls) e.className = cls;
    if (text != null) e.textContent = text;
    return e;
  }

  let box = null;
  let drawnKey = "";
  /** Out of the chat's place: the room right of it, else left of it; the page's own when none. */
  function fit() {
    if (!box) return;
    const places = [...document.querySelectorAll("#root .ajan .slot")]
      .map((s) => s.getBoundingClientRect())
      .filter((r) => r.width > 0 && r.height > 0);
    let left = "";
    let right = "";
    let width = "";
    if (places.length) {
      const after = innerWidth - Math.max(...places.map((r) => r.right)) - 24;
      const before = Math.min(...places.map((r) => r.left)) - 24;
      if (after >= 240) {
        right = "16px";
        width = `${Math.min(360, after)}px`;
      } else if (before >= 200) {
        left = "12px";
        right = "auto";
        width = `${Math.min(360, before)}px`;
      }
    }
    const was = [box.style.left, box.style.right, box.style.width];
    box.style.left = left;
    box.style.right = right;
    box.style.width = width;
    if (was[0] === left && was[1] === right && was[2] === width) return;
    // macOS 15's WebKit keeps a fixed box where its old style put it until the box is laid out
    // anew (macos-15-intel: style "width: 357px", drawn 360 px wide at the old place, over the
    // chat): it goes out of the layout and back in the same task, its focus kept.
    const had = box.contains(document.activeElement) ? document.activeElement : null;
    box.style.display = "none";
    void box.offsetWidth;
    box.style.display = "";
    if (had && had.isConnected && document.activeElement !== had) had.focus({ preventScroll: true });
  }
  function draw() {
    const made = (F.made ? F.made() : []).filter((m) => m && typeof m.project === "string");
    const key = JSON.stringify(made);
    if (key === drawnKey) {
      fit();
      return;
    }
    drawnKey = key;
    if (!made.length) {
      if (box) box.remove();
      box = null;
      return;
    }
    if (!box) {
      box = el("section", "fa-made");
      box.setAttribute("aria-label", W.list);
      box.setAttribute("role", "status");
      document.body.append(box);
    }
    box.replaceChildren(
      ...made.map((m) => {
        const row = el("div", "fa-made-it");
        row.dataset.project = m.project;
        const open = el("button", "btn primary fa-made-open", W.open);
        open.type = "button";
        open.addEventListener("click", () => post("madeOpen", m.project));
        const close = el("button", "btn fa-made-close", W.close);
        close.type = "button";
        close.addEventListener("click", () => post("madeClose", m.project));
        const acts = el("div", "fa-made-acts");
        acts.append(open, close);
        row.append(el("p", "fa-made-said", W.said(m.by, m.title, m.folder)), acts);
        return row;
      }),
    );
    fit();
  }
  window.addEventListener("faustian-state", draw);
  window.addEventListener("resize", fit);
})();
