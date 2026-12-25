"use strict";
// The shell island's first page (bridge v1, kind "shell"): the handshake, then ready. The
// v2 shell and the chat panes take its place in the next steps of Ü0.
(() => {
  const bridge = window.faustianBridge;
  const state = document.getElementById("state");
  bridge.hello({ kind: "shell", page: "0.1.0", caps: [] }).then((init) => {
    state.textContent = `köprü hazır (${init.platform})`;
    bridge.ready();
  }, () => { state.textContent = "köprü reddetti"; });
})();
