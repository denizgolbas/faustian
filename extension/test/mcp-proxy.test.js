// The thin MCP server each chat starts (mcp-server/server.js): it forwards its lines over the hub's
// socket, and the hub runs the protocol (mcp-server/protocol.js) as that caller, so the process
// loads next to nothing. Tool calls through that path, each chat called as itself (`you`, the
// sender's label, the reach question and its answer), a call on its way when an outside client is
// removed, a hub that goes and comes back, and a hub of an older build.
// Run: node test/mcp-proxy.test.js
const fs = require('fs');
const os = require('os');
const path = require('path');

const HOME = fs.mkdtempSync(path.join(os.tmpdir(), 'faustian-mcp-proxy-'));
process.env.HOME = HOME; process.env.USERPROFILE = HOME;
const { check, counts, sleep, settle, startHub, fakeWindow, mcpClient, SOCK, net } = require('./fakes');

// Each module the server process loads goes to its error output, so a test sees what it keeps in memory.
const PRELOAD = path.join(HOME, 'loaded.js');
fs.writeFileSync(PRELOAD, "const M = require('module'); const load = M.prototype.load; M.prototype.load = function (file) { process.stderr.write(`LOADED ${file}\\n`); return load.apply(this, arguments); };\n");
const loaded = (c) => c.stderr().split('\n').filter((l) => l.startsWith('LOADED ')).map((l) => path.basename(path.dirname(l)) + '/' + path.basename(l));
// The chat's server, with a protocol.js that will not load (an update half written to disk).
const BROKEN = path.join(HOME, 'broken.js');
fs.writeFileSync(BROKEN, "const M = require('module'); const load = M.prototype.load; M.prototype.load = function (file) { if (/protocol\\.js$/.test(file)) { throw new Error('half written'); } return load.apply(this, arguments); };\n");
// The hub, with a protocol session that throws at once for the method `test/throw`.
const THROWS = path.join(HOME, 'throws.js');
fs.writeFileSync(THROWS, "const M = require('module'); const load = M.prototype.load; M.prototype.load = function (file) { const r = load.apply(this, arguments); if (/protocol\\.js$/.test(file)) { const session = this.exports.session; this.exports.session = (o) => { const s = session(o); return { ...s, handle: (msg) => { if (msg.method === 'test/throw') { throw new Error('thrown in the hub'); } return s.handle(msg); } }; }; } return r; };\n");
const HEAVY = ['link/ops.js', 'link/client.js', 'mcp-server/protocol.js', 'link/machines.js', 'jobs/ops.js', 'docker/ops.js'];

/**
 * A stand-in hub on the hub's socket: `features` in its welcome; it answers Link calls with
 * `answers[op]` (and keeps their names in `calls`) and keeps the MCP lines it is sent (and answers
 * only initialize, and a tool call with `opts.toolAnswer` written in two parts). `opts.silent`: it
 * never says welcome. `opts.dropOn`: it closes the connection when it gets that MCP method.
 */
