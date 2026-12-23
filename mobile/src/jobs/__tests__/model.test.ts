// What the jobs, accounts, history and code screens work out from the computer's answers.
import {
  accountName, accountsFrom, askText, bars, byGroup, clock, dayLabel, describeCron, emptiest, fileChanges, fillsAt, firstToFill,
  freeOrder, isFull, historyFrom, localSchedule, shiftCron, zoneGap, zoneOffset, readingsOf, jobsFrom, markOf, money, nextRows, numbered, okShare, ruleText, runsFrom, shortSchedule, todayRows,
  trAtTime, trLocative, untilText, weekStrip,
} from '../model';
import { percent, percentIn, W } from '../../i18n';
import { balanceLine } from '../words';

const H = 3600000;
const DAY = 24 * H;
// Wednesday 23 December 2026, 10:00 local time.
const NOW = new Date(2026, 11, 23, 10, 0).getTime();

const acc = (id: string, extra: Record<string, unknown> = {}) => ({ id, tool: 'claude', toolName: 'Claude Code', label: id, color: '#a78bfa', signedIn: true, usage: [], ...extra });

describe('accounts', () => {
  it('reads the answer, with groups, and drops what is not an account', () => {
    const list = accountsFrom([acc('a', { group: '  İş  ', usage: [{ name: 'winWeek', percent: 64, resetsAt: NOW + DAY }, { bad: 1 }] }), null, { id: '' }, 'x']);
    expect(list).toHaveLength(1);
    expect(list[0].group).toBe('İş');
    expect(list[0].usage).toEqual([{ name: 'winWeek', percent: 64, resetsAt: NOW + DAY }]);
    expect(accountsFrom('nope')).toEqual([]);
  });

  it('names an account by its tool and label, as the drawings do', () => {
    expect(accountName({ tool: 'codex', toolName: 'Codex', label: 'İş' })).toBe('Codex İş');
    expect(accountName({ tool: 'other', toolName: 'Other Tool', label: 'Home' })).toBe('Other Tool Home');
  });

  it('finds the emptiest account only when there is a choice, never a full or signed-out one', () => {
    const a = accountsFrom([acc('a', { usage: [{ name: 'winWeek', percent: 64 }] }), acc('b', { usage: [{ name: 'winWeek', percent: 22 }] }), acc('c', { usage: [{ name: 'winWeek', percent: 100 }] }), acc('d', { signedIn: false })]);
    expect(emptiest(a)).toBe('b');
    expect(emptiest(a.slice(0, 1))).toBeNull();
  });

  it('keeps an account with a zero balance usable: never full, after those with credit, its balance said', () => {
    const list = accountsFrom([
      acc('ds', { tool: 'deepseek', toolName: 'DeepSeek', plan: '0.00 USD', note: 'dsBalanceEmpty', balanceEmpty: true, balance: '0.00 USD' }),
      acc('work', { usage: [{ name: 'winWeek', percent: 40 }] }),
    ]);
    const ds = list.find((a) => a.id === 'ds')!;
    expect(ds.noCredit).toBe(true);
    expect(ds.balance).toBe('0.00 USD');
    expect(isFull(ds)).toBe(false);
    expect(freeOrder(list).map((a) => a.id)).toEqual(['work', 'ds']);
    expect(emptiest(list)).toBe('work');
    expect(freeOrder(list.slice(0, 1)).map((a) => a.id)).toEqual(['ds']);
    expect(list.find((a) => a.id === 'work')!.noCredit).toBe(false);
    expect(balanceLine(ds)).toMatch(/0[.,]00 USD/);
  });

  it('says when the weekly window fills at this pace, as the desktop panel does', () => {
    // Half a week gone, 64% used: it fills before the window starts again.
    const [fast] = accountsFrom([acc('a', { usage: [{ name: 'winWeek', percent: 64, resetsAt: NOW + 3.5 * DAY }] })]);
    const at = fillsAt(fast, NOW)!;
    expect(at).toBeGreaterThan(NOW);
    expect(at).toBeLessThan(NOW + 3.5 * DAY);
    expect(Math.round((at - NOW) / H)).toBe(47);
    const [slow] = accountsFrom([acc('b', { usage: [{ name: 'winWeek', percent: 22, resetsAt: NOW + 3.5 * DAY }] })]);
    expect(fillsAt(slow, NOW)).toBeNull();
    const [full] = accountsFrom([acc('c', { usage: [{ name: 'winWeek', percent: 100, resetsAt: NOW + DAY }] })]);
    expect(fillsAt(full, NOW)).toBeNull();
    const [model] = accountsFrom([acc('d', { usage: [{ name: 'winWeek', group: 'Opus', percent: 90, resetsAt: NOW + 3.5 * DAY }] })]);
    expect(fillsAt(model, NOW)).toBeNull();
  });

  it('names the account that fills first and the emptiest other one of its group', () => {
    const list = accountsFrom([
      acc('work', { group: 'İş', usage: [{ name: 'winWeek', percent: 64, resetsAt: NOW + 3.5 * DAY }] }),
      acc('codex', { group: 'iş', usage: [{ name: 'winWeek', percent: 22, resetsAt: NOW + 4 * DAY }] }),
      acc('home', { group: 'Kişisel', usage: [{ name: 'winWeek', percent: 30, resetsAt: NOW + 4 * DAY }] }),
    ]);
    const f = firstToFill(list, NOW)!;
    expect(f.account.id).toBe('work');
    expect(f.other && f.other.id).toBe('codex');
  });

  it('puts the accounts in their groups, with their agents counted from the chats', () => {
    const list = accountsFrom([acc('Work', { group: 'İş' }), acc('Home', { group: 'Kişisel' }), acc('Loose'), acc('Codex', { group: 'iş', tool: 'codex', toolName: 'Codex' })]);
    const chats = [
      { toolName: 'Claude Code', accountLabel: 'Work', state: 'running' },
      { toolName: 'Claude Code', accountLabel: 'Work', state: 'permission' },
      { toolName: 'Codex', accountLabel: 'Work', state: 'idle' },
      { toolName: 'Claude Code', accountLabel: 'Home', state: 'permission' },
    ];
    const g = byGroup(list, chats);
    expect(g.map((x) => x.name)).toEqual(['İş', 'Kişisel', '']);
    expect(g[0].accounts.map((r) => r.account.id)).toEqual(['Work', 'Codex']);
    expect(g[0].agents).toBe(2);
    expect(g[0].waiting).toBe(1);
    expect(g[1].waiting).toBe(1);
  });
});

