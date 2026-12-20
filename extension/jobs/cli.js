// The CLI's job commands: `faustian jobs`, `faustian job show|run|pause|resume|new|edit|rm`,
// `faustian runs [<job>]` and `faustian run show|cancel|wait`. cli/faustian.js dispatches them here
// and passes its helpers (h): the Link client, call(), the table printer, the exit codes.
// They need the hub but no window, since a job runs with Faustian's windows closed: a hub that is
// not running is started, as the jobs' alarm clock does.
'use strict';
const path = require('path');


/**
 * Connects for the job commands, which need the hub but no window: a job runs with Faustian's
 * windows closed. A hub that is not running is started, as the jobs' alarm clock does.
 */
async function hubReady(ctx, h) {
  ctx.client = h.link.connect({ name: 'faustian-cli', reconnect: false, timeout: 60000, ...h.whereRun() });
  if (await h.hubStatus(ctx)) { return; }
  const hub = path.join(__dirname, '..', 'remote', 'hub.js');
  const child = h.spawn(process.execPath, [hub], { env: { ...process.env, ELECTRON_RUN_AS_NODE: '1' }, detached: true, stdio: 'ignore', windowsHide: true });
  child.unref();
  for (let i = 0; i < 40; i++) {
    await new Promise((r) => setTimeout(r, 150));
    ctx.client = h.link.connect({ name: 'faustian-cli', reconnect: false, timeout: 60000, ...h.whereRun() });
    if (await h.hubStatus(ctx)) { return; }
  }
  throw new h.CliError(h.EXIT.notRunning, 'not-running', 'Faustian\'s hub could not be started.');
}

const when = (ms) => (ms ? new Date(ms).toLocaleString() : '');
const outcomeExit = (EXIT, outcome) => ({ done: EXIT.ok, failed: EXIT.failed, cancelled: EXIT.failed, skipped: EXIT.skipped })[outcome];

async function jobs(ctx, h) {
  await hubReady(ctx, h);
  const state = ctx.flags.paused ? 'paused' : ctx.flags['needs-you'] ? 'needsYou' : undefined;
  const list = await h.call(ctx, 'jobs.list', state ? { state } : {});
  if (ctx.json) { ctx.emit({ jobs: list }); return h.EXIT.ok; }
  if (!list.length) { ctx.note('No jobs yet. Make one with: faustian job new --name N --account A --folder F --prompt T [--cron C]'); return h.EXIT.ok; }
  const c = ctx.c;
  const rows = [['JOB', 'ID', 'SCHEDULE', 'NEXT', 'LAST']].concat(list.map((j) => [
    `${j.needsYou ? c.yellow('● ') : j.running.length ? c.green('● ') : ''}${j.name}${j.paused || !j.enabled ? c.dim(' (paused)') : ''}${j.problems.length ? c.red(' (invalid)') : ''}${j.autoApprove ? c.red(' (automatic)') : ''}`,
    j.id, j.schedule || c.dim('launched'), j.next ? when(j.next) : '', j.last ? `${j.last.outcome}${j.last.reason ? `: ${j.last.reason}` : ''}`.slice(0, 60) : '',
  ]));
  ctx.out(h.table(rows));
  return h.EXIT.ok;
}

/** Reads all of standard input. */
function readStdin() {
  return new Promise((resolve) => { let text = ''; process.stdin.setEncoding('utf8'); process.stdin.on('data', (d) => { text += d; }); process.stdin.on('end', () => resolve(text)); });
}

