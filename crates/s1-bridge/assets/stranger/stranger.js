"use strict";
// A page on another island kind's origin, loaded by the bridge test (s1-bridge/src/test_run.rs).
// It claims to be the bridge kind; the host must refuse all three messages by origin and
// answer none of them.
(() => {
  const bridge = window.faustianBridge;
  bridge.hello({ kind: "bridge", page: "0.1.0", caps: ["probe"] }).then(
    () => bridge.send("probe.stranger", { init: true }),
    () => {},
  );
  bridge.send("probe.report", { page: "stranger", origin: location.origin });
  bridge.request("probe.echo", { s: "stranger" }).catch(() => {});
})();
