// Agents creating work-item projects (faustian.projects.agentsMayCreate): a real hub in a scratch
// home, a window made of the real window code, agents calling create_project through the Faustian
// MCP server with their chats' tokens, an outside MCP client, and the user's terminal. Covers where
// an agent may create a project (as many as it is asked to), the setting, who made it, the user's notice, and
// deleting it again. Run: node test/workitems-agents.test.js
const fs = require('fs');
const os = require('os');
const path = require('path');

const HOME = fs.mkdtempSync(path.join(os.tmpdir(), 'faustian-wiagents-'));
process.env.HOME = HOME; process.env.USERPROFILE = HOME;
const { check, counts, sleep, settle, startHub, fakeWindow, mcpClient, rawLink } = require('./fakes');
const link = require('../link/client');

const until = async (fn, ms = 3000) => { for (let i = 0; i < ms / 25; i++) { if (fn()) { return true; } await sleep(25); } return !!fn(); };
const readLog = (dir, id) => fs.readFileSync(path.join(dir, 'items', `${id}.log.jsonl`), 'utf8').split('\n').filter(Boolean).map((l) => JSON.parse(l));

async function main() {
  const proj = path.join(HOME, 'work', 'proj');
  for (const dir of ['work/proj/sub', 'work/proj/sub2', 'work/proj/sub3', 'work/proj/sub4', 'other', 'known', 'elsewhere']) { fs.mkdirSync(path.join(HOME, dir), { recursive: true }); }
  const hub = await startHub();
  const extra = [];
  process.on('exit', () => { for (const c of extra) { try { c.child.kill(); } catch { /* gone */ } } try { hub.kill(); } catch { /* gone */ } try { fs.rmSync(HOME, { recursive: true, force: true }); } catch { /* the hub was still writing as it stopped */ } });

  const w = await fakeWindow('One');
  // The window's work items part: what the hub sends it (the Projects sidebar, the notices).
  const seen = { projects: new Map(), notices: [], gone: [] };
  w.remote.useProjects({ connected: () => {}, changed: (s) => seen.projects.set(s.id, s), gone: (id) => { seen.gone.push(id); seen.projects.delete(id); }, byAgent: (m) => seen.notices.push(m), openChat: () => ({ ok: false }), deliver: async () => ({ ok: true }) });
  // A folder the user has open in Faustian (a known project, as list_projects gives it).
  w.projects = [{ name: 'known', path: path.join(HOME, 'known'), display: '~/known' }];
  await w.remote.call('settings', { agentsMayCreate: true });
  const recep = w.openChat('Deli Recep', { cwd: proj });
  const temel = w.openChat('Varyemez Temel', { cwd: proj });
  await settle();
  const a = recep.mcp();

  check('with the setting on, an agent is offered create_project', (await a.tools()).includes('create_project'));

  // ---- in its own folder
  const made = await a.call('create_project', { folder: proj, title: 'Shop', goal: 'Sell shoes.' });
  check('an agent creates a project in its own folder', made.ok && made.data.title === 'Shop' && fs.existsSync(path.join(proj, '.faustian', 'project', 'project.json')), made.text);
  const snap = made.data;
  const root = snap.items.find((i) => i.id === snap.rootId);
  check('in the repository by default, not personal', snap.personal === false && snap.dir === path.join(proj, '.faustian', 'project'));
  check('the goal is the root item, made by the agent', root && root.description === 'Sell shoes.' && root.createdBy === 'Deli Recep' && root.status === 'todo', root);
  const log0 = readLog(snap.dir, snap.rootId);
  check('the project\'s log says which agent and chat made it', log0[0].kind === 'created' && log0[0].by === 'agent Deli Recep' && String(log0[0].chat).endsWith(`:${recep.id}`), log0);
  const config = JSON.parse(fs.readFileSync(path.join(snap.dir, 'project.json'), 'utf8'));
  check('project.json records the agent too', config.createdBy && config.createdBy.agent === 'Deli Recep');
  check('the window is sent the project at once (the Projects sidebar)', await until(() => seen.projects.has(snap.id)));
  check('the user is told: which agent, which project, where', await until(() => seen.notices.length === 1) && seen.notices[0].by === 'Deli Recep' && seen.notices[0].project.title === 'Shop' && seen.notices[0].project.folder === proj, seen.notices);
  const strings = require('../i18n');
  check('the notice reads "<Agent> created the project <title> in <folder>."', strings.t('wiAgentCreatedProject', 'Deli Recep', 'Shop', proj) === `Deli Recep created the project Shop in ${proj}.`);

  // ---- what stays the user's
  const agentLink = rawLink(recep.chatToken);
  const acceptRoot = await agentLink.call('item.setStatus', { project: snap.id, item: snap.rootId, status: 'accepted' }).catch((e) => e);
  check('the agent still never accepts, not even in its own project', acceptRoot instanceof Error && /never accept|not allowed/.test(acceptRoot.message), acceptRoot.message);
  const delAgent = await agentLink.call('project.delete', { project: snap.id }).catch((e) => e);
  check('an agent cannot delete a project (no such Link operation)', delAgent instanceof Error && /unknown operation/.test(delAgent.message), delAgent.message);
  const editAgent = await agentLink.call('item.edit', { project: snap.id, item: snap.rootId, title: 'Mine' }).catch((e) => e);
  check('an agent still cannot edit items as the user does', editAgent instanceof Error && /projects grant/.test(editAgent.message), editAgent.message);
  agentLink.close();

  // ---- where it may not
  const again = await a.call('create_project', { folder: proj, title: 'Shop again' });
  check('one project per folder', !again.ok && /already has a project/.test(again.text), again.text);
  const outside = await a.call('create_project', { folder: path.join(HOME, 'other'), title: 'Elsewhere' });
  check('a folder outside its own and not open in Faustian is refused, with the reason', !outside.ok && /only in its own folder/.test(outside.text) && !fs.existsSync(path.join(HOME, 'other', '.faustian')), outside.text);
  const missing = await a.call('create_project', { folder: path.join(proj, 'nope'), title: 'Nothing' });
  check('a folder that does not exist is refused; the agent cannot make folders', !missing.ok && /does not exist/.test(missing.text) && !fs.existsSync(path.join(proj, 'nope')), missing.text);
  const home = await a.call('create_project', { folder: '~', title: 'Home' });
  check('the home folder is refused', !home.ok && /home folder/.test(home.text), home.text);
  const parent = await a.call('create_project', { folder: path.join(proj, '..'), title: 'Up' });
  check('a folder above its own is refused', !parent.ok && /only in its own folder/.test(parent.text) && !fs.existsSync(path.join(HOME, 'work', '.faustian')), parent.text);
  if (process.platform !== 'win32') {
    fs.symlinkSync(path.join(HOME, 'elsewhere'), path.join(proj, 'door'));
    const viaLink = await a.call('create_project', { folder: path.join(proj, 'door'), title: 'Through a link' });
    check('a link inside its folder that leads outside is refused', !viaLink.ok && /only in its own folder/.test(viaLink.text) && !fs.existsSync(path.join(HOME, 'elsewhere', '.faustian')), viaLink.text);
  }

  // ---- a folder open in Faustian, and a personal one inside its own
  const known = await a.call('create_project', { folder: path.join(HOME, 'known'), title: 'Known' });
  check('a folder open in Faustian (list_projects) is allowed', known.ok && fs.existsSync(path.join(HOME, 'known', '.faustian', 'project', 'project.json')), known.text);
  const personal = await a.call('create_project', { folder: path.join(proj, 'sub'), title: 'Personal', personal: true });
  check('a folder inside its own, personal when the agent asks', personal.ok && personal.data.personal === true && fs.existsSync(path.join(HOME, '.faustian', 'projects', personal.data.id, 'project.json')) && !fs.existsSync(path.join(proj, 'sub', '.faustian')), personal.text);

  // ---- how many is not limited
  const fourth = await a.call('create_project', { folder: path.join(proj, 'sub2'), title: 'Fourth' });
  check('a fourth project in a day is created like the others', fourth.ok && fs.existsSync(path.join(proj, 'sub2', '.faustian', 'project', 'project.json')), fourth.text);
  const other = await temel.mcp().call('create_project', { folder: path.join(proj, 'sub4'), title: 'By Temel' });
  check('another agent creates one too, and it records who made it', other.ok && other.data.items[0].createdBy === 'Varyemez Temel', other.text);

  // ---- with the setting off
  await w.remote.call('settings', { agentsMayCreate: false });
  check('with the setting off, create_project is not offered', !(await temel.mcp().tools()).includes('create_project'));
  const off = await temel.mcp().call('create_project', { folder: path.join(proj, 'sub3'), title: 'Off' });
  check('with the setting off, creating is refused', !off.ok && /agentsMayCreate is off/.test(off.text) && !fs.existsSync(path.join(proj, 'sub3', '.faustian')), off.text);
  await w.remote.call('settings', { agentsMayCreate: true });

  // ---- an outside MCP client, whatever its grants
  const added = await w.remote.hubRequest({ t: 'mcpClients', op: 'add', name: 'Claude Desktop' });
  await w.remote.hubRequest({ t: 'mcpClients', op: 'update', client: added.data.id, grants: { start: true, autoChats: true, permissions: true, jobs: true, jobsAdmin: true } });
  const desktop = mcpClient({ FAUSTIAN_MCP_TOKEN: added.data.token });
  extra.push(desktop);
  check('an outside client is never offered create_project', !(await desktop.tools()).includes('create_project'));
  const byDesktop = await desktop.call('create_project', { folder: path.join(proj, 'sub3'), title: 'Desktop' });
  check('an outside client calling it anyway is refused', !byDesktop.ok && /projects grant/.test(byDesktop.text) && !fs.existsSync(path.join(proj, 'sub3', '.faustian')), byDesktop.text);

  // ---- the user's terminal: anywhere, as the user
  const terminal = link.connect({ name: 'test', reconnect: false });
  const byTerminal = await terminal.call('project.create', { folder: path.join(HOME, 'other'), title: 'Mine' }).catch((e) => e);
  check('the terminal still creates a project anywhere, as the user', !(byTerminal instanceof Error) && byTerminal.items[0].createdBy === 'user', String(byTerminal.message || ''));
  terminal.close();
  await sleep(200);
  check('...and the user is not told of their own project', seen.notices.length === 5 && !seen.notices.some((n) => n.project.title === 'Mine'), seen.notices.map((n) => n.project.title));

  // ---- Delete, from the notice
  const del = await w.remote.call('project.delete', { project: snap.id });
  check('the window deletes an agent\'s project: its files go', del.ok && !fs.existsSync(path.join(proj, '.faustian', 'project')), del.error);
  check('...and it leaves the Projects sidebar', await until(() => seen.gone.includes(snap.id) && !seen.projects.has(snap.id)));
  const listed = await w.remote.call('project.list', { folders: [proj] });
  check('...and stays gone', listed.ok && !listed.data.some((x) => x.id === snap.id));
  const delPersonal = await w.remote.call('project.delete', { project: personal.data.id });
  check('a personal one is deleted from ~/.faustian/projects', delPersonal.ok && !fs.existsSync(path.join(HOME, '.faustian', 'projects', personal.data.id)), delPersonal.error);
  check('the folder itself stays', fs.existsSync(proj) && fs.existsSync(path.join(proj, 'sub')));
  const deleteAsAgent = await w.remote.call('project.delete', { project: known.data.id }, 'S-agent');
  check('a window cannot delete a project as an agent', !deleteAsAgent.ok && /only the user/.test(deleteAsAgent.error));

  for (const c of extra) { c.close(); }
  const { passed, failed } = counts();
  console.log(`\nagents creating projects: ${passed} passed, ${failed} failed`);
  process.exit(failed ? 1 : 0);
}

main().catch((err) => { console.error(err); process.exit(1); });