describe('jobs', () => {
  const jobs = jobsFrom([
    { id: 'pr', name: 'Sabah PR özeti', account: 'acc-work', next: NOW + 23 * H, running: [{ run: 'r1', needsYou: true, chat: 'w:c1' }], needsYou: true },
    { id: 'tests', name: 'Gece testleri', running: [{ run: 'r2', needsYou: false, chat: 'w:' }] },
    { id: 'deps', name: 'Bağımlılık güncelle', next: NOW + 4 * H },
    { id: 'mail', name: 'Destek kutusu', next: NOW + 2 * DAY, paused: false },
    { nope: true },
  ]);
  const runs = runsFrom([
    { run: 'r1', job: 'pr', outcome: 'needsYou', start: NOW - 60000 },
    { run: 'r2', job: 'tests', outcome: 'running', start: NOW - 12 * 60000 },
    { run: 'a', job: 'tests', outcome: 'done', start: NOW - DAY, cost: { amount: 0.22, currency: 'USD' } },
    { run: 'b', job: 'tests', outcome: 'failed', start: NOW - 2 * DAY },
    { run: 'c', job: 'pr', outcome: 'skipped', start: NOW - 2 * DAY },
    { run: 'd', job: 'pr', outcome: 'done', start: NOW - 9 * DAY },
  ]);

  it('reads the job list and its runs, and drops a runner chat that has no chat yet', () => {
    expect(jobs.map((j) => j.id)).toEqual(['pr', 'tests', 'deps', 'mail']);
    expect(jobs[0].running[0].chat).toBe('w:c1');
    expect(jobs[1].running[0].chat).toBeNull();
    expect(runs[2].cost).toBe(0.22);
    expect(runs[3].cost).toBeNull();
  });

  it('draws the week from Monday: past runs as squares, runs to come as outlines', () => {
    const week = weekStrip(NOW, runs, [NOW + 4 * H, NOW + 23 * H, NOW + 2 * DAY, NOW + 9 * DAY]);
    expect(week).toHaveLength(7);
    expect(week[0].weekday).toBe(1);
    expect(week[2].today).toBe(true);
    expect(week[0].marks).toEqual(['bad']); // Monday: the failed run; the skipped one is not drawn
    expect(week[1].marks).toEqual(['ok']);
    expect(week[2].marks).toEqual(['run', 'you', 'next']);
    expect(week[3].marks).toEqual(['next']);
    expect(week[4].marks).toEqual(['next']);
    expect(week.flatMap((c) => c.marks)).toHaveLength(7); // next week's run is not this week's
  });

  it('lists today: waiting and working first, then what is still to come today', () => {
    const rows = todayRows(jobs, runs, new Map([['deps', [NOW + 4 * H, NOW + DAY + 4 * H]]]), NOW);
    expect(rows.map((r) => [r.job.id, r.kind])).toEqual([['pr', 'waiting'], ['tests', 'running'], ['deps', 'next']]);
    expect(rows[1].at).toBe(NOW - 12 * 60000);
  });

  it('marks runs and counts how many went well', () => {
    expect(markOf('done')).toBe('ok');
    expect(markOf('cancelled')).toBe('bad');
    expect(markOf('skipped')).toBeNull();
    expect(okShare(runs)).toBe(67);
    expect(okShare([])).toBeNull();
  });

  it('says a permission rule as the drawing\'s chips do', () => {
    const w = { readsFiles: 'dosya okur', editsFiles: 'dosya yazar', runsCommands: 'komut çalıştırır' };
    expect(ruleText('read', w)).toBe('dosya okur');
    expect(ruleText('execute:git log *', w)).toBe('git log');
    expect(ruleText('execute:gh pr list *', w)).toBe('gh pr list');
    expect(ruleText('fetch:example.com', w)).toBe('fetch example.com');
  });

  it('writes times and money as the drawings do', () => {
    expect(clock(new Date(2026, 0, 1, 9, 5).getTime())).toBe('09:05');
    expect(untilText(NOW + 5 * H, NOW, { inMin: '{0} dk sonra', inHours: '{0} sa sonra' })).toBe('5 sa sonra');
    expect(untilText(NOW + 12 * 60000, NOW, { inMin: '{0} dk sonra', inHours: '{0} sa sonra' })).toBe('12 dk sonra');
    expect(money(0.41, true)).toBe('$0,41');
    expect(money(0.41, false)).toBe('$0.41');
    expect(money(209.4, true)).toBe('$209');
  });
});

