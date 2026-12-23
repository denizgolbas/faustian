import { indexProject, projectOf } from '../model';
import { afterAccept, agentOfPart, cardOf, criteriaOf, diffOf, draftView, partState, rankOf, reviewNoteOf, stepNumber, stepsOf, waiting } from '../view';

type Spec = { id: string; parent?: string; order?: string; status?: string; blockedBy?: string[]; blocked?: string[]; draft?: boolean; criteria?: { text: string; done?: boolean }[]; progress?: any; runtime?: any; needsYou?: boolean; updated?: string; after?: string[] };
const project = (items: Spec[]) => indexProject(projectOf({
  id: 'p', title: 'Shop', rootId: 'r',
  items: [{ id: 'r', title: 'Shop', order: 'a', progress: null }, ...items.map((i, n) => ({ title: i.id.toUpperCase(), parent: 'r', order: i.order || String.fromCharCode(98 + n), status: 'todo', blockedBy: [], blocked: [], criteria: [], ...i }))],
})!);
const chat = (sessionId: string, live: string | null, started = 1, role = 'worker') => ({ sessionId, account: 'acc', nickname: sessionId, role, started, ended: null, live });

// Three steps in order: s1 accepted, s2 under way with three parts, s3 waiting for s2.
const shop = () => project([
  { id: 's1', status: 'accepted' },
  { id: 's2', blockedBy: ['s1'] },
  { id: 's3', blockedBy: ['s2'], blocked: ['s2'] },
  { id: 'a', parent: 's2', status: 'running', runtime: { account: 'acc', chats: [chat('x', 'running', 5)] } },
  { id: 'b', parent: 's2', status: 'running', needsYou: true, runtime: { account: 'acc', question: { text: 'Which?', at: 1 }, chats: [chat('y', 'running', 6)] } },
  { id: 'c', parent: 's2', status: 'toReview', updated: '2026-01-02', runtime: { account: 'acc', chats: [chat('z', 'idle', 7)] } },
]);

test('a card says the step, waits with a pill, and counts the agents at work', () => {
  const c = cardOf(shop());
  expect(c.where).toEqual({ kind: 'step', n: 2, total: 3, title: 'S2' });
  expect(c.pill).toEqual({ kind: 'review', n: 1 });
  expect(c.agents.map((a) => a.sessionId)).toEqual(['y', 'x']);
  expect(c.segs).toHaveLength(3);
  expect(c.segs[0]).toBe(1);
  expect(c.quiet).toBe(false);
  expect(rankOf(shop())).toBe(0);
});

test('a project with only a draft offers it; a finished one ranks last', () => {
  const draft = project([{ id: 'd1', draft: true }, { id: 'd2', draft: true }]);
  expect(cardOf(draft).draftOnly).toBe(true);
  expect(cardOf(draft).where).toEqual({ kind: 'draft', n: 2 });
  expect(cardOf(draft).pill).toEqual({ kind: 'draft', n: 2 });
  const done = project([{ id: 'x', status: 'accepted' }, { id: 'y', status: 'accepted' }]);
  expect(cardOf(done).where.kind).toBe('done');
  expect(cardOf(done).percent).toBe(100);
  expect(rankOf(done)).toBe(4);
  expect(rankOf(draft)).toBe(1);
});

test('steps in order: done before the first unfinished one, later after it', () => {
  const s = stepsOf(shop(), 'r');
  expect(s.mode).toBe('seq');
  expect(s.steps.map((x) => [x.it.id, x.kind])).toEqual([['s1', 'done'], ['s2', 'now'], ['s3', 'later']]);
  expect(stepsOf(shop(), 's2').mode).toBe('par');
});

test('what each part is doing, and what waits for you under a step', () => {
  const P = shop();
  expect(partState(P, P.byId.get('a')!)).toBe('run');
  expect(partState(P, P.byId.get('b')!)).toBe('question');
  expect(partState(P, P.byId.get('c')!)).toBe('rev');
  const w = waiting(P, 's2');
  expect(w.reviews.map((x) => x.id)).toEqual(['c']);
  expect(w.questions.map((x) => x.id)).toEqual(['b']);
  expect(w.permissions).toEqual([]);
  expect(agentOfPart(P, P.byId.get('s2')!)!.sessionId).toBe('y');
});

