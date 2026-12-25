// The first screen while no account is signed in: the agents area's empty middle column says
// how to sign in (the hub's `signIn {command, then}` for each account, the command on a line of
// its own to copy) instead of v2's "+ Yeni ajan", which would only lead to the new agent
// dialog's "Giriş yap". The window reads the accounts again when it is activated, so once the
// owner signed in in a terminal and comes back, the state says so and v2's own screen returns.
// v2 does not draw the column again when only the accounts changed: its own text is kept and
// put back once an account is signed in.
(() => {
  const F = window.faustianShell;
  const field = (v, k) => (v && typeof v[k] === "string" && v[k].trim()) || null;

  function el(tag, cls, text) {
    const e = document.createElement(tag);
    if (cls) e.className = cls;
    if (text != null) e.textContent = text;
    return e;
  }

  const kept = new WeakMap();

  function draw() {
    const none = document.querySelector("#root section.panel.chat > .none");
    if (!none) return;
    const accounts = F ? F.accounts() : [];
    const out = accounts.length > 0 && accounts.every((a) => a.signedIn === false);
    const key = out ? JSON.stringify(accounts.map((a) => [a.id, a.label, a.signIn])) : "";
    if ((none.dataset.faSignIn || "") === key) return;
    if (!out) {
      none.replaceChildren(...(kept.get(none) || []));
      none.classList.remove("fa-signin");
      delete none.dataset.faSignIn;
      return;
    }
    if (!kept.has(none)) kept.set(none, [...none.childNodes]);
    none.dataset.faSignIn = key;
    none.classList.add("fa-signin");
    const parts = [el("h1", null, "Önce giriş yap")];
    for (const a of accounts) {
      const command = field(a.signIn, "command");
      const name = accounts.length > 1 ? `${a.label || a.id} hesabının` : "Hesabının";
      if (!command) {
        parts.push(el("div", null, `${name} oturumu kapalı; giriş komutunu hub söylemedi.`));
        continue;
      }
      const then = field(a.signIn, "then") || "/login";
      parts.push(
        el("div", null, `${name} oturumu kapalı. Bir terminalde şunu çalıştır, Claude açılınca ${then} yaz, sonra buraya dön:`),
        el("pre", "fa-cmd", command),
      );
    }
    none.replaceChildren(...parts);
  }

  new MutationObserver(draw).observe(document.body, { subtree: true, childList: true });
  window.addEventListener("faustian-state", draw);
})();
