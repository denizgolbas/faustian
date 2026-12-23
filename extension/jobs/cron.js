// Schedules for jobs: five-field cron (`minute hour day month weekday`), the shortcuts `@hourly`,
// `@daily`, `@weekly`, `@monthly`, `@yearly`, and `at` for a single time. Written by hand, with no
// package, like the rest of the extension.
//
// A schedule is read in a time zone: `local` (the computer's) or an IANA name. Daylight saving:
// a time that does not exist that day (the clock jumps over it) runs at the first minute after
// the jump; a time that happens twice runs once, the first time.
//
// Day of month and day of week, when both are restricted, match either one, as in cron.

const NAMES = {
  month: ['jan', 'feb', 'mar', 'apr', 'may', 'jun', 'jul', 'aug', 'sep', 'oct', 'nov', 'dec'],
  weekday: ['sun', 'mon', 'tue', 'wed', 'thu', 'fri', 'sat'],
};
const FIELDS = [
  { name: 'minute', min: 0, max: 59 },
  { name: 'hour', min: 0, max: 23 },
  { name: 'day', min: 1, max: 31 },
  { name: 'month', min: 1, max: 12 },
  { name: 'weekday', min: 0, max: 7 },
];
const SHORTCUTS = { '@hourly': '0 * * * *', '@daily': '0 0 * * *', '@midnight': '0 0 * * *', '@weekly': '0 0 * * 0', '@monthly': '0 0 1 * *', '@yearly': '0 0 1 1 *', '@annually': '0 0 1 1 *' };
const MINUTE = 60000;
const DAY = 86400000;

/** The sorted values one cron field allows. Throws with a readable reason. */
function parseField(text, field) {
  const out = new Set();
  const names = NAMES[field.name];
  const num = (s) => {
    const lower = s.toLowerCase();
    if (names && names.includes(lower)) { return names.indexOf(lower) + (field.name === 'month' ? 1 : 0); }
    if (!/^\d+$/.test(s)) { throw new Error(`${field.name}: "${s}" is not a number`); }
    const n = Number(s);
    if (n < field.min || n > field.max) { throw new Error(`${field.name}: ${n} is outside ${field.min}-${field.max}`); }
    return n;
  };
  for (const part of String(text).split(',')) {
    if (!part) { throw new Error(`${field.name}: an empty list entry`); }
    const [range, stepText] = part.split('/');
    let step = 1;
    if (stepText !== undefined) {
      if (!/^\d+$/.test(stepText) || Number(stepText) < 1) { throw new Error(`${field.name}: step "${stepText}" is not a positive number`); }
      step = Number(stepText);
    }
    let lo;
    let hi;
    if (range === '*') { lo = field.min; hi = field.name === 'weekday' ? 6 : field.max; }
    else if (range.includes('-')) {
      const [a, b] = range.split('-');
      lo = num(a); hi = num(b);
      if (hi < lo) { throw new Error(`${field.name}: range ${range} runs backwards`); }
    } else { lo = num(range); hi = stepText !== undefined ? (field.name === 'weekday' ? 6 : field.max) : lo; }
    for (let v = lo; v <= hi; v += step) { out.add(field.name === 'weekday' && v === 7 ? 0 : v); }
  }
  return [...out].sort((a, b) => a - b);
}

/**
 * A schedule, read: `{ kind: 'cron', minute, hour, day, month, weekday, dayAny, weekdayAny, tz }`
 * or `{ kind: 'at', at: {y, mo, d, h, mi}, tz }`. Throws with a readable reason.
 * @param {{cron?: string, at?: string, tz?: string}} schedule
 */
function parse(schedule) {
  if (!schedule || typeof schedule !== 'object') { throw new Error('a schedule needs cron or at'); }
  const tz = schedule.tz && schedule.tz !== 'local' ? String(schedule.tz) : 'local';
  if (tz !== 'local') { zoneFormat(tz); }
  if (schedule.at) {
    const m = /^(\d{4})-(\d{2})-(\d{2})[T ](\d{2}):(\d{2})$/.exec(String(schedule.at));
    if (!m) { throw new Error('at must look like 2026-12-24T09:00'); }
    const [y, mo, d, h, mi] = m.slice(1).map(Number);
    if (mo < 1 || mo > 12 || d < 1 || d > 31 || h > 23 || mi > 59) { throw new Error(`at: ${schedule.at} is not a time`); }
    return { kind: 'at', at: { y, mo, d, h, mi }, tz };
  }
  let text = String(schedule.cron || '').trim();
  if (SHORTCUTS[text.toLowerCase()]) { text = SHORTCUTS[text.toLowerCase()]; }
  const parts = text.split(/\s+/);
  if (parts.length !== 5) { throw new Error(`cron needs five fields (minute hour day month weekday), not ${parts.length}`); }
  const out = { kind: 'cron', tz, text };
  FIELDS.forEach((f, i) => { out[f.name] = parseField(parts[i], f); });
  out.dayAny = parts[2] === '*';
  out.weekdayAny = parts[4] === '*';
  out.raw = parts;
  return out;
}

