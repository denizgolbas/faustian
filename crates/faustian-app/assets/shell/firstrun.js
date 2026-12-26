// The first screen while this computer lacks what an agent runs on, or no account is signed in:
// the agents area's empty middle column says what to install first (the hub's `setup`: Node.js,
// Claude Code's ACP adapter, the `claude` command, in that order, each with its command on a line
// of its own to copy; the sign-in command needs them), else how to sign in (the hub's `signIn {command, then}` for each account, the command on a line of
// its own to copy) instead of v2's "+ Yeni ajan", which would only lead to the new agent
// dialog's "Giriş yap". The window reads the accounts again when it is activated, so once the
// owner installed or signed in in a terminal and comes back, the state says so: the next step,
// then v2's own screen.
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
        setupTitle: "Önce kurulum",
        setupHow: "Ajanlar bunlarla çalışıyor, bu bilgisayarda bulunamadılar. Bir terminalde sırayla kur, sonra buraya dön:",
        need: {
          node: "Node.js (node): Claude Code'un bağdaştırıcısı onunla çalışıyor.",
          adapter: "Claude Code'un ACP bağdaştırıcısı: Faustian ajanla onun üzerinden konuşuyor.",
          claude: "Claude Code (claude): giriş komutu onu açıyor.",
        },
        more: (url) => `Ayrıntısı: ${url}`,
        thenSignIn: "Kurulum bitince giriş komutu burada çıkacak.",
        title: "Önce giriş yap",
        noCommand: (who) => `${who ? `${who} hesabının` : "Hesabının"} oturumu kapalı; giriş komutu alınamadı.`,
        how: (who, then) => then
          ? `${who ? `${who} hesabının` : "Hesabının"} oturumu kapalı. Bir terminalde şunu çalıştır, Claude açılınca ${then} yaz, sonra buraya dön:`
          : `${who ? `${who} hesabının` : "Hesabının"} oturumu kapalı. Bir terminalde şunu çalıştır; Claude giriş ekranını açar. Girişi tamamlayınca buraya dön:`,
      }
    : {
        setupTitle: "Install first",
        setupHow: "Agents run on these, and this computer does not have them. Install them in a terminal, in this order, then come back here:",
        need: {
          node: "Node.js (node): Claude Code's adapter runs on it.",
          adapter: "Claude Code's ACP adapter: Faustian talks with the agent through it.",
          claude: "Claude Code (claude): the sign-in command opens it.",
        },
        more: (url) => `More: ${url}`,
        thenSignIn: "Once this is done, the sign-in command shows here.",
        title: "Sign in first",
        noCommand: (who) => `${who ? `The account ${who}` : "Your account"} is signed out; how to sign in could not be read.`,
        how: (who, then) => then
          ? `${who ? `The account ${who}` : "Your account"} is signed out. Run this in a terminal, type ${then} when Claude opens, then come back here:`
          : `${who ? `The account ${who}` : "Your account"} is signed out. Run this in a terminal; Claude opens on its sign-in. Sign in, then come back here:`,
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
    // In the order the chat's notices ask for them one at a time (the hub's `setup_needed`):
    // the `claude` command, Node.js, the adapter.
    const order = ["claude", "node", "adapter"];
    const setup = (F && F.setup ? F.setup() : [])
      .filter((n) => n && W.need[n.what])
      .sort((a, b) => order.indexOf(a.what) - order.indexOf(b.what));
    const out = accounts.length > 0 && accounts.every((a) => a.signedIn === false);
    const key = setup.length
      ? JSON.stringify(["setup", setup, out])
      : out
        ? JSON.stringify(accounts.map((a) => [a.id, a.label, a.signIn]))
        : "";
    if ((none.dataset.faSignIn || "") === key) return;
    if (!key) {
      none.replaceChildren(...(kept.get(none) || []));
      none.classList.remove("fa-signin", "fa-setup");
      delete none.dataset.faSignIn;
      return;
    }
    if (!kept.has(none)) kept.set(none, [...none.childNodes]);
    none.dataset.faSignIn = key;
    none.classList.add("fa-signin");
    none.classList.toggle("fa-setup", setup.length > 0);
    if (setup.length) {
      const parts = [el("h1", null, W.setupTitle), el("div", null, W.setupHow)];
      for (const n of setup) {
        const step = el("div", "fa-need");
        step.dataset.what = n.what;
        step.append(el("div", null, W.need[n.what]));
        const command = field(n, "command");
        const url = field(n, "url");
        if (command) step.append(el("pre", "fa-cmd", command));
        if (url) step.append(el("div", "fa-more", W.more(url)));
        parts.push(step);
      }
      if (out) parts.push(el("div", "fa-then", W.thenSignIn));
      none.replaceChildren(...parts);
      return;
    }
    const parts = [el("h1", null, W.title)];
    for (const a of accounts) {
      const command = field(a.signIn, "command");
      const who = accounts.length > 1 ? a.label || a.id : null;
      if (!command) {
        parts.push(el("div", null, W.noCommand(who)));
        continue;
      }
      // What to type once Claude Code is open (`/login`); none in a fresh account folder, where
      // it opens on its sign-in by itself (#576: the hub leaves `then` out).
      const then = field(a.signIn, "then") || "";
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