describe('history', () => {
  it('reads the answer and stacks each day\'s spending in the accounts\' order', () => {
    const h = historyFrom({ span: 2, days: [{ day: '2026-12-22', accounts: [{ account: 'b', cost: 2 }, { account: 'a', cost: 1 }] }, { day: '2026-12-23', accounts: [] }], accounts: [{ id: 'a', name: 'A' }, { id: 'b', name: 'B' }], total: { cost: 3, chats: 2 } })!;
    expect(h.total.cost).toBe(3);
    const b = bars(h);
    expect(b[0].parts.map((p) => p.account)).toEqual(['a', 'b']);
    expect(b[0].total).toBe(3);
    expect(b[1].parts).toEqual([]);
    expect(historyFrom({ nope: 1 })).toBeNull();
  });
});

describe('code', () => {
  const items = [
    { kind: 'user' },
    { kind: 'tool', diffs: [{ path: '/p/a.ts', oldText: 'one\ntwo\nthree\n', newText: 'one\n2\nthree\n' }] },
    { kind: 'tool', diffs: [{ path: '/p/b.ts', oldText: null, newText: 'new file\n' }] },
    { kind: 'tool', diffs: [{ path: '/p/a.ts', oldText: 'one\n2\nthree\n', newText: 'one\n2\nthree\nfour\n' }] },
  ];

  it('gathers each changed file once, newest change first, from its first old text to its last new one', () => {
    const files = fileChanges(items);
    expect(files.map((f) => f.name)).toEqual(['a.ts', 'b.ts']);
    expect(files[0].oldText).toBe('one\ntwo\nthree\n');
    expect(files[0].newText).toBe('one\n2\nthree\nfour\n');
  });

  it('numbers the lines of a change, and asks about chosen lines with where they are', () => {
    const lines = numbered(fileChanges(items)[0])!;
    expect(lines.map((l) => `${l.mark}${l.no}`)).toEqual([' 1', '-2', '+2', ' 3', '+4', ' 5']);
    const text = askText('src/a.ts', lines.slice(2, 5), 'Why four?');
    expect(text.split('\n')[0]).toBe('src/a.ts:2-4');
    expect(text).toContain('+ four');
    expect(text.endsWith('Why four?')).toBe(true);
  });
});

// ---- Direction B ----

const TR = { everyDay: 'Her gün', weekdays: 'Hafta içi', everyMinutes: 'Her {0} dakikada', everyHours: 'Her {0} saatte', everyDayAt: 'Her gün {0}', weekdaysAt: 'Hafta içi her gün {0}', onDaysAt: '{0} {1}', once: 'Bir kez', daysLong: ['Pazar', 'Pazartesi', 'Salı', 'Çarşamba', 'Perşembe', 'Cuma', 'Cumartesi'] };