// ---------------------------------------------------------------- time zones

const formats = new Map();
/** A formatter that gives a zone's wall clock; throws for an unknown zone. */
function zoneFormat(tz) {
  if (!formats.has(tz)) {
    try {
      formats.set(tz, new Intl.DateTimeFormat('en-US', { timeZone: tz, hourCycle: 'h23', year: 'numeric', month: 'numeric', day: 'numeric', hour: 'numeric', minute: 'numeric', second: 'numeric' }));
    } catch { throw new Error(`unknown time zone: ${tz}`); }
  }
  return formats.get(tz);
}

/** The wall clock of `ms` in a zone, as a UTC timestamp of the same fields (seconds dropped). */
function wallOf(ms, tz) {
  if (tz === 'local') {
    const d = new Date(ms);
    return Date.UTC(d.getFullYear(), d.getMonth(), d.getDate(), d.getHours(), d.getMinutes());
  }
  const p = {};
  for (const part of zoneFormat(tz).formatToParts(new Date(ms))) { p[part.type] = Number(part.value); }
  return Date.UTC(p.year, p.month - 1, p.day, p.hour === 24 ? 0 : p.hour, p.minute);
}

/** The zone's offset at `ms`, in milliseconds (wall clock minus UTC), to the minute. */
const offsetAt = (ms, tz) => wallOf(ms, tz) - Math.floor(ms / MINUTE) * MINUTE;

/**
 * The moment a wall clock time happens in a zone. A time the clock skips gives the first minute
 * after the jump; a time that happens twice gives the first.
 * @param {number} wall a UTC timestamp whose fields are the wall clock
 */
function instantOf(wall, tz) {
  const before = offsetAt(wall - DAY / 2, tz);
  const after = offsetAt(wall + DAY / 2, tz);
  const valid = [wall - before, wall - after].filter((c) => wallOf(c, tz) === wall);
  if (valid.length) { return Math.min(...valid); }
  // In a gap: the moment the offset changes, between the two readings.
  let lo = wall - Math.max(before, after) - MINUTE;
  let hi = wall - Math.min(before, after) + MINUTE;
  const offLo = offsetAt(lo, tz);
  while (hi - lo > MINUTE) {
    const mid = Math.floor((lo + hi) / 2 / MINUTE) * MINUTE;
    if (offsetAt(mid, tz) === offLo) { lo = mid; } else { hi = mid; }
  }
  return hi;
}

// ---------------------------------------------------------------- occurrences

/** Whether a calendar day matches the schedule's day, month and weekday fields. */
function dayMatches(s, y, mo, d) {
  if (!s.month.includes(mo)) { return false; }
  const dim = new Date(Date.UTC(y, mo, 0)).getUTCDate();
  if (d > dim) { return false; }
  const wd = new Date(Date.UTC(y, mo - 1, d)).getUTCDay();
  const dayOk = s.day.includes(d);
  const wdOk = s.weekday.includes(wd);
  if (s.dayAny && s.weekdayAny) { return true; }
  if (s.dayAny) { return wdOk; }
  if (s.weekdayAny) { return dayOk; }
  return dayOk || wdOk;
}

/**
 * The occurrences after `from` (exclusive), in order, at most `count` of them and none after
 * `until`. Searches at most `maxDays` days ahead.
 * @param {object|{cron?: string, at?: string, tz?: string}} schedule parsed or not
 * @returns {number[]} timestamps
 */
function next(schedule, from, count = 1, { until = Infinity, maxDays = 5 * 366 } = {}) {
  const s = schedule && schedule.kind ? schedule : parse(schedule);
  const out = [];
  if (s.kind === 'at') {
    const at = instantOf(Date.UTC(s.at.y, s.at.mo - 1, s.at.d, s.at.h, s.at.mi), s.tz);
    return at > from && at <= until ? [at] : [];
  }
  // Walk the zone's calendar from the day `from` falls on (a day before, for zones ahead of it).
  const fromWall = wallOf(from, s.tz);
  const untilWall = until === Infinity ? Infinity : wallOf(until, s.tz);
  const start = new Date(fromWall - DAY);
  let y = start.getUTCFullYear();
  let mo = start.getUTCMonth() + 1;
  let d = start.getUTCDate();
  let last = -Infinity;
  for (let i = 0; i < maxDays + 2; i++) {
    if (dayMatches(s, y, mo, d)) {
      for (const h of s.hour) {
        // Wall times well before `from` cannot come after it, whatever the offset does.
        if (Date.UTC(y, mo - 1, d, h, 59) < fromWall - 3 * 3600000) { continue; }
        for (const mi of s.minute) {
          const wall = Date.UTC(y, mo - 1, d, h, mi);
          if (wall < fromWall - 3 * 3600000) { continue; }
          const at = instantOf(wall, s.tz);
          // Two skipped times fall on one minute after a jump: it runs once.
          if (at <= from || at <= last) { continue; }
          if (at > until) { return out; }
          out.push(at);
          last = at;
          if (out.length >= count) { return out; }
        }
      }
    }
    const nextDay = new Date(Date.UTC(y, mo - 1, d + 1));
    y = nextDay.getUTCFullYear(); mo = nextDay.getUTCMonth() + 1; d = nextDay.getUTCDate();
    if (Date.UTC(y, mo - 1, d) > untilWall + DAY) { break; }
  }
  return out;
}

