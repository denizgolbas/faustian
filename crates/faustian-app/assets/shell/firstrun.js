// The first screen while this computer lacks what an agent runs on, or no account is signed in:
// the agents area's empty middle column says what to install first (the hub's `setup`: Node.js,
// Claude Code's ACP adapter, the `claude` command, in that order, each with its command on a line
// of its own to copy; the sign-in command needs them), else how to sign in instead of v2's
// "+ Yeni ajan": for each account "Claude ile giriş yap" (`newSignIn`, as the new agent dialog's
// "Giriş yap": the drawer opens on a terminal of its own that runs the hub's sign-in command),
// and the command (`signIn {command, then}`) on a line of its own to copy, for a terminal of
// the owner's. The hub says when an account signed in (`accounts.changed`) and the window
// reads the accounts again when it is activated, so the state says so: the next step, then
// v2's own screen.
// v2 does not draw the column again when only the accounts changed: its own text is kept and
// put back once an account is signed in.
// Its words are in the page's language (`<html lang>`, which the app sets from
// `faustian_app::lang`), as v2's shell page's are (`words.js`).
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
        how: (who, then) => `${who ? `${who} hesabının` : "Hesabının"} oturumu kapalı. "Claude ile giriş yap" altta bir terminal açar ve giriş komutunu orada çalıştırır; ${then ? `Claude açılınca ${then} yaz.` : "Claude giriş ekranını açar."}`,
        go: "Claude ile giriş yap",
        own: "Ya da kendi terminalinde şunu çalıştır, girişi tamamlayınca buraya dön:",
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
        how: (who, then) => `${who ? `The account ${who}` : "Your account"} is signed out. "Sign in with Claude" opens a terminal below and runs the sign-in command there; ${then ? `type ${then} when Claude opens.` : "Claude opens on its sign-in."}`,
        go: "Sign in with Claude",
        own: "Or run this in a terminal of your own, and come back here once signed in:",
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
      const go = el("button", "btn primary fa-signin-go", W.go);
      go.type = "button";
      go.dataset.account = a.id;
      go.addEventListener("click", () =>
        F.post({ type: "areaMsg", area: "ajanlar", msg: { op: "newSignIn", account: a.id } }));
      parts.push(
        el("div", null, W.how(who, then)),
        go,
        el("div", "fa-own", W.own),
        el("pre", "fa-cmd", command),
      );
    }
    none.replaceChildren(...parts);
  }

  new MutationObserver(draw).observe(document.body, { subtree: true, childList: true });
  window.addEventListener("faustian-state", draw);
})();
