// The first screen while no account is signed in: the agents area's empty middle column says
// how to sign in (the hub's `signIn {command, then}` for each account, the command on a line of
// its own to copy) instead of v2's "+ Yeni ajan", which would only lead to the new agent
// dialog's "Giriş yap". The window reads the accounts again when it is activated, so once the
// owner signed in in a terminal and comes back, the state says so and v2's own screen returns.
// v2 does not draw the column again when only the accounts changed: its own text is kept and
// put back once an account is signed in.
// Its words are in the page's language (`<html lang>`, which the app sets from
// `faustian_app::lang`): Turkish today, as v2's shell page is; the English ones are ready.
(() => {
  const F = window.faustianShell;
  const field = (v, k) => (v && typeof v[k] === "string" && v[k].trim()) || null;
  // `who`: the account's label when there are several, else null.
  const W = (document.documentElement.lang || "tr").toLowerCase().startsWith("tr")
    ? {
        title: "Önce giriş yap",
        noCommand: (who) => `${who ? `${who} hesabının` : "Hesabının"} oturumu kapalı; giriş komutunu hub söylemedi.`,
        how: (who, then) => `${who ? `${who} hesabının` : "Hesabının"} oturumu kapalı. Bir terminalde şunu çalıştır, Claude açılınca ${then} yaz, sonra buraya dön:`,
      }
    : {
        title: "Sign in first",
        noCommand: (who) => `${who ? `The account ${who}` : "Your account"} is signed out; the hub did not say how to sign in.`,
        how: (who, then) => `${who ? `The account ${who}` : "Your account"} is signed out. Run this in a terminal, type ${then} when Claude opens, then come back here:`,
      };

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
    const parts = [el("h1", null, W.title)];
    for (const a of accounts) {
      const command = field(a.signIn, "command");
      const who = accounts.length > 1 ? a.label || a.id : null;
      if (!command) {
        parts.push(el("div", null, W.noCommand(who)));
        continue;
      }
      const then = field(a.signIn, "then") || "/login";
      parts.push(
        el("div", null, W.how(who, then)),
        el("pre", "fa-cmd", command),
      );
    }
    none.replaceChildren(...parts);
  }

  new MutationObserver(draw).observe(document.body, { subtree: true, childList: true });
  window.addEventListener("faustian-state", draw);
})();
