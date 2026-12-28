// The projects agents made (the hub's `projects.created`, while the user lets agents make
// projects): each told as v2 tells it, "{agent}, {folder} klasöründe {title} projesini
// oluşturdu.", with "Aç" (`madeOpen {project}`: the projects view on it), "Sil" and "Kapat"
// (`madeClose {project}`). "Sil" asks first, in v2's words (what goes and what stays, from
// where: the project's `dir`, else its folder), then `madeDelete {project}`: the hub deletes the
// project's own files, never its folder; a refusal is said in the notice (`error`). They stay
// at the page's foot, on every page, until opened, closed or deleted; the shell pane keeps them
// (its state's `made`, the last few). A toast, as the design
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
        del: "Sil",
        ask: (title) => `${title} projesi silinsin mi?`,
        detail: (where) => `İşleri ve kayıtları ${where} içinden silinir. Klasörün kendisi ve içindeki diğer dosyalar kalır.`,
        yes: "Projeyi Sil",
        no: "Vazgeç",
        list: "Ajanların açtığı projeler",
      }
    : {
        said: (by, title, folder) => `${by || "An agent"} created the project ${title} in ${folder}.`,
        open: "Open",
        close: "Close",
        del: "Delete",
        ask: (title) => `Delete the project ${title}?`,
        detail: (where) => `Its items and their logs are removed from ${where}. The folder itself and its other files stay.`,
        yes: "Delete Project",
        no: "Cancel",
        list: "Projects agents made",
      };
  const post = (op, project) => F.post({ type: "areaMsg", area: "ajanlar", msg: { op, project } });
  // v2's question in the page (a web view has no window.confirm); none, nothing deleted.
  const S = window.FaustianStates;
  async function remove(m) {
    if (!S || !S.confirm) return;
    const yes = await S.confirm({
      title: W.ask(m.title),
      text: W.detail(m.dir || m.folder),
      yes: { text: W.yes, danger: true },
      no: W.no,
    });
    if (yes) post("madeDelete", m.project);
  }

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
    const was = [box.style.left, box.style.right, box.style.width].join();
    box.style.left = left;
    box.style.right = right;
    box.style.width = width;
    if (was === [left, right, width].join()) return;
    // A changed place is laid out now, through a display cycle: macOS 15's WebKit kept a
    // hidden page's box at its old place and width (its computed style too) until something
    // else laid it out (a hidden window, the notices left over the chat). The button that had
    // the focus keeps it.
    const had = box.contains(document.activeElement) ? document.activeElement : null;
    box.style.display = "none";
    void box.offsetWidth;
    box.style.display = "";
    if (had && had.isConnected) had.focus({ preventScroll: true });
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
    // The button that had the focus keeps it when the notices are drawn again.
    const had = box.contains(document.activeElement) ? document.activeElement : null;
    const kept = had && had.closest(".fa-made-it") ? [had.closest(".fa-made-it").dataset.project, had.className] : null;
    box.replaceChildren(
      ...made.map((m) => {
        const row = el("div", "fa-made-it");
        row.dataset.project = m.project;
        const open = el("button", "btn primary fa-made-open", W.open);
        open.type = "button";
        open.addEventListener("click", () => post("madeOpen", m.project));
        const del = el("button", "btn fa-made-delete", W.del);
        del.type = "button";
        del.disabled = m.deleting === true;
        if (m.deleting === true) del.setAttribute("aria-busy", "true");
        del.addEventListener("click", () => remove(m));
        const close = el("button", "btn fa-made-close", W.close);
        close.type = "button";
        close.addEventListener("click", () => post("madeClose", m.project));
        const acts = el("div", "fa-made-acts");
        acts.append(open, del, close);
        row.append(el("p", "fa-made-said", W.said(m.by, m.title, m.folder)));
        if (typeof m.error === "string" && m.error) {
          const why = el("p", "fa-made-why", m.error);
          why.setAttribute("role", "alert");
          row.append(why);
        }
        row.append(acts);
        return row;
      }),
    );
    if (kept) {
      const row = [...box.querySelectorAll(".fa-made-it")].find((r) => r.dataset.project === kept[0]);
      const again = row && [...row.querySelectorAll("button")].find((b) => b.className === kept[1]);
      if (again && !again.disabled) again.focus({ preventScroll: true });
    }
    fit();
  }
  window.addEventListener("faustian-state", draw);
  window.addEventListener("resize", fit);
})();
