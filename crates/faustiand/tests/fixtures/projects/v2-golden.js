// The answers v2's own projects service gives on this fixture and on tree/ (v2's roll-up test's
// tree, as files), and the context a worker starts with for prompts-cases.json (prompts.json),
// which faustiand must give too (crates/faustiand/tests/projects.rs). Run it with a v2
// checkout's extension folder:
//
//   FAUSTIAN_V2=<v2>/extension node crates/faustiand/tests/fixtures/projects/v2-golden.js [--check]
//
// It copies each set to a temporary folder (the service writes runtime.json as it loads), asks
// its cases.json and writes v2-golden.json beside it; --check fails when one differs. A
// case that names a `file` (an item id, or a list of them) records those files after the call
// too, their `updated:` line as @NOW@ (the cases run in order, on the same files). An item a case makes has
// a random id: each is @ID1@, @ID2@, ... in the order the answers first give them, and a case
// with `files` records the files it made (their `created:` line as @NOW@ too). A case with `as`
// is asked by the agent of that chat (`session`: its session id, which v2 knows it by; `chat`:
// its key, which v3 does), not the user. A `turn.end` case is no op: that chat's turn ended with
// the reply `args.reply`, taken as v2's window takes it (`turnEnded`).
'use strict';
const fs = require('fs');
const os = require('os');
const path = require('path');

const here = __dirname;
const v2 = process.env.FAUSTIAN_V2;
if (!v2) { console.error('set FAUSTIAN_V2 to a v2 checkout\'s extension folder'); process.exit(2); }
const { ProjectsService } = require(path.join(path.resolve(v2), 'workitems', 'service.js'));

function copy(from, to) {
  fs.mkdirSync(to, { recursive: true });
  for (const e of fs.readdirSync(from, { withFileTypes: true })) {
    const a = path.join(from, e.name);
    const b = path.join(to, e.name);
    if (e.isDirectory()) { copy(a, b); } else { fs.copyFileSync(a, b); }
  }
}

/**
 * Item lists in id order (v2 keeps them in the order the folder lists them), paths as @ROOT@,
 * an `updated` from this run (`since` or later) as @NOW@; a batch made or changed keeps its order
 * (`made`: some of its ids are random).
 */
function normal(v, root, made, since) {
  const text = JSON.stringify(v).split(JSON.stringify(root).slice(1, -1)).join('@ROOT@');
  const out = JSON.parse(text);
  const sortItems = (x) => {
    if (Array.isArray(x)) { x.forEach(sortItems); return; }
    if (!x || typeof x !== 'object') { return; }
    for (const k of Object.keys(x)) { sortItems(x[k]); }
    // An item written or made in this run, or a version kept: when is another moment each time.
    for (const k of ['updated', 'created', 'at']) { if (typeof x[k] === 'string' && x[k] >= since) { x[k] = '@NOW@'; } }
    if (!made && Array.isArray(x.items) && x.items.every((i) => i && typeof i.id === 'string')) { x.items.sort((a, b) => (a.id < b.id ? -1 : 1)); }
  };
  sortItems(out);
  return out;
}

/**
 * A `turn.end` case: the end of the turn of the chat `as` names, whose agent's reply is
 * `args.reply`, as v2's window takes it (window.js's `turnEnded`, its `ITEM:` lines, for a chat
 * bound to an item; v2's own code, with its words for the notices in English): the notices the
 * chat is told, as `said`.
 */
