// `faustian project`, `faustian items` and `faustian item ...`: work-item projects from a terminal
// (docs/plans/project-management.md, "The command line"). Every command is one Link operation of
// the hub's projects service (remote/projects.js), which runs without a window: reading, adding and
// accepting work with Faustian closed; starting an item's agent opens its chat in a window.
// The user's terminal acts as the user; run inside an agent's chat, the hub applies that agent's rules.
const fs = require('fs');
const os = require('os');
const path = require('path');
const platform = require('../platform');

const PROJECT = {
  list: '                     the work-item projects on this computer, with their progress',
  new: '--title T [--folder F] [--goal G] [--base B] [--personal]   makes one in a folder (here by default)',
  show: '[<project>]          its tree, as faustian items',
};
const PROJECT_FLAGS = { title: 'string', folder: 'string', goal: 'string', base: 'string', personal: 'bool', status: 'string', depth: 'int' };

const ITEM = {
  show: '<item>                      its description, criteria, children and log',
  add: '<title> [--parent I] [--description D] [--criteria T]... [--size S|M|L] [--draft]   adds an item (or - : a JSON list of items on standard input)',
  start: '<item> [--account A] [--main]   starts its agent in a worktree of its own (or the main checkout)',
  continue: '<item>                  resumes its last agent chat',
  accept: '<item> [--comment T]        accepts it',
  reopen: '<item> --comment T          sends it back with what must change',
  answer: '<item> <text>               answers the question its agent asked',
  drop: '<item> [--comment T]          drops it: it will not be done',
};
const ITEM_FLAGS = { project: 'string', parent: 'string', description: 'string', criteria: 'list', size: 'string', draft: 'bool', account: 'string', main: 'bool', comment: 'string' };

const readStdin = () => new Promise((resolve) => { let text = ''; process.stdin.setEncoding('utf8'); process.stdin.on('data', (d) => { text += d; }); process.stdin.on('end', () => resolve(text)); });

/** A folder with its links resolved (macOS's /tmp is /private/tmp); as it is when it cannot be. */
const real = (p) => { try { return fs.realpathSync(p); } catch { return p; } };
/** Whether `folder` is a project's folder or inside it, through links too. */
const inside = (folder, project) => platform.isInside(folder, project.folder) || platform.isInside(real(folder), real(project.folder));

/**
 * The project a command means: --project (or the positional) as an id, a title or a folder; without
 * one, the project whose folder holds the current one. Undefined lets the service pick the only one.
 */
async function projectArg(ctx, h, given) {
  const list = await h.call(ctx, 'project.list', { folders: [process.cwd()] });
  const pick = (hits, what) => {
    if (hits.length === 1) { return hits[0].id; }
    if (hits.length > 1) { throw new h.CliError(h.EXIT.notFound, 'ambiguous', `${what} names ${hits.length} projects: ${hits.map((p) => `${p.title} (${p.id})`).join(', ')}`); }
    return null;
  };
  if (given) {
    const full = path.resolve(platform.expandHome(given, os.homedir()));
    let isDir = false;
    try { isDir = fs.statSync(full).isDirectory(); } catch { /* not a folder: an id or a title */ }
    const lower = given.toLowerCase();
    const hit = pick(list.filter((p) => p.id === given), given)
      || pick(list.filter((p) => String(p.title).toLowerCase() === lower), given)
      || (isDir ? pick(list.filter((p) => inside(full, p)).sort((a, b) => b.folder.length - a.folder.length).slice(0, 1), given) : null)
      || pick(list.filter((p) => String(p.title).toLowerCase().startsWith(lower)), given);
    if (hit) { return hit; }
    throw new h.CliError(h.EXIT.notFound, 'no-project', `no project named ${given}; see faustian project list`);
  }
  const here = list.filter((p) => inside(process.cwd(), p)).sort((a, b) => b.folder.length - a.folder.length);
  if (here.length) { return here[0].id; }
  if (list.length === 1) { return list[0].id; }
  if (!list.length) { throw new h.CliError(h.EXIT.notFound, 'no-project', 'no work-item project yet; make one with faustian project new --title T'); }
  throw new h.CliError(h.EXIT.usage, 'usage', `which project? The current folder has none; pass --project (one of: ${list.map((p) => p.title).join(', ')})`);
}

