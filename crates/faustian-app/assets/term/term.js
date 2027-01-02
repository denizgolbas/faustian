"use strict";
// The terminal island (fpbz85): xterm.js (./vendor, as published) draws one terminal of the hub
// (`term.*`). What the program prints comes in as term.output / term.reset, what the user types
// goes out as term.input; the app's window ties them to term.subscribe and term.input.
//
// Above it, one tab per terminal the drawer can show (term.tabs from the window): a click says
// term.pick, "+" and Ctrl+Shift+` say term.new, a tab's × (or Delete on it) says term.close. The
// window answers term.ask while a program runs in it; the page asks, and yes says term.close sure.
// A tab is renamed as in v2's terminal (VS Code's): a double click, F2, or "Yeniden adlandır" in
// its menu (a right click) puts a field in its place; Enter says term.rename, Escape leaves it as
// it was, an empty name gives back its first one. Every window's tabs follow (the hub's list).
//
// Only the hub answers the program's queries (where is the cursor, which terminal is this, which
// colours): its own emulator sees the same bytes first and answers them. xterm.js would answer
// them too, and the program would read every answer twice, so the handlers below take those
// sequences from xterm.js before its own do: they draw nothing, and nothing is sent.
//
// A web address in what the program prints (or an OSC 8 link to one) is a link: a click asks
// where it goes, as v2's chat does (its link menu: "Tarayıcıda aç", "Adresi kopyala"; no
// "Önizlemede aç", the app has no preview beside it). Nothing opens by itself; the window opens
// http and https only (link.open).
//
// ⌘F (Ctrl+Shift+F on Windows/Linux, where Ctrl+F is the shell's) searches what the terminal
// shows and its scrollback, as v2's log view searches: plain text with case ignored, or
// /a regular expression/; Enter goes to the match above, Shift+Enter to the one below.
//
// ⌘C and ⌘V copy and paste; on Windows/Linux Ctrl+Shift+C and Ctrl+Shift+V, as in v2's
// terminal (Ctrl+C and Ctrl+V are the program's there).
//
// An agent's terminal (m8yolw; its tab says `readOnly`): the commands a chat's agent runs itself,
// as the hub shows them. Nothing is typed into it (xterm.js takes no input, its text area says
// aria-readonly, and what it might still give is dropped here); a band says why and what to do
// instead. Its agent ending, the band says so; Enter asks for nothing.
//
// The text reaches the page only through xterm.js's write(); the page sets no HTML from it.
(() => {
  const B = window.faustianBridge;
  const boot = window.FAUSTIAN_TERM || {};
  const WORDS = {
    tr: {
      terminal: "Terminal",
      region: "Terminal çekmecesi",
      close: "Terminali kapat",
      maximise: "Çekmeceyi büyüt",
      restore: "Çekmeceyi küçült",
      opening: "açılıyor…",
      failed: "açılamadı",
      exited: "bitti",
      exitedCode: (c) => `bitti, çıkış kodu ${c}`,
      again: "İşlem bitti. Yeni terminal için Enter'a bas.",
      againFailed: "Terminal açılamadı. Yeni terminal için Enter'a bas.",
      notProven: "Bu pencere hub'ı başlatmadı; terminaller yalnız onu başlatan pencerede.",
      notProvenWay: "Banttan yeniden başlatabilirsin.",
      noClaude:
        "Claude Code bu bilgisayarda kurulu değil; giriş onunla yapılıyor. Enter'a basınca açılan terminalde şunu çalıştır, sonra yeniden \"Giriş yap\"a bas:",
      noProgram: (t) => `${t} kurulu değil.`,
      noProgramVia: (t, p) => `${t}, ${p} ile çalışır ve ${p} kurulu değil. Önce ${p} kur.`,
      terminals: "Terminaller",
      newTerm: "Yeni terminal",
      tabEnded: "bitti",
      tabFailed: "hata ile çıktı",
      exitedWith: (c) => `Süreç ${c} koduyla çıktı.`,
      stoppedBy: (g) => `Süreç ${g} sinyaliyle durdu.`,
      stoppedAny: "Süreç bir sinyalle durdu.",
      rerun: "Yeniden çalıştır",
      signInFailed: (c) => `Giriş tamamlanmadı: süreç ${c} koduyla çıktı.`,
      signInStoppedBy: (g) => `Giriş tamamlanmadı: süreç ${g} sinyaliyle durdu.`,
      signInStoppedAny: "Giriş tamamlanmadı: süreç bir sinyalle durdu.",
      retry: "Tekrar dene",
      tabContainer: "konteyner",
      toAgent: "Hatayı ajana ver",
      lastLines: (t) => `${t} terminalinin son satırları:`,
      fromTerm: (t) => `${t} terminalinden:`,
      closeTab: (t) => `${t} terminalini kapat`,
      rename: "Yeniden adlandır",
      renameField: (t) => `${t} terminalinin yeni adı`,
      renameHint: "Enter: kaydet · Esc: vazgeç · boş bırakılırsa ilk adı",
      ask: (t) => `${t} terminalinde program çalışıyor. Kapatılsın mı?`,
      askProgram: (t, p) => `${t} terminalinde ${p} çalışıyor. Kapatılsın mı?`,
      yes: "Kapat",
      no: "Vazgeç",
      linkBrowser: "Tarayıcıda aç",
      linkCopy: "Adresi kopyala",
      linkCopied: "Adres kopyalandı",
      linkHint: (k) => `Bağlantıyı aç (${k} + tıkla)`,
      findIn: "Terminalde ara",
      findHint: "Ara: metin ya da /düzenli ifade/",
      matches: (n) => `${n} eşleşme`,
      noMatch: "Eşleşen satır yok.",
      findOlder: "Önceki eşleşme",
      findNewer: "Sonraki eşleşme",
      findClose: "Aramayı kapat",
      roBand: (k) =>
        `Ajanın terminali · salt okunur. Komutları ajan kendisi çalıştırıyor; kendi işin için yeni terminal aç (${k}).`,
      roEnded: (k) => `Ajan kapandı · bu terminal yalnız gösterdiklerini tutar. Kendi işin için yeni terminal aç (${k}).`,
      tabReadOnly: "salt okunur",
      tabBusy: "çalışıyor",
      agentEnded: "ajan kapandı",
    },
    en: {
      terminal: "Terminal",
      region: "Terminal drawer",
      close: "Close the terminal",
      maximise: "Maximise drawer",
      restore: "Restore drawer",
      opening: "opening…",
      failed: "did not open",
      exited: "ended",
      exitedCode: (c) => `ended, exit code ${c}`,
      again: "The process ended. Press Enter for a new terminal.",
      againFailed: "The terminal did not open. Press Enter for a new terminal.",
      notProven: "This window did not start the hub; terminals are only in the window that started it.",
      notProvenWay: "You can restart it from the band.",
      noClaude:
        'Claude Code is not installed on this computer; signing in runs it. Press Enter for a terminal, run this there, then press "Sign in" again:',
      noProgram: (t) => `${t} is not installed.`,
      noProgramVia: (t, p) => `${t} runs on ${p}, which is not installed. Install ${p} first.`,
      terminals: "Terminals",
      newTerm: "New terminal",
      tabEnded: "ended",
      tabFailed: "exited with an error",
      exitedWith: (c) => `The process exited with code ${c}.`,
      stoppedBy: (g) => `The process was stopped by ${g}.`,
      stoppedAny: "The process was stopped by a signal.",
      rerun: "Run again",
      signInFailed: (c) => `The sign-in did not finish: the process exited with code ${c}.`,
      signInStoppedBy: (g) => `The sign-in did not finish: the process was stopped by ${g}.`,
      signInStoppedAny: "The sign-in did not finish: the process was stopped by a signal.",
      retry: "Try again",
      tabContainer: "container",
      toAgent: "Give the error to an agent",
      lastLines: (t) => `Last lines of the ${t} terminal:`,
      fromTerm: (t) => `From the ${t} terminal:`,
      closeTab: (t) => `Close the ${t} terminal`,
      rename: "Rename",
      renameField: (t) => `New name of the ${t} terminal`,
      renameHint: "Enter: save · Esc: cancel · left empty: its first name",
      ask: (t) => `A program is running in the ${t} terminal. Close it?`,
      askProgram: (t, p) => `${p} is running in the ${t} terminal. Close it?`,
      yes: "Close",
      no: "Cancel",
      linkBrowser: "Open In Browser",
      linkCopy: "Copy Address",
      linkCopied: "Address copied",
      linkHint: (k) => `Follow link (${k} + click)`,
      findIn: "Search the terminal",
      findHint: "Search: text, or /a regular expression/",
      matches: (n) => `${n} matches`,
      noMatch: "No line matches.",
      findOlder: "Previous match",
      findNewer: "Next match",
      findClose: "Close the search",
      roBand: (k) =>
        `The agent's terminal · read-only. The agent runs these commands itself; for your own work, open a new terminal (${k}).`,
      roEnded: (k) => `The agent ended · this terminal only keeps what it showed. For your own work, open a new terminal (${k}).`,
      tabReadOnly: "read-only",
      tabBusy: "running",
      agentEnded: "agent ended",
    },
  };
  const lang = boot.lang === "tr" ? "tr" : "en";
  const W = WORDS[lang];
  document.documentElement.lang = lang;

  // The host's own limit is 64 KiB of text per term.input; a long paste goes in pieces.
  const PIECE = 16384;

  const mac = /Mac/.test(navigator.userAgent);
  // A chord as the buttons' labels say it: macOS's signs there, spelled out elsewhere (as in v2's
  // "Ctrl+Alt+J"): ctrl, shift, then the key.
  const chord = (ctrl, shift, key) =>
    mac ? `${ctrl ? "⌃" : ""}${shift ? "⇧" : ""}${key}` : [ctrl && "Ctrl", shift && "Shift", key].filter(Boolean).join("+");

  const $ = (id) => document.getElementById(id);
  $("drawer").setAttribute("aria-label", W.region);
  const close = $("close");
  close.setAttribute("aria-label", `${W.close} (${chord(true, false, "`")})`);
  close.title = `${W.close} (${chord(true, false, "`")})`;
  close.addEventListener("click", () => B.send("ui.action", { id: "drawer.toggle" }));
  const add = $("new");
  add.setAttribute("aria-label", `${W.newTerm} (${chord(true, true, "`")})`);
  add.title = `${W.newTerm} (${chord(true, true, "`")})`;
  add.addEventListener("click", () => B.send("term.new", {}));
  // Maximise or restore (⇧Esc): the window fills its page area with the drawer, or gives the
  // pages their room back, and says which (term.sized); the button follows.
  const maxBtn = $("max");
  function sayMax(max) {
    const label = `${max ? W.restore : W.maximise} (${chord(false, true, "Esc")})`;
    maxBtn.setAttribute("aria-label", label);
    maxBtn.title = label;
    maxBtn.dataset.max = String(max);
    maxBtn.firstElementChild.textContent = max ? "▾" : "▴";
  }
  sayMax(false);
  maxBtn.addEventListener("click", () => B.send("term.max", {}));
  B.on("term.sized", (env) => sayMax(!!(env.b && env.b.max)));
  // ⇧Esc (Shift+Esc on Windows and Linux too) anywhere in the drawer, before xterm.js reads
  // it: maximise or restore. Ctrl+Shift+` anywhere in the drawer, before xterm.js reads it. ⌘R (Ctrl+R) while the error
  // band shows: Run again (its program has ended, so the key is no program's; no app chord
  // has it).
  window.addEventListener(
    "keydown",
    (e) => {
      const mod = mac ? e.metaKey && !e.ctrlKey : e.ctrlKey && !e.metaKey;
      if (mod && !e.shiftKey && !e.altKey && e.code === "KeyR" && !$("err").hidden) {
        e.preventDefault();
        e.stopPropagation();
        if (!e.repeat) $("rerun").click();
        return;
      }
      if (e.code === "Escape" && e.shiftKey && !e.ctrlKey && !e.altKey && !e.metaKey) {
        e.preventDefault();
        e.stopPropagation();
        if (!e.repeat) B.send("term.max", {});
        return;
      }
      if (!(e.ctrlKey && e.shiftKey && !e.altKey && !e.metaKey && e.code === "Backquote")) return;
      e.preventDefault();
      e.stopPropagation();
      if (!e.repeat) B.send("term.new", {});
    },
    true,
  );

  // The tabs: [{term, title, ended, failed, group, readOnly, busy, chatName, signIn, container}] and
  // the shown one's id. Before the window says
  // them, one tab for the terminal being opened. The terminals of one group share a tab (the
  // split): it is drawn once, where its first one is, with both names; it is its first one's.
  const tablist = $("tabs");
  tablist.setAttribute("aria-label", W.terminals);
  let tabs = [{ term: null, title: W.terminal, ended: false }];
  let shown = null;
  // The tabs to draw: one per group, its members' names joined, ended or failed if one is.
  function drawn() {
    const out = [];
    for (const t of tabs) {
      const lead = t.group && out.find((o) => o.group === t.group);
      if (lead) {
        lead.members.push(t);
        lead.label = lead.members.map((m) => m.title || W.terminal).join(" | ");
        lead.ended = lead.ended || t.ended;
        lead.failed = lead.failed || t.failed;
        continue;
      }
      out.push({ ...t, members: [t], label: t.title || W.terminal });
    }
    return out;
  }
  function drawTabs() {
    const all = drawn();
    const on = (t) => t.members.some((m) => m.term === shown);
    const any = all.some(on);
    tablist.replaceChildren(
      ...all.map((t, i) => {
        const name = t.label;
        const b = document.createElement("button");
        b.type = "button";
        b.className = "dr-tab";
        b.setAttribute("role", "tab");
        if (t.term) b.dataset.term = t.term;
        const selected = on(t);
        b.setAttribute("aria-selected", selected ? "true" : "false");
        b.tabIndex = selected || (!any && i === 0) ? 0 : -1;
        if (t.readOnly) {
          if (t.chatName) b.append(avatar(t.chatName));
          b.append(lockIcon());
        }
        // A container's shell (the hub's docker.shell): the container's mark, its name the tab's.
        if (t.container) b.append(containerIcon());
        const label = document.createElement("span");
        label.className = "ell";
        label.textContent = name;
        b.append(label);
        if (t.container) {
          b.dataset.container = t.container;
          const said = document.createElement("span");
          said.className = "sr-only";
          said.textContent = `, ${W.tabContainer}`;
          b.append(said);
        }
        if (t.readOnly) {
          b.dataset.readOnly = "true";
          const said = document.createElement("span");
          said.className = "sr-only";
          said.textContent = `, ${W.tabReadOnly}`;
          b.append(said);
        }
        if (t.readOnly && t.busy && !t.ended) {
          const dot = document.createElement("span");
          dot.className = "dot run";
          dot.setAttribute("aria-hidden", "true");
          const said = document.createElement("span");
          said.className = "sr-only";
          said.textContent = `, ${W.tabBusy}`;
          b.append(dot, said);
        }
        if (t.ended) {
          const dot = document.createElement("span");
          dot.className = t.failed ? "dot err" : "dot";
          dot.setAttribute("aria-hidden", "true");
          const said = document.createElement("span");
          said.className = "sr-only";
          said.textContent = `, ${t.failed ? W.tabFailed : W.tabEnded}`;
          b.append(dot, said);
        }
        b.addEventListener("click", () => {
          if (t.term && !on(t)) B.send("term.pick", { term: t.term });
        });
        if (!t.term) return b;
        b.addEventListener("keydown", (e) => {
          if (e.key === "Delete") closeTab(t);
          else if (e.key === "F2") rename(t);
          else return;
          e.preventDefault();
        });
        b.addEventListener("dblclick", () => rename(t));
        b.addEventListener("contextmenu", (e) => {
          e.preventDefault();
          showMenu(e, name, [[W.rename, () => rename(t)]]);
        });
        // The tab and its ×, side by side: a button cannot hold another.
        const x = document.createElement("button");
        x.type = "button";
        x.className = "dr-x";
        x.tabIndex = -1;
        x.setAttribute("aria-label", W.closeTab(name));
        x.title = W.closeTab(name);
        x.dataset.close = t.term;
        x.textContent = "×";
        x.addEventListener("click", () => closeTab(t));
        const one = document.createElement("span");
        one.className = "dr-one";
        one.setAttribute("role", "presentation");
        one.append(b, x);
        return one;
      }),
    );
    for (const s of slots) if (s) nameSide(s);
  }

  // An agent's chat, as the rail draws it: its name's initials (the first letter of its first two
  // words), in the chats' colour. Words alone: the tab's name says the chat.
  function avatar(name) {
    const a = document.createElement("span");
    a.className = "av";
    a.setAttribute("aria-hidden", "true");
    a.textContent = String(name)
      .split(/\s+/)
      .filter(Boolean)
      .map((w) => w[0])
      .join("")
      .slice(0, 2)
      .toLocaleUpperCase(lang);
    return a;
  }
  // The lock on an agent's tab and its band (Lucide's "lock", as the design's icons; ISC).
  function lockIcon() {
    const ns = "http://www.w3.org/2000/svg";
    const svg = document.createElementNS(ns, "svg");
    svg.setAttribute("class", "lock");
    svg.setAttribute("viewBox", "0 0 24 24");
    svg.setAttribute("aria-hidden", "true");
    const rect = document.createElementNS(ns, "rect");
    for (const [k, v] of [["x", 3], ["y", 11], ["width", 18], ["height", 11], ["rx", 2]]) rect.setAttribute(k, v);
    const arch = document.createElementNS(ns, "path");
    arch.setAttribute("d", "M7 11V7a5 5 0 0 1 10 0v4");
    svg.append(rect, arch);
    return svg;
  }

  // A container (Lucide's "container", ISC), drawn as the lock is.
  function containerIcon() {
    const ns = "http://www.w3.org/2000/svg";
    const svg = document.createElementNS(ns, "svg");
    svg.setAttribute("class", "lock box");
    svg.setAttribute("viewBox", "0 0 24 24");
    svg.setAttribute("aria-hidden", "true");
    for (const d of [
      "M22 7.7c0-.6-.4-1.2-.8-1.5l-6.3-3.9a1.72 1.72 0 0 0-1.7 0l-10.3 6c-.5.2-.9.8-.9 1.4v6.6c0 .5.4 1.2.8 1.5l6.3 3.9a1.72 1.72 0 0 0 1.7 0l10.3-6c.5-.3.9-1 .9-1.5Z",
      "M10 21.9V14L2.1 9.1",
      "m10 14 11.9-6.9",
      "M14 19.8v-8.1",
      "M18 17.5V9.4",
    ]) {
      const path = document.createElementNS(ns, "path");
      path.setAttribute("d", d);
      svg.append(path);
    }
    return svg;
  }

  // Renaming a tab: a field in its place, its name selected. While it is open the tabs the window
  // says are kept for after it. A shared tab's name is its first terminal's.
  let renaming = null;
  function rename(t) {
    const b = tablist.querySelector(`[role="tab"][data-term="${CSS.escape(t.term)}"]`);
    if (!b || renaming) return;
    const name = t.title || W.terminal;
    const field = document.createElement("input");
    field.className = "dr-name";
    field.value = t.title;
    field.maxLength = 200;
    field.spellcheck = false;
    field.setAttribute("aria-label", W.renameField(name));
    field.title = W.renameHint;
    renaming = t.term;
    b.replaceWith(field);
    field.focus();
    field.select();
    let done = false;
    const finish = (save) => {
      if (done) return;
      done = true;
      renaming = null;
      const title = field.value.replace(/[\x00-\x1f\x7f-\x9f]/g, "").trim();
      if (save && title !== t.title) {
        B.send("term.rename", { term: t.term, title });
        if (title) {
          const own = tabs.find((x) => x.term === t.term);
          if (own) own.title = title;
        }
      }
      drawTabs();
      const back = tablist.querySelector(`[role="tab"][data-term="${CSS.escape(t.term)}"]`);
      if (back) back.focus();
    };
    field.addEventListener("keydown", (e) => {
      if (e.key === "Enter") finish(true);
      else if (e.key === "Escape") finish(false);
      else return;
      e.preventDefault();
      e.stopPropagation();
    });
    field.addEventListener("blur", () => finish(true));
  }

  // Closing a tab (every terminal of it: both sides of a split) or one side of a split (its
  // head's ×, the other then has the drawer): the window closes each, or asks first (term.ask)
  // while a program runs in it; the question is a line over the terminal, one at a time.
  const ask = $("ask");
  let asking = null;
  const waiting = [];
  function closeTab(t) {
    for (const m of [...t.members].reverse()) B.send("term.close", { term: m.term });
  }
  function asked(env) {
    const t = tabs.find((x) => x.term === env.b.term);
    if (!t) return;
    if (asking) {
      if (asking.term !== t.term && !waiting.some((w) => w.b.term === t.term)) waiting.push(env);
      return;
    }
    asking = t;
    // The tab asked about keeps its × in sight (more than one may have the same name).
    for (const x of tablist.querySelectorAll(".dr-x")) x.classList.toggle("asked", x.dataset.close === t.term);
    const name = t.title || W.terminal;
    const program = typeof env.b.program === "string" ? env.b.program.replace(/[\x00-\x1f\x7f-\x9f]/g, "") : "";
    $("ask-text").textContent = program ? W.askProgram(name, program) : W.ask(name);
    ask.hidden = false;
    $("ask-no").focus();
  }
  B.on("term.ask", asked);
  function answer(yes) {
    const t = asking;
    asking = null;
    ask.hidden = true;
    for (const x of tablist.querySelectorAll(".dr-x.asked")) x.classList.remove("asked");
    if (yes && t) B.send("term.close", { term: t.term, sure: true });
    const next = waiting.shift();
    if (next) asked(next);
    else if (!yes) cur().term.focus();
  }
  $("ask-yes").textContent = W.yes;
  $("ask-no").textContent = W.no;
  $("ask-yes").addEventListener("click", () => answer(true));
  $("ask-no").addEventListener("click", () => answer(false));
  ask.addEventListener("keydown", (e) => {
    if (e.key !== "Escape") return;
    e.preventDefault();
    answer(false);
  });
  // Left and Right (Home, End) go between the tabs; Enter or Space picks one.
  tablist.addEventListener("keydown", (e) => {
    const all = [...tablist.querySelectorAll('[role="tab"]')];
    const at = all.indexOf(document.activeElement);
    if (at < 0) return;
    const to = { ArrowLeft: at - 1, ArrowRight: at + 1, Home: 0, End: all.length - 1 }[e.key];
    if (to === undefined) return;
    e.preventDefault();
    all[(to + all.length) % all.length].focus();
  });

  // A web address with a host: http or https, nothing before the scheme, no space or control
  // character (the window checks it again).
  const webUrl = (u) =>
    typeof u === "string" && u.length <= 8192 && /^https?:\/\/[^/?#\s]/i.test(u) && !/[\s\x00-\x1f\x7f]/.test(u);

  // A link's menu, where it was clicked: its address, "Tarayıcıda aç" (the window opens the
  // default browser) and "Adresi kopyala". Escape, a click elsewhere or a pick closes it; the
  // keyboard goes back to the terminal.
  const menu = $("menu");
  function hideMenu() {
    if (menu.hidden) return;
    menu.hidden = true;
    menu.replaceChildren();
    cur().term.focus();
  }
  // As in v2's terminal (VS Code's), a link follows only with ⌘ held (Ctrl on Windows and
  // Linux); a plain click stays the program's or the selection's, and opens nothing.
  function askLink(e, url) {
    if (!e || !(mac ? e.metaKey : e.ctrlKey)) return;
    if (e.preventDefault) e.preventDefault();
    showMenu(e, url, [
      [W.linkBrowser, () => B.send("link.open", { url, where: "browser" })],
      [W.linkCopy, () => copyAddress(url)],
    ]);
  }
  // Pointing at a link says how it follows (the terminal's tooltip, as VS Code's hover does).
  function linkTip(t, on) {
    if (t.element) t.element.title = on ? W.linkHint(mac ? "⌘" : "Ctrl") : "";
  }
  // A menu at the pointer: its title (cut at 60 characters, whole on hover) and [label, pick]s.
  function showMenu(e, heading, picks) {
    const title = document.createElement("h6");
    title.id = "menu-title";
    title.className = "ell";
    title.textContent = heading.length > 60 ? `${heading.slice(0, 58)}…` : heading;
    title.title = heading;
    const item = (label, pick) => {
      const it = document.createElement("div");
      it.className = "it";
      it.setAttribute("role", "menuitem");
      it.tabIndex = -1;
      it.textContent = label;
      it.addEventListener("click", (ev) => {
        ev.stopPropagation();
        hideMenu();
        pick();
      });
      return it;
    };
    menu.replaceChildren(title, ...picks.map(([label, pick]) => item(label, pick)));
    menu.hidden = false;
    const x = e && typeof e.clientX === "number" ? e.clientX : 8;
    const y = e && typeof e.clientY === "number" ? e.clientY : 8;
    const w = menu.offsetWidth;
    const h = menu.offsetHeight;
    menu.style.left = `${Math.max(8, Math.min(x, window.innerWidth - w - 8))}px`;
    menu.style.top = `${y + 8 + h <= window.innerHeight - 8 ? y + 8 : Math.max(8, y - h - 8)}px`;
    menu.querySelector(".it").focus();
  }
  menu.addEventListener("keydown", (e) => {
    const items = [...menu.querySelectorAll(".it")];
    const at = items.indexOf(document.activeElement);
    if (e.key === "Escape") hideMenu();
    else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      const to = at + (e.key === "ArrowDown" ? 1 : -1);
      items[(to + items.length) % items.length].focus();
    } else if ((e.key === "Enter" || e.key === " ") && at >= 0) items[at].click();
    else return;
    e.preventDefault();
    e.stopPropagation();
  });
  window.addEventListener(
    "mousedown",
    (e) => {
      if (!menu.hidden && !menu.contains(e.target)) hideMenu();
    },
    true,
  );
  // The address on the clipboard (the page's own copy, as the chat's page does), and the state
  // line says so for a moment.
  function copyAddress(url) {
    const box = document.createElement("textarea");
    box.value = url;
    box.setAttribute("readonly", "");
    box.style.position = "fixed";
    box.style.opacity = "0";
    document.body.append(box);
    box.select();
    let done = false;
    try {
      done = document.execCommand("copy");
    } catch (_) {
      done = false;
    }
    box.remove();
    if (!done && navigator.clipboard) navigator.clipboard.writeText(url).catch(() => {});
    const st = $("state");
    const was = st.textContent;
    st.textContent = W.linkCopied;
    setTimeout(() => {
      if (st.textContent === W.linkCopied) st.textContent = was;
    }, 1500);
    cur().term.focus();
  }

  const THEME = {
    background: "#111114",
    foreground: "#ededf2",
    cursor: "#ededf2",
    selectionBackground: "#3a3a44",
  };
  // While the search box has the keyboard the terminal does not, so the match (the selection)
  // is drawn in the inactive colour: an ember one then, plain again once the search closes.
  const FINDING = { ...THEME, selectionInactiveBackground: "#7a3a24" };

  // The queries xterm.js answers itself, by the xterm.js 6.0.0 source (InputHandler.ts and
  // CoreBrowserTerminal.ts): device attributes (CSI c, CSI > c, CSI = c), device status and the
  // cursor position (CSI n, CSI ? n), a mode's state (CSI $ p, CSI ? $ p), the window's reports
  // (CSI t), a setting's state (DCS $ q), and a colour asked with "?" (OSC 4, 10, 11, 12).
  // Returning true takes the sequence from xterm.js's own handler.
  const quiet = () => true;
  const CSI_QUERIES = [
    { final: "c" },
    { prefix: ">", final: "c" },
    { prefix: "=", final: "c" },
    { final: "n" },
    { prefix: "?", final: "n" },
    { intermediates: "$", final: "p" },
    { prefix: "?", intermediates: "$", final: "p" },
    { prefix: ">", final: "q" },
  ];
  // CSI t: the reports only (11, 13-21); the title stack (22, 23) stays xterm.js's.
  const WINDOW_REPORTS = [11, 13, 14, 15, 16, 18, 19, 20, 21];

  // Copy and paste as in v2's terminal (VS Code's). On macOS ⌘C and ⌘V come through the app's
  // Edit menu as the page's copy and paste events, which xterm.js answers with the selection and
  // by typing what was pasted. On Windows/Linux Ctrl+C and Ctrl+V are the program's, so
  // Ctrl+Shift+C copies the selection (the same copy event) and Ctrl+Shift+V is left to the web
  // view's own paste; xterm.js would send them to the program as ^C and ^V.
  function clipKey(e, onMac) {
    if (onMac || !e.ctrlKey || !e.shiftKey || e.altKey || e.metaKey) return null;
    return { KeyC: "copy", KeyV: "paste" }[e.code] || null;
  }

  // A web address in the lines the program printed, found as the user points at it. A line the
  // terminal wrapped is read with the rows it goes on to, so an address over two rows is one
  // link. Characters that cannot be in an address end it; so do a sentence's last marks and a
  // closing bracket the address did not open.
  const ADDRESS = /https?:\/\/[^\s"'<>`\\^{}|]+/gi;
  function trimAddress(u) {
    const count = (c) => u.split(c).length - 1;
    for (;;) {
      const last = u[u.length - 1];
      const open = { ")": "(", "]": "[" }[last];
      if (/[.,;:!?'"*]/.test(last) || (open && count(last) > count(open))) u = u.slice(0, -1);
      else return u;
    }
  }
  // Each character of a line and the rows it wraps onto, with its cell: [col, row, width].
  function logicalLine(t, row) {
    const b = t.buffer.active;
    let top = row;
    while (top > 0 && b.getLine(top) && b.getLine(top).isWrapped) top--;
    let text = "";
    const at = [];
    for (let y = top; y < b.length; y++) {
      const line = b.getLine(y);
      if (!line || (y > top && !line.isWrapped)) break;
      for (let x = 0; x < line.length; x++) {
        const cell = line.getCell(x);
        if (!cell || cell.getWidth() === 0) continue;
        const ch = cell.getChars() || " ";
        for (const c of ch) {
          text += c;
          at.push([x, y, cell.getWidth()]);
        }
      }
    }
    return { text, at };
  }

  const bytes = (b64) => {
    const s = atob(b64);
    const out = new Uint8Array(s.length);
    for (let i = 0; i < s.length; i++) out[i] = s.charCodeAt(i);
    return out;
  };

  // ---- The terminals: one, or two side by side ----
  // Each side has its emulator, the terminal it shows (`id`, from term.layout; null until the
  // window says), its size as last told, whether its program ended (Enter then asks for a new
  // one), where the page's own line after that begins, its state line and how it ended (for the
  // band). `active` is the side with the keyboard: the band, the state line, the search, Give to
  // an agent and Run again are its.
  const sides = $("sides");
  const slots = [];
  let active = 0;
  const cur = () => slots[active] || slots[0];
  const split = () => !!(slots[1] && !slots[1].el.hidden);
  function makeSlot(i) {
    const el = document.createElement("div");
    el.className = "side";
    const head = document.createElement("div");
    head.className = "term-h";
    head.hidden = true;
    const name = document.createElement("b");
    name.className = "ell grow";
    const x = document.createElement("button");
    x.type = "button";
    x.className = "ib side-x";
    x.textContent = "✕";
    head.append(name, x);
    const xt = document.createElement("div");
    xt.className = "xt";
    el.append(head, xt);
    sides.append(el);
    const s = { i, el, head, name, x, xt, id: null, sized: { cols: 0, rows: 0 }, ended: false, noteAt: -1, ro: false };
    s.state = "";
    s.exit = null;
    s.held = "";
    s.writes = 0;
    x.addEventListener("click", () => {
      if (s.id) B.send("term.close", { term: s.id });
    });
    const t = new window.Terminal({
      allowProposedApi: false,
      cursorBlink: true,
      // v2's terminal (VS Code's "line" cursor and 1.25 line height).
      cursorStyle: "bar",
      fontFamily: 'ui-monospace, "SF Mono", Menlo, "Cascadia Mono", "DejaVu Sans Mono", monospace',
      fontSize: 12,
      lineHeight: 1.25,
      scrollback: 5000,
      // Option types the layout's third-level characters (@, €, …): no Meta from it.
      macOptionIsMeta: false,
      // An OSC 8 link asks as any web address does (below), instead of xterm.js's own question
      // and window.open; one to anything but a web address does nothing.
      linkHandler: {
        activate: (e, url) => {
          if (webUrl(url)) askLink(e, url);
        },
        hover: (_e, url) => linkTip(t, webUrl(url)),
        leave: () => linkTip(t, false),
        allowNonHttpProtocols: false,
      },
      theme: THEME,
    });
    s.term = t;
    s.fit = new window.FitAddon.FitAddon();
    t.loadAddon(s.fit);
    for (const id of CSI_QUERIES) t.parser.registerCsiHandler(id, quiet);
    t.parser.registerCsiHandler({ final: "t" }, (params) => WINDOW_REPORTS.includes(params[0]));
    t.parser.registerDcsHandler({ intermediates: "$", final: "q" }, quiet);
    for (const n of [4, 10, 11, 12]) {
      t.parser.registerOscHandler(n, (data) => data.split(";").includes("?"));
    }
    t.open(xt);
    t.attachCustomKeyEventHandler((e) => {
      const what = clipKey(e, mac);
      if (!what) return true;
      if (what === "copy" && e.type === "keydown") {
        e.preventDefault();
        if (t.hasSelection()) document.execCommand("copy");
      }
      return false;
    });
    t.registerLinkProvider({
      provideLinks(y, done) {
        const row = y - 1;
        const { text, at } = logicalLine(t, row);
        const links = [];
        for (const m of text.matchAll(ADDRESS)) {
          const url = trimAddress(m[0]);
          if (!webUrl(url)) continue;
          const [sx, sy] = at[m.index];
          const [ex, ey, ew] = at[m.index + url.length - 1];
          if (ey < row || sy > row) continue;
          links.push({
            range: { start: { x: sx + 1, y: sy + 1 }, end: { x: ex + ew, y: ey + 1 } },
            text: url,
            activate: (e) => askLink(e, url),
            hover: () => linkTip(t, true),
            leave: () => linkTip(t, false),
          });
        }
        done(links.length ? links : undefined);
      },
    });
    t.onData((data) => {
      // An agent's: nothing typed reaches it.
      if (s.ro) return;
      if (s.ended) {
        if (data === "\r") {
          s.ended = false;
          B.send("term.restart", s.id ? { term: s.id } : {});
        }
        return;
      }
      input(s, data);
    });
    t.onWriteParsed(() => {
      s.writes += 1;
    });
    // The side the keyboard went to is the active one.
    t.textarea.addEventListener("focus", () => activate(i));
    new ResizeObserver(() => refitSlot(s)).observe(xt);
    slots[i] = s;
    return s;
  }
  // A side's head: the name of the terminal it shows, and its × (closes that one only).
  function nameSide(s) {
    const t = tabs.find((x) => x.term === s.id);
    const title = s.id ? (t && t.title) || W.terminal : W.opening;
    s.name.textContent = title;
    s.x.setAttribute("aria-label", W.closeTab(title));
    s.x.title = W.closeTab(title);
    s.x.hidden = !s.id;
  }
  // Whether each side shows an agent's terminal, as its tab says: then xterm.js takes no input
  // and its text area says it is read-only.
  function sayReadOnly() {
    for (const s of slots) {
      if (!s) continue;
      const tab = tabs.find((x) => x.term === s.id);
      const ro = !!(s.id && tab && tab.readOnly);
      s.roEnded = ro && !!tab.ended;
      if (s.ro === ro) continue;
      s.ro = ro;
      s.term.options.disableStdin = ro;
      s.term.options.cursorBlink = !ro;
      // No cursor where nothing is typed (this page's drawing only; the hub's screen is as it is).
      s.term.write(ro ? "\x1b[?25l" : "\x1b[?25h");
      if (ro) s.term.textarea.setAttribute("aria-readonly", "true");
      else s.term.textarea.removeAttribute("aria-readonly");
    }
    drawRo();
    drawBand();
  }
  // The band over an agent's terminal (the active side's): why nothing can be typed, and what to
  // do instead; once its agent ended, that.
  const roBand = $("ro");
  function drawRo() {
    const s = cur();
    roBand.hidden = !s.ro;
    if (!s.ro) return;
    const k = chord(true, true, "`");
    $("ro-text").textContent = s.roEnded || s.exit ? W.roEnded(k) : W.roBand(k);
  }
  roBand.prepend(lockIcon());
  function activate(i) {
    if (!slots[i] || active === i) return;
    active = i;
    for (const s of slots) if (s) s.el.classList.toggle("on", split() && s.i === active);
    drawRo();
    drawBand();
    $("state").textContent = cur().state;
    if (!finder.hidden) runSearch();
  }
  // The side a message from the window is for: the one showing its terminal, the first one when
  // it names none; none when it names one no side shows (an old one's).
  function slotFor(b) {
    if (!b || typeof b.term !== "string") return slots[0];
    return slots.find((s) => s && s.id === b.term) || null;
  }

  const tell = (s) => {
    const t = s.term;
    if (t.cols === s.sized.cols && t.rows === s.sized.rows) return;
    // The second side's terminal is opened at its size (term.beside); until then nothing to tell.
    if (s.i > 0 && !s.id) return;
    s.sized = { cols: t.cols, rows: t.rows };
    B.send("term.resize", s.id ? { ...s.sized, term: s.id } : s.sized);
  };
  function refitSlot(s) {
    if (s.el.hidden) return;
    try {
      s.fit.fit();
    } catch (_) {
      // A hidden page has no size to fit; the next resize fits it.
    }
    tell(s);
  }
  const refit = () => {
    for (const s of slots) if (s) refitSlot(s);
  };
  // The window says when it resized a page (a hidden one may not observe it).
  window.addEventListener("resize", refit);

  // What is typed into the new side before the window says which terminal it is (term.layout):
  // kept for it, not sent untagged to the first one.
  const HELD = 65536;
  function input(s, data) {
    if (s.i !== 0 && !s.id) {
      s.held = (s.held + data).slice(0, HELD);
      return;
    }
    for (let i = 0; i < data.length; ) {
      let end = Math.min(i + PIECE, data.length);
      // Not between the two halves of a character outside the BMP.
      const last = data.charCodeAt(end - 1);
      if (end < data.length && last >= 0xd800 && last <= 0xdbff) end -= 1;
      const piece = data.slice(i, end);
      B.send("term.input", s.id ? { data: piece, term: s.id } : { data: piece });
      i = end;
    }
  }

  const first = makeSlot(0);
  const term = first.term;

  // Which terminals the drawer shows: the first side shows the first; a second, when there is
  // one, the other side, which is drawn (with both heads) or hidden again.
  B.on("term.layout", (env) => {
    const terms = Array.isArray(env.b.terms) ? env.b.terms.filter((t) => typeof t === "string") : [];
    if (!terms.length) return;
    first.id = terms[0];
    if (terms[1]) {
      const s = slots[1] || makeSlot(1);
      s.id = terms[1];
      s.el.hidden = false;
      const held = s.held;
      s.held = "";
      if (held) input(s, held);
    } else if (slots[1]) {
      slots[1].el.hidden = true;
      slots[1].id = null;
      slots[1].held = "";
      slots[1].sized = { cols: 0, rows: 0 };
      if (active === 1) {
        active = 0;
        if (document.activeElement === slots[1].term.textarea) term.focus();
      }
    }
    for (const s of slots) {
      if (!s) continue;
      s.head.hidden = !split();
      s.el.classList.toggle("on", split() && s.i === active);
      nameSide(s);
    }
    refit();
    sayReadOnly();
  });
  // ⌘\ (the window's, while the terminal has the keyboard): room for a second terminal, at once,
  // and the window is asked for it at that size. Nothing while two are shown.
  B.on("term.split", () => {
    if (split()) return;
    const s = slots[1] || makeSlot(1);
    s.id = null;
    s.held = "";
    // A side used before starts empty, not with the closed one's lines.
    s.term.reset();
    s.el.hidden = false;
    for (const x of slots) {
      x.head.hidden = false;
      nameSide(x);
    }
    refit();
    try {
      s.fit.fit();
    } catch (_) {
      // Fitted once it has a size.
    }
    B.send("term.beside", { cols: s.term.cols, rows: s.term.rows });
    s.term.focus();
    // The new side is the active one at once: a window without the system's keyboard (a test's,
    // on Windows) gives the page no focus event for it.
    activate(s.i);
  });
  // ⌥⌘→ / ⌥⌘← (the window's): the keyboard to the other side.
  B.on("term.other", () => {
    if (!split()) return;
    const o = slots[active === 0 ? 1 : 0];
    o.term.focus();
    activate(o.i);
  });

  B.on("term.output", (env) => {
    const s = slotFor(env.b);
    if (s) s.term.write(bytes(env.b.data));
  });
  B.on("term.reset", (env) => {
    const s = slotFor(env.b);
    if (!s) return;
    s.noteAt = -1;
    // In the emulator's write queue (ESC c, a full reset), not at once: what was written before
    // it and is not drawn yet (the terminal shown before, on a slow machine) is drawn first and
    // cleared by it, not after it over the new one.
    // The redraw is for an emulator of the hub's size; after it the page fits its own and
    // tells the hub, whose program draws again.
    s.term.write("\x1bc", () => s.term.resize(env.b.cols, env.b.rows));
    s.sized = { cols: env.b.cols, rows: env.b.rows };
    s.term.write(bytes(env.b.data), () => refitSlot(s));
    if (s.ro) s.term.write("\x1b[?25l");
  });
  // A program that ended with an error: a band over the terminal says how, with Run again (the
  // same program, folder and tab; the hub's term.rerun). In a split, the band is the active
  // side's.
  const err = $("err");
  $("rerun").textContent = W.rerun;
  $("rerun").addEventListener("click", () => {
    err.hidden = true;
    const s = cur();
    s.exit = null;
    B.send("term.rerun", s.id ? { term: s.id } : {});
  });
  // Give the error to an agent: the selected lines, or the last 100 (as v2's "Send To Chat"), in
  // a fenced block under a heading. The window puts it in the message box of the chat in front;
  // nothing is sent by itself: the user reads it and sends it.
  $("toagent").textContent = W.toAgent;
  // The keys on the buttons: ⌘L is the app's "give to an agent" (agent.give), which the window
  // sends here as term.give; in the terminal on Windows/Linux it is Ctrl+Shift+L (Ctrl+L
  // clears the program's screen).
  for (const [id, keys, said] of [
    ["rerun", mac ? "Meta+R" : "Control+R", mac ? "⌘R" : "Ctrl+R"],
    ["toagent", mac ? "Meta+L" : "Control+Shift+L", mac ? "⌘L" : "Ctrl+Shift+L"],
  ]) {
    $(id).setAttribute("aria-keyshortcuts", keys);
    $(id).title = `${$(id).textContent} (${said})`;
  }
  B.on("term.give", () => {
    if (!$("err").hidden) $("toagent").click();
  });
  $("toagent").addEventListener("click", () => {
    const s = cur();
    const t = s.term;
    const name = (tabs.find((x) => x.term === (s.id || shown)) || {}).title || W.terminal;
    let text = t.hasSelection() ? t.getSelection() : "";
    let heading = W.fromTerm(name);
    if (!text.trim()) {
      const b = t.buffer.active;
      const lines = [];
      const end = s.noteAt >= 0 ? Math.min(s.noteAt, b.length) : b.length;
      for (let i = 0; i < end; i++) lines.push(b.getLine(i).translateToString(true));
      while (lines.length && !lines[lines.length - 1].trim()) lines.pop();
      text = lines.slice(-100).join("\n");
      heading = W.lastLines(name);
    }
    // The bridge's limit, from the end (where the error is).
    text = text.replace(/\s+$/, "").slice(-120000);
    // A fence longer than any run of backticks in the lines.
    const runs = text.match(/`+/g) || [];
    const fence = "`".repeat(Math.max(3, ...runs.map((r) => r.length + 1)));
    const block = `${heading}\n${fence}\n${text}\n${fence}\n`;
    B.send("term.toChat", { text: block });
  });
  // The band for the active side: how its program ended (a signal's name, as the hub says it;
  // with none, or nothing but marks, "a signal"), or none.
  function drawBand() {
    const b = cur().exit;
    const stopped = !!b && typeof b.signal === "string";
    const signal = stopped ? b.signal.replace(/[^\w-]/g, "") : "";
    const code = b && typeof b.code === "number" ? b.code : 0;
    // An agent's terminal ends with its agent: no band of a program's error.
    err.hidden = cur().ro || !(stopped || code !== 0);
    if (!err.hidden) {
      // A sign-in's (the hub's accounts.signIn) says the sign-in did not finish, and its Run
      // again is Try again: the same sign-in in the same tab.
      const id = cur().id || shown;
      const signIn = tabs.some((x) => x.term === id && x.signIn);
      $("err-text").textContent = signIn
        ? signal ? W.signInStoppedBy(signal) : stopped ? W.signInStoppedAny : W.signInFailed(code)
        : signal ? W.stoppedBy(signal) : stopped ? W.stoppedAny : W.exitedWith(code);
      const rerun = $("rerun");
      rerun.textContent = signIn ? W.retry : W.rerun;
      rerun.title = `${rerun.textContent} (${mac ? "⌘R" : "Ctrl+R"})`;
    }
  }
  B.on("term.state", (env) => {
    const b = env.b;
    const s = slotFor(b);
    if (!s) return;
    const t = s.term;
    s.exit = b.state === "exited" ? b : null;
    if (s === cur()) drawBand();
    // Until the window says the tabs, the one tab is named for the terminal being opened.
    if (b.title && tabs.every((x) => x.term === null)) {
      tabs = [{ term: null, title: b.title, ended: false }];
      drawTabs();
    }
    if (b.state === "opening") s.state = W.opening;
    else if (b.state === "failed") {
      // Nothing to type into: Enter asks for the user's terminal, as after a program ended.
      s.state = W.failed;
      if (!s.ended) {
        s.ended = true;
        // No Claude Code to sign in with: what installs it, on a line of its own (the hub's
        // text, with no control character, so it cannot move the cursor or colour anything).
        const command = typeof b.command === "string" ? b.command.replace(/[\x00-\x1f\x7f-\x9f]/g, "") : "";
        // Another tool's program is not here: its name (and the one it runs on), as the hub says.
        const name = (v) => (typeof v === "string" ? v.replace(/[\x00-\x1f\x7f-\x9f]/g, "") : "");
        const tool = name(b.tool);
        const via = name(b.via);
        if (b.why === "sign_in_no_claude" && command) {
          t.write(`\r\n\x1b[2m${W.noClaude}\x1b[0m\r\n\r\n  ${command}\r\n`);
        } else if (b.why === "proven_window_only") {
          // Only the window that started the hub reaches its terminals (plan/19 3d): why, and
          // the way, the band's restart under the top bar.
          t.write(`\r\n${W.notProven}\r\n\x1b[2m${W.notProvenWay}\x1b[0m\r\n`);
        } else if (b.why === "sign_in_no_program" && tool) {
          const said = via ? W.noProgramVia(tool, via) : W.noProgram(tool);
          t.write(`\r\n${said}\r\n\x1b[2m${W.againFailed}\x1b[0m\r\n`);
        } else {
          t.write(`\r\n\x1b[2m${W.againFailed}\x1b[0m\r\n`);
        }
      }
    } else if (b.state === "exited" && s.ro) {
      // Its agent ended: the band says so; Enter asks for nothing.
      s.state = W.agentEnded;
      if (s === cur()) drawRo();
    } else if (b.state === "exited") {
      s.state = typeof b.code === "number" ? W.exitedCode(b.code) : W.exited;
      if (!s.ended) {
        s.ended = true;
        // Once what came before it is parsed: where the note begins.
        t.write("", () => {
          const buf = t.buffer.active;
          s.noteAt = buf.baseY + buf.cursorY + 1;
        });
        t.write(`\r\n\x1b[2m${W.again}\x1b[0m\r\n`);
      }
    } else {
      s.state = "";
      s.ended = false;
      s.noteAt = -1;
    }
    if (s === cur()) $("state").textContent = s.state;
  });

  B.on("term.tabs", (env) => {
    const said = Array.isArray(env.b.tabs) ? env.b.tabs : [];
    shown = typeof env.b.shown === "string" ? env.b.shown : null;
    tabs = said
      .filter((t) => t && typeof t.term === "string")
      .map((t) => ({
        term: t.term,
        title: typeof t.title === "string" ? t.title : "",
        ended: t.ended === true,
        failed: t.failed === true,
        group: typeof t.group === "string" ? t.group : null,
        readOnly: t.readOnly === true,
        busy: t.busy === true,
        chatName: typeof t.chatName === "string" ? t.chatName : "",
        signIn: t.signIn === true,
        container: typeof t.container === "string" ? t.container : "",
      }));
    if (!tabs.length) tabs = [{ term: null, title: W.terminal, ended: false }];
    // A tab being renamed is drawn anew when its field closes.
    if (!renaming || !tabs.some((t) => t.term === renaming)) {
      renaming = null;
      drawTabs();
    }
    sayReadOnly();
    // Whether the shown one is a sign-in may be said after how it ended.
    drawBand();
  });
  drawTabs();

  // ---- Searching the terminal, its scrollback too ----
  // A query as v2's log view reads it: /a regular expression/ with its flags, else plain text
  // with case ignored.
  function pattern(q) {
    if (!q) return null;
    const m = /^\/(.+)\/([imsu]*)$/.exec(q);
    if (m) {
      try {
        return new RegExp(m[1], `${m[2]}g`);
      } catch (_) {
        // As text.
      }
    }
    return new RegExp(q.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"), "gi");
  }
  // At most this many matches are kept (the count then says "+").
  const MOST = 10000;
  // The rows of the line that starts at `row` (it and the rows it wraps onto).
  function rowsOf(b, row) {
    const rows = [b.getLine(row)];
    while (row + rows.length < b.length && b.getLine(row + rows.length).isWrapped) {
      rows.push(b.getLine(row + rows.length));
    }
    return rows;
  }
  // Every match in the buffer, top to bottom: {row, at, len} (`at` in the line's text). Each
  // row is read as text once; cells are looked at only for the match shown.
  function search(q) {
    const rx = pattern(q);
    const hits = [];
    if (!rx) return hits;
    const b = cur().term.buffer.active;
    for (let row = 0; row < b.length; ) {
      const rows = rowsOf(b, row);
      const text = rows.map((l, i) => l.translateToString(i === rows.length - 1)).join("");
      rx.lastIndex = 0;
      let m;
      while ((m = rx.exec(text))) {
        if (!m[0].length) {
          rx.lastIndex += 1;
          continue;
        }
        hits.push({ row, at: m.index, len: m[0].length });
        if (hits.length >= MOST) return hits;
      }
      row += rows.length;
    }
    return hits;
  }
  // The cell of the character at `index` of a line's text: [row, col, width].
  function cellOf(b, row, index) {
    const rows = rowsOf(b, row);
    for (let r = 0; r < rows.length; r++) {
      const line = rows[r];
      for (let x = 0; x < line.length; x++) {
        const cell = line.getCell(x);
        if (!cell || cell.getWidth() === 0) continue;
        const n = (cell.getChars() || " ").length;
        if (index < n) return [row + r, x, cell.getWidth()];
        index -= n;
      }
    }
    return [row + rows.length - 1, Math.max(0, cur().term.cols - 1), 1];
  }
  const finder = $("find");
  const findQ = $("find-q");
  const findN = $("find-n");
  finder.setAttribute("aria-label", W.findIn);
  findQ.placeholder = W.findHint;
  findQ.setAttribute("aria-label", W.findHint);
  for (const [id, label, keys] of [
    ["find-up", W.findOlder, "Enter"],
    ["find-down", W.findNewer, chord(false, true, "Enter")],
    ["find-x", W.findClose, "Esc"],
  ]) {
    $(id).setAttribute("aria-label", label);
    $(id).title = `${label} (${keys})`;
  }
  let hits = [];
  let hitAt = -1;
  let query = "";
  // The active side's writes when it was searched: a search older than its last is made again.
  let searchedAt = -1;
  function show() {
    const term = cur().term;
    if (!hits.length) {
      findN.textContent = query ? W.noMatch : "";
      term.clearSelection();
      return;
    }
    const more = hits.length >= MOST ? "+" : "";
    findN.textContent = `${hitAt + 1}/${W.matches(`${hits.length}${more}`)}`;
    const h = hits[hitAt];
    const b = term.buffer.active;
    const [r0, c0] = cellOf(b, h.row, h.at);
    const [r1, c1, w1] = cellOf(b, h.row, h.at + h.len - 1);
    // Into view first: xterm.js draws a selection for the rows in view when it is made.
    term.scrollToLine(Math.max(0, r0 - Math.floor(term.rows / 2)));
    term.select(c0, r0, (r1 - r0) * term.cols + c1 + w1 - c0);
  }
  function runSearch() {
    query = findQ.value;
    hits = search(query);
    searchedAt = cur().writes;
    hitAt = hits.length - 1;
    show();
  }
  // To the match above (`up`) or below, round; a search the output went past is made again,
  // from where it was.
  function step(up) {
    if (searchedAt !== cur().writes && query) {
      const was = hits[hitAt];
      hits = search(query);
      searchedAt = cur().writes;
      hitAt = was ? hits.findLastIndex((h) => h.row < was.row || (h.row === was.row && h.at <= was.at)) : -1;
      if (hitAt < 0) hitAt = hits.length - 1;
    }
    if (!hits.length) return show();
    hitAt = (hitAt + (up ? -1 : 1) + hits.length) % hits.length;
    show();
  }
  function openFind() {
    cur().term.options.theme = FINDING;
    finder.hidden = false;
    findQ.focus();
    findQ.select();
  }
  function closeFind() {
    if (finder.hidden) return;
    finder.hidden = true;
    for (const s of slots) if (s) s.term.options.theme = THEME;
    cur().term.focus();
  }
  let typing = null;
  findQ.addEventListener("input", () => {
    clearTimeout(typing);
    typing = setTimeout(runSearch, 120);
  });
  findQ.addEventListener("keydown", (e) => {
    if (e.key === "Escape") closeFind();
    else if (e.key === "Enter" || e.key === "F3") {
      if (typing) {
        clearTimeout(typing);
        typing = null;
        if (findQ.value !== query) {
          runSearch();
          e.preventDefault();
          return;
        }
      }
      step(!e.shiftKey);
    } else return;
    e.preventDefault();
    e.stopPropagation();
  });
  $("find-up").addEventListener("click", () => step(true));
  $("find-down").addEventListener("click", () => step(false));
  $("find-x").addEventListener("click", closeFind);
  findQ.setAttribute("aria-keyshortcuts", mac ? "Meta+F" : "Control+Shift+F");
  window.addEventListener(
    "keydown",
    (e) => {
      const open = mac
        ? e.metaKey && !e.ctrlKey && !e.shiftKey && !e.altKey
        : e.ctrlKey && e.shiftKey && !e.metaKey && !e.altKey;
      if (open && e.code === "KeyF") {
        e.preventDefault();
        e.stopPropagation();
        openFind();
      } else if (e.key === "F3" && !finder.hidden && document.activeElement !== findQ) {
        e.preventDefault();
        e.stopPropagation();
        step(!e.shiftKey);
      }
    },
    true,
  );

  // The page's own handle for tests (automation builds drive it through island.eval).
  // `term` is the first side's emulator; `terms()` the shown ones, left to right, `ids()` their
  // terminals (null while the window has not said); `active()` the side with the keyboard.
  Object.defineProperty(window, "faustianTerm", {
    value: Object.freeze({
      term,
      refit,
      search: (q) => search(q).length,
      clipKey,
      terms: () => slots.filter((s) => s && !s.el.hidden).map((s) => s.term),
      active: () => active,
      ids: () => slots.filter((s) => s && !s.el.hidden).map((s) => s.id),
    }),
  });

  B.hello({ kind: "term", page: "faustian-app-term-0.1.0", caps: [] }).then(
    () => {
      refit();
      let said = false;
      const ready = () => {
        if (said) return;
        said = true;
        B.ready();
      };
      if (document.visibilityState === "hidden") setTimeout(ready, 0);
      else {
        document.addEventListener("visibilitychange", () => setTimeout(ready, 0), { once: true });
        requestAnimationFrame(ready);
      }
    },
    (e) => console.error(`sys.hello failed: ${e && e.message}`),
  );
})();
