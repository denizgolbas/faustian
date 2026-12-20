// What is due: given the jobs, their state and the time, which occurrences start now and which are
// skipped as missed. Pure: the hub calls it at start and every minute, with the wall clock, and
// saves the state it changed before starting anything, so one occurrence runs once whoever looks
// (the hub's timers, a second tick, a clock that jumped).
const cron = require('./cron');

/** An occurrence this close to its time runs as on time; later ones are "missed" and follow `missed`. */
const ON_TIME = 90 * 1000;
/** How far back a gap is looked at: a computer off for months does not count every minute of it. */
const LOOK_BACK = 31 * 86400000;
// How recently a job must have been made for its first sight to count from when it was made.
const FIRST_SIGHT = 5 * 60 * 1000;

/**
 * @param {{jobs: {id: string, job: object}[], state: {jobs: object, pausedAll?: boolean}, now: number, enabled?: boolean}} input
 *   `jobs`: valid jobs, normalized (see store.normalize); `state.jobs[id]`: `{since, lastOccurrence, paused}`.
 * @returns {{start: {jobId: string, occurrence: number, late: boolean, missedCount: number}[], skip: {jobId: string, occurrence: number, reason: string, count: number}[], changed: boolean}}
 */
function evaluate({ jobs, state, now, enabled = true }) {
  const start = [];
  const skip = [];
  let changed = false;
  for (const { id, job } of jobs) {
    if (!job.schedule) { continue; }
    let st = state.jobs[id];
    if (!st) { st = state.jobs[id] = {}; changed = true; }
    // First sight of a job: it starts counting from when it was made, if that was in the last few
    // minutes (a job made at 08:59:30 for 09:00 and first seen at 09:00:01 still runs), otherwise
    // from now, so an old or copied job file never catches up runs from before it was seen.
    if (!st.since && !st.lastOccurrence) {
      const made = typeof job.created === 'number' && job.created <= now && now - job.created <= FIRST_SIGHT ? job.created : now;
      st.since = made;
      changed = true;
      if (made === now) { continue; }
    }
    const after = Math.max(st.lastOccurrence || 0, st.since || 0, now - LOOK_BACK);
    let list;
    try { list = cron.between(job.schedule, after, now); } catch { continue; }
    if (!list.length) { continue; }
    const latest = list[list.length - 1];
    st.lastOccurrence = latest;
    changed = true;
    // Paused (the job, every job, or the scheduler): the time passes, nothing is caught up later.
    if (!enabled || state.pausedAll || st.paused || job.enabled === false) { continue; }
    const late = now - latest > ON_TIME;
    if (!late) {
      if (list.length > 1) { skip.push({ jobId: id, occurrence: list[list.length - 2], reason: 'missed', count: list.length - 1 }); }
      start.push({ jobId: id, occurrence: latest, late: false, missedCount: 0 });
    } else if (now - latest > (job.missedWithinHours ?? 12) * 3600000 || job.missed === 'skip') {
      skip.push({ jobId: id, occurrence: latest, reason: 'missed', count: list.length });
    } else {
      start.push({ jobId: id, occurrence: latest, late: true, missedCount: list.length });
    }
  }
  return { start, skip, changed };
}

/** The next `count` times a job runs, from `now`; empty for a job without a schedule or with a bad one. */
function upcoming(job, now, count = 5) {
  if (!job || !job.schedule) { return []; }
  try { return cron.next(job.schedule, now, count); } catch { return []; }
}

module.exports = { evaluate, upcoming, ON_TIME };