const STATUS_PAINT = { accepted: 'green', done: 'green', toReview: 'yellow', running: 'cyan', reopened: 'red', dropped: 'dim' };

/** A tree of items as indented lines: outline number, title, status, progress, flags. */
function treeLines(node, c, depth = 0, out = []) {
  if (!node) { return out; }
  const paint = c[STATUS_PAINT[node.status]] || ((x) => x);
  const head = depth === 0 && !node.number ? c.bold(node.title) : `${'  '.repeat(Math.max(0, depth - 1))}${node.number ? c.dim(node.number + ' ') : ''}${node.title}`;
  const extra = [paint(node.status || ''), node.progress ? c.dim(node.progress) : '', node.needsYou ? c.yellow('needs you') : '', (node.flags || []).length ? c.dim(`[${node.flags.join(', ')}]`) : '', node.draft ? c.dim('draft') : ''].filter(Boolean).join('  ');
  out.push(`${head}  ${extra}`.trimEnd());
  for (const child of node.children || []) { treeLines(child, c, depth + 1, out); }
  return out;
}

/** Leaves only the items with a status (and the ancestors that lead to them). */
function onlyStatus(node, status) {
  if (!node) { return null; }
  const children = (node.children || []).map((x) => onlyStatus(x, status)).filter(Boolean);
  if (node.status === status || children.length) { return { ...node, children }; }
  return null;
}

async function cmdItems(ctx, h) {
  if (ctx.rest[0] && ctx.flags.project && ctx.rest[0] !== ctx.flags.project) { throw h.usageError('give the project once: as an argument or with --project'); }
  await h.hubOnly(ctx);
  const project = await projectArg(ctx, h, ctx.rest[0] || ctx.flags.project);
  const args = { ...(project ? { project } : {}), ...(ctx.flags.item ? { item: ctx.flags.item } : {}), ...(ctx.flags.depth !== undefined ? { depth: ctx.flags.depth } : {}) };
  const r = await h.call(ctx, 'project.overview', args);
  const tree = ctx.flags.status ? onlyStatus(r.tree, ctx.flags.status) : r.tree;
  if (ctx.json) { ctx.emit({ project: r.project, tree: tree || null }); return h.EXIT.ok; }
  ctx.line(ctx.c.dim(`${r.project.title} · ${h.display(r.project.folder)}`));
  if (!tree) { ctx.note(`No item is ${ctx.flags.status}.`); return h.EXIT.ok; }
  for (const line of treeLines(tree, ctx.c)) { ctx.line(line); }
  return h.EXIT.ok;
}

async function cmdProject(ctx, h) {
  const sub = ctx.rest[0] || 'list';
  if (!PROJECT[sub]) { throw h.usageError(`project takes ${Object.keys(PROJECT).join(', ')}; see faustian help project`); }
  const extra = ctx.rest.slice(1);
  if (sub === 'show') {
    if (extra.length > 1) { throw h.usageError('faustian project show [<project>]'); }
    return cmdItems({ ...ctx, rest: extra }, h);
  }
  if (extra.length) { throw h.usageError(`project ${sub} takes no more words, not ${extra.map((x) => JSON.stringify(x)).join(' ')}`); }
  if (sub === 'new' && !ctx.flags.title) { throw h.usageError('project new needs --title T'); }
  await h.hubOnly(ctx);
  if (sub === 'list') {
    const list = await h.call(ctx, 'project.list', { folders: [process.cwd()] });
    if (ctx.json) { ctx.emit({ projects: list }); return h.EXIT.ok; }
    if (!list.length) { ctx.note('No work-item project yet. Make one with: faustian project new --title T [--folder F]'); return h.EXIT.ok; }
    const { c } = ctx;
    ctx.out(h.table([['PROJECT', 'ID', 'ITEMS', 'PROGRESS', 'FOLDER'].map((x) => c.dim(x)), ...list.map((p) => [c.bold(p.title), p.id, String(p.items || 0), p.complete ? c.green('complete') : p.progress || '', h.display(p.folder)])]));
    return h.EXIT.ok;
  }
  const folder = path.resolve(platform.expandHome(ctx.flags.folder || process.cwd(), os.homedir()));
  if (!fs.existsSync(folder)) { throw new h.CliError(h.EXIT.notFound, 'no-folder', `no such folder: ${ctx.flags.folder}`); }
  const args = { folder, title: ctx.flags.title, ...(ctx.flags.goal ? { goal: ctx.flags.goal } : {}), ...(ctx.flags.base ? { baseBranch: ctx.flags.base } : {}), ...(ctx.flags.personal ? { personal: true } : {}) };
  const p = await h.call(ctx, 'project.create', args);
  if (ctx.json) { ctx.emit({ project: { id: p.id, title: p.title, folder: p.folder, personal: !!p.personal, dir: p.dir, root: p.rootId } }); return h.EXIT.ok; }
  ctx.line(`Made ${p.title} (${p.id}) in ${h.display(p.folder)}. Add items with: faustian item add <title>`);
  return h.EXIT.ok;
}