test('accepting the last open item of a step starts the next step', () => {
  const P = project([
    { id: 's1' },
    { id: 's2', blockedBy: ['s1'], blocked: ['s1'] },
    { id: 'a', parent: 's1', status: 'accepted' },
    { id: 'b', parent: 's1', status: 'toReview' },
  ]);
  expect(stepNumber(P, P.byId.get('b')!)).toBe(1);
  expect(afterAccept(P, P.byId.get('b')!)).toEqual({ kind: 'step', n: 2, title: 'S2' });
  expect(afterAccept(shop(), shop().byId.get('c')!)).toBeNull();
  const chain = project([{ id: 'a', status: 'toReview' }, { id: 'b', blockedBy: ['a'], blocked: ['a'] }]);
  expect(afterAccept(chain, chain.byId.get('a')!)).toEqual({ kind: 'items', titles: ['B'] });
});

test('criteria carry the newest word and evidence from the agent and the reviewer', () => {
  const P = project([{ id: 'a', criteria: [{ text: 'Fast' }, { text: 'Right' }, { text: 'Small', done: true }] }]);
  const log = [
    { kind: 'claims', criteria: [{ met: true, evidence: '6/6' }, { met: true, evidence: 'screens' }] },
    { kind: 'review', verdict: 'reopen', comment: 'Fix it', criteria: [{ met: true }, { met: false, evidence: 'only totals' }], findings: [{ severity: 'medium', file: 'a.php', line: 3, text: 'No TL' }, { text: '' }] },
  ];
  expect(criteriaOf(P.byId.get('a')!, log)).toEqual([
    { text: 'Fast', met: true, evidence: '6/6' },
    { text: 'Right', met: false, evidence: 'only totals' },
    { text: 'Small', met: true, evidence: '' },
  ]);
  expect(reviewNoteOf(log)).toEqual({ at: '', verdict: 'reopen', comment: 'Fix it', findings: [{ severity: 'medium', file: 'a.php', line: 3, text: 'No TL' }] });
  expect(reviewNoteOf([])).toBeNull();
});

test('a diff answer is checked', () => {
  const d = diffOf({ base: 'main', branch: 'b', files: [{ path: 'src/A.php', add: 2, del: 1, lines: [{ m: '+', n: 1, t: 'x' }, { m: '-', t: 'y' }] }, { path: '' }, null] });
  expect(d.files).toHaveLength(1);
  expect(d.files[0]).toMatchObject({ path: 'src/A.php', add: 2, del: 1, status: 'M' });
  expect(d.files[0].lines[1]).toEqual({ m: '-', n: null, t: 'y' });
  expect(diffOf(null)).toEqual({ base: '', branch: '', files: [], why: '' });
});

test('a draft is shown in steps, marked against the planner\'s version before', () => {
  const P = project([
    { id: 'd1', draft: true },
    { id: 'd2', draft: true, blockedBy: ['d1'], criteria: [{ text: 'Waits a day' }] },
    { id: 'd3', draft: true, blockedBy: ['d2'] },
  ]);
  const v = draftView(P, 'r', [{ items: [{ title: 'D1', criteria: [], after: [], children: [] }, { title: 'D2', criteria: [], after: ['D1'], children: [] }, { title: 'Old', criteria: [], after: [], children: [] }] }]);
  expect(v.mode).toBe('seq');
  expect(v.total).toBe(3);
  expect(v.steps.map((s) => [s.n, s.item.title, s.mark])).toEqual([[1, 'D1', ''], [2, 'D2', '+1'], [3, 'D3', 'new']]);
  expect(v.removed.map((r) => r.title)).toEqual(['Old']);
  expect(draftView(P, 'r', []).steps.every((s) => !s.mark)).toBe(true);
});
