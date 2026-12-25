
// The chat page for a screen reader (h5mf9j), appended to the page's focus start script. v2's
// page has the buttons' names; what is missing is put on its elements after it drew them
// (roles and aria attributes, no classes), and what happens is said in two live regions:
//
// - `#log` is a log named "Sohbet", with `aria-live="off"`: v2 draws a message anew with every
//   piece the agent writes, and a live log would read it from the start each time. A message
//   is an article ("Sen, 14:02" / "Ajan"), a permission request a group named by what it asks.
// - `#fa-live` (role status, polite): a permission request that waits for an answer ("İzin
//   istiyor: … . Bir kez izin ver, Reddet"), and the agent's answer once its turn is over (its
//   first 600 characters). Nothing is said for a chat's history as it loads.
// - `#fa-alert` (role alert): why a chat failed.
// - The composer is named "Mesaj"; the work mode button says what it is and its value.
// - A step's box of input and output opens and closes on a click anywhere in it. Its first
//   label ("IN") is made the button for that: a Tab stop with `aria-expanded`, Enter or Space
//   toggles it. Not the box itself: a button's content is not read as text, and the box holds
//   the command and its output.
(() => {
  const log = document.getElementById("log");
  if (!log) return;
  const tr = !!(window.STR && window.STR.lang === "tr");
  const W = tr
    ? { log: "Sohbet", you: "Sen", agent: "Ajan", message: "Mesaj", details: "Adım ayrıntısı" }
    : { log: "Conversation", you: "You", agent: "Agent", message: "Message", details: "Step details" };
  const TOGGLE = '.io[data-act="toggle"] > .row:first-child > .lab';
  const set = (el, name, value) => {
    if (el.getAttribute(name) !== value) el.setAttribute(name, value);
  };
  const clean = (text) => String(text || "").replace(/\s+/g, " ").trim();

  // A region that is read when its text changes, and is not seen.
  function region(id, role, live) {
    const el = document.createElement("div");
    el.id = id;
    el.setAttribute("role", role);
    el.setAttribute("aria-live", live);
    el.setAttribute("aria-atomic", "true");
    // Through the CSSOM: the island CSP has no 'unsafe-inline' for style attributes.
    Object.assign(el.style, { position: "absolute", width: "1px", height: "1px", overflow: "hidden", clipPath: "inset(50%)", whiteSpace: "nowrap" });
    document.body.appendChild(el);
    return el;
  }
  const polite = region("fa-live", "status", "polite");
  const alert = region("fa-alert", "alert", "assertive");

  const permName = (perm) => {
    const head = perm.querySelector(":scope > .head");
    return head ? [clean((head.querySelector("b") || {}).textContent), clean((head.querySelector(".sum") || {}).textContent)].filter(Boolean).join(": ") : "";
  };

  function dress() {
    set(log, "role", "log");
    set(log, "aria-live", "off");
    set(log, "aria-label", W.log);
    const input = document.getElementById("input");
    if (input) set(input, "aria-label", W.message);
    for (const el of log.querySelectorAll(":scope > .user")) {
      const time = el.querySelector(":scope > time");
      set(el, "role", "article");
      set(el, "aria-label", [W.you, time ? clean(time.textContent) : ""].filter(Boolean).join(", "));
    }
    for (const el of log.querySelectorAll(":scope > .step")) {
      if (!el.querySelector(":scope > .md")) continue;
      set(el, "role", "article");
      set(el, "aria-label", W.agent);
    }
    for (const el of document.querySelectorAll(".perm")) {
      set(el, "role", "group");
      set(el, "aria-label", permName(el));
    }
    for (const el of document.querySelectorAll(TOGGLE)) {
      set(el, "role", "button");
      set(el, "tabindex", "0");
      set(el, "aria-label", [W.details, clean(el.textContent)].filter(Boolean).join(": "));
      set(el, "aria-expanded", el.closest(".io").classList.contains("open") ? "true" : "false");
    }
    for (const el of document.querySelectorAll("#log > .tail > i, button.mode > .bolt")) set(el, "aria-hidden", "true");
    for (const el of document.querySelectorAll("button.mode[title]")) {
      const value = clean(Array.from(el.childNodes).filter((n) => n.nodeType === 3).map((n) => n.nodeValue).join(" "));
      set(el, "aria-label", [el.title, value].filter(Boolean).join(": "));
    }
  }

  const asked = new Set(); // the permission requests that were said
  const failed = new WeakSet();
  let working = false;
  let answered = null; // the last answer that was said

  function announce() {
    for (const step of log.querySelectorAll(":scope > .step.run")) {
      const perm = step.querySelector(":scope > .perm");
      const btns = perm && perm.querySelector(".btns");
      if (!btns || asked.has(step.dataset.id)) continue;
      asked.add(step.dataset.id);
      const options = Array.from(btns.querySelectorAll("button")).map((b) => clean(b.textContent));
      polite.textContent = `${permName(perm)}. ${options.join(", ")}`;
    }
    const now = !!log.querySelector(":scope > .tail.working");
    if (working && !now) {
      const answers = log.querySelectorAll(":scope > .step > .md");
      const last = answers[answers.length - 1];
      const id = last && last.parentElement.dataset.id;
      if (last && id !== answered) {
        answered = id;
        const text = clean(last.textContent);
        polite.textContent = `${W.agent}: ${text.length > 600 ? `${text.slice(0, 600)}…` : text}`;
      }
    }
    working = now;
    for (const el of log.querySelectorAll(":scope > .notice.fa-failed")) {
      if (failed.has(el)) continue;
      failed.add(el);
      alert.textContent = clean(el.textContent);
    }
  }

  // Right after v2 drew (before anything is read or painted): a name must be there when focus
  // or a reader's cursor arrives. What this writes itself brings it here once more, to no change.
  function changed() {
    dress();
    announce();
  }
  // The click goes up to the box, where v2 listens.
  document.addEventListener("keydown", (e) => {
    if (e.defaultPrevented || e.isComposing || !e.target.matches || !e.target.matches(TOGGLE)) return;
    if (e.key !== "Enter" && e.key !== " ") return;
    e.preventDefault();
    e.target.click();
  });
  new MutationObserver(changed).observe(document.body, { childList: true, subtree: true, attributes: true, attributeFilter: ["class", "title"] });
  dress();
})();
