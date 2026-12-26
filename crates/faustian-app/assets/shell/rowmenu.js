// The app's two more ways on a chat in v2's list, added to its row menu (right click on a row)
// without touching v2's files: "Yeniden adlandır" (chat.rename) and "Sil" (chat.forget). They
// go to the shell pane as v2 messages, `areaMsg {area: "ajanlar", msg: {op: "rename"|"forget",
// chat, nickname?}}`, through compat.js (`window.faustianShell`), which also finds the row's
// chat by its name (the hub keeps names unique). The menu is drawn again with every state, so
// the options are added whenever a menu appears. The rename box stays open until the hub
// answered (the app sends it back as `shell.pageMsg {page: "rename", msg: {chat, error}}`, a
// "faustian-page" event here): a refusal (the name another chat's, say) is said in the box, as an
// alert, and the name can be changed again.
// Its words are in the page's language (`<html lang>`, which the app sets from
// `faustian_app::lang`): Turkish today, as v2's shell page is; the English ones are ready.
(() => {
  const F = window.faustianShell;
  const post = (msg) => F && F.post({ type: "areaMsg", area: "ajanlar", msg });
  const W = (document.documentElement.lang || "tr").toLowerCase().startsWith("tr")
    ? {
        rename: "Yeniden adlandır", renameTitle: "Sohbeti yeniden adlandır", cancel: "Vazgeç", save: "Kaydet", forget: "Sil",
        noAnswer: "Hub cevap vermedi; ad değişmedi.",
        forgetTitle: "Sohbet silinsin mi?",
        forgetText: (of) => `${of}: sohbet ve geçmişi silinir, geri alınamaz. Ajanın yazdığı dosyalar durur.`,
      }
    : {
        rename: "Rename", renameTitle: "Rename the chat", cancel: "Cancel", save: "Save", forget: "Delete",
        noAnswer: "The hub did not answer; the name is unchanged.",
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

  // The hub's answers to renames, by chat: what the open box waits for.
  const answers = new Map();
  window.addEventListener("faustian-page", (e) => {
    const d = e.detail;
    if (!d || d.page !== "rename" || !d.msg) return;
    const answer = answers.get(d.msg.chat);
    if (answer) answer(typeof d.msg.error === "string" && d.msg.error ? d.msg.error : null);
  });

  /**
   * A new name for `old`, asked in v2's dialog look and given to `send(name)`, which resolves the
   * hub's refusal (a text) or null once renamed. The box closes when it is renamed or left; a
   * refusal is said in it and the name can be changed again.
   */
  function askName(old, send) {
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
      // What the hub said against the name, read out when it changes.
      const why = el("div", "fa-why");
      why.setAttribute("role", "alert");
      box.append(el("b", "st-d-title", W.renameTitle), input, why, acts);
      scrim.append(box);
      let busy = false;
      const done = (answer) => {
        document.removeEventListener("keydown", onKey, true);
        scrim.remove();
        resolve(answer);
      };
      const take = async () => {
        if (busy) return;
        const v = input.value.trim();
        if (!v || v === old) return done(null);
        busy = true;
        yes.disabled = true;
        why.textContent = "";
        const refused = await send(v);
        busy = false;
        yes.disabled = false;
        if (refused === null) return done(v);
        why.textContent = refused;
        input.focus();
        input.select();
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
      option(W.rename, (of) => {
        const chat = F && F.chatId(of);
        if (!chat) return;
        askName(of, (nickname) => new Promise((answered) => {
          // A hub that never answers leaves the box usable, saying so.
          const late = setTimeout(() => { answers.delete(chat); answered(W.noAnswer); }, 15000);
          answers.set(chat, (error) => { clearTimeout(late); answers.delete(chat); answered(error); });
          post({ op: "rename", chat, nickname });
        }));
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
