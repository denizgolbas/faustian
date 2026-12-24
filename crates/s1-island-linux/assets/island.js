// Probe page for the S1.4 spike. Everything it sees goes to the host as one JSON message.
(function () {
  "use strict";
  var send = function (msg) { window.ipc.postMessage(JSON.stringify(msg)); };
  var size = function () {
    return { w: window.innerWidth, h: window.innerHeight, dpr: window.devicePixelRatio };
  };
  var show = function () {
    var s = size();
    document.getElementById("size").textContent = s.w + " × " + s.h + " @" + s.dpr;
  };
  var frames = 0;
  var tick = function () { frames += 1; window.requestAnimationFrame(tick); };
  window.requestAnimationFrame(tick);
  window.setInterval(function () { send({ t: "raf", frames: frames }); frames = 0; }, 1000);

  window.addEventListener("resize", function () {
    show();
    var s = size(); s.t = "resize"; send(s);
  });
  var clicks = 0;
  document.getElementById("btn").addEventListener("click", function (e) {
    clicks += 1;
    e.target.textContent = "Ada tık: " + clicks;
    send({ t: "click", n: clicks });
  });
  var field = document.getElementById("field");
  field.addEventListener("input", function () { send({ t: "input", value: field.value }); });
  field.addEventListener("focus", function () { send({ t: "focus" }); });
  field.addEventListener("blur", function () { send({ t: "blur" }); });

  // Host → page.
  window.__fromHost = function (msg) {
    if (msg.t === "ping") { send({ t: "pong", n: msg.n }); }
  };

  show();
  var ready = size();
  ready.t = "ready";
  ready.origin = window.location.origin;
  ready.href = window.location.href;
  ready.top = window.top === window;
  ready.inlineRan = window.__inlineRan === true;
  ready.visibility = document.visibilityState;
  send(ready);
})();