/** The items `item add` creates: its words as one title with the flags, or a JSON list on standard input. */
async function newItems(ctx, h) {
  const words = ctx.rest.slice(1);
  if (words.length === 1 && words[0] === '-') {
    let list;
    try { list = JSON.parse(await readStdin()); } catch (err) { throw h.usageError(`the items are not JSON: ${err.message}`); }
    if (!Array.isArray(list)) { list = [list]; }
    if (!list.length || list.some((x) => !x || typeof x.title !== 'string')) { throw h.usageError('each item needs a title: [{"title": "...", "children": [...]}]'); }
    return list;
  }
  const title = words.join(' ').trim();
  if (!title) { throw h.usageError('faustian item add <title> [--parent I] [--description D] [--criteria T]...'); }
  if (ctx.flags.size && !['S', 'M', 'L'].includes(ctx.flags.size.toUpperCase())) { throw h.usageError('--size takes S, M or L'); }
  return [{ title, ...(ctx.flags.description ? { description: ctx.flags.description } : {}), ...(ctx.flags.criteria ? { criteria: ctx.flags.criteria } : {}), ...(ctx.flags.size ? { size: ctx.flags.size.toUpperCase() } : {}) }];
}

async function cmdItem(ctx, h) {
  const [sub, handle] = ctx.rest;
  if (!ITEM[sub]) { throw h.usageError(`item takes ${Object.keys(ITEM).join(', ')}; see faustian help item`); }
  if (!handle) { throw h.usageError(`faustian item ${sub} ${ITEM[sub].trim().split(/\s{2,}/)[0]}`); }
  if (sub === 'reopen' && !ctx.flags.comment) { throw h.usageError('reopen needs --comment: what must change'); }
  if (sub === 'answer' && ctx.rest.length < 3) { throw h.usageError('faustian item answer <item> <text>'); }
  if (!['add', 'answer'].includes(sub) && ctx.rest.length > 2) { throw h.usageError(`item ${sub} takes one item, not ${ctx.rest.slice(1).map((x) => JSON.stringify(x)).join(' ')}`); }
  const adding = sub === 'add' ? await newItems(ctx, h) : null;
  await h.hubOnly(ctx);
  const project = await projectArg(ctx, h, ctx.flags.project);
  const base = project ? { project } : {};
  const { c } = ctx;
  switch (sub) {
    case 'show': {
      const it = await h.call(ctx, 'item.get', { ...base, item: handle });
      if (ctx.json) { ctx.emit({ item: it }); return h.EXIT.ok; }
      ctx.line(`${it.number ? c.dim(it.number + ' ') : ''}${c.bold(it.title)}  ${it.status}${it.draft ? c.dim('  draft') : ''}${(it.flags || []).length ? c.dim(`  [${it.flags.join(', ')}]`) : ''}  ${c.dim(it.id)}`);
      if (it.description) { ctx.line(`\n${it.description}`); }
      if ((it.criteria || []).length) { ctx.line(`\n${c.dim('Acceptance criteria:')}`); for (const k of it.criteria) { ctx.line(`  ${k.done ? c.green('✓') : '·'} ${k.text}`); } }
      if (it.result) { ctx.line(`\n${c.dim('Result:')}\n${it.result}`); }
      if (it.pr) { ctx.line(`${c.dim('PR:')} ${it.pr}`); }
      if (it.branch) { ctx.line(`${c.dim('Branch:')} ${it.branch}`); }
      if ((it.children || []).length) { ctx.line(`\n${c.dim('Items:')}`); for (const k of it.children) { ctx.line(`  ${c.dim(k.number || '')} ${k.title}  ${k.status}`); } }
      if ((it.blocked || []).length) { ctx.line(c.yellow(`\nWaiting for: ${it.blocked.map((b) => b.title || b).join(', ')}`)); }
      return h.EXIT.ok;
    }
    case 'add': {
      // `handle` is the first word of the title; the parent is --parent (the goal by default).
      const r = await h.call(ctx, 'items.create', { ...base, items: adding, ...(ctx.flags.parent ? { parent: ctx.flags.parent } : {}), ...(ctx.flags.draft ? { draft: true } : {}) });
      if (ctx.json) { ctx.emit({ items: r.items || [] }); return h.EXIT.ok; }
      const flat = (list, out = []) => { for (const x of list || []) { out.push(x); flat(x.children, out); } return out; };
      for (const x of flat(r.items)) { ctx.line(`Added ${x.number ? `${x.number} ` : ''}${x.title} (${x.id})`); }
      return h.EXIT.ok;
    }
    case 'start': {
      let account;
      if (ctx.flags.account) {
        const list = await h.call(ctx, 'accounts.list');
        account = h.resolveAccount(list, ctx.flags.account).id;
      }
      const r = await h.call(ctx, 'item.start', { ...base, item: handle, ...(account ? { account } : {}), ...(ctx.flags.main ? { folder: 'main' } : {}) }, { timeout: 120000 });
      if (ctx.json) { ctx.emit({ project: r.project, item: r.item, branch: r.branch || '', chat: r.chat || '' }); return h.EXIT.ok; }
      ctx.line(`Started ${handle}${r.branch ? ` on ${r.branch}` : ''}${r.chat ? ` (chat ${r.chat})` : ''}.`);
      return h.EXIT.ok;
    }
    case 'continue': {
      const r = await h.call(ctx, 'item.continue', { ...base, item: handle }, { timeout: 120000 });
      if (ctx.json) { ctx.emit({ project: r.project, item: r.item, branch: r.branch || '', chat: r.chat || '' }); return h.EXIT.ok; }
      ctx.line(`Continued ${handle}${r.chat ? ` (chat ${r.chat})` : ''}.`);
      return h.EXIT.ok;
    }
    case 'accept': case 'reopen': case 'drop': {
      const r = await h.call(ctx, `item.${sub}`, { ...base, item: handle, ...(ctx.flags.comment ? { comment: ctx.flags.comment } : {}) });
      const it = r && r.item && typeof r.item === 'object' ? r.item : r;
      if (ctx.json) { ctx.emit({ item: handle, status: (it && it.status) || { accept: 'accepted', reopen: 'reopened', drop: 'dropped' }[sub], result: r === undefined ? null : r }); return h.EXIT.ok; }
      ctx.line(`${(it && it.title) || handle}: ${(it && it.status) || { accept: 'accepted', reopen: 'reopened', drop: 'dropped' }[sub]}.`);
      return h.EXIT.ok;
    }
    case 'answer': {
      const r = await h.call(ctx, 'item.answer', { ...base, item: handle, answer: ctx.rest.slice(2).join(' ') });
      if (ctx.json) { ctx.emit({ item: handle, answered: true, result: r === undefined ? null : r }); return h.EXIT.ok; }
      ctx.line(`Answered ${handle}.`);
      return h.EXIT.ok;
    }
    default: return h.EXIT.usage;
  }
}

module.exports = { cmdProject, cmdItems, cmdItem, PROJECT, PROJECT_FLAGS, ITEM, ITEM_FLAGS, treeLines };