function fakeHub(features, answers = {}, opts = {}) {
  const hub = { lines: [], hellos: [], calls: [], conns: new Set() };
  hub.server = net.createServer((conn) => {
    hub.conns.add(conn);
    conn.on('close', () => hub.conns.delete(conn));
    conn.on('error', () => {});
    let buffer = '';
    conn.on('data', (d) => {
      buffer += d;
      let at;
      while ((at = buffer.indexOf('\n')) >= 0) {
        const m = JSON.parse(buffer.slice(0, at));
        buffer = buffer.slice(at + 1);
        if (m.t === 'hello') { hub.hellos.push(m); if (!opts.silent) { conn.write(JSON.stringify({ t: 'welcome', protocol: 3, features, client: 'c1' }) + '\n'); } }
        if (m.t === 'mcp') {
          hub.lines.push(m.m);
          if (opts.dropOn === m.m.method) { conn.destroy(); return; }
          if (opts.toolAnswer && m.m.method === 'tools/call') {
            // Cut inside a character, and sent apart, so the server gets the halves as two chunks.
            const bytes = Buffer.from(JSON.stringify({ t: 'mcp', m: { jsonrpc: '2.0', id: m.m.id, result: { content: [{ type: 'text', text: opts.toolAnswer }] } } }) + '\n', 'utf8');
            let cut = bytes.length >> 1;
            while ((bytes[cut] & 0xc0) !== 0x80) { cut++; }
            conn.write(bytes.subarray(0, cut));
            setTimeout(() => conn.write(bytes.subarray(cut)), 100);
          }
          if (m.m.method === 'initialize') { conn.write(JSON.stringify({ t: 'mcp', m: { jsonrpc: '2.0', id: m.m.id, result: { protocolVersion: m.m.params.protocolVersion, capabilities: { tools: {} }, serverInfo: { name: 'faustian' } } } }) + '\n'); }
        }
        if (m.t === 'call') { hub.calls.push(m.op); const a = answers[m.op]; conn.write(JSON.stringify({ t: 'result', id: m.id, ...(a ? { ok: true, data: a } : { ok: false, error: `no ${m.op} here` }) }) + '\n'); }
      }
    });
  });
  hub.listen = () => {
    if (process.platform !== 'win32') { fs.mkdirSync(path.dirname(SOCK), { recursive: true }); }
    return new Promise((r) => hub.server.listen(SOCK, r));
  };
  hub.close = () => new Promise((r) => { for (const c of hub.conns) { c.destroy(); } hub.server.close(() => r()); });
  return hub;
}

