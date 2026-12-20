// The alarm clock: what starts the hub at a job's time when Faustian is closed (see "Where jobs run"
// in docs/plans/jobs.md). It does nothing but run ~/.faustian/bin/faustian-jobs, which runs
// jobs/tick.js with the current build's Node; the hub decides what is due.
//   macOS    ~/Library/LaunchAgents/dev.faustian.jobs.plist (StartCalendarInterval, RunAtLoad)
//   Linux    ~/.config/systemd/user/faustian-jobs.{timer,service} (OnCalendar, Persistent=true)
//   Windows  a Task Scheduler task "Faustian Jobs" of the user (schtasks /Create /XML), run only
//            while the user is logged on, StartWhenAvailable for times missed while off or asleep
// No administrator rights are needed anywhere. The files are rewritten when jobs change and removed
// when no job needs them; a tick is idempotent, so firing early, late or twice does no harm.
//
// Every system command goes through `system`, which runs a stand-in (FAUSTIAN_JOBS_SYSTEM_STUB, a
// Node script given the command and its arguments) when one is set: tests never reach the real
// launchd, systemd or Task Scheduler.
const fs = require('fs');
const os = require('os');
const path = require('path');
const { execFileSync, spawn } = require('child_process');
const cron = require('./cron');
const snap = require('../snap');
const msstore = require('../msstore');

const LABEL = 'dev.faustian.jobs';
const TASK = 'Faustian Jobs';
/** More calendar entries than this, and the alarm fires every five minutes instead. */
const MAX_ENTRIES = 48;
const TICK = path.join(__dirname, 'tick.js');
const DAYS = ['Sunday', 'Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday'];
const MONTHS = ['January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September', 'October', 'November', 'December'];

const home = () => os.homedir();
const binDir = () => path.join(home(), '.faustian', 'bin');
// systemd's user folder; in a test's scratch home, never one outside it.
const configDir = () => {
  const xdg = process.env.XDG_CONFIG_HOME;
  return xdg && !(scratchHome() && path.relative(home(), xdg).startsWith('..')) ? xdg : path.join(home(), '.config');
};
const paths = () => ({
  bin: path.join(binDir(), 'faustian-jobs'),
  cmd: path.join(binDir(), 'faustian-jobs.cmd'),
  vbs: path.join(binDir(), 'faustian-jobs.vbs'),
  plist: path.join(home(), 'Library', 'LaunchAgents', `${LABEL}.plist`),
  timer: path.join(configDir(), 'systemd', 'user', 'faustian-jobs.timer'),
  service: path.join(configDir(), 'systemd', 'user', 'faustian-jobs.service'),
  taskXml: path.join(home(), '.faustian', 'jobs', 'alarm-task.xml'),
  log: path.join(home(), '.faustian', 'jobs', 'tick.log'),
});

/** Runs a system command (or its stand-in in tests). Never throws. */
function system(cmd, args = [], { timeout = 20000 } = {}) {
  const stub = process.env.FAUSTIAN_JOBS_SYSTEM_STUB;
  if (!stub && scratchHome()) { return { ok: false, code: -1, out: '', err: 'not run: the home folder is not the user\'s own (a test)' }; }
  try {
    const out = stub
      ? execFileSync(process.execPath, [stub, cmd, ...args], { encoding: 'utf8', timeout, windowsHide: true, stdio: ['ignore', 'pipe', 'pipe'], env: { ...process.env, ELECTRON_RUN_AS_NODE: '1' } })
      : execFileSync(cmd, args, { encoding: 'utf8', timeout, windowsHide: true, stdio: ['ignore', 'pipe', 'pipe'] });
    return { ok: true, code: 0, out: String(out || '') };
  } catch (err) {
    return { ok: false, code: typeof err.status === 'number' ? err.status : -1, out: String(err.stdout || ''), err: String(err.stderr || err.message || '') };
  }
}