async function job(ctx, h) {
  const [sub, handle] = ctx.rest;
  const subs = ['show', 'run', 'pause', 'resume', 'new', 'edit', 'rm'];
  if (!subs.includes(sub)) { throw h.usageError(`faustian job ${subs.join('|')} <job>`); }
  if (sub !== 'new' && !handle) { throw h.usageError(`faustian job ${sub} <job>`); }
  await hubReady(ctx, h);
  switch (sub) {
    case 'show': {
      const j = await h.call(ctx, 'jobs.get', { job: handle });
      if (ctx.json) { ctx.emit({ job: j }); return h.EXIT.ok; }
      ctx.line(`${ctx.c.bold(j.name)} (${j.id})${j.paused ? ' paused' : ''}${j.problems.length ? `\n  ${ctx.c.red(j.problems.join('\n  '))}` : ''}`);
      ctx.line(`  ${h.display(j.file)}`);
      if (j.nextRuns.length) { ctx.line(`  next: ${j.nextRuns.map(when).join(', ')}`); }
      if (j.wake && j.wake.command) { ctx.line(ctx.c.dim(`  to wake the computer for it, run once yourself: ${j.wake.command}`)); }
      ctx.line(JSON.stringify(j.definition, null, 2));
      return h.EXIT.ok;
    }
    case 'run': {
      let input = ctx.flags.input;
      if (input === '-') { input = await readStdin(); }
      const started = await h.call(ctx, 'jobs.run', { job: handle, ...(input ? { input } : {}) });
      if (started.status === 'skipped') {
        if (ctx.json) { ctx.emit(started); } else { ctx.note(`Skipped: ${started.reason}`); }
        return h.EXIT.skipped;
      }
      if (!ctx.flags.wait) {
        if (ctx.json) { ctx.emit(started); } else { ctx.line(`${started.status === 'queued' ? 'Waiting for a slot' : 'Started'}: run ${started.run}${started.note ? ` (${started.note})` : ''}`); }
        return h.EXIT.ok;
      }
      return waitRun(ctx, h, started.run);
    }
    case 'pause': case 'resume': {
      const r = await h.call(ctx, `jobs.${sub}`, { job: handle });
      if (ctx.json) { ctx.emit(r); } else { ctx.line(`${r.job} ${sub === 'pause' ? 'paused' : 'resumed'}.`); }
      return h.EXIT.ok;
    }
    case 'new': {
      let def;
      if (ctx.flags.name || ctx.flags.prompt) {
        const account = ctx.flags.account ? h.resolveAccount(await h.call(ctx, 'accounts.list').catch(() => []), ctx.flags.account) : null;
        def = { name: ctx.flags.name, account: account ? account.id : ctx.flags.account, folder: path.resolve(ctx.flags.folder || process.cwd()), prompt: ctx.flags.prompt };
        if (ctx.flags.cron || ctx.flags.at) { def.schedule = { ...(ctx.flags.cron ? { cron: ctx.flags.cron } : { at: ctx.flags.at }), ...(ctx.flags.tz ? { tz: ctx.flags.tz } : {}) }; }
      } else {
        if (process.stdin.isTTY) { throw h.usageError('faustian job new --name N --account A --folder F --prompt T [--cron C], or a job\'s JSON on standard input'); }
        try { def = JSON.parse(await readStdin()); } catch (err) { throw h.usageError(`the definition is not JSON: ${err.message}`); }
      }
      const r = await h.call(ctx, 'jobs.create', { job: def });
      if (ctx.json) { ctx.emit(r); } else { ctx.line(`Made ${r.name} (${r.job}).${r.note ? ` ${r.note}.` : ''}`); }
      return h.EXIT.ok;
    }
    case 'edit': {
      const j = await h.call(ctx, 'jobs.get', { job: handle });
      const editor = process.env.VISUAL || process.env.EDITOR;
      if (!editor || !ctx.interactive) { ctx.line(j.file); return h.EXIT.ok; }
      await new Promise((resolve) => h.spawn(editor, [j.file], { stdio: 'inherit', shell: true }).on('close', resolve));
      const after = await h.call(ctx, 'jobs.get', { job: j.id });
      if (after.problems.length) { ctx.note(`The job is not valid now and will not run:\n  ${after.problems.join('\n  ')}`); return h.EXIT.failed; }
      return h.EXIT.ok;
    }
    case 'rm': {
      const j = await h.call(ctx, 'jobs.get', { job: handle });
      if (!ctx.flags.yes) {
        if (!ctx.interactive) { throw new h.CliError(h.EXIT.notAllowed, 'needs-confirmation', `Deleting ${j.name}: pass --yes to confirm.`); }
        if (!(await h.askYesNo(`Delete the job ${j.name}? Its history stays. [y/N] `, false))) { throw new h.CliError(h.EXIT.notAllowed, 'needs-confirmation', 'Not deleted.'); }
      }
      const r = await h.call(ctx, 'jobs.delete', { job: j.id });
      if (ctx.json) { ctx.emit(r); } else { ctx.line(`Deleted ${j.name}.`); }
      return h.EXIT.ok;
    }
    default: return h.EXIT.usage;
  }
}

