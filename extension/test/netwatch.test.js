// remote/netwatch.js: a change of this computer's addresses, or a check that comes long after it
// was due (the computer slept), is told at once; nothing else is.
// Run: node test/netwatch.test.js
const netwatch = require('../remote/netwatch');

let failed = 0;
let passed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : (extra || '')); };

const wifi = { lo0: [{ address: '127.0.0.1', family: 'IPv4', internal: true }], en0: [{ address: '192.168.1.20', family: 'IPv4', internal: false }, { address: 'fe80::1', family: 'IPv6', internal: false }] };
const cell = { lo0: wifi.lo0, en0: [{ address: '10.0.0.7', family: 'IPv4', internal: false }] };

check('loopback and link-local addresses are left out', netwatch.signature(wifi) === 'en0=192.168.1.20');
check('the same addresses in another order are the same', netwatch.signature({ b: [{ address: '10.0.0.2', family: 'IPv4' }], a: [{ address: '10.0.0.1', family: 'IPv4' }] }) === netwatch.signature({ a: [{ address: '10.0.0.1', family: 'IPv4' }], b: [{ address: '10.0.0.2', family: 'IPv4' }] }));

let now = 0;
let nets = wifi;
const seen = [];
const w = netwatch.watch({ onChange: (e) => seen.push(e), every: 2000, slept: 10000, interfaces: () => nets, now: () => now, timers: false });
now += 2000; w.check();
check('nothing changed: nothing told', seen.length === 0);
nets = cell; now += 2000; w.check();
check('another network: told at once', seen.length === 1 && seen[0].changed === true && seen[0].woke === false, JSON.stringify(seen));
now += 2000; w.check();
check('...once', seen.length === 1);
now += 60000; w.check();
check('a check long overdue: the computer woke', seen.length === 2 && seen[1].woke === true && seen[1].changed === false, JSON.stringify(seen));
const bad = netwatch.watch({ onChange: () => { throw new Error('boom'); }, interfaces: () => nets, now: () => now, timers: false });
nets = wifi;
let threw = false;
try { bad.check(); } catch { threw = true; }
check('a listener that throws does not stop the watch', !threw);
w.stop(); bad.stop();

console.log(`\nnetwatch: ${passed} passed, ${failed} failed`);
process.exit(failed ? 1 : 0);
