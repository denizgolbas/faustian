// The app's two more ways on a chat in v2's list, added to its row menu (right click on a row)
// without touching v2's files: "Yeniden adlandır" (chat.rename) and "Sil" (chat.forget). They
// go to the shell pane as v2 messages, `areaMsg {area: "ajanlar", msg: {op: "rename"|"forget",
// chat, nickname?}}`, through compat.js (`window.faustianShell`), which also finds the row's
// chat by its name (the hub keeps names unique). The menu is drawn again with every state, so
// the options are added whenever a menu appears.
// Its words are in the page's language (`<html lang>`, which the app sets from
// `faustian_app::lang`): Turkish today, as v2's shell page is; the English ones are ready.
(() => {
  const F = window.faustianShell;
  const post = (msg) => F && F.post({ type: "areaMsg", area: "ajanlar", msg });
  const W = (document.documentElement.lang || "tr").toLowerCase().startsWith("tr")
    ? {
        rename: "Yeniden adlandır", renameTitle: "Sohbeti yeniden adlandır", cancel: "Vazgeç", save: "Kaydet", forget: "Sil",
        forgetTitle: "Sohbet silinsin mi?",
        forgetText: (of) => `${of}: sohbet ve geçmişi silinir, geri alınamaz. Ajanın yazdığı dosyalar durur.`,
      }
    : {
        rename: "Rename", renameTitle: "Rename the chat", cancel: "Cancel", save: "Save", forget: "Delete",
        forgetTitle: "Delete the chat?",
        forgetText: (of) => `${of}: the chat and its history are deleted and cannot be brought back. The files the agent wrote stay.`,
      };
  const S = window.FaustianStates;
  // The row the menu was opened on: its name, read when it was right-clicked.
  let name = null;
  document.addEventListener(
    "contextmenu",
    (e) => {
      const row = e.target instanceof Element ? e.target.closest("#root .ajan .list .it") : null;
      const nm = row && row.querySelector(".nm");
      name = nm ? nm.textContent : null;
    },
    true,
  );

  function el(tag, cls, text) {
    const e = document.createElement(tag);
    if (cls) e.className = cls;
    if (text != null) e.textContent = text;
    return e;
  }

  /** A new name for `old`, asked in v2's dialog look; resolves the name or null. */
  function askName(old) {
    return new Promise((resolve) => {
      const scrim = el("div", "st-scrim");
      const box = el("div", "st-dialog fa-rename");
      box.setAttribute("role", "dialog");
      box.setAttribute("aria-modal", "true");
      box.setAttribute("aria-label", W.renameTitle);
      const input = el("input");
      input.type = "text";
      input.value = old;
      input.maxLength = 200;
      const acts = el("div", "st-d-acts");
      const no = el("button", "btn", W.cancel);
      no.type = "button";
      const yes = el("button", "btn primary", W.save);
      yes.type = "button";
      acts.append(no, yes);
      box.append(el("b", "st-d-title", W.renameTitle), input, acts);
      scrim.append(box);
      const done = (answer) => {
        document.removeEventListener("keydown", onKey, true);
        scrim.remove();
        resolve(answer);
      };
      const take = () => {
        const v = input.value.trim();
        done(v && v !== old ? v : null);
      };
      // Escape and Enter are the dialog's, before the shell's own keys see them.
      const onKey = (e) => {
        if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); done(null); }
        else if (e.key === "Enter" && !e.isComposing) { e.preventDefault(); e.stopPropagation(); take(); }
      };
      no.addEventListener("click", () => done(null));
      yes.addEventListener("click", take);
      scrim.addEventListener("mousedown", (e) => { if (e.target === scrim) done(null); });
      document.addEventListener("keydown", onKey, true);
      document.body.append(scrim);
      input.focus();
      input.select();
    });
  }

  function option(text, run) {
    const o = el("button", "o fa-o", text);
    o.type = "button";
    // The click goes on to v2's document listener, which closes the menu.
    o.addEventListener("click", () => {
      const of = name;
      if (of) run(of);
    });
    return o;
  }

  function addTo(menu) {
    if (menu.querySelector(".fa-o")) return;
    menu.append(
      option(W.rename, async (of) => {
        const nickname = await askName(of);
        const chat = F && F.chatId(of);
        if (nickname && chat) post({ op: "rename", chat, nickname });
      }),
      option(W.forget, async (of) => {
        const ok = S && (await S.confirm({
          title: W.forgetTitle,
          text: W.forgetText(of),
          yes: { text: W.forget, danger: true },
          no: W.cancel,
        }));
        const chat = F && F.chatId(of);
        if (ok && chat) post({ op: "forget", chat });
      }),
    );
  }

  new MutationObserver(() => {
    for (const menu of document.querySelectorAll("#root .ajan .rowmenu")) addTo(menu);
  }).observe(document.getElementById("root"), { subtree: true, childList: true });
})();
