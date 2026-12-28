// What v2's `model.may` answers (extension/workitems/model.js): who may do what to which item,
// for every caller, action and item of a small tree, with the settings off and on. faustiand's
// `projects::model::may` must answer the same (its test reads may-golden.json). Run it with a v2
// checkout's extension folder:
//
//   FAUSTIAN_V2=<v2>/extension node crates/faustiand/tests/fixtures/projects/may/may-golden.js [--check]
//
// It writes may-golden.json beside it; --check fails when v2 now answers otherwise.
'use strict';
const fs = require('fs');
const path = require('path');

const v2 = process.env.FAUSTIAN_V2;
if (!v2) { console.error('set FAUSTIAN_V2 to a v2 checkout\'s extension folder'); process.exit(2); }
const model = require(path.join(path.resolve(v2), 'workitems', 'model.js'));

// The goal g0; the agent's item w1 under it, with children c1 (todo), c2 (a todo draft), c3
// (running) and c1's child d1 (a todo draft); o1, an item beside w1, and o2, a todo draft beside
// it.
const tree = [
  { id: 'g0', parent: null, status: 'todo', draft: false },
  { id: 'w1', parent: 'g0', status: 'running', draft: false },
  { id: 'c1', parent: 'w1', status: 'todo', draft: false },
  { id: 'c2', parent: 'w1', status: 'todo', draft: true },
  { id: 'c3', parent: 'w1', status: 'running', draft: false },
  { id: 'd1', parent: 'c1', status: 'todo', draft: true },
  { id: 'o1', parent: 'g0', status: 'todo', draft: false },
  { id: 'o2', parent: 'g0', status: 'todo', draft: true },
];
const callers = [
  { kind: 'user' },
  { kind: 'phone' },
  { kind: 'agent' },
  { kind: 'agent', item: 'w1' },
  { kind: 'agent', item: 'w1', role: 'worker' },
  { kind: 'agent', item: 'w1', role: 'planner' },
  { kind: 'agent', item: 'w1', role: 'reviewer' },
  { kind: 'agent', item: 'w1', role: 'reviewer', mayAccept: true },
];
const actions = ['create', 'editAppend', 'edit', 'criteria', 'move', 'delete', 'flags', 'claim', 'attach', 'start', 'review',
  'status.running', 'status.done', 'status.toReview', 'status.accepted', 'status.reopened', 'status.todo', 'status.dropped',
  'createProject', 'other'];
const settings = [{}, { agentsMayClaim: true, agentsMayCreate: true }];

const items = new Map(tree.map((i) => [i.id, i]));
const cases = [];
for (let c = 0; c < callers.length; c++) {
  for (const action of actions) {
    for (const target of [null, ...tree.map((i) => i.id)]) {
      for (let s = 0; s < settings.length; s++) {
        const why = model.may(callers[c], action, target ? items.get(target) : null, { items, rootId: 'g0', settings: settings[s] });
        cases.push([c, action, target, s, why]);
      }
    }
  }
}
const text = JSON.stringify({ tree, root: 'g0', callers, settings, cases }, null, 0).replace(/\],\[/g, '],\n[') + '\n';
const out = path.join(__dirname, 'may-golden.json');
if (process.argv.includes('--check')) {
  if (fs.readFileSync(out, 'utf8') !== text) { console.error('may-golden.json is not what v2 says'); process.exit(1); }
  console.log('may-golden.json is what v2 says');
} else {
  fs.writeFileSync(out, text);
  console.log(`may-golden.json: ${cases.length} cases`);
}