test('a schedule in words: short for the lists, long with the time', () => {
  expect(describeCron('0 9 * * 1-5', TR)).toEqual({ short: 'Hafta içi', long: 'Hafta içi her gün 09:00' });
  expect(describeCron('0 2 * * *', TR)).toEqual({ short: 'Her gün', long: 'Her gün 02:00' });
  expect(describeCron('30 17 * * 5', TR)).toEqual({ short: 'Cuma', long: 'Cuma 17:30' });
  expect(describeCron('0 9 * * 1,3', TR).short).toBe('Pazartesi, Çarşamba');
  expect(describeCron('*/15 * * * *', TR).long).toBe('Her 15 dakikada');
  expect(describeCron('0 9 1 * *', TR, 'zamanlı').long).toBe('zamanlı');
  expect(shortSchedule({ schedule: 'every weekday at 09:00', scheduleTr: 'Pzt-Cum' }, true, TR)).toBe('Hafta içi');
  expect(shortSchedule({ schedule: 'at 18:00 on Friday', scheduleTr: 'Cum' }, true, TR)).toBe('Cuma');
  expect(shortSchedule({ schedule: 'at 18:00 on Friday', scheduleTr: 'Cum' }, false, TR)).toBe('Friday');
});

test('the runs to come, soonest first, without paused jobs; their day in words', () => {
  const list = jobsFrom([{ id: 'a', next: NOW + 5 * H }, { id: 'b', next: NOW + H }, { id: 'c', next: NOW + H, paused: true }]);
  expect(nextRows(list, new Map([['a', [NOW - H, NOW + 2 * H]]]), NOW).map((r) => [r.job.id, r.at])).toEqual([['b', NOW + H], ['a', NOW + 2 * H]]);
  const w = { todayLower: 'bugün', tomorrowLower: 'yarın', daysLower: ['pazar', 'pazartesi', 'salı', 'çarşamba', 'perşembe', 'cuma', 'cumartesi'] };
  expect([NOW + H, NOW + DAY, NOW + 2 * DAY].map((t) => dayLabel(t, NOW, w))).toEqual(['bugün', 'yarın', 'cuma']);
});

test('Turkish endings: where, and at what time', () => {
  expect(trLocative('Mac mini')).toBe('’de');
  expect(trLocative('MacBook')).toBe('’ta');
  expect(['15:00', '09:00', '08:02', '10:30', '00:00'].map(trAtTime)).toEqual(['15:00’te', '09:00’da', '08:02’de', '10:30’da', '00:00’da']);
});

test('the order of a group\'s accounts when one fills: the most free first, full ones left out', () => {
  const list = accountsFrom([acc('a', { usage: [{ name: 'winWeek', percent: 64 }] }), acc('b', { usage: [{ name: 'winWeek', percent: 100 }] }), acc('c', { usage: [{ name: 'winWeek', percent: 22 }] })]);
  expect(freeOrder(list).map((a) => a.id)).toEqual(['c', 'a']);
});

test('the usage a row shows: the 5-hour and the weekly window, else the fullest, else none', () => {
  const five = { name: 'win5h', percent: 64, resetsAt: 0 };
  const week = { name: 'winWeek', percent: 31, resetsAt: 0 };
  const opus = { name: 'winWeekOpus', group: 'Opus', percent: 90, resetsAt: 0 };
  expect(readingsOf([opus, week, five])).toEqual([{ name: 'win5h', percent: 64 }, { name: 'winWeek', percent: 31 }]);
  expect(readingsOf([week])).toEqual([{ name: 'winWeek', percent: 31 }]);
  expect(readingsOf([{ name: 'winDay', percent: 12 }, { name: 'winMonth', percent: 40 }])).toEqual([{ name: 'winMonth', percent: 40 }]);
  expect(readingsOf([])).toEqual([]);
});

// ---- A job's time on the phone's clock ----

const TRZ = { ...TR, zoneAt: '{0} saatiyle {1}' };
const utc = () => 0;
// 1 June 2026, 11:00 UTC: Tokyo is 9 hours ahead, New York 4 hours behind (summer time).
const JUNE = Date.UTC(2026, 5, 1, 11, 0);