async function turnEnded(svc, as, reply, made) {
  const protocol = require(path.join(path.resolve(v2), 'workitems', 'protocol.js'));
  const user = { kind: 'user' };
  // window.js's `bindingOf`: the first item whose runtime has the chat's session.
  let b = null;
  for (const p of (await svc.run(user, 'project.list', {})).data) {
    const snap = (await svc.run(user, 'project.snapshot', { project: p.id })).data;
    for (const it of snap.items) {
      const chat = (it.runtime && it.runtime.chats || []).find((c) => c.sessionId === as.session);
      if (chat && !b) { b = { p, it, chat, items: snap.items }; }
    }
  }
  const said = [];
  // i18n.js's wiProtocolProblem and wiProtocolRefused, in English.
  const notice = (text) => said.push(text);
  if (!b) { return said; }
  const call = async (op, args) => svc.run({ kind: 'agent', sessionId: as.session }, op, args);
  const base = { project: b.p.id, item: b.it.id };
  if (b.chat.role === 'planner') {
    const block = protocol.itemsBlock(reply);
    if (!block) { return said; }
    if (block.items.length) {
      // The window's discard is the user's; its items.create the planner's, past no limit
      // (no one here to ask).
      if (b.items.some((i) => i.draft && i.parent === b.it.id)) { await svc.run(user, 'plan.discard', base); }
      const r = await call('items.create', { ...base, parent: b.it.id, items: block.items });
      const count = (list) => list.reduce((n, x) => n + 1 + count(x.children || []), 0);
      // i18n.js's wiDraftsMade, in English.
      notice(r.ok ? `${count(block.items)} draft items were added to the project. Accept the plan in the Projects view.` : `Work item: ${r.error}`);
      if (r.ok) { const walk = (list) => { for (const x of list) { made.push(x.id); walk(x.children || []); } }; walk(r.data.items); }
    }
    for (const problem of block.problems) { notice(`Work item: not read: ${problem}`); }
    return said;
  }
  const { actions, problems } = protocol.itemLines(reply);
  for (const problem of problems) { notice(`Work item: not read: ${problem}`); }
  const findings = [];
  let verdict = null;
  for (const a of actions) {
    let r = { ok: true };
    if (a.kind === 'done') { r = await call('item.setStatus', { ...base, status: 'done', summary: a.text }); }
    else if (a.kind === 'review') { r = await call('item.requestReview', { ...base, note: a.text }); }
    else if (a.kind === 'ask') { r = await call('item.ask', { ...base, question: a.text }); }
    else if (a.kind === 'flag') { r = await call('item.flags', { ...base, add: a.add, remove: a.remove }); }
    else if (a.kind === 'finding') { findings.push({ severity: a.severity, file: a.file, line: a.line, text: a.text }); }
    else if (a.kind === 'verdict') { verdict = a; }
    if (!r.ok) { notice(`Work item: ${r.error}`); }
  }
  // i18n.js's wiVerdictApplied (with wiStatus), wiVerdictRecommended and wiFindingsLogged.
  if (findings.length || verdict) {
    const r = await call('review.submit', { ...base, findings, verdict: verdict ? verdict.verdict : undefined, comment: verdict ? verdict.comment : undefined });
    const word = { accepted: 'Accepted', reopened: 'Reopened' };
    if (!r.ok) { notice(`Work item: ${r.error}`); }
    else { notice(r.data.applied ? `Review applied: ${word[r.data.status] || r.data.status}.` : r.data.recommendation ? `Review recorded; the verdict "${r.data.recommendation}" is a recommendation for the user.` : `${findings.length} findings recorded.`); }
  }
  if (b.chat.role === 'worker' && b.it.status === 'reopened' && !actions.some((a) => a.kind === 'done' || a.kind === 'review')) {
    await call('item.setStatus', { ...base, status: 'running' });
  }
  return said;
}

/** A path as it goes inside a JSON string: Windows' backslashes escaped. */
const inJson = (p) => JSON.stringify(p).slice(1, -1);

