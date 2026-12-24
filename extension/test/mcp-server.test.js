// The Faustian MCP server against a client, the protocol side: initialize and versions, the tools
// each role is shown, errors, no token, a removed token, and Faustian not running.
// Run: node test/mcp-server.test.js
const fs = require('fs');
const os = require('os');
const path = require('path');

const HOME = fs.mkdtempSync(path.join(os.tmpdir(), 'faustian-mcp-'));
process.env.HOME = HOME; process.env.USERPROFILE = HOME;
const { check, counts, sleep, settle, startHub, fakeWindow, mcpClient } = require('./fakes');
const ops = require('../link/ops');

const AGENT_TOOLS = ['get_run', 'job_history', 'list_accounts', 'list_chats', 'list_jobs', 'list_machines', 'list_projects', 'read_chat', 'send_message', 'set_chat_flag', 'set_chat_option', 'start_agent', 'stop', 'wait_reply'];
// Jobs (jobs/ops.js): agents list and read them; running them needs faustian.jobs.agentsMayRun; changing them is the user's.
const JOB_ONLY_TOOLS = ['create_job', 'update_job', 'run_job', 'cancel_run'];
// Creating work-item projects: an agent's only while faustian.projects.agentsMayCreate is on; never an outside client's.
const PROJECT_TOOLS = ['create_project'];
// An agent's own web pages in its chat's preview (link/browser.js): an agent's only, while faustian.browser.agents is on.
const BROWSER_TOOLS = ['click_element', 'close_browser_page', 'list_browser_pages', 'navigate_page', 'open_browser_page', 'read_page', 'screenshot_page', 'type_in_page'];
const DEFAULT_CLIENT_TOOLS = ['list_accounts', 'list_chats', 'list_machines', 'list_projects', 'read_chat', 'send_message', 'set_chat_flag', 'set_chat_option', 'stop', 'wait_reply'];

