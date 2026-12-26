"use strict";
// Images added to a message, shared by the chat page (its message box) and the shell page (the
// new agent dialog's first message). Each image is handed to the host over bridge v1
// (attach.begin {name, mime, size} → a token, attach.chunk {token, seq, data} in order,
// attach.end) by `upload(file)`. What the hub takes as an image (faustiand, #449): PNG, JPEG, GIF
// or WebP, at most 5 MB, at most 10 and 11 MB in all for one message (one hub call is one frame,
// the host says so: `refusal(code)`); another file is not taken (a web page cannot
// know a dropped file's path, and the hub takes other files by their path only), which
// `check(file)` says in the page's language.
// `window.faustianAttachTray({ place, focus })` makes the chat page's tray: a chip per image,
// with ✕ to take it off (the host is told, attach.cancel); `note(text)` says why a message came
// back; `take()` gives the ready ones' tokens for the message going out and
// clears them. `place()` gives where the tray goes, `{parent, before}`, or null while there is
// no such place; `focus()` is where the focus goes after a chip is taken off. (The new agent
// dialog has v2's own chips: shell/attach.js.)
// A chunk is a whole number of 3-byte groups, so its base64 pieces join into one.
(() => {
  const TYPES = ["image/png", "image/jpeg", "image/gif", "image/webp"];
  const MAX = 5 * 1024 * 1024;
  const MOST = 10;
  const CHUNK = 3 * 174762;
  const en = () =>
    window.STR ? window.STR.lang === "en" : !(document.documentElement.lang || "tr").toLowerCase().startsWith("tr");
  const W = () =>
    en()
      ? {
          tray: "Attached images", remove: "Remove", pasted: "pasted image", loading: "adding…", failed: "could not be added",
          only: "Only images (PNG, JPEG, GIF, WebP) can be attached for now.",
          large: (n) => `${n} is larger than 5 MB.`, many: "At most 10 images in one message.",
          total: "At most 11 MB of images in one message.",
        }
      : {
          tray: "Eklenen resimler", remove: "Kaldır", pasted: "yapıştırılan resim", loading: "ekleniyor…", failed: "eklenemedi",
          only: "Şimdilik yalnız resim (PNG, JPEG, GIF, WebP) eklenebilir.",
          large: (n) => `${n} 5 MB'tan büyük.`, many: "Bir iletide en çok 10 resim olur.",
          total: "Bir iletideki resimlerin toplamı en çok 11 MB olur.",
        };
  const el = (tag, cls, text) => {
    const e = document.createElement(tag);
    if (cls) e.className = cls;
    if (text != null) e.textContent = text;
    return e;
  };
  const isImage = (f) => TYPES.includes(f.type);
  const hasFiles = (dt) => !!dt && Array.prototype.some.call(dt.items || [], (i) => i.kind === "file");
  const hasImages = (dt) => !!dt && Array.prototype.some.call(dt.items || [], (i) => i.kind === "file" && TYPES.includes(i.type));
  const base64 = (part) => {
    let bin = "";
    for (let j = 0; j < part.length; j += 0x8000) bin += String.fromCharCode.apply(null, part.subarray(j, j + 0x8000));
    return btoa(bin);
  };
  const ok = (r) => !!r && r.ok === true;
  // An attachment taken off before its message went: the host drops it.
  const cancel = (token) => window.faustianBridge.send("attach.cancel", { token });
  // The host's refusal of a count or a size in all (attach.begin), in the page's language.
  const refusal = (code) =>
    code === "attachment_too_many" ? W().many : code === "attachment_total_too_large" ? W().total : null;
  // Why `f` is not taken, in the page's language; null when it is.
  const check = (f) => {
    if (!isImage(f)) return W().only;
    if (f.size > MAX) return W().large(f.name || W().pasted);
    return null;
  };
  // Hands `f` over; `began(token)` once the host gave its token. Throws an Error whose message
  // is the host's refusal code (attachment_too_many and the like) or the step that failed;
  // "gone" when `gone()` turned true on the way.
  async function upload(f, began, gone) {
    const B = window.faustianBridge;
    const name = f.name || W().pasted;
    const no = (r, step) => new Error((r && r.err && r.err.msg) || step);
    const begun = await B.request("attach.begin", { name, mime: f.type, size: f.size }, 10000);
    if (!ok(begun)) throw no(begun, "begin");
    const token = begun.b.token;
    if (began) began(token);
    const bytes = new Uint8Array(await f.arrayBuffer());
    for (let i = 0, seq = 0; i < bytes.length; i += CHUNK, seq++) {
      if (gone && gone()) throw new Error("gone");
      const sent = await B.request("attach.chunk", { token, seq, data: base64(bytes.subarray(i, i + CHUNK)) }, 30000);
      if (!ok(sent)) throw no(sent, "chunk");
    }
    const ended = await B.request("attach.end", { token }, 10000);
    if (!ok(ended)) throw no(ended, "end");
    return token;
  }

  function tray({ place, focus }) {
    // {token, name, state: loading | ready | failed, gone}
    const kept = [];
    let said = "";
    let box = null;
    const draw = () => {
      const at = place();
      if (!at) return;
      if (!box || !box.isConnected) {
        box = el("div", "fa-attach");
        box.setAttribute("role", "list");
        at.parent.insertBefore(box, at.before || null);
      }
      box.setAttribute("aria-label", W().tray);
      box.replaceChildren();
      for (const k of kept) {
        const chip = el("span", `fa-chip ${k.state}`);
        chip.setAttribute("role", "listitem");
        chip.append(el("span", "fa-chip-ic", "▣"), el("span", "fa-chip-nm", k.name));
        if (k.state !== "ready") chip.append(el("span", "fa-chip-st", k.state === "loading" ? W().loading : W().failed));
        const x = el("button", "fa-chip-x", "✕");
        x.type = "button";
        x.setAttribute("aria-label", `${W().remove}: ${k.name}`);
        x.addEventListener("click", () => {
          k.gone = true;
          kept.splice(kept.indexOf(k), 1);
          // The host drops it (a host without attach.cancel drops it once a message goes).
          if (k.token) cancel(k.token);
          said = "";
          draw();
          const f = focus && focus();
          if (f) f.focus();
        });
        chip.append(x);
        box.append(chip);
      }
      if (said) {
        const line = el("span", "fa-attach-note", said);
        line.setAttribute("role", "status");
        box.append(line);
      }
      box.hidden = !kept.length && !said;
    };
    const say = (text) => {
      said = text;
      draw();
    };
    async function add(f) {
      const name = f.name || W().pasted;
      const no = check(f) || (kept.length >= MOST ? W().many : null);
      if (no) return say(no);
      const k = { token: null, name, state: "loading", gone: false };
      kept.push(k);
      said = "";
      draw();
      // One taken off on the way stops (its ✕ said attach.cancel).
      try {
        const began = (token) => {
          k.token = token;
          // Taken off before the host gave its token.
          if (k.gone) cancel(token);
        };
        await upload(f, began, () => k.gone);
        k.state = "ready";
      } catch (e) {
        if (k.gone) return;
        const why = refusal(e && e.message);
        if (why && !k.gone) {
          kept.splice(kept.indexOf(k), 1);
          return say(why);
        }
        k.state = "failed";
      }
      if (!k.gone) draw();
    }
    return Object.freeze({
      // Files dropped or pasted: the images are added, another file is said not to be taken.
      takeFiles(list) {
        let other = false;
        for (const f of list) {
          if (isImage(f)) add(f);
          else other = true;
        }
        if (other) say(W().only);
      },
      // Why a message came back (the host's chat.draft {note}), beside the box.
      note: say,
      // The ready ones' tokens, for the message going out; they leave the tray.
      take() {
        const ready = kept.filter((k) => k.state === "ready");
        for (const k of ready) kept.splice(kept.indexOf(k), 1);
        said = "";
        if (box) draw();
        return ready.map((k) => k.token);
      },
      draw,
      has: () => kept.length > 0 || !!said,
    });
  }

  Object.defineProperty(window, "faustianAttachTray", {
    value: Object.freeze(Object.assign(tray, { hasFiles, hasImages, isImage, check, refusal, upload, cancel, words: W })),
  });
})();
