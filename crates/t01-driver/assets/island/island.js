"use strict";
// The demo island of the T-0.1 driver spike. It knows nothing about the driver: it speaks
// bridge v0 like any island, and tells the host when someone pressed "Selam".
(() => {
  const bridge = window.faustianBridge;
  const $ = (id) => document.getElementById(id);
  bridge
    .hello({ kind: "demo", page: "0.1.0" })
    .then(() => bridge.ready())
    .catch(() => {});
  // Typing reaches the page as input events; #echo shows the name as they arrive.
  $("name").addEventListener("input", () => {
    $("echo").textContent = $("name").value;
  });
  $("go").addEventListener("click", () => {
    const text = `Merhaba, ${$("name").value}`;
    $("out").textContent = text;
    bridge.send("demo.greet", { text });
  });
  // An answer that comes later, on the page's own clock: the driver's island.wait_for must
  // wait for it without polling.
  $("later").addEventListener("click", () => {
    setTimeout(() => {
      $("late").textContent = "ok";
    }, 300);
  });
})();
