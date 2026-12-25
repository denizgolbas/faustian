"use strict";
// The island page of the focus test (crates/s1-focus). It has three stops, "Bir" (a button),
// "Alan" (a text field) and "İki" (a button), and nothing that uses Escape.
//
// Besides what /focus.js sends, it tells the host what the page itself got:
//   probe.key {chord, key, code}  a keydown that reached the page's own handler (so: not a
//                         reserved chord), with the engine's own key and code for the log
//   probe.unnamed {key, code}     the same for a key the chord grammar has no name for
//   probe.input {value}   the field's value after every input event
// and it answers probe.forge {send:[{t,b}]} by sending those messages as they are: the test
// uses it for focus.leave and key.chord messages no key press stands behind.
(() => {
  const bridge = window.faustianBridge;
  const focus = window.faustianFocus;
  const state = document.getElementById("state");
  const field = document.getElementById("field");

  document.addEventListener("keydown", (e) => {
    const chord = focus.chordOf(e);
    if (chord !== null) bridge.send("probe.key", { chord, key: e.key, code: e.code });
    else bridge.send("probe.unnamed", { key: e.key, code: e.code });
  });
  field.addEventListener("input", () => bridge.send("probe.input", { value: field.value }));
  bridge.on("probe.forge", (msg) => {
    const list = (msg.b && msg.b.send) || [];
    for (const m of list) bridge.send(m.t, m.b);
    return { sent: list.length };
  });

  bridge.hello({ kind: "focus", page: "0.1.0", caps: ["focus"] }).then(
    (init) => {
      focus.start(init);
      state.textContent = `hazır · ${init.platform} · ayrılmış tuş: ${init.reserved.length}`;
      bridge.ready();
    },
    (e) => {
      state.textContent = `köprü yok: ${e.message}`;
    },
  );
})();
