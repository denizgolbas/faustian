// Node half of the golden wire test: runs the real assets/bridge.js in a VM with a fake
// window.ipc and checks it against testdata/golden.json (the Rust half is src/golden.rs).
//   node --test crates/s1-bridge/js/
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import vm from "node:vm";

const here = new URL(".", import.meta.url);
const BRIDGE = readFileSync(new URL("../assets/bridge.js", here), "utf8");
const GOLDEN = JSON.parse(readFileSync(new URL("../testdata/golden.json", here), "utf8"));

function page(extra = {}) {
  const sent = [];
  const ctx = {
    ...extra,
    ipc: { postMessage: (text) => sent.push(text) },
    setTimeout,
    clearTimeout,
    Promise,
    performance: { getEntriesByType: () => [{ name: "first-contentful-paint", startTime: 12.5 }], now: () => 1 },
  };
  vm.createContext(ctx);
  ctx.window = vm.runInContext("globalThis", ctx); // as in a browser: window === globalThis
  vm.runInContext(BRIDGE, ctx, { filename: "bridge.js" });
  const run = (script) => vm.runInContext(script, ctx);
  return { ctx, sent, run, bridge: ctx.faustianBridge };
}

const tick = () => new Promise((r) => setImmediate(r));

test("page → host: the page writes exactly the golden wire text", async () => {
  const p = page();
  for (const { call, wire } of GOLDEN.page_to_host) {
    const [fn, ...args] = call;
    const before = p.sent.length;
    const pending = p.bridge[fn](...args);
    if (pending && pending.catch) pending.catch(() => {});
    assert.equal(p.sent.length, before + 1, `${fn} posts one message`);
    assert.equal(p.sent.at(-1), wire);
  }
});

test("host → page: the page answers as the golden file says", async () => {
  for (const { name, script, replies } of GOLDEN.host_to_page) {
    const p = page();
    p.run(script);
    await tick();
    assert.deepEqual(p.sent, replies, name);
  }
});

test("hello resolves with the host's sys.init body", async () => {
  const p = page();
  p.bridge.request("probe.first").catch(() => {}); // takes id 1, so hello is id 2 as in the golden file
  const hello = p.bridge.hello({ kind: "bridge", page: "0.1.0", caps: ["probe"] });
  assert.equal(p.sent.at(-1), GOLDEN.page_to_host[3].wire);
  p.run(GOLDEN.init_reply);
  const init = await hello;
  assert.equal(init.platform, "linux");
  assert.equal(init.test, true);
  // test: true opens the raw sender, and only then.
  assert.equal(typeof p.ctx.__faustianTest.postRaw, "function");
  p.ctx.__faustianTest.postRaw("{");
  assert.equal(p.sent.at(-1), "{");
});

test("no raw sender in the public object, nor without test: true", async () => {
  const p = page();
  assert.equal(p.bridge.postRaw, undefined);
  assert.deepEqual(Object.keys(p.bridge).sort(), ["hello", "on", "ready", "request", "send"]);
  const hello = p.bridge.hello({ kind: "bridge", page: "0.1.0" });
  p.run('window.__faustian.receive({"v":1,"t":"sys.init","re":1,"ok":true,"b":{"platform":"win","test":false}});');
  assert.equal((await hello).test, false);
  assert.equal("__faustianTest" in p.ctx, false);
});

test("a refused hello rejects", async () => {
  const p = page();
  const hello = p.bridge.hello({ kind: "bridge", page: "0.1.0" });
  p.run('window.__faustian.receive({"v":1,"t":"sys.hello","re":1,"ok":false,"err":{"code":"bad_body"}});');
  await assert.rejects(hello, /hello refused: bad_body/);
});

test("handlers: return value is the reply body, a throw is failed", async () => {
  const p = page();
  p.bridge.on("probe.add", (m) => ({ sum: m.b.a + m.b.b }));
  p.bridge.on("probe.boom", () => { throw new Error("nope"); });
  p.bridge.on("probe.later", async () => ({ done: true }));
  p.run('window.__faustian.receive({"v":1,"t":"probe.add","id":4,"b":{"a":2,"b":3}});');
  p.run('window.__faustian.receive({"v":1,"t":"probe.boom","id":5});');
  p.run('window.__faustian.receive({"v":1,"t":"probe.later","id":6});');
  await tick();
  assert.deepEqual(p.sent, [
    '{"v":1,"t":"probe.add","re":4,"ok":true,"b":{"sum":5}}',
    '{"v":1,"t":"probe.boom","re":5,"ok":false,"err":{"code":"failed","msg":"nope"}}',
    '{"v":1,"t":"probe.later","re":6,"ok":true,"b":{"done":true}}',
  ]);
});

test("a request with no reply times out", async () => {
  const p = page();
  await assert.rejects(p.bridge.request("probe.slow", undefined, 20), /no reply to probe.slow/);
});

test("the entry points cannot be replaced by page code", () => {
  const p = page();
  assert.throws(() => p.run('"use strict"; globalThis.__faustian = {};'));
  assert.throws(() => p.run('"use strict"; globalThis.faustianBridge.send = null;'));
});

test("WebView2: an envelope comes as a web message, in order, and the page counts them", async () => {
  const listeners = [];
  const webview = { addEventListener: (type, fn) => listeners.push([type, fn]) };
  const p = page({ chrome: { webview } });
  assert.deepEqual(listeners.map(([type]) => type), ["message"], "one listener, from the start");
  const message = (data) => listeners[0][1]({ data });
  assert.equal(p.run("window.__faustian.got()"), 0);
  for (const n of [1, 2, 3]) message({ v: 1, t: "sys.ping", b: { n } });
  // Not an envelope: let go, and counted all the same (the host counts what it posted).
  message("nonsense");
  await tick();
  assert.deepEqual(p.sent, [1, 2, 3].map((n) => `{"v":1,"t":"sys.pong","b":{"n":${n}}}`));
  assert.equal(p.run("window.__faustian.got()"), 4);
});

test("without WebView2 nothing listens and the count stays at nought", () => {
  const p = page();
  assert.equal(p.run("window.__faustian.got()"), 0);
});