/**
 * True when HOME is not the user's own home folder (a test's scratch home): the real launchd,
 * systemd and Task Scheduler are then never touched, whatever the test forgot to set.
 */
function scratchHome() {
  try { return path.resolve(os.homedir()) !== path.resolve(os.userInfo().homedir); } catch { return false; }
}

/** Starts a system command and does not wait for it (notifications). Never throws. */
function systemLater(cmd, args = []) {
  const stub = process.env.FAUSTIAN_JOBS_SYSTEM_STUB;
  if (!stub && scratchHome()) { return false; }
  try {
    const child = stub
      ? spawn(process.execPath, [stub, cmd, ...args], { stdio: 'ignore', windowsHide: true, env: { ...process.env, ELECTRON_RUN_AS_NODE: '1' } })
      : spawn(cmd, args, { stdio: 'ignore', windowsHide: true });
    child.on('error', () => {});
    child.unref();
    return true;
  } catch { return false; }
}

/** The jobs the alarm is for: enabled, scheduled, not paused, to run when Faustian is closed. */
function alarmJobs(jobs, state = { jobs: {} }) {
  return jobs.filter(({ id, job }) => job && job.schedule && job.whenClosed && job.enabled !== false && !state.pausedAll && !((state.jobs || {})[id] || {}).paused);
}

// ---------------------------------------------------------------- the script

