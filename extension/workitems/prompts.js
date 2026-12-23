// The first messages Faustian gives the agents of a project: a worker starting an item, a planner
// breaking an item down, a reviewer checking an item. Written for the agent, in English, as the other
// notes to agents are. Kept under a limit; long parts are cut from the middle, as transcriptOf does.

const DEFAULT_LIMIT = 12000;

/** `text` cut to `max` characters by taking out its middle. */
function cutMiddle(text, max) {
  const s = String(text || '');
  if (s.length <= max) { return s; }
  const keep = Math.max(0, max - 20);
  return `${s.slice(0, Math.ceil(keep / 2))}\n[…]\n${s.slice(s.length - Math.floor(keep / 2))}`;
}

const numbered = (criteria) => criteria.map((c, i) => `${i + 1}. ${c.text}`).join('\n');

const WORKER_PROTOCOL = [
  'How to report: if you have the `faustian` MCP tools (set_status, attach_result, request_review, ask_user, set_flags), use them.',
  'Otherwise end your reply with lines like these, each on its own line at the very end:',
  '`ITEM: done: <a one-line summary of what you did>` when the item is finished,',
  '`ITEM: review: <a note for the reviewer>` to ask for a review,',
  '`ITEM: ask: <your question>` when you need the user to decide something,',
  '`ITEM: flag: +risky -needs-design` to add or remove flags.',
].join('\n');

/**
 * The context a worker gets when it starts an item.
 * @param {{project: object, item: object, ancestors: object[], deps: object[], siblings: object[], number: string, branch: string, worktree: string, limit?: number}} c
 */
function workerPrompt(c) {
  const limit = c.limit || DEFAULT_LIMIT;
  const head = [
    `You are working on item ${c.number} "${c.item.title}" of the project "${c.project.title}", which Faustian keeps as a tree of work items.`,
    c.branch ? `You are in your own git worktree ${c.worktree}, on the branch ${c.branch}. Commit your work on this branch. Do not edit anything under .faustian/project/: Faustian keeps the project there and reads your item through its tools.` : 'Do not edit anything under .faustian/project/: Faustian keeps the project there.',
  ].join('\n');
  const item = [
    '## Your item',
    c.item.description || '(no description)',
    c.item.criteria.length ? `\n## Acceptance criteria\n${numbered(c.item.criteria)}` : '',
  ].join('\n');
  const chain = c.ancestors.length ? `## Where it belongs\n${c.ancestors.map((a) => `- ${a.number ? `${a.number} ` : ''}${a.title}${a.description ? `: ${cutMiddle(a.description, 600)}` : ''}`).join('\n')}` : '';
  const results = (list, title) => (list.length ? `## ${title}\n${list.map((x) => `- ${x.number} ${x.title} (${x.status})${x.result ? `: ${cutMiddle(x.result, 800)}` : ''}`).join('\n')}` : '');
  const tail = WORKER_PROTOCOL;
  // The item itself and how to report always fit; ancestors and results share what is left.
  const fixed = [head, item, tail].join('\n\n');
  const middle = [chain, results(c.deps, 'Results of the items this one depends on'), results(c.siblings, 'Done or accepted items beside this one')].filter(Boolean).join('\n\n');
  const room = Math.max(0, limit - fixed.length - 8);
  return [head, item, middle ? cutMiddle(middle, room) : '', tail].filter(Boolean).join('\n\n').slice(0, limit);
}

/** The planner's first message: the goal, where the item sits, how to size items, how to answer. */
function plannerPrompt(c) {
  const limit = c.limit || DEFAULT_LIMIT;
  const existing = c.children.length ? `## Items already under it\n${c.children.map((x) => `- ${x.number} ${x.title} (${x.status})`).join('\n')}` : '';
  const chain = c.ancestors.length ? `## Where it belongs\n${c.ancestors.map((a) => `- ${a.title}`).join('\n')}` : '';
  const text = [
    `You are planning ${c.isRoot ? 'the project' : 'an item of the project'} "${c.project.title}". Break ${c.isRoot ? 'its goal' : 'the item'} below into a tree of work items. Do not change any files.`,
    `## ${c.isRoot ? 'Goal' : `Item ${c.number}`}: ${c.item.title}\n${c.item.description || '(no description)'}${c.item.criteria.length ? `\n\nAcceptance criteria:\n${numbered(c.item.criteria)}` : ''}`,
    chain,
    existing,
    [
      '## How to size items',
      '- A leaf is work for one agent chat, roughly an hour or two.',
      '- At most four levels under the item.',
      '- Every leaf has acceptance criteria that can be checked.',
      '- Dependencies only where order matters.',
      '- Give each leaf a size: S (under an hour), M (an hour or two) or L (more; consider splitting it).',
    ].join('\n'),
    [
      '## How to answer',
      'If you have the `faustian` MCP tools, use create_items. Otherwise end your reply with one fenced block like this (two spaces per level):',
      '```faustian-items',
      '- Login page',
      '  Email and password sign-in on the web app.',
      '  - [ ] Signing in with a valid account lands on the dashboard.',
      '  size: M',
      '  after: Auth API',
      '  - Form validation',
      '    - [ ] A wrong password shows an error under the field.',
      '- Auth API',
      '  - [ ] The API returns a session token.',
      '```',
      'Your items arrive as drafts. The user edits them and accepts the plan; when the user asks you to change the plan, answer with the whole block again.',
      'When you must ask the user to choose before planning further, end your reply with a block like this, one question per line, its options after `|`:',
      '```faustian-choices',
      '1. How do customers pay by card? | POS device | Payment link | Both',
      '```',
    ].join('\n'),
  ].filter(Boolean).join('\n\n');
  return cutMiddle(text, limit);
}

/** The reviewer's first message: the criteria, the agent's claims and summary, the files changed. */
function reviewerPrompt(c) {
  const limit = c.limit || DEFAULT_LIMIT;
  const claims = (c.claims || []);
  const crit = c.item.criteria.map((x, i) => {
    const claim = claims[i];
    return `${i + 1}. ${x.text}${claim ? ` (the agent says: ${claim.met ? 'met' : 'not met'}${claim.evidence ? `, ${claim.evidence}` : ''})` : ''}`;
  }).join('\n');
  const text = [
    `You are reviewing item ${c.number} "${c.item.title}" of the project "${c.project.title}". Another agent did the work${c.branch ? ` on the branch ${c.branch}, compared with ${c.base}` : ''}. You are in its worktree; read the code and run what helps, but do not change files.`,
    `## The item\n${c.item.description || '(no description)'}`,
    crit ? `## Acceptance criteria\n${crit}` : '',
    c.item.result ? `## The agent's summary\n${cutMiddle(c.item.result, 3000)}` : '',
    c.files && c.files.length ? `## Files changed\n${c.files.slice(0, 200).map((f) => `${f.status} ${f.path}`).join('\n')}` : '',
    [
      '## How to answer',
      'If you have the `faustian` MCP tools, use submit_review. Otherwise end your reply with lines like these:',
      '`ITEM: finding: high src/login.js:42 The error is shown as a toast, not under the field.` (severity: high, medium or low)',
      '`ITEM: verdict: accept` or `ITEM: verdict: reopen: <what must change>`',
      c.mayAccept ? 'Your verdict is applied.' : 'Your verdict is a recommendation; the user decides.',
    ].join('\n'),
  ].filter(Boolean).join('\n\n');
  return cutMiddle(text, limit);
}

module.exports = { workerPrompt, plannerPrompt, reviewerPrompt, cutMiddle, DEFAULT_LIMIT };