/** The occurrences in (`from`, `to`], oldest first, at most `limit`. */
function between(schedule, from, to, limit = 10000) {
  return next(schedule, from, limit, { until: to, maxDays: Math.ceil((to - from) / DAY) + 2 });
}

/** The last occurrence at or before `at`, or null (looking back at most `days` days). */
function previous(schedule, at, days = 8) {
  const list = between(schedule, at - days * DAY, at);
  return list.length ? list[list.length - 1] : null;
}

// ---------------------------------------------------------------- presets and words

/** The editor's presets, as cron text. */
const PRESETS = {
  weekdaysAt: (h, m) => `${m} ${h} * * 1-5`,
  dailyAt: (h, m) => `${m} ${h} * * *`,
  everyHours: (n) => `0 */${n} * * *`,
  everyMinutes: (n) => `*/${n} * * * *`,
  weeklyAt: (weekday, h, m) => `${m} ${h} * * ${weekday}`,
};

const pad = (n) => String(n).padStart(2, '0');

/** A short description of a schedule in English (the editor shows the next times in its own words). */
function describe(schedule) {
  const s = schedule && schedule.kind ? schedule : parse(schedule);
  if (s.kind === 'at') { return `once at ${s.at.y}-${pad(s.at.mo)}-${pad(s.at.d)} ${pad(s.at.h)}:${pad(s.at.mi)}`; }
  const [mi, h, d, mo, wd] = s.raw;
  const zone = s.tz === 'local' ? '' : ` (${s.tz})`;
  if (/^\*\/\d+$/.test(mi) && h === '*' && d === '*' && mo === '*' && wd === '*') { return `every ${mi.slice(2)} minutes${zone}`; }
  if (mi === '*' && h === '*' && d === '*' && mo === '*' && wd === '*') { return `every minute${zone}`; }
  if (/^\d+$/.test(mi) && /^\d+$/.test(h) && d === '*' && mo === '*') {
    const time = `${pad(h)}:${pad(mi)}`;
    if (wd === '*') { return `every day at ${time}${zone}`; }
    if (wd === '1-5') { return `every weekday at ${time}${zone}`; }
    return `at ${time} on ${s.weekday.map((x) => NAMES.weekday[x]).join(', ')}${zone}`;
  }
  if (/^\d+$/.test(mi) && /^\*\/\d+$/.test(h) && d === '*' && mo === '*' && wd === '*') { return `every ${h.slice(2)} hours${zone}`; }
  return `cron ${s.text}${zone}`;
}

const GUN = ['Paz', 'Pzt', 'Sal', 'Çar', 'Per', 'Cum', 'Cmt'];
/** How often, in short Turkish words, without the time of day (Pano shows the next time beside it). */
function describeTr(schedule) {
  const s = schedule && schedule.kind ? schedule : parse(schedule);
  if (s.kind === 'at') { return 'bir kez'; }
  const [mi, h, d, mo, wd] = s.raw;
  if (/^\*\/\d+$/.test(mi) && h === '*' && d === '*' && mo === '*' && wd === '*') { return `her ${mi.slice(2)} dakikada`; }
  if (mi === '*' && h === '*' && d === '*' && mo === '*' && wd === '*') { return 'her dakika'; }
  if (/^\d+$/.test(mi) && /^\*\/\d+$/.test(h) && d === '*' && mo === '*' && wd === '*') { return `her ${h.slice(2)} saatte`; }
  if (/^\d+$/.test(mi) && /^\d+$/.test(h) && d === '*' && mo === '*') {
    if (wd === '*') { return 'her gün'; }
    if (wd === '1-5') { return 'Pzt-Cum'; }
    return s.weekday.map((x) => GUN[x]).join(', ');
  }
  return 'zamanlı';
}

module.exports = { parse, next, between, previous, describe, describeTr, PRESETS, instantOf, wallOf, offsetAt };
