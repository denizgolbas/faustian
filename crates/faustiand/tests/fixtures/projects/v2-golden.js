// The answers v2's own projects service gives on this fixture, which faustiand must give too
// (crates/faustiand/tests/projects.rs). Run it with a v2 checkout's extension folder:
//
//   FAUSTIAN_V2=<v2>/extension node crates/faustiand/tests/fixtures/projects/v2-golden.js [--check]
//
// It copies the fixture to a temporary folder (the service writes runtime.json as it loads), asks
// each case and writes v2-golden.json beside this file; --check fails when the file differs. A
// case that names a `file` (an item id) records that item's file after the call too, its
// `updated:` line as @NOW@ (the cases run in order, on the same files).
'use strict';
const fs = require('fs');
const os = require('os');
const path = require('path');

const here = __dirname;
const v2 = process.env.FAUSTIAN_V2;
if (!v2) { console.error('set FAUSTIAN_V2 to a v2 checkout\'s extension folder'); process.exit(2); }
const { ProjectsService } = require(path.join(path.resolve(v2), 'workitems', 'service.js'));
const cases = require('./cases.json');

function copy(from, to) {
  fs.mkdirSync(to, { recursive: true });
  for (const e of fs.readdirSync(from, { withFileTypes: true })) {
    const a = path.join(from, e.name);
    const b = path.join(to, e.name);
    if (e.isDirectory()) { copy(a, b); } else { fs.copyFileSync(a, b); }
  }
}

/** Item lists in id order (v2 keeps them in the order the folder lists them), paths as @ROOT@. */
function normal(v, root) {
  const text = JSON.stringify(v).split(JSON.stringify(root).slice(1, -1)).join('@ROOT@');
  const out = JSON.parse(text);
  const sortItems = (x) => {
    if (Array.isArray(x)) { x.forEach(sortItems); return; }
    if (!x || typeof x !== 'object') { return; }
    for (const k of Object.keys(x)) { sortItems(x[k]); }
    if (Array.isArray(x.items) && x.items.every((i) => i && typeof i.id === 'string')) { x.items.sort((a, b) => (a.id < b.id ? -1 : 1)); }
  };
  sortItems(out);
  return out;
}

(async () => {
  const root = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'dvvkc0-')));
  copy(path.join(here, 'home'), path.join(root, 'home'));
  copy(path.join(here, 'repo'), path.join(root, 'repo'));
  for (const id of fs.readdirSync(path.join(root, 'home', '.faustian', 'projects'))) {
    const f = path.join(root, 'home', '.faustian', 'projects', id, 'runtime.json');
    fs.writeFileSync(f, fs.readFileSync(f, 'utf8').split('@REPO@').join(path.join(root, 'repo')));
  }
  const svc = new ProjectsService({ home: path.join(root, 'home'), pollMs: 0 });
  const out = [];
  try {
    for (const c of cases) {
      const args = JSON.parse(JSON.stringify(c.args).split('@REPO@').join(path.join(root, 'repo')));
      const r = await svc.run({ kind: 'user' }, c.op, args);
      const file = c.file
        ? { file: c.file, text: fs.readFileSync(path.join(root, 'repo', '.faustian', 'project', 'items', `${c.file}.md`), 'utf8').replace(/^updated: .*$/m, 'updated: @NOW@') }
        : {};
      out.push({ op: c.op, args: c.args, ...(r.ok ? { data: normal(r.data, root) } : { error: r.error }), ...file });
    }
  } finally {
    svc.close();
    fs.rmSync(root, { recursive: true, force: true });
  }
  const text = JSON.stringify(out, null, 2) + '\n';
  const file = path.join(here, 'v2-golden.json');
  if (process.argv.includes('--check')) {
    if (fs.readFileSync(file, 'utf8') !== text) { console.error('v2-golden.json differs from what v2 answers'); process.exit(1); }
    console.log('v2-golden.json is what v2 answers');
  } else {
    fs.writeFileSync(file, text);
    console.log(`wrote ${out.length} cases`);
  }
})();