const quote = (s) => `'${String(s).replace(/'/g, `'\\''`)}'`;

/**
 * ~/.faustian/bin/faustian-jobs (and .cmd and .vbs on Windows): runs this build's Node with
 * tick.js. Rewritten at every start of the hub, so moving or updating the app keeps the alarm
 * working; with the app deleted, a tick writes one line to tick.log and ends. The Microsoft Store
 * build is updated while it is closed, into a new folder, so it goes through its app execution
 * alias (`faustian __jobs-tick`, see msstore.js), which follows the installed version.
 */
function scriptText(platform = process.platform, exe = process.execPath, tick = TICK, store = msstore.inStore()) {
  const p = paths();
  if (platform === 'win32') {
    const gone = `echo %DATE% %TIME% Faustian is not at ${exe} any more>> "${p.log}"`;
    return {
      cmd: [
        '@echo off',
        'rem Faustian\'s alarm clock for scheduled jobs: starts the hub, which runs what is due.',
        'rem Faustian rewrites this file each time it starts.',
        ...(store ? msstore.cmdLines('__jobs-tick', exe, tick, [gone, 'exit /b 0'], [
          'if not errorlevel 1 exit /b 0',
          `echo %DATE% %TIME% Faustian at ${exe} did not run the tick (exit %ERRORLEVEL%)>> "${p.log}"`,
          'exit /b 0',
        ]) : [
          `if not exist "${exe}" (${gone} & exit /b 0)`,
          'set ELECTRON_RUN_AS_NODE=1',
          `"${exe}" "${tick}" %*`,
        ]),
        '',
      ].join('\r\n'),
      // Task Scheduler shows a console for a .cmd; through wscript it runs hidden.
      vbs: [
        '\' Runs faustian-jobs.cmd without a window (Task Scheduler starts this).',
        `CreateObject("WScript.Shell").Run """${p.cmd}""", 0, True`,
        '',
      ].join('\r\n'),
    };
  }
  return {
    bin: [
      '#!/bin/sh',
      '# Faustian\'s alarm clock for scheduled jobs: starts the hub, which runs what is due.',
      '# Faustian rewrites this file each time it starts.',
      `EXE=${quote(snap.lasting(exe))}`,
      `TICK=${quote(snap.lasting(tick))}`,
      `if [ ! -x "$EXE" ] || [ ! -f "$TICK" ]; then echo "$(date) Faustian is not at $EXE any more" >> ${quote(p.log)}; exit 0; fi`,
      'ELECTRON_RUN_AS_NODE=1 exec "$EXE" "$TICK" "$@"',
      '',
    ].join('\n'),
  };
}

function writeIfChanged(file, text, mode = 0o600, encoding = 'utf8') {
  let old = null;
  try { old = fs.readFileSync(file); } catch { /* first time */ }
  const next = Buffer.from(text, encoding);
  if (old && old.equals(next)) { return false; }
  fs.mkdirSync(path.dirname(file), { recursive: true, mode: 0o700 });
  fs.writeFileSync(`${file}.tmp`, next, { mode });
  fs.renameSync(`${file}.tmp`, file);
  try { fs.chmodSync(file, mode); } catch { /* Windows */ }
  return true;
}

function writeScript(platform = process.platform) {
  const t = scriptText(platform);
  const p = paths();
  if (t.cmd) { writeIfChanged(p.cmd, t.cmd, 0o700); writeIfChanged(p.vbs, t.vbs, 0o700); return p.cmd; }
  writeIfChanged(p.bin, t.bin, 0o700);
  return p.bin;
}

// ---------------------------------------------------------------- calendars

/**
 * A job's times as calendar entries `{Minute?, Hour?, Day?, Month?, Weekday?}` (a missing field is
 * any), or null when they cannot be written that way (another time zone).
 */
function entriesOf(job) {
  let s;
  try { s = cron.parse(job.schedule); } catch { return []; }
  if (s.tz !== 'local') { return null; }
  if (s.kind === 'at') { return [{ Month: s.at.mo, Day: s.at.d, Hour: s.at.h, Minute: s.at.mi }]; }
  const field = (list, size, key) => (list.length === size ? [{}] : list.map((v) => ({ [key]: v })));
  const days = [];
  if (s.dayAny && s.weekdayAny) { days.push({}); }
  else {
    if (!s.dayAny) { days.push(...s.day.map((d) => ({ Day: d }))); }
    if (!s.weekdayAny) { days.push(...[...new Set(s.weekday)].map((w) => ({ Weekday: w }))); }
  }
  const out = [];
  for (const mo of field(s.month, 12, 'Month')) {
    for (const d of days) {
      for (const h of field(s.hour, 24, 'Hour')) {
        for (const mi of field(s.minute, 60, 'Minute')) {
          out.push({ ...mi, ...h, ...d, ...mo });
          if (out.length > MAX_ENTRIES * 4) { return out; }
        }
      }
    }
  }
  return out;
}

/** Every alarm job's entries together; null means "every five minutes". */
function calendar(jobs) {
  const all = [];
  for (const { job } of jobs) {
    const e = entriesOf(job);
    if (e === null) { return null; }
    all.push(...e);
  }
  const unique = [...new Map(all.map((e) => [JSON.stringify(e), e])).values()];
  return unique.length > MAX_ENTRIES ? null : unique;
}

const esc = (s) => String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');

/** The launchd agent's plist for the alarm jobs. */
function plist(jobs, bin = paths().bin) {
  const cal = calendar(jobs);
  const dict = (e) => `\t\t<dict>\n${Object.entries(e).map(([k, v]) => `\t\t\t<key>${k}</key>\n\t\t\t<integer>${v}</integer>\n`).join('')}\t\t</dict>\n`;
  const when = cal === null
    ? '\t<key>StartInterval</key>\n\t<integer>300</integer>\n'
    : `\t<key>StartCalendarInterval</key>\n\t<array>\n${cal.map(dict).join('')}\t</array>\n`;
  return `<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