async function main() {
  const clients = [];
  const client = (env, nodeArgs = []) => { const c = mcpClient(env, HOME, nodeArgs); clients.push(c); return c; };
  let hub = null;
  process.on('exit', () => { for (const c of clients) { try { c.child.kill(); } catch { /* gone */ } } try { if (hub) { hub.kill(); } } catch { /* gone */ } try { fs.rmSync(HOME, { recursive: true, force: true }); } catch { /* the hub was still writing as it stopped */ } });
  const AGENT_TOKEN = 'a'.repeat(32);

  // ---- no hub, and protocol.js will not load: each request is answered with the reason, and the process lives on
  const broken = client({ FAUSTIAN_CHAT_TOKEN: AGENT_TOKEN }, ['-r', BROKEN]);
  const brokenInit = await Promise.race([broken.init(), sleep(5000).then(() => null)]);
  check('when protocol.js will not load, initialize gets an error, not silence', brokenInit && brokenInit.error && brokenInit.error.code === -32603 && /half written/.test(brokenInit.error.message), brokenInit);
  const brokenPing = await Promise.race([broken.request('ping', {}), sleep(5000).then(() => null)]);
  check('...and the process lives on to answer the next line', brokenPing && brokenPing.error && broken.child.exitCode === null, [brokenPing, broken.child.exitCode]);
  broken.close();

  // ---- a hub of an older build (no mcpServe): the server runs the protocol itself, as it did.
  const old = fakeHub(['mcp'], { whoami: { role: 'chat', grants: ['read', 'message'] }, 'chats.list': [{ key: 'w:1', nickname: 'Eski Hüsnü', you: true }] });
  await old.listen();
  const onOld = client({ FAUSTIAN_CHAT_TOKEN: AGENT_TOKEN });
  const oldList = await onOld.call('list_chats');
  check('with an older hub, a tool call still works (the server runs the protocol itself)', oldList.ok && oldList.data.chats[0].you && oldList.data.chats[0].nickname === 'Eski Hüsnü', oldList);
  check('...and it was never sent an MCP line', old.lines.length === 0);
  check('...and its tools come from the caller\'s grants', JSON.stringify(await onOld.tools()) === JSON.stringify(['list_chats', 'read_chat', 'send_message', 'stop', 'wait_reply'].concat(['list_accounts', 'list_machines', 'list_projects']).sort()), await onOld.tools());
  onOld.close();
  await old.close();

  // ---- a hub that closes the connection on a tool call but is still there: the call is not sent again
  // (the hub may have run it: a message sent twice, two agents started), and is answered as on a closed connection.
  const dropping = fakeHub(['mcp', 'mcpServe'], { whoami: { role: 'chat', grants: ['read', 'message'] }, 'chat.send': { status: 'sent' } }, { dropOn: 'tools/call' });
  await dropping.listen();
  const once = client({ FAUSTIAN_CHAT_TOKEN: AGENT_TOKEN });
  const dropped = await once.call('send_message', { chat: 'Temel', text: 'only once' });
  await sleep(300);
  check('a tool call the hub dropped is answered "Faustian is not running"', !dropped.ok && /Faustian is not running/.test(dropped.text), dropped.text);
  check('...and never sent again, to the hub or over a Link connection', dropping.lines.filter((m) => m.method === 'tools/call').length === 1 && dropping.calls.length === 0, [dropping.lines.map((m) => m.method), dropping.calls]);
  const listedAfterDrop = once.request('tools/list', {});
  for (let i = 0; i < 50 && !dropping.lines.some((m) => m.method === 'tools/list'); i++) { await sleep(50); }
  check('...and the next line goes to the hub again', dropping.lines.filter((m) => m.method === 'tools/list').length === 1, dropping.lines.map((m) => m.method));
  await dropping.close();
  check('...and a list the hub left unanswered is answered here', (await listedAfterDrop).result.tools.length > 0);
  once.close();

  // ---- a hub that takes the connection but never says welcome (it hangs): the server does not wait on it
  const silent = fakeHub(['mcp', 'mcpServe'], {}, { silent: true });
  await silent.listen();
  const patient = client({ FAUSTIAN_CHAT_TOKEN: AGENT_TOKEN });
  const startedAt = Date.now();
  const silentInit = await Promise.race([patient.init(), sleep(8000).then(() => null)]);
  check('with a hub that never welcomes, initialize is answered all the same, in a few seconds', silentInit && silentInit.result && silentInit.result.serverInfo.name === 'faustian' && Date.now() - startedAt < 6000, Date.now() - startedAt);
  const quick = Date.now();
  await patient.request('ping', {});
  check('...and the next lines do not wait on it again', Date.now() - quick < 1000 && silent.hellos.length === 1 && silent.lines.length === 0, [Date.now() - quick, silent.hellos.length]);
  patient.close();
  await silent.close();

  // ---- a hub that welcomes, then never answers a request (it hangs): the request is answered here in time
  const mute = fakeHub(['mcp', 'mcpServe']);
  await mute.listen();
  const waiter = client({ FAUSTIAN_CHAT_TOKEN: AGENT_TOKEN });
  await waiter.init();
  const muteAt = Date.now();
  const muteList = await Promise.race([waiter.request('tools/list', {}), sleep(25000).then(() => null)]);
  check('a request the hub never answers gets an error after its budget (15 s for a list)', muteList && muteList.error && /did not answer in time/.test(muteList.error.message) && Date.now() - muteAt >= 14000, [muteList, Date.now() - muteAt]);
  waiter.close();
  await mute.close();

  // ---- a long answer in any language, in chunks cut inside a character: it arrives whole
  const text = 'Çağrı şöyle dedi: ğüşıöç — 日本語 ✓ '.repeat(3000);
  const chunky = fakeHub(['mcp', 'mcpServe'], {}, { toolAnswer: text });
  await chunky.listen();
  const reader = client({ FAUSTIAN_CHAT_TOKEN: AGENT_TOKEN });
  const long = await reader.call('read_chat', { chat: 'Temel' });
  check('a long answer cut inside a character comes through whole', long.text === text, long.text.length);
  reader.close();
  await chunky.close();

  // ---- a hub that goes in the middle of a call, then comes back
  const going = fakeHub(['mcp', 'mcpServe']);
  await going.listen();
  const steady = client({ FAUSTIAN_CHAT_TOKEN: AGENT_TOKEN });
  await steady.init('2024-11-05');
  const onTheWay = steady.call('send_message', { chat: 'Temel', text: 'hi', wait: true });
  for (let i = 0; i < 50 && !going.lines.some((m) => m.method === 'tools/call'); i++) { await sleep(50); }
  check('the hub gets the lines as they are: initialize, initialized, the tool call', going.lines.map((m) => m.method).join() === 'initialize,notifications/initialized,tools/call', going.lines.map((m) => m.method));
  check('the hello carries the chat\'s token and says it is an agent', going.hellos[0].token === AGENT_TOKEN && going.hellos[0].mcp.agent === true && /^faustian-mcp\b/.test(going.hellos[0].client.name));
  await going.close();
  const cut = await onTheWay;
  check('a call on its way when the hub goes is answered "Faustian is not running"', !cut.ok && /Faustian is not running/.test(cut.text), cut.text);
  // The hub back (a stand-in again, to see what the server sends it): the next line goes to it, with initialize's version.
  const back = fakeHub(['mcp', 'mcpServe']);
  await back.listen();
  const listed = steady.request('tools/list', {});
  for (let i = 0; i < 50 && !back.lines.length; i++) { await sleep(50); }
  const hello = back.hellos.find((m) => m.mcp);
  check('after the hub is back, the next line goes to it', back.lines.map((m) => m.method).join() === 'tools/list', back.lines);
  check('...and its hello tells the version spoken at initialize', hello && hello.mcp.init && hello.mcp.init.protocolVersion === '2024-11-05' && hello.token === AGENT_TOKEN, hello);
  await back.close();
  const listedLocally = await listed;
  check('...and when it goes unanswered, the server answers the list itself, in that version', listedLocally.result && listedLocally.result.tools.length > 0 && listedLocally.result.tools.every((x) => !x.outputSchema));
  hub = await startHub({ NODE_OPTIONS: `-r ${THROWS}` });
  const afterCall = await steady.call('list_chats');
  check('with the real hub up, a tool call reaches it as this chat', !afterCall.ok && /not known to Faustian/.test(afterCall.text) && afterCall.data === undefined, afterCall.text);
  // A request whose handling throws in the hub: answered with the error, and the hub runs on.
  const thrown = await Promise.race([steady.request('test/throw', {}), sleep(5000).then(() => null)]);
  check('a request that throws in the hub is answered with the error', thrown && thrown.error && thrown.error.code === -32603 && /thrown in the hub/.test(thrown.error.message), thrown);
  const stillUp = await steady.call('list_chats');
  check('...and the hub runs on', /not known to Faustian/.test(stillUp.text) && hub.exitCode === null, stillUp.text);
  steady.close();

  // ---- with the hub and windows: every chat calls as itself
  const w1 = await fakeWindow('One', { 'faustian.mcp.sameWorkFree': false });
  const w2 = await fakeWindow('Two', { 'faustian.mcp.sameWorkFree': false, 'faustian.mcp.agentReach': 'ask' });
  const recep = w1.openChat('Deli Recep');
  const temel = w1.openChat('Varyemez Temel', { brain: async (text) => (/six times seven/.test(text) ? '42' : 'ok') });
  const hatice = w2.openChat('Hamarat Hatice');
  w1.links.set(recep.id, new Set([temel.id]));
  await settle();
  const a = client({ FAUSTIAN_CHAT_TOKEN: recep.chatToken }, ['-r', PRELOAD]);
  const b = client({ FAUSTIAN_CHAT_TOKEN: temel.chatToken }, ['-r', PRELOAD]);
  const c = client({ FAUSTIAN_CHAT_TOKEN: hatice.chatToken }, ['-r', PRELOAD]);

  const tools = await a.tools();
  check('an agent is shown its tools through the hub, never answer_permission', tools.includes('list_chats') && tools.includes('send_message') && tools.includes('start_agent') && !tools.includes('answer_permission'), tools);
  const [la, lb, lc] = await Promise.all([a.call('list_chats'), b.call('list_chats'), c.call('list_chats')]);
  const you = (r) => (r.ok ? r.data.chats.filter((x) => x.you).map((x) => x.nickname).join() : r.text);
  check('three chats calling at once: each is told it is itself', you(la) === 'Deli Recep' && you(lb) === 'Varyemez Temel' && you(lc) === 'Hamarat Hatice', [you(la), you(lb), you(lc)]);
  check('list_chats keeps its structured content and text', la.ok && la.data.chats.length === 3 && JSON.parse(la.text).chats.length === 3);

  const asked = await a.call('send_message', { chat: 'Temel', text: 'What is six times seven?', wait: true });
  check('send_message with wait answers through the hub', asked.ok && asked.data.status === 'replied' && asked.data.reply === '42', asked);
  check('the message reaches Temel labelled as from Recep', temel.items.some((i) => i.kind === 'user' && i.label === 'Deli Recep → Varyemez Temel'));
  check('the hop counter is Recep\'s', recep.autoRelays === 1);

  // agentReach `ask` in the other window: the question names the chat that calls, and its answer is that chat's alone.
  w2.answer = (text, buttons) => buttons.find((x) => x === (/^Varyemez Temel /.test(text) ? 'Allow' : 'Deny'));
  const [ra, rb] = await Promise.all([a.call('read_chat', { chat: 'Hatice' }), b.call('read_chat', { chat: 'Hatice' })]);
  check('the reach question is asked for each caller by name', w2.questions.includes('Deli Recep wants to message Hamarat Hatice. Allow?') && w2.questions.includes('Varyemez Temel wants to message Hamarat Hatice. Allow?'), w2.questions);
  check('Deny refuses Recep only, Allow lets Temel read', !ra.ok && /did not allow/.test(ra.text) && rb.ok, [ra.text, rb.ok]);
  const outOfRange = await a.call('read_chat', { chat: 'Temel', limit: 5000 });
  check('arguments out of range are refused with the reason', !outOfRange.ok && /at most 100/.test(outOfRange.text));

  const heavy = [a, b, c].map(loaded).flat().filter((f) => HEAVY.includes(f));
  check('the chats\' server processes load none of the ops or the protocol', heavy.length === 0 && loaded(a).includes('mcp-server/server.js'), heavy);

  // ---- an outside client removed while a call waits: answered "not connected", before the hub lets it go.
  const made = await w1.remote.hubRequest({ t: 'mcpClients', op: 'add', name: 'Claude Desktop' });
  let release = null;
  w1.openChat('Ağır Abi', { brain: () => new Promise((r) => { release = r; }) });
  await settle();
  const desktop = client({ FAUSTIAN_MCP_TOKEN: made.data.token });
  check('an outside client is named by its client to the hub', (await desktop.init()).result.serverInfo.name === 'faustian');
  const waiting = desktop.call('send_message', { chat: 'Ağır Abi', text: 'take your time', wait: true, timeoutSeconds: 30 });
  for (let i = 0; i < 50 && !release; i++) { await sleep(50); }
  await w1.remote.hubRequest({ t: 'mcpClients', op: 'remove', client: made.data.id });
  const removed = await Promise.race([waiting, sleep(5000).then(() => ({ text: 'no answer' }))]);
  check('a removed client\'s call on its way is answered "not connected"', !removed.ok && /not connected: run "Faustian: Connect An MCP Client"/.test(removed.text), removed.text);
  if (release) { release('done'); }
  const again = await desktop.call('list_chats');
  check('...and its next call too', !again.ok && /not connected/.test(again.text), again.text);

  // ---- a chat closed: its token stops working at the next call, as before.
  w1.closeChat(temel);
  await sleep(200);
  const gone = await b.call('list_chats');
  check('a closed chat\'s server is refused at its next call', !gone.ok && /not known to Faustian/.test(gone.text), gone.text);

  for (const x of clients) { x.close(); }
  const tokens = [recep.chatToken, temel.chatToken, hatice.chatToken, made.data.token];
  const hubLog = fs.readFileSync(path.join(HOME, '.faustian', 'remote', 'hub.log'), 'utf8');
  check('no token in the hub log', tokens.every((x) => !hubLog.includes(x)));

  const { passed, failed } = counts();
  console.log(`\nmcp proxy: ${passed} passed, ${failed} failed`);
  process.exit(failed ? 1 : 0);
}

main().catch((err) => { console.error(err); process.exit(1); });
