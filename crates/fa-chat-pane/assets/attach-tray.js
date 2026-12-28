"use strict";
// Files added to a message, shared by the chat page (its message box) and the shell page (the
// new agent dialog's first message): pasted or dropped, so their path is not known and their
// bytes go. Each is handed to the host over bridge v1 (attach.begin {name, mime, size} → a
// token, attach.chunk {token, seq, data} in order, attach.end) by `upload(file)`. Any type: the
// hub takes PNG, JPEG, GIF and WebP as images and the others as files, each up to its own most,
// which it says when it refuses one (the message comes back with why). Here: at most 10 for one
// message and 11 MB in all (one hub call is one frame), which `check(file)` and the host's
// refusal (`refusal(code)`) say in the page's language.
// `window.faustianAttachTray({ place, focus })` makes the chat page's tray: a chip per file,
// with ✕ to take it off (the host is told, attach.cancel); `note(text)` says why a message came
// back; `over(text)` says the message typed is too long (and, "", takes back only that, not
// another note said since); `take()` gives the ready ones' tokens for the message going out and
// clears them; `added({files, refused})` shows the files the host took by their path (the
// chat's "+", attach.added), ready at once. `place()` gives where the tray goes, `{parent, before}`, or null while there is
// no such place; `focus()` is where the focus goes after a chip is taken off. (The new agent
// dialog has v2's own chips: shell/attach.js.)
// A chunk is a whole number of 3-byte groups, so its base64 pieces join into one.
(() => {
  const TYPES = ["image/png", "image/jpeg", "image/gif", "image/webp"];
  // What one hub call carries, all a message's files together.
  const MAX = 11 * 1024 * 1024;
  const MOST = 10;
  const CHUNK = 3 * 174762;
  const en = () =>
    window.STR ? window.STR.lang === "en" : !(document.documentElement.lang || "tr").toLowerCase().startsWith("tr");
  const W = () =>
    en()
      ? {
          tray: "Attached files", remove: "Remove", pasted: "pasted image", loading: "adding…", failed: "could not be added",
          large: (n) => `${n} is larger than 11 MB, more than one message can carry.`,
          many: "At most 10 files in one message.",
          total: "At most 11 MB of files in one message.",
          folder: "A folder cannot be attached; pick the files in it.",
          missing: "The file is not there.",
          empty: "An empty file cannot be attached.",
        }
      : {
          tray: "Eklenen dosyalar", remove: "Kaldır", pasted: "yapıştırılan resim", loading: "ekleniyor…", failed: "eklenemedi",
          large: (n) => `${n} 11 MB'tan büyük; bir mesaj bu kadarını taşıyamaz.`,
          many: "Bir mesajda en çok 10 dosya olabilir.",
          total: "Bir mesajdaki dosyaların toplamı en çok 11 MB olabilir.",
          folder: "Klasör eklenemez; içindeki dosyaları seç.",
          missing: "Dosya bulunamadı.",
          empty: "Boş dosya eklenemez.",
        };
  const el = (tag, cls, text) => {
    const e = document.createElement(tag);
    if (cls) e.className = cls;
    if (text != null) e.textContent = text;
    return e;
  };
  const isImage = (f) => TYPES.includes(f.type);
  const hasFiles = (dt) => !!dt && Array.prototype.some.call(dt.items || [], (i) => i.kind === "file");
  const base64 = (part) => {
    let bin = "";
    for (let j = 0; j < part.length; j += 0x8000) bin += String.fromCharCode.apply(null, part.subarray(j, j + 0x8000));
    return btoa(bin);
  };
  const ok = (r) => !!r && r.ok === true;
  // An attachment taken off before its message went: the host drops it.
  const cancel = (token) => window.faustianBridge.send("attach.cancel", { token });
  // The host's refusal (attach.begin, attach.added's `refused`) in the page's language; null
  // for another code.
  const refusal = (code) =>
    ({
      attachment_too_many: W().many,
      attachment_total_too_large: W().total,
      attachment_folder: W().folder,
      attachment_missing: W().missing,
      attachment_empty: W().empty,
    })[code] || null;
  // Why `f` is not taken, in the page's language; null when it is.
  const check = (f) => {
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
        chip.append(el("span", "fa-chip-ic", k.image ? "▣" : "▤"), el("span", "fa-chip-nm", k.name));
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
    // What over() said last, so that taking it back leaves any other note in place.
    let overSaid = "";
    const over = (text) => {
      if (text) {
        overSaid = text;
        if (said !== text) say(text);
      } else if (overSaid) {
        if (said === overSaid) say("");
        overSaid = "";
      }
    };
    async function add(f) {
      const name = f.name || W().pasted;
      const no = check(f) || (kept.length >= MOST ? W().many : null);
      if (no) return say(no);
      const k = { token: null, name, image: isImage(f), state: "loading", gone: false };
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
      // Files dropped or pasted.
      takeFiles(list) {
        for (const f of list) add(f);
      },
      // Files the host took by their path (attach.added {files: [{name, mime, token}], refused}).
      added(b) {
        for (const f of (b && b.files) || []) {
          kept.push({ token: f.token, name: String(f.name || ""), image: TYPES.includes(f.mime), state: "ready", gone: false });
        }
        said = refusal(b && b.refused) || "";
        draw();
      },
      // Why a message came back (the host's chat.draft {note}), beside the box.
      note: say,
      // The message typed is longer than it may be (the chat page's chat.limits), or "": no more.
      over,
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
    value: Object.freeze(Object.assign(tray, { hasFiles, check, refusal, upload, cancel, words: W })),
  });
})();