async function main() {
  const clients = [];
  const client = (env, home) => { const c = mcpClient(env, home); clients.push(c); return c; };
  let hub = null;
  process.on('exit', () => { for (const c of clients) { try { c.child.kill(); } catch { /* gone */ } } try { if (hub) { hub.kill(); } } catch { /* gone */ } try { fs.rmSync(HOME, { recursive: true, force: true }); } catch { /* the hub was still writing as it stopped */ } });

  // ---- Faustian not running: the server starts and every tool says so.
  const away = client({ FAUSTIAN_CHAT_TOKEN: 'x'.repeat(32) });
  const init = await away.init('2025-06-18');
  check('initialize answers without the hub', init.result && init.result.protocolVersion === '2025-06-18' && init.result.serverInfo.name === 'faustian' && init.result.capabilities.tools, init);
  check('an agent is shown its tools without the hub', JSON.stringify(await away.tools()) === JSON.stringify(AGENT_TOOLS));
  let all = true;
  for (const name of AGENT_TOOLS) {
    const r = await away.call(name, {});
    if (r.ok || !/Faustian is not running/.test(r.text)) { all = false; console.log('  ', name, r.text); }
  }
  check('with Faustian closed, every tool answers "Faustian is not running"', all);

  // ---- versions and the JSON-RPC basics
  const older = client({ FAUSTIAN_MCP_TOKEN: 'fmcp_nothing' });
  const oldInit = await older.init('2024-11-05');
  check('an older version is spoken when asked', oldInit.result.protocolVersion === '2024-11-05');
  const oldList = (await older.request('tools/list', {})).result.tools;
  check('no outputSchema for a version before structured results', oldList.every((x) => !x.outputSchema));
  const oldCall = await older.request('tools/call', { name: 'list_chats', arguments: {} });
  check('no structuredContent before 2025-06-18', oldCall.result && !('structuredContent' in oldCall.result) && oldCall.result.isError);
  const newer = client({ FAUSTIAN_MCP_TOKEN: 'fmcp_nothing' });
  const unknownVersion = await newer.init('2099-01-01');
  check('an unknown version gets the newest', unknownVersion.result.protocolVersion === '2025-11-25');
  const newList = (await newer.request('tools/list', {})).result.tools;
  check('tools have input and output schemas from the ops table', newList.every((x) => x.inputSchema.type === 'object' && x.outputSchema && x.description));
  const send = newList.find((x) => x.name === 'send_message');
  check('send_message requires chat and text, limits timeoutSeconds', send && send.inputSchema.required.join() === 'chat,text' && send.inputSchema.properties.timeoutSeconds.maximum === 600);
  check('ping', (await newer.request('ping', {})).result !== undefined);
  check('an unknown method is an error', (await newer.request('nope/nothing', {})).error.code === -32601);
  check('an unknown tool is an error', (await newer.request('tools/call', { name: 'delete_everything', arguments: {} })).error.code === -32602);
  check('a broken line is a parse error', (await newer.raw('{not json')).error.code === -32700);
  check('the tool names match the ops table', ops.OPS.filter((o) => o.tool).map((o) => o.tool).sort().join() === [...AGENT_TOOLS, ...JOB_ONLY_TOOLS, ...PROJECT_TOOLS, ...BROWSER_TOOLS, 'answer_permission'].sort().join());

  // ---- with the hub and a window
  hub = await startHub();
  const w = await fakeWindow('One');
  const recep = w.openChat('Deli Recep');
  w.openChat('Varyemez Temel');
  await settle();

  const agent = client({ FAUSTIAN_CHAT_TOKEN: recep.chatToken });
  const WITH_BROWSER = [...AGENT_TOOLS, ...BROWSER_TOOLS].sort();
  check('an agent sees its tools and the browser\'s, never answer_permission', JSON.stringify(await agent.tools()) === JSON.stringify(WITH_BROWSER));
  // The window sends faustian.projects.agentsMayCreate (on by default) with the other project settings.
  await w.remote.call('settings', { agentsMayCreate: true });
  check('with agentsMayCreate on, an agent also sees create_project', JSON.stringify(await agent.tools()) === JSON.stringify([...WITH_BROWSER, ...PROJECT_TOOLS].sort()));
  const createTool = (await agent.request('tools/list', {})).result.tools.find((x) => x.name === 'create_project');
  check('create_project requires folder and title, and says where an agent may create one', createTool && createTool.inputSchema.required.join() === 'folder,title' && /own folder/.test(createTool.description) && !/a day/.test(createTool.description));
  await w.remote.call('settings', { agentsMayCreate: false });
  check('with it off, not', JSON.stringify(await agent.tools()) === JSON.stringify(WITH_BROWSER));
  await w.remote.call('settings', { agentsMayCreate: true });
  // The accounts with their limits, as phones get them too (remote/client.js `accounts`): no email, sign-in or folder.
  w.accounts[0].directory = '/home/secret/accounts/work';
  w.statuses = { 'acc-claude': { auth: 'ok', email: 'me@example.com', plan: 'Max', identity: 'uuid-1', windows: [{ name: 'win5h', percent: 42.5, resetsAt: 1767225600000 }, { name: 'winWeek', group: 'Fable', percent: 81, resetsAt: null }], note: 'usageLimited', updatedAt: 1767200000000 } };
  const accts = await agent.call('list_accounts');
  const work = accts.ok && accts.data.accounts.find((a) => a.id === 'acc-claude');
  const home = accts.ok && accts.data.accounts.find((a) => a.id === 'acc-codex');
  check('list_accounts: an account\'s plan and limits, a model\'s own limit kept apart', work && work.plan === 'Max' && work.signedIn && work.note === 'usageLimited' && work.usage.length === 2 && work.usage[0].percent === 42.5 && work.usage[0].resetsAt === 1767225600000 && work.usage[1].group === 'Fable' && work.usage[1].resetsAt === 0, accts);
  check('list_accounts: an account not read yet has no limits', home && Array.isArray(home.usage) && home.usage.length === 0 && home.plan === '', home);
  check('list_accounts: never the email, the sign-in or a folder', accts.ok && !/me@example|uuid-1|secret/.test(JSON.stringify(accts.data)), accts);
  const listed = await agent.call('list_chats');
  check('list_chats gives structured content with you and canMessage', listed.ok && listed.data.chats.length === 2 && listed.data.chats.some((x) => x.you && x.nickname === 'Deli Recep') && listed.data.chats.every((x) => 'canMessage' in x), listed);
  check('and the same as text for clients that read text only', JSON.parse(listed.text).chats.length === 2);
  const asPermission = await agent.request('tools/call', { name: 'answer_permission', arguments: { chat: 'Temel', item: 'x', option: 'y' } });
  check('an agent calling answer_permission anyway is refused', asPermission.result && asPermission.result.isError && /only the user/i.test(asPermission.result.content[0].text));
  const badArgs = await agent.call('read_chat', { chat: 'Temel', limit: 5000 });
  check('arguments out of range are refused with the reason', !badArgs.ok && /at most 100/.test(badArgs.text));

  // No token at all, and a token the hub does not know.
  const none = client({});
  const noneRead = await none.call('list_chats');
  check('no token: every tool says to connect the client', !noneRead.ok && /Connect An MCP Client/.test(noneRead.text));
  const unknown = client({ FAUSTIAN_MCP_TOKEN: 'fmcp_unknown_token_000000000000' });
  const unknownRead = await unknown.call('list_chats');
  check('an unknown token: not connected', !unknownRead.ok && /not connected/.test(unknownRead.text), unknownRead.text);
  check('an unknown token is shown the default tools', JSON.stringify(await unknown.tools()) === JSON.stringify(DEFAULT_CLIENT_TOOLS));

  // A client token with the default grants.
  const made = await w.remote.hubRequest({ t: 'mcpClients', op: 'add', name: 'Claude Desktop' });
  check('a client is added and its token given once', made.ok && /^fmcp_/.test(made.data.token));
  const desktop = client({ FAUSTIAN_MCP_TOKEN: made.data.token });
  check('a client with the default grants sees read and message tools', JSON.stringify(await desktop.tools()) === JSON.stringify(DEFAULT_CLIENT_TOOLS));
  const start = await desktop.call('start_agent', { account: 'Work', folder: HOME });
  check('a tool of a grant that is off is refused when called anyway', !start.ok && /needs the start grant/.test(start.text), start.text);
  const clientsFile = fs.readFileSync(path.join(HOME, '.faustian', 'remote', 'clients.json'), 'utf8');
  check('the hub keeps only a hash of the token, owner-only', !clientsFile.includes(made.data.token) && (process.platform === 'win32' || (fs.statSync(path.join(HOME, '.faustian', 'remote', 'clients.json')).mode & 0o077) === 0));
  await w.remote.hubRequest({ t: 'mcpClients', op: 'update', client: made.data.id, grants: { start: true, permissions: true } });
  check('a grant turned on shows its tools', (await desktop.tools()).includes('start_agent') && (await desktop.tools()).includes('answer_permission'));
  check('an outside client never sees create_project, whatever its grants', !(await desktop.tools()).includes('create_project'));

  // Both tokens: the chat's wins.
  const both = client({ FAUSTIAN_CHAT_TOKEN: recep.chatToken, FAUSTIAN_MCP_TOKEN: made.data.token });
  const whoBoth = await both.call('list_chats');
  check('with a chat token and a client token, the server acts as the chat', whoBoth.ok && whoBoth.data.chats.some((x) => x.you));
  check('...and never offers answer_permission', !(await both.tools()).includes('answer_permission'));

  // A closed chat's token stops working.
  w.closeChat(recep);
  await sleep(200);
  const gone = await agent.call('list_chats');
  check('a closed chat\'s token is refused', !gone.ok && /not known to Faustian/.test(gone.text), gone.text);

  // The stable command for outside clients.
  const clientsModule = require('../mcp-server/clients');
  clientsModule.writeCommand();
  const WIN = process.platform === 'win32';
  const bin = path.join(HOME, '.faustian', 'bin', WIN ? 'faustian-mcp.cmd' : 'faustian-mcp');
  const binText = fs.readFileSync(bin, 'utf8');
  check('~/.faustian/bin/faustian-mcp runs this Node with the server, owner-only', (WIN ? /set ELECTRON_RUN_AS_NODE=1\r\n/.test(binText) : (fs.statSync(bin).mode & 0o777) === 0o700 && binText.includes('ELECTRON_RUN_AS_NODE=1 exec')) && binText.includes(process.execPath) && binText.includes('server.js'));
  const viaBin = client({ FAUSTIAN_MCP_TOKEN: made.data.token });
  viaBin.child.kill();
  const platform = require('../platform');
  const ran = await new Promise((resolve) => {
    const env = { ...process.env, HOME, USERPROFILE: HOME, FAUSTIAN_MCP_TOKEN: made.data.token };
    delete env.FAUSTIAN_CHAT_TOKEN;
    // On Windows the .cmd goes through cmd.exe, so the whole tree is ended.
    const c = platform.spawnProgram(bin, [], { env, stdio: ['pipe', 'pipe', 'ignore'] });
    let out = '';
    c.stdout.on('data', (d) => { out += d; if (out.includes('\n')) { platform.killTree(c); resolve(out); } });
    c.stdin.write(JSON.stringify({ jsonrpc: '2.0', id: 1, method: 'initialize', params: { protocolVersion: '2025-06-18', capabilities: {}, clientInfo: { name: 'sh' } } }) + '\n');
    setTimeout(() => { platform.killTree(c); resolve(out); }, 5000);
  });
  check('the stable command starts the server', /"serverInfo"/.test(ran));

  for (const c of clients) { c.close(); }
  const tokens = [made.data.token, recep.chatToken];
  const hubLog = fs.readFileSync(path.join(HOME, '.faustian', 'remote', 'hub.log'), 'utf8');
  check('no token in the hub log', tokens.every((x) => !hubLog.includes(x)));
  check('no token in the window log', tokens.every((x) => !w.logs.join('\n').includes(x)));
  check('no token on any server\'s error output', clients.every((c) => tokens.every((x) => !c.stderr().includes(x))));

  const { passed, failed } = counts();
  console.log(`\nmcp server: ${passed} passed, ${failed} failed`);
  process.exit(failed ? 1 : 0);
}

main().catch((err) => { console.error(err); process.exit(1); });