test('a named zone\'s offset comes from Intl; an unknown one gives nothing', () => {
  expect(zoneOffset('Asia/Tokyo', JUNE)).toBe(540);
  expect(zoneOffset('America/New_York', JUNE)).toBe(-240);
  expect(zoneOffset('America/New_York', Date.UTC(2026, 0, 15, 12))).toBe(-300);
  expect(zoneOffset('Nowhere/City', JUNE)).toBeNull();
});

test('the gap between the phone\'s clock and a schedule\'s zone', () => {
  expect(zoneGap('0 14 * * *', 'Asia/Tokyo', JUNE, JUNE, utc)).toBe(-540);
  expect(zoneGap('0 14 * * *', 'Asia/Tokyo', JUNE, JUNE, () => 540)).toBe(0);
  // The computer's own clock: read off a run it worked out (14:00 there is 13:00 here).
  expect(zoneGap('0 14 * * *', 'local', Date.UTC(2026, 5, 1, 13, 0), JUNE, utc)).toBe(-60);
  expect(zoneGap('0 23 * * *', 'local', Date.UTC(2026, 5, 2, 1, 30), JUNE, utc)).toBe(150);
  expect(zoneGap('0 14 * * *', 'local', null, JUNE, utc)).toBe(0);
  expect(zoneGap('*/15 * * * *', 'local', JUNE, JUNE, utc)).toBe(0);
  // An unknown zone falls back to the run time.
  expect(zoneGap('0 14 * * *', 'Nowhere/City', Date.UTC(2026, 5, 1, 12, 0), JUNE, utc)).toBe(-120);
});

test('a cron line moved onto the phone\'s clock, its days too when it crosses midnight', () => {
  expect(shiftCron('0 14 * * *', -60)).toBe('0 13 * * *');
  expect(shiftCron('30 9 * * 1-5', 0)).toBe('30 9 * * 1-5');
  expect(shiftCron('30 9 * * 1-5', 150)).toBe('0 12 * * 1-5');
  expect(shiftCron('0 2 * * 1-5', -180)).toBe('0 23 * * 0,1,2,3,4');
  expect(shiftCron('0 22 * * 5', 180)).toBe('0 1 * * 6');
  expect(shiftCron('0 22 * * 6', 180)).toBe('0 1 * * 0');
  expect(shiftCron('*/15 * * * *', 60)).toBe('*/15 * * * *');
  expect(shiftCron('0 9 1 * *', 60)).toBe('0 9 1 * *');
});

test('a job\'s schedule shows the phone\'s time, and its own zone only when that differs', () => {
  // Same zone: just the time.
  expect(localSchedule('0 14 * * *', 'Asia/Tokyo', JUNE, TRZ, { local: () => 540, now: JUNE })).toBe('Her gün 14:00');
  // Another zone: the phone's time first, then the zone's own.
  expect(localSchedule('0 14 * * *', 'Asia/Tokyo', JUNE, TRZ, { local: () => 480, now: JUNE })).toBe('Her gün 13:00 · Tokyo saatiyle 14:00');
  expect(localSchedule('0 9 * * 1-5', 'America/New_York', JUNE, TRZ, { local: utc, now: JUNE })).toBe('Hafta içi her gün 13:00 · New York saatiyle 09:00');
  expect(localSchedule('0 22 * * 5', 'America/New_York', JUNE, TRZ, { local: utc, now: JUNE })).toBe('Cumartesi 02:00 · New York saatiyle 22:00');
  // The computer's own clock, told apart by a run time: named by the computer.
  expect(localSchedule('0 14 * * *', 'local', Date.UTC(2026, 5, 1, 13, 0), TRZ, { local: utc, computer: 'Mac mini', now: JUNE })).toBe('Her gün 13:00 · Mac mini saatiyle 14:00');
  expect(localSchedule('0 14 * * *', 'local', Date.UTC(2026, 5, 1, 14, 0), TRZ, { local: utc, computer: 'Mac mini', now: JUNE })).toBe('Her gün 14:00');
  // What the phone does not word keeps the computer's words.
  expect(localSchedule('0 9 1 * *', 'Asia/Tokyo', JUNE, TRZ, { local: utc, fallback: 'ayın 1’i 09:00', now: JUNE })).toBe('ayın 1’i 09:00');
});

test('a percent in either language, the sign where each writes it', () => {
  expect(percentIn('tr', 39)).toBe('%39');
  expect(percentIn('en', 39)).toBe('39%');
  expect(percentIn('tr', 82.6)).toBe('%83');
  expect(percentIn('en', null)).toBe('—');
  expect(percentIn('tr', NaN)).toBe('—');
  expect(percent(39)).toBe(W.cancel === 'Vazgeç' ? '%39' : '39%');
});
