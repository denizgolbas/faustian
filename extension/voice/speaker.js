// Speech output for voice mode, with the system's own free voices only: macOS `say` (Yelda, the
// Turkish voice that comes with macOS), Windows' System.Speech through PowerShell (a Turkish voice
// when one is installed), and on Linux spd-say or espeak-ng when present. One sentence at a time,
// in a queue; stop() cuts the sentence being said and empties the queue (barge-in, "sus").
const { spawn } = require('child_process');

/** Words per minute of macOS's voices at rate 1; a repeat is said at 0.85 of it. */
const MAC_WPM = 185;

/** The command that says `text`, for this platform: [file, args] or null when none is there. */
function command(text, { rate = 1, voice = 'Yelda', platform = process.platform } = {}) {
  const r = Math.max(0.5, Math.min(1.5, Number(rate) || 1));
  if (platform === 'darwin') { return ['say', ['-v', voice || 'Yelda', '-r', String(Math.round(MAC_WPM * r)), '--', text]]; }
  if (platform === 'win32') {
    // The text goes in through an environment variable, never into the script itself.
    const script = 'Add-Type -AssemblyName System.Speech; $s = New-Object System.Speech.Synthesis.SpeechSynthesizer; '
      + "$v = $s.GetInstalledVoices() | Where-Object { $_.VoiceInfo.Culture.Name -eq 'tr-TR' } | Select-Object -First 1; if ($v) { $s.SelectVoice($v.VoiceInfo.Name) }; "
      + `$s.Rate = ${Math.round((r - 1) * 10)}; $s.Speak($env:FAUSTIAN_SAY)`;
    return ['powershell.exe', ['-NoProfile', '-NonInteractive', '-Command', script]];
  }
  return ['spd-say', ['-w', '-l', 'tr', '-r', String(Math.round((r - 1) * 100)), '--', text]];
}

class Speaker {
  /** @param {{voice?: string, run?: typeof spawn, log?: Function}} [opts] */
  constructor(opts = {}) {
    this.voice = opts.voice || 'Yelda';
    this.run = opts.run || spawn;
    this.log = opts.log || (() => {});
    this.queue = [];
    this.child = null;
    this.busy = false;
  }

  /** Says a sentence after those before it; resolves { completed } once it is said or cut. */
  speak(text, opts = {}) {
    return new Promise((resolve) => {
      this.queue.push({ text: String(text || ''), rate: opts.rate || 1, resolve });
      this.next();
    });
  }

  next() {
    if (this.busy) { return; }
    const job = this.queue.shift();
    if (!job) { return; }
    this.busy = true;
    const finish = (completed) => { this.busy = false; this.child = null; job.resolve({ completed }); this.next(); };
    const [file, args] = command(job.text, { rate: job.rate, voice: this.voice });
    let child;
    try { child = this.run(file, args, { stdio: 'ignore', env: { ...process.env, FAUSTIAN_SAY: job.text }, windowsHide: true }); } catch (err) { this.log('voice say failed', { error: err.message }); finish(false); return; }
    this.child = child;
    let over = false;
    child.on('error', (err) => {
      if (over) { return; }
      over = true;
      // spd-say missing on Linux: espeak-ng is the other free voice there.
      if (file === 'spd-say' && err.code === 'ENOENT') { this.fallback(job, finish); return; }
      this.log('voice say failed', { error: err.message });
      finish(false);
    });
    child.on('exit', (code, signal) => { if (!over) { over = true; finish(code === 0 && !signal); } });
  }

  fallback(job, finish) {
    let child;
    try { child = this.run('espeak-ng', ['-v', 'tr', '-s', String(Math.round(160 * job.rate)), '--', job.text], { stdio: 'ignore' }); } catch { finish(false); return; }
    this.child = child;
    child.on('error', () => finish(false));
    child.on('exit', (code, signal) => finish(code === 0 && !signal));
  }

  /** Cuts what is being said and drops what waits; their promises resolve as not completed. */
  stop() {
    const waiting = this.queue.splice(0);
    for (const j of waiting) { j.resolve({ completed: false }); }
    if (this.child) { try { this.child.kill(); } catch { /* already gone */ } }
  }
}

module.exports = { Speaker, command, MAC_WPM };
