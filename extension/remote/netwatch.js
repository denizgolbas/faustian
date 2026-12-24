// Notices at once when this computer's network changes or it wakes from sleep, so the hub can serve
// on its new addresses, tell its phones, and announce itself again on the local network without
// waiting for the half-minute check (methods/lan.js). Nothing here is pushed by the system: the
// addresses are read every few seconds (cheap: no process, no I/O), and a check that comes much
// later than asked means the computer slept in between.
const os = require('os');

/** How often the addresses are read, and how late a check must be to count as a wake from sleep. */
const EVERY = 2000;
const SLEPT = 10000;

/** This computer's own addresses, as one string to compare: not loopback, not link-local IPv6. */
function signature(interfaces = os.networkInterfaces()) {
  const found = [];
  for (const [name, list] of Object.entries(interfaces || {})) {
    for (const a of list || []) {
      if (a.internal || (a.family === 'IPv6' && /^fe80:/i.test(a.address))) { continue; }
      found.push(`${name}=${a.address}`);
    }
  }
  return found.sort().join(',');
}

/**
 * Starts watching. `onChange({ woke, changed })`: `woke` when the computer slept, `changed` when its
 * addresses differ from the last check. Returns `{ stop, check }` (`check` runs one check now: tests).
 * @param {{ onChange: (e: {woke: boolean, changed: boolean}) => void, every?: number, slept?: number, interfaces?: () => object, now?: () => number, timers?: boolean }} o
 */
function watch({ onChange, every = EVERY, slept = SLEPT, interfaces = os.networkInterfaces, now = Date.now, timers = true }) {
  let last = signature(interfaces());
  let tick = now();
  function check() {
    const sig = signature(interfaces());
    const at = now();
    const woke = at - tick > Math.max(slept, every * 3);
    tick = at;
    const changed = sig !== last;
    last = sig;
    if (woke || changed) { try { onChange({ woke, changed }); } catch { /* the hub's own fault */ } }
  }
  const timer = timers ? setInterval(check, every) : null;
  if (timer && timer.unref) { timer.unref(); }
  return { stop() { if (timer) { clearInterval(timer); } }, check };
}

module.exports = { watch, signature, EVERY, SLEPT };