/** Waits for a run's outcome (in rounds the hub allows), and prints it; the exit code says it. */
async function waitRun(ctx, h, run) {
  const limit = ctx.flags.timeout ? Date.now() + ctx.flags.timeout * 1000 : Infinity;
  let told = false;
  for (;;) {
    const left = Math.max(1, Math.min(300, Math.ceil((limit - Date.now()) / 1000)));
    const r = await h.call(ctx, 'runs.wait', { run, timeoutSeconds: left }, { timeout: (left + 30) * 1000 });
    if (r.status !== 'pending') {
      const code = outcomeExit(h.EXIT, r.outcome) === undefined ? h.EXIT.failed : outcomeExit(h.EXIT, r.outcome);
      if (ctx.json) { ctx.emit(r); return code; }
      if (r.reply) { ctx.out(r.reply.endsWith('\n') ? r.reply : r.reply + '\n'); }
      ctx.note(`${r.name || run}: ${r.outcome}${r.reason ? `: ${r.reason}` : ''}`);
      return code;
    }
    if (r.needsYou && !told) { told = true; ctx.note(`The run needs you: a permission card waits (faustian permissions, the editor or the phone).`); }
    if (Date.now() >= limit) {
      if (ctx.json) { ctx.emit({ run, status: 'pending' }); } else { ctx.note(`Still running: run ${run}`); }
      return h.EXIT.timeout;
    }
  }
}

async function runs(ctx, h) {
  await hubReady(ctx, h);
  const args = { limit: ctx.flags.limit || 20 };
  if (ctx.rest[0]) { args.job = ctx.rest[0]; }
  if (ctx.flags.outcome) { args.outcome = ctx.flags.outcome; }
  const list = await h.call(ctx, 'jobs.history', args);
  if (ctx.json) { ctx.emit({ runs: list }); return h.EXIT.ok; }
  if (!list.length) { ctx.note('No runs yet.'); return h.EXIT.ok; }
  ctx.out(h.table([['RUN', 'JOB', 'STARTED', 'OUTCOME', 'TOKENS']].concat(list.map((r) => [r.run, r.name || r.job, when(r.start || r.queued), `${r.outcome}${r.reason ? `: ${r.reason}` : ''}`.slice(0, 70), r.tokens ? String(r.tokens) : '']))));
  return h.EXIT.ok;
}

async function run(ctx, h) {
  const [sub, run] = ctx.rest;
  if (!['show', 'cancel', 'wait'].includes(sub) || !run) { throw h.usageError('faustian run show|cancel|wait <run>'); }
  await hubReady(ctx, h);
  if (sub === 'wait') { return waitRun(ctx, h, run); }
  if (sub === 'cancel') {
    const r = await h.call(ctx, 'runs.cancel', { run });
    if (ctx.json) { ctx.emit(r); } else { ctx.line(`${run}: ${r.outcome || r.status}`); }
    return h.EXIT.ok;
  }
  const r = await h.call(ctx, 'runs.get', { run, transcript: true, limit: 20 });
  if (ctx.json) { ctx.emit({ run: r }); return h.EXIT.ok; }
  ctx.line(`${ctx.c.bold(r.name)} · ${r.run} · ${r.outcome}${r.reason ? `: ${r.reason}` : ''}`);
  ctx.line(ctx.c.dim(`  ${r.trigger} · ${r.account || ''} · ${when(r.start)} → ${when(r.end)} · ${r.turns || 0} turns · ${r.tokens || 0} tokens`));
  for (const d of r.decisions || []) { ctx.line(ctx.c.dim(`  ${d.what}: ${d.answer || 'waiting'} (${d.by || ''}${d.rule ? `, ${d.rule}` : ''})`)); }
  if (r.transcript) { h.printItems(ctx, r.transcript.items, r.name); }
  return h.EXIT.ok;
}

module.exports = { jobs, job, runs, run };