\t<key>Label</key>
\t<string>${LABEL}</string>
\t<key>Comment</key>
\t<string>Faustian: starts the hub for scheduled jobs. Faustian writes and removes this file.</string>
\t<key>ProgramArguments</key>
\t<array>
\t\t<string>${esc(bin)}</string>
\t</array>
\t<key>RunAtLoad</key>
\t<true/>
${when}\t<key>ProcessType</key>
\t<string>Background</string>
\t<key>StandardOutPath</key>
\t<string>${esc(paths().log)}</string>
\t<key>StandardErrorPath</key>
\t<string>${esc(paths().log)}</string>
</dict>
</plist>
`;
}

/** A job's times as systemd OnCalendar values. */
function onCalendar(job) {
  let s;
  try { s = cron.parse(job.schedule); } catch { return []; }
  const zone = s.tz === 'local' ? '' : ` ${s.tz}`;
  const p2 = (n) => String(n).padStart(2, '0');
  if (s.kind === 'at') { return [`${s.at.y}-${p2(s.at.mo)}-${p2(s.at.d)} ${p2(s.at.h)}:${p2(s.at.mi)}:00${zone}`]; }
  const list = (values, size) => (values.length === size ? '*' : values.map(p2).join(','));
  const time = `${list(s.hour, 24)}:${list(s.minute, 60)}:00`;
  const month = list(s.month, 12);
  const names = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat'];
  const out = [];
  if (s.dayAny && s.weekdayAny) { out.push(`*-${month}-* ${time}`); }
  if (!s.weekdayAny) { out.push(`${[...new Set(s.weekday)].map((w) => names[w]).join(',')} *-${month}-* ${time}`); }
  if (!s.dayAny) { out.push(`*-${month}-${list(s.day, 31)} ${time}`); }
  return out.map((x) => x + zone);
}

/** The systemd user timer and service for the alarm jobs. */
function systemdUnits(jobs, bin = paths().bin) {
  const calendars = [...new Set(jobs.flatMap(({ job }) => onCalendar(job)))];
  const service = [
    '# Faustian: starts the hub for scheduled jobs. Faustian writes and removes this file.',
    '[Unit]',
    'Description=Faustian scheduled jobs',
    '',
    '[Service]',
    'Type=oneshot',
    `ExecStart=${bin.replace(/%/g, '%%')}`,
    '',
  ].join('\n');
  const timer = [
    '# Faustian: starts the hub for scheduled jobs. Faustian writes and removes this file.',
    '# To wake the computer for a job, WakeSystem=true can be added here by hand (it may need privileges).',
    '[Unit]',
    'Description=Faustian scheduled jobs',
    '',
    '[Timer]',
    ...calendars.map((c) => `OnCalendar=${c}`),
    'Persistent=true',
    'Unit=faustian-jobs.service',
    '',
    '[Install]',
    'WantedBy=timers.target',
    '',
  ].join('\n');
  return { service, timer };
}

/** A job's times as Task Scheduler triggers (XML), or null for "every five minutes". */
function taskTriggers(jobs) {
  const out = [];
  const start = (h, mi) => `2026-01-01T${String(h).padStart(2, '0')}:${String(mi).padStart(2, '0')}:00`;
  for (const { job } of jobs) {
    let s;
    try { s = cron.parse(job.schedule); } catch { continue; }
    if (s.tz !== 'local') { return null; }
    if (s.kind === 'at') {
      const p2 = (n) => String(n).padStart(2, '0');
      out.push(`<TimeTrigger><StartBoundary>${s.at.y}-${p2(s.at.mo)}-${p2(s.at.d)}T${p2(s.at.h)}:${p2(s.at.mi)}:00</StartBoundary><Enabled>true</Enabled></TimeTrigger>`);
      continue;
    }
    const months = `<Months>${s.month.map((m) => `<${MONTHS[m - 1]} />`).join('')}</Months>`;
    const weekdays = `<DaysOfWeek>${[...new Set(s.weekday)].map((w) => `<${DAYS[w]} />`).join('')}</DaysOfWeek>`;
    const schedules = [];
    if (s.dayAny && s.weekdayAny) {
      schedules.push(s.month.length === 12 ? '<ScheduleByDay><DaysInterval>1</DaysInterval></ScheduleByDay>'
        : `<ScheduleByMonth><DaysOfMonth>${Array.from({ length: 31 }, (_, i) => `<Day>${i + 1}</Day>`).join('')}</DaysOfMonth>${months}</ScheduleByMonth>`);
    }
    if (!s.weekdayAny) {
      schedules.push(s.month.length === 12 ? `<ScheduleByWeek><WeeksInterval>1</WeeksInterval>${weekdays}</ScheduleByWeek>`
        : `<ScheduleByMonthDayOfWeek><Weeks><Week>1</Week><Week>2</Week><Week>3</Week><Week>4</Week><Week>Last</Week></Weeks>${weekdays}${months}</ScheduleByMonthDayOfWeek>`);
    }
    if (!s.dayAny) { schedules.push(`<ScheduleByMonth><DaysOfMonth>${s.day.map((d) => `<Day>${d}</Day>`).join('')}</DaysOfMonth>${months}</ScheduleByMonth>`); }
    for (const h of s.hour) {
      for (const mi of s.minute) {
        for (const sched of schedules) {
          out.push(`<CalendarTrigger><StartBoundary>${start(h, mi)}</StartBoundary><Enabled>true</Enabled>${sched}</CalendarTrigger>`);
          if (out.length > MAX_ENTRIES) { return null; }
        }
      }
    }
  }
  return [...new Set(out)];
}

/** The Task Scheduler task for the alarm jobs: the user's own, run only while logged on. */
function taskXml(jobs, vbs = paths().vbs) {
  let triggers = taskTriggers(jobs);
  if (triggers === null) {
    triggers = ['<CalendarTrigger><Repetition><Interval>PT5M</Interval><Duration>P1D</Duration><StopAtDurationEnd>false</StopAtDurationEnd></Repetition><StartBoundary>2026-01-01T00:00:00</StartBoundary><Enabled>true</Enabled><ScheduleByDay><DaysInterval>1</DaysInterval></ScheduleByDay></CalendarTrigger>'];
  }
  return `<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo>
    <Description>Faustian: starts the hub for scheduled jobs. Faustian makes and removes this task.</Description>
    <URI>\\${TASK}</URI>
  </RegistrationInfo>
  <Triggers>
    ${triggers.join('\n    ')}
  </Triggers>
  <Principals>
    <Principal id="Author">
      <LogonType>InteractiveToken</LogonType>
      <RunLevel>LeastPrivilege</RunLevel>
    </Principal>
  </Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <AllowHardTerminate>true</AllowHardTerminate>
    <StartWhenAvailable>true</StartWhenAvailable>
    <RunOnlyIfNetworkAvailable>false</RunOnlyIfNetworkAvailable>
    <IdleSettings>
      <StopOnIdleEnd>false</StopOnIdleEnd>
      <RestartOnIdle>false</RestartOnIdle>
    </IdleSettings>
    <AllowStartOnDemand>true</AllowStartOnDemand>
    <Enabled>true</Enabled>
    <Hidden>false</Hidden>
    <RunOnlyIfIdle>false</RunOnlyIfIdle>
    <WakeToRun>false</WakeToRun>
    <ExecutionTimeLimit>PT10M</ExecutionTimeLimit>
    <Priority>7</Priority>
  </Settings>
  <Actions Context="Author">
    <Exec>
      <Command>wscript.exe</Command>
      <Arguments>//B //Nologo "${esc(vbs)}"</Arguments>
    </Exec>
  </Actions>
