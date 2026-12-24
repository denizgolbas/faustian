'use strict';
// The test items of 7yk7kf. Their expected results are kept in schema/hub/item-run.cases.json
// (the golden file); the JS hub and the Rust crate must both reproduce it.

const accounts = [
  { id: 'claude-altay-ea-claude', label: 'Altay EA Claude', tool: 'claude', group: 'Faustian' },
  { id: 'claude-ravenbord', label: 'ravenbord', tool: 'claude', group: 'Faustian' },
  { id: 'claude-full', label: 'Full Claude', tool: 'claude', group: 'Faustian', limitFull: true, resetsAt: '2026-12-24T18:00:00Z' },
  { id: 'deepseek-retrocket', label: 'retrocket', tool: 'deepseek', group: 'Faustian' },
  { id: 'claude-orbitmice', label: 'Orbitmice Claude', tool: 'claude', group: 'Orbitmice' },
  { id: 'deepseek-orbitmice', label: 'Orbitmice DeepSeek', tool: 'deepseek', group: 'Orbitmice' },
];
const project = { group: 'Faustian', defaults: { account: 'claude-altay-ea-claude' } };
const base = { project, accounts };

const cases = [
  { name: 'RUN-1 item fields go to start_agent', kind: 'start', input: { ...base, item: { id: 't1', model: 'opus', effort: 'high', mode: 'auto', account: 'claude-ravenbord' } } },
  { name: 'RUN-1 v2 keeps the fields in extra', kind: 'start', input: { ...base, item: { id: 't2', extra: { model: 'opus', effort: 'high', mode: 'auto', account: 'claude-ravenbord' } } } },
  { name: 'RUN-1 no fields: project default', kind: 'start', input: { ...base, item: { id: 't3' } } },
  { name: 'RUN-1 no fields, no project account: refused', kind: 'start', input: { accounts, project: { group: 'Faustian' }, item: { id: 't4' } } },
  { name: 'RUN-1 the account the item last used', kind: 'start', input: { ...base, lastAccount: 'claude-ravenbord', item: { id: 't5' } } },
  { name: 'RUN-1 an explicit account wins over the item', kind: 'start', input: { ...base, args: { account: 'claude-altay-ea-claude' }, item: { id: 't6', account: 'claude-ravenbord', model: 'sonnet' } } },
  { name: 'RUN-1 account by label', kind: 'start', input: { ...base, item: { id: 't7', account: 'ravenbord' } } },
  { name: 'RUN-1 full Claude model id', kind: 'start', input: { ...base, item: { id: 't8', model: 'claude-opus-5-5', effort: 'max' } } },
  { name: 'RUN-1 DeepSeek item', kind: 'start', input: { ...base, item: { id: 't9', tool: 'deepseek', model: 'opencode/deepseek-v4.1-flash-free', effort: 'default', mode: 'plan', account: 'deepseek-retrocket' } } },
  { name: 'RUN-2 review uses reviewModel and reviewAccount', kind: 'review', input: { ...base, item: { id: 'r1', model: 'sonnet', account: 'claude-altay-ea-claude', effort: 'high', mode: 'auto', reviewModel: 'opus', reviewAccount: 'claude-ravenbord' } } },
  { name: 'RUN-2 review of a DeepSeek item by a Claude account', kind: 'review', input: { ...base, item: { id: 'r2', tool: 'deepseek', account: 'deepseek-retrocket', reviewModel: 'opus', reviewAccount: 'claude-ravenbord' } } },
  { name: 'RUN-2 review without reviewAccount: refused', kind: 'review', input: { ...base, item: { id: 'r3', reviewModel: 'opus' } } },
  { name: 'RUN-2 reviewer same as writer: warned', kind: 'review', input: { ...base, item: { id: 'r4', model: 'opus', account: 'claude-ravenbord', reviewModel: 'opus', reviewAccount: 'claude-ravenbord' } } },
  { name: 'RUN-3 DeepSeek item with model opus and effort xhigh', kind: 'start', input: { ...base, item: { id: 'd1', tool: 'deepseek', model: 'opus', effort: 'xhigh', account: 'deepseek-retrocket' } } },
  { name: 'RUN-3 account of the Orbitmice group', kind: 'start', input: { ...base, item: { id: 'd2', account: 'claude-orbitmice' } } },
  { name: 'RUN-3 all at once: DeepSeek, opus, xhigh, Orbitmice', kind: 'start', input: { ...base, item: { id: 'd3', tool: 'deepseek', model: 'opus', effort: 'xhigh', account: 'deepseek-orbitmice' } } },
  { name: 'RUN-3 Claude account for a DeepSeek item', kind: 'start', input: { ...base, item: { id: 'd4', tool: 'deepseek', account: 'claude-ravenbord' } } },
  { name: 'RUN-3 mode that does not fit the tool', kind: 'start', input: { ...base, item: { id: 'd5', tool: 'deepseek', mode: 'auto', account: 'deepseek-retrocket' } } },
  { name: 'RUN-3 unknown tool', kind: 'start', input: { ...base, item: { id: 'd6', tool: 'codex' } } },
  { name: 'RUN-3 unknown account', kind: 'start', input: { ...base, item: { id: 'd7', account: 'nobody' } } },
  { name: 'RUN-3 bypassPermissions: default mode and a warning', kind: 'start', input: { ...base, item: { id: 'b1', model: 'opus', mode: 'bypassPermissions' } } },
  { name: 'RUN-3 bypassPermissions on DeepSeek: build', kind: 'start', input: { ...base, item: { id: 'b2', tool: 'deepseek', mode: 'bypassPermissions', account: 'deepseek-retrocket' } } },
  { name: 'RUN-3 bypassPermissions as project default is not used', kind: 'start', input: { accounts, project: { group: 'Faustian', defaults: { account: 'claude-ravenbord', mode: 'bypassPermissions' } }, item: { id: 'b3' } } },
  { name: 'Limit full: refused, no other account', kind: 'start', input: { ...base, item: { id: 'l1', account: 'claude-full', model: 'opus' } } },
];

module.exports = { accounts, project, cases };