/** One set: `home` and `repo` under `dir`, its cases.json asked in order, v2-golden.json beside. */
async function answer(dir) {
  const cases = require(path.join(dir, 'cases.json'));
  const root = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'dvvkc0-')));
  const since = new Date().toISOString().replace(/\.\d+Z$/, 'Z');
  copy(path.join(dir, 'home'), path.join(root, 'home'));
  copy(path.join(dir, 'repo'), path.join(root, 'repo'));
  for (const id of fs.readdirSync(path.join(root, 'home', '.faustian', 'projects'))) {
    const f = path.join(root, 'home', '.faustian', 'projects', id, 'runtime.json');
    fs.writeFileSync(f, fs.readFileSync(f, 'utf8').split('@REPO@').join(inJson(path.join(root, 'repo'))));
  }
  const svc = new ProjectsService({ home: path.join(root, 'home'), pollMs: 0 });
  const out = [];
  const fresh = new Map();
  const hide = (t) => { for (const [id, k] of fresh) { t = t.split(id).join(k); } return t; };
  try {
    for (const c of cases) {
      const args = JSON.parse(JSON.stringify(c.args).split('@REPO@').join(inJson(path.join(root, 'repo'))));
      // Where v3 differs from v2 on purpose (`v3: {why, before}`): v2's own ops doing by hand,
      // just before the case's op, what v3 does in it, so v2's answers are v3's.
      // They are not changes of their own in v3: each project's count (`seq`) is set back.
      const seqs = new Map([...svc.projects].map(([id, p]) => [id, p.seq]));
      for (const b of (c.v3 && c.v3.before) || []) {
        const done = await svc.run({ kind: 'user' }, b.op, b.args);
        if (!done.ok) { throw new Error(`v3.before ${b.op}: ${done.error}`); }
      }
      if (c.v3 && c.v3.before) { for (const [id, seq] of seqs) { svc.projects.get(id).seq = seq; } }
      const planned = [];
      const r = c.op === 'turn.end'
        ? { ok: true, data: { said: await turnEnded(svc, c.as, args.reply, planned) } }
        : await svc.run(c.as ? { kind: 'agent', sessionId: c.as.session } : { kind: 'user' }, c.op, args);
      const real = (id) => [...fresh].find(([, k]) => k === id)?.[0] || id;
      const itemFile = (id) => {
        const text = fs.readFileSync(path.join(root, 'repo', '.faustian', 'project', 'items', `${real(id)}.md`), 'utf8').replace(/^updated: .*$/m, 'updated: @NOW@');
        return real(id) === id ? text : text.replace(/^created: .*$/m, 'created: @NOW@');
      };
      const made = [...planned];
      for (const id of made) { if (!fresh.has(id)) { fresh.set(id, `@ID${fresh.size + 1}@`); } }
      if (r.ok && c.op === 'items.create') {
        const walk = (list) => { for (const x of list) { made.push(x.id); walk(x.children || []); } };
        walk(r.data.items);
        for (const id of made) { if (!fresh.has(id)) { fresh.set(id, `@ID${fresh.size + 1}@`); } }
      }
      // A project made: its id, then its goal's.
      if (r.ok && c.op === 'project.create' && !r.data.restored) {
        for (const id of [r.data.id, r.data.rootId]) { if (!fresh.has(id)) { fresh.set(id, `@ID${fresh.size + 1}@`); } }
      }
      // The files a case names by their path under the scratch folder, after the call.
      const saved = !c.paths ? {} : { saved: c.paths.map((p) => {
        let at = p;
        for (const [id, k] of fresh) { at = at.split(k).join(id); }
        const text = fs.readFileSync(path.join(root, ...at.split('/')), 'utf8')
          .replace(/^(updated|created): .*$/gm, '$1: @NOW@').replace(/"at":"[^"]*"/g, '"at":"@NOW@"')
          // A question's moment in a runtime file, in ms.
          .replace(/"at": \d+/g, '"at": "@NOW@"');
        return hide(text.split(inJson(root)).join('@ROOT@').split(root).join('@ROOT@'));
      }) };
      const file = !c.file ? {} : Array.isArray(c.file)
        ? { file: c.file, text: c.file.map((id) => hide(itemFile(id))) }
        : { file: c.file, text: hide(itemFile(c.file)) };
      const files = c.files ? { texts: made.map((id) => hide(itemFile(fresh.get(id)))) } : {};
      out.push({ op: c.op, ...(c.as ? { as: c.as } : {}), args: c.args, ...(c.v3 ? { v3: c.v3 } : {}), ...(r.ok ? { data: JSON.parse(hide(JSON.stringify(normal(r.data, root, ['items.create', 'items.update'].includes(c.op), since)))) } : { error: r.error }), ...file, ...files, ...(c.paths ? { paths: c.paths } : {}), ...saved });
    }
  } finally {
    svc.close();
    fs.rmSync(root, { recursive: true, force: true });
  }
  const text = JSON.stringify(out, null, 2) + '\n';
  const file = path.join(dir, 'v2-golden.json');
  const name = path.relative(here, file);
  if (process.argv.includes('--check')) {
    if (!fs.existsSync(file) || fs.readFileSync(file, 'utf8') !== text) { console.error(`${name} differs from what v2 answers`); process.exitCode = 1; return; }
    console.log(`${name} is what v2 answers`);
  } else {
    fs.writeFileSync(file, text);
    console.log(`${name}: wrote ${out.length} cases`);
  }
}

/**
 * The context a worker starts with (v2's workerPrompt) for each input of prompts-cases.json, in
 * prompts.json beside it: the first is v2's own context test's.
 */
function prompts() {
  const said = require(path.join(path.resolve(v2), 'workitems', 'prompts.js'));
  // Each input to the prompt its kind names: a worker's (no kind), a planner's, a reviewer's.
  const of = { worker: said.workerPrompt, planner: said.plannerPrompt, reviewer: said.reviewerPrompt };
  const inputs = require('./prompts-cases.json');
  const text = JSON.stringify(inputs.map((input) => ({ input, text: of[input.kind || 'worker'](input) })), null, 2) + '\n';
  const file = path.join(here, 'prompts.json');
  if (process.argv.includes('--check')) {
    if (!fs.existsSync(file) || fs.readFileSync(file, 'utf8') !== text) { console.error('prompts.json differs from what v2 says'); process.exitCode = 1; return; }
    console.log('prompts.json is what v2 says');
  } else {
    fs.writeFileSync(file, text);
    console.log(`prompts.json: wrote ${inputs.length} contexts`);
  }
}

(async () => {
  // The fixture, the tree of v2's roll-up test (tree/), projects made (create/), plans (plan/),
  // agents' items (agent/), the `ITEM:` lines of their replies (lines/).
  for (const dir of [here, path.join(here, 'tree'), path.join(here, 'create'), path.join(here, 'plan'), path.join(here, 'agent'), path.join(here, 'lines')]) { await answer(dir); }
  prompts();
})();