</Task>
`;
}

// ---------------------------------------------------------------- installing

const uid = () => (typeof process.getuid === 'function' ? process.getuid() : 0);
const exists = (f) => { try { fs.statSync(f); return true; } catch { return false; } };
function remove(f) { try { fs.unlinkSync(f); return true; } catch { return false; } }

/**
 * Makes the alarm match the jobs: written (and loaded) when some job needs it, removed when none
 * does. Changes nothing when it already matches. Returns what it did, for the log.
 * @param {{id: string, job: object}[]} jobs every valid job, normalized
 * @param {object} state jobs/state.json
 * @param {{enabled?: boolean, platform?: string}} [opts]
 */
function sync(jobs, state, { enabled = true, platform = process.platform } = {}) {
  const wanted = enabled ? alarmJobs(jobs, state) : [];
  const p = paths();
  if (platform === 'darwin') {
    if (!wanted.length) {
      if (!exists(p.plist)) { return { action: 'none' }; }
      system('launchctl', ['bootout', `gui/${uid()}/${LABEL}`]);
      remove(p.plist);
      return { action: 'removed', file: p.plist };
    }
    writeScript(platform);
    if (!writeIfChanged(p.plist, plist(wanted, p.bin), 0o644)) { return { action: 'unchanged', file: p.plist }; }
    system('launchctl', ['bootout', `gui/${uid()}/${LABEL}`]);
    const loaded = system('launchctl', ['bootstrap', `gui/${uid()}`, p.plist]);
    return { action: 'written', file: p.plist, loaded: loaded.ok, error: loaded.ok ? '' : (loaded.err || '').trim().slice(0, 200) };
  }
  if (platform === 'win32') {
    if (!wanted.length) {
      if (!exists(p.taskXml)) { return { action: 'none' }; }
      system('schtasks', ['/Delete', '/TN', TASK, '/F']);
      remove(p.taskXml);
      return { action: 'removed', task: TASK };
    }
    writeScript(platform);
    // schtasks reads the task's XML as UTF-16 with a byte order mark.
    if (!writeIfChanged(p.taskXml, '﻿' + taskXml(wanted, p.vbs), 0o600, 'utf16le')) { return { action: 'unchanged', task: TASK }; }
    const made = system('schtasks', ['/Create', '/TN', TASK, '/XML', p.taskXml, '/F']);
    return { action: 'written', task: TASK, file: p.taskXml, loaded: made.ok, error: made.ok ? '' : (made.err || made.out || '').trim().slice(0, 200) };
  }
  if (!wanted.length) {
    if (!exists(p.timer)) { return { action: 'none' }; }
    system('systemctl', ['--user', 'disable', '--now', 'faustian-jobs.timer']);
    remove(p.timer);
    remove(p.service);
    system('systemctl', ['--user', 'daemon-reload']);
    return { action: 'removed', file: p.timer };
  }
  writeScript(platform);
  const units = systemdUnits(wanted, p.bin);
  const a = writeIfChanged(p.service, units.service, 0o644);
  const b = writeIfChanged(p.timer, units.timer, 0o644);
  if (!a && !b) { return { action: 'unchanged', file: p.timer }; }
  system('systemctl', ['--user', 'daemon-reload']);
  const loaded = system('systemctl', ['--user', 'enable', '--now', 'faustian-jobs.timer']);
  return { action: 'written', file: p.timer, loaded: loaded.ok, error: loaded.ok ? '' : (loaded.err || '').trim().slice(0, 200) };
}

/**
 * Whether the alarm is there and allowed to fire: `{installed, active, note}`. `note`: why jobs run
 * only while Faustian is open (`backgroundOff`: turned off in Login Items, or the task is disabled;
 * `noLinger`: Linux runs user timers only while the user is logged in).
 */
function status(platform = process.platform) {
  const p = paths();
  if (platform === 'darwin') {
    if (!exists(p.plist)) { return { installed: false, active: false, note: '' }; }
    const disabled = system('launchctl', ['print-disabled', `gui/${uid()}`]);
    const off = disabled.ok && new RegExp(`"${LABEL.replace(/\./g, '\\.')}"\\s*=>\\s*(disabled|true)`).test(disabled.out);
    const loaded = system('launchctl', ['print', `gui/${uid()}/${LABEL}`]).ok;
    return { installed: true, active: !off && loaded, note: off || !loaded ? 'backgroundOff' : '' };
  }
  if (platform === 'win32') {
    if (!exists(p.taskXml)) { return { installed: false, active: false, note: '' }; }
    const q = system('schtasks', ['/Query', '/TN', TASK, '/FO', 'LIST']);
    const off = !q.ok || /Disabled|Devre D/i.test(q.out);
    return { installed: true, active: !off, note: off ? 'backgroundOff' : '' };
  }
  if (!exists(p.timer)) { return { installed: false, active: false, note: '' }; }
  const user = (() => { try { return os.userInfo().username; } catch { return process.env.USER || ''; } })();
  const linger = system('loginctl', ['show-user', user, '-p', 'Linger']);
  return { installed: true, active: true, note: linger.ok && /Linger=no/.test(linger.out) ? 'noLinger' : '' };
}

/**
 * The command that wakes the computer before a job, for the user to run once (never run by
 * Faustian): `pmset` on macOS (it needs an administrator and keeps one repeating wake time), a
 * line for the timer on Linux, and on Windows the task's own "wake the computer" setting.
 */
function wakeHint(job, platform = process.platform) {
  let s;
  try { s = cron.parse(job.schedule); } catch { return null; }
  if (platform === 'darwin') {
    if (s.kind !== 'cron' || s.tz !== 'local' || s.hour.length !== 1 || s.minute.length !== 1) { return null; }
    // Five minutes before the job, on its weekdays.
    let h = s.hour[0];
    let mi = s.minute[0] - 5;
    if (mi < 0) { mi += 60; h = (h + 23) % 24; }
    const letters = ['U', 'M', 'T', 'W', 'R', 'F', 'S'];
    const days = s.weekdayAny ? 'MTWRFSU' : [...new Set(s.weekday)].sort().map((w) => letters[w]).join('');
    const p2 = (n) => String(n).padStart(2, '0');
    return { command: `sudo pmset repeat wakeorpoweron ${days} ${p2(h)}:${p2(mi)}:00`, note: 'replacesOtherWake' };
  }
  // Windows: the task's own "Wake the computer to run this task" (Task Scheduler, Conditions), with
  // wake timers allowed in the power options. Faustian leaves both to the user.
  if (platform === 'win32') { return { command: '', note: 'windowsWake' }; }
  return { command: 'WakeSystem=true', note: 'linuxWake' };
}

/**
 * A notification from the system itself, for when no Faustian window is open: says what to open,
 * never the prompt or the reply. Best effort.
 */
function notify(title, body, platform = process.platform) {
  const t = String(title).slice(0, 120);
  const b = String(body).slice(0, 300);
  if (platform === 'darwin') { return systemLater('osascript', ['-e', `display notification ${JSON.stringify(b)} with title ${JSON.stringify(t)}`]); }
  if (platform === 'win32') {
    const ps = [
      'Add-Type -AssemblyName System.Windows.Forms',
      '$n = New-Object System.Windows.Forms.NotifyIcon',
      '$n.Icon = [System.Drawing.SystemIcons]::Information',
      '$n.Visible = $true',
      `$n.ShowBalloonTip(10000, '${t.replace(/'/g, "''")}', '${b.replace(/'/g, "''")}', 'Info')`,
      'Start-Sleep -Seconds 10',
      '$n.Dispose()',
    ].join('; ');
    return systemLater('powershell.exe', ['-NoLogo', '-NoProfile', '-NonInteractive', '-EncodedCommand', Buffer.from(ps, 'utf16le').toString('base64')]);
  }
  return systemLater('notify-send', ['--app-name=Faustian', t, b]);
}

module.exports = { LABEL, TASK, MAX_ENTRIES, paths, system, systemLater, scratchHome, alarmJobs, scriptText, writeScript, entriesOf, calendar, plist, onCalendar, systemdUnits, taskTriggers, taskXml, sync, status, wakeHint, notify };
