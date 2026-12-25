"use strict";
// The last script of an island page: every script before it has run.
window.faustianBridge.send("probe.loaded", { ms: performance.now() });
