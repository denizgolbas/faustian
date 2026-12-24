// Speech input for voice mode: Turkish speech recognition on this computer, free and offline.
// On macOS a small Swift helper (voice/listen.swift) drives SFSpeechRecognizer with tr-TR and
// requiresOnDeviceRecognition: no audio leaves the Mac, nothing is paid for, and it refuses rather
// than fall back to Apple's servers. The helper comes built with Faustian (build/build.sh); in a
// development window it is built once with swiftc into the extension's storage. Other platforms
// have no recognizer yet: voice mode still speaks there, and the owner answers on the screen.
//
// listen() resolves one utterance: { text, confidence, alternatives } or { error, code }, where
// `code` is 'denied' (the owner said no to the microphone or speech recognition), 'unavailable'
// (no on-device Turkish, no microphone, not macOS) or 'failed'.
const fs = require('fs');
const path = require('path');
const crypto = require('crypto');
const { spawn, execFile } = require('child_process');
const grammar = require('./grammar');

const SOURCE = path.join(__dirname, 'listen.swift');
const PLIST = path.join(__dirname, 'listen-Info.plist');
const SHIPPED = path.join(__dirname, 'bin', 'faustian-listen');
/** The identifier the helper is signed with: macOS keeps its microphone and speech answers by it. */
const IDENTIFIER = 'dev.faustian.listen';

/** The helper's version: a hash of its source, so a changed source is built again. */
const sourceHash = () => crypto.createHash('sha256').update(fs.readFileSync(SOURCE)).update(fs.readFileSync(PLIST)).digest('hex').slice(0, 12);

/** The swiftc and codesign lines that build the helper into `out`. */
function buildSteps(out) {
  return [
    ['swiftc', ['-O', '-o', out, SOURCE, '-Xlinker', '-sectcreate', '-Xlinker', '__TEXT', '-Xlinker', '__info_plist', '-Xlinker', PLIST]],
    ['codesign', ['-s', '-', '-i', IDENTIFIER, '-f', out]],
  ];
}

const run = (file, args) => new Promise((resolve, reject) => execFile(file, args, { timeout: 180000 }, (err, stdout, stderr) => (err ? reject(new Error(String(stderr || err.message).trim().split('\n').slice(-3).join(' '))) : resolve())));

class Listener {
  /** @param {{storage?: string, platform?: string, log?: Function, locale?: string}} opts */
  constructor(opts = {}) {
    this.storage = opts.storage || '';
    this.platform = opts.platform || process.platform;
    this.log = opts.log || (() => {});
    this.locale = opts.locale || 'tr-TR';
    this.child = null;
    this.building = null;
  }

  /** Whether speech can be heard on this platform at all. */
  supported() { return this.platform === 'darwin'; }

  /** The helper's path, built first when needed; rejects when it cannot be had. */
  async helper() {
    if (!this.supported()) { throw new Error('speech recognition is only on macOS for now'); }
    if (fs.existsSync(SHIPPED)) { return SHIPPED; }
    if (!this.storage) { throw new Error('no place to build the speech helper'); }
    const out = path.join(this.storage, 'voice', `faustian-listen-${sourceHash()}`);
    if (fs.existsSync(out)) { return out; }
    if (!this.building) {
      this.building = (async () => {
        fs.mkdirSync(path.dirname(out), { recursive: true });
        const tmp = `${out}.part`;
        const steps = buildSteps(tmp);
        this.log('voice building helper', {});
        for (const [file, args] of steps) { await run(file, args); }
        fs.renameSync(tmp, out);
        return out;
      })().finally(() => { this.building = null; });
    }
    return this.building;
  }

  /** Whether it is listening now. */
  listening() { return !!this.child; }

  /**
   * Listens for one utterance: until a short silence after speech, `seconds`, or stop().
   * `onReady` is called once the microphone is open; `onPartial` with what is heard so far.
   */
  async listen({ seconds = 8, onReady, onPartial, file, check } = {}) {
    if (this.child) { return { error: 'already listening' }; }
    let bin;
    try { bin = await this.helper(); } catch (err) { return { error: err.message, code: this.supported() ? 'failed' : 'unavailable' }; }
    const args = ['--locale', this.locale, '--seconds', String(seconds), '--hints', grammar.hints().join(',')];
    if (file) { args.push('--file', file); }
    if (check) { args.push('--check'); }
    return new Promise((resolve) => {
      let child;
      try { child = spawn(bin, args, { stdio: ['pipe', 'pipe', 'pipe'] }); } catch (err) { resolve({ error: err.message, code: 'failed' }); return; }
      this.child = child;
      let buf = '';
      let result = null;
      const guard = setTimeout(() => { try { child.kill(); } catch { /* gone */ } }, (check ? 70 : seconds + 8) * 1000);
      child.stdout.on('data', (d) => {
        buf += d;
        let i;
        while ((i = buf.indexOf('\n')) >= 0) {
          const line = buf.slice(0, i);
          buf = buf.slice(i + 1);
          let m;
          try { m = JSON.parse(line); } catch { continue; }
          if (m.t === 'ready' && onReady) { onReady(); }
          if (m.t === 'partial' && onPartial) { onPartial(String(m.text || '')); }
          if (m.t === 'final') { result = { text: String(m.text || ''), confidence: Number(m.confidence) || 0, alternatives: Array.isArray(m.alternatives) ? m.alternatives : [] }; }
          if (m.t === 'error') { result = { error: String(m.error || 'speech recognition failed'), code: ['denied', 'unavailable'].includes(m.code) ? m.code : 'failed' }; }
          if (m.t === 'ok') { result = { ok: true }; }
        }
      });
      child.stderr.on('data', () => {});
      child.on('error', (err) => { result = result || { error: err.message, code: 'failed' }; });
      child.on('close', (code, signal) => {
        clearTimeout(guard);
        this.child = null;
        // macOS ends a process that asks for the microphone or speech without a usage text.
        resolve(result || { error: signal ? `speech helper ended (${signal})` : `speech helper exited with ${code}`, code: 'failed' });
      });
    });
  }

  /**
   * Asks macOS for the microphone and speech recognition once, listening to nothing: { ok } or
   * { error, code }. A minute at most, for the owner to answer the system's question.
   */
  check() { return this.listen({ seconds: 1, check: true }); }

  /** Push-to-talk pressed again: the listen ends now and what was heard is used. */
  stop() { if (this.child) { try { this.child.stdin.write('stop\n'); this.child.stdin.end(); } catch { /* gone */ } } }

  /** Ends a listen without using it. */
  cancel() { if (this.child) { try { this.child.kill(); } catch { /* gone */ } } }
}

module.exports = { Listener, buildSteps, IDENTIFIER, SHIPPED };
