// The first screen while no account is signed in: the agents area's empty middle column says
// how to sign in (the hub's `signIn {command, then}` for each account, the command on a line of
// its own to copy) instead of v2's "+ Yeni ajan", which would only lead to the new agent
// dialog's "Giriş yap". The window reads the accounts again when it is activated, so once the
// owner signed in in a terminal and comes back, the state says so and v2's own screen returns.
// v2 draws the column again with every state; the text is put back whenever it is drawn.
(() => {
  const F = window.faustianShell;
  const field = (v, k) => (v && typeof v[k] === "string" && v[k].trim()) || null;

  function el(tag, cls, text) {
    const e = document.createElement(tag);
    if (cls) e.className = cls;
    if (text != null) e.textContent = text;
    return e;
  }

  function draw() {
    const none = document.querySelector("#root section.panel.chat > .none");
    if (!none || none.dataset.faSignIn) return;
    const accounts = F ? F.accounts() : [];
    if (!accounts.length || accounts.some((a) => a.signedIn !== false)) return;
    none.dataset.faSignIn = "1";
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
})();
