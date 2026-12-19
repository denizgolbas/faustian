// One frame source per device, shared by every viewer (editor windows now; phones and agents
// later). With idb, frames come from its MJPEG stream: one long-running process whose output is
// cut into JPEGs at their start and end markers. Without idb, or while the stream starts, frames
// are screenshots. A viewer gets the newest frame when it says it is ready for one, so a slow
// viewer gets fewer frames, never a backlog; a frame equal to the last one is not sent at all.
const fs = require('fs');
const os = require('os');
const path = require('path');

const SOI = Buffer.from([0xff, 0xd8]);
const EOI = Buffer.from([0xff, 0xd9]);

/**
 * Cuts a byte stream of concatenated JPEGs into whole frames. Entropy-coded JPEG data never holds
 * a bare 0xFFD9 (0xFF bytes are stuffed with 0x00), so the first end marker after a start marker
 * ends the frame.
 */
class MjpegCutter {
  constructor(onFrame, maxFrame = 8 * 1024 * 1024) {
    this.onFrame = onFrame;
    this.maxFrame = maxFrame;
    this.buf = Buffer.alloc(0);
  }

  push(chunk) {
    this.buf = this.buf.length ? Buffer.concat([this.buf, chunk]) : chunk;
    for (;;) {
      const start = this.buf.indexOf(SOI);
      if (start < 0) { this.buf = this.buf.subarray(Math.max(0, this.buf.length - 1)); return; }
      const end = this.buf.indexOf(EOI, start + 2);
      if (end < 0) {
        // Keep the partial frame, unless something has gone wrong and it grows without end.
        this.buf = this.buf.length - start > this.maxFrame ? Buffer.alloc(0) : this.buf.subarray(start);
        return;
      }
      this.onFrame(Buffer.from(this.buf.subarray(start, end + 2)));
      this.buf = this.buf.subarray(end + 2);
    }
  }
}

/**
 * A device's frame source.
 * @param {object} o
 * @param {string} o.id The device.
 * @param {() => import('child_process').ChildProcess|null} [o.stream] Starts the MJPEG process (null when there is none).
 * @param {() => Promise<Buffer>} o.shot Takes one screenshot.
 * @param {number} [o.fps]
 * @param {number} [o.linger] How long the source runs after its last viewer leaves.
 * @param {(what: string, data?: object) => void} [o.log]
 */
class FrameSource {
  constructor(o) {
    this.o = { fps: 15, linger: 5000, log: () => {}, ...o };
    this.viewers = new Map(); // id -> { ready, send, sent }
    this.last = null;
    this.seq = 0;
    this.proc = null;
    this.shotTimer = null;
    this.stopTimer = null;
    this.running = false;
    this.streamFrames = 0;
    this.stats = { frames: 0, dropped: 0, sent: 0, since: Date.now() };
  }

  /** Adds a viewer; `send(frame, seq)` is called with each new frame it is ready for. */
  watch(id, send) {
    clearTimeout(this.stopTimer);
    this.viewers.set(id, { ready: true, send, sent: 0 });
    if (!this.running) { this.start(); } else if (this.last) { this.deliver(); }
  }

  /** The viewer has shown its last frame: it gets the newest one at once, if there is a newer one. */
  ack(id) {
    const v = this.viewers.get(id);
    if (!v) { return; }
    v.ready = true;
    this.deliver();
  }

  unwatch(id) {
    this.viewers.delete(id);
    if (!this.viewers.size) {
      clearTimeout(this.stopTimer);
      this.stopTimer = setTimeout(() => { if (!this.viewers.size) { this.stop(); } }, this.o.linger);
    }
  }

  get watched() { return this.viewers.size > 0; }

  start() {
    this.running = true;
    this.streamFrames = 0;
    this.stats = { frames: 0, dropped: 0, sent: 0, since: Date.now() };
    // A screenshot first: idb's stream takes a few seconds to start its companion.
    this.shotLoop(true);
    const proc = this.o.stream ? this.o.stream() : null;
    if (!proc) { return; }
    this.proc = proc;
    const cutter = new MjpegCutter((frame) => { this.streamFrames++; this.frame(frame); });
    proc.stdout.on('data', (d) => cutter.push(d));
    proc.on('error', () => {});
    proc.on('exit', (code) => {
      if (this.proc !== proc) { return; }
      this.proc = null;
      this.o.log('screen stream ended', { device: this.o.id, code, frames: this.streamFrames });
      // The stream died while someone watches: screenshots go on, and the stream is tried again.
      if (this.running) { this.shotLoop(false); setTimeout(() => { if (this.running && !this.proc && this.viewers.size) { this.stop(); this.start(); } }, 5000); }
    });
  }

  /** Screenshots while there is no stream (or it has not sent a frame yet). */
  shotLoop(first) {
    clearTimeout(this.shotTimer);
    const tick = async () => {
      if (!this.running || (this.proc && this.streamFrames > 0)) { return; }
      const started = Date.now();
      try { this.frame(await this.o.shot()); } catch { /* the device may be booting */ }
      if (!this.running || (this.proc && this.streamFrames > 0)) { return; }
      this.shotTimer = setTimeout(tick, Math.max(first ? 150 : 250, 1000 / this.o.fps - (Date.now() - started)));
    };
    tick();
  }

  frame(buf) {
    if (!buf || !buf.length) { return; }
    this.stats.frames++;
    if (this.last && this.last.length === buf.length && this.last.equals(buf)) { this.stats.dropped++; return; }
    this.last = buf;
    this.seq++;
    this.deliver();
  }

  deliver() {
    if (!this.last) { return; }
    for (const v of this.viewers.values()) {
      if (v.ready && v.sent !== this.seq) {
        v.ready = false;
        v.sent = this.seq;
        this.stats.sent++;
        try { v.send(this.last, this.seq); } catch { /* the viewer went away */ }
      }
    }
  }

  stop() {
    const was = this.running;
    this.running = false;
    clearTimeout(this.shotTimer);
    clearTimeout(this.stopTimer);
    if (this.proc) { const p = this.proc; this.proc = null; try { p.kill(); } catch { /* gone */ } }
    // The linger timer and the hub's shutdown may both stop a source: the stats are logged once.
    if (was) { this.o.log('screen stream stopped', { device: this.o.id, ...this.stats, seconds: Math.round((Date.now() - this.stats.since) / 1000) }); }
  }
}

/** The screens of every device, one source each. */
class Screens {
  /** @param {(id: string) => object} options What a new source of a device gets (stream, shot…). */
  constructor(options) {
    this.options = options;
    this.sources = new Map();
  }

  source(id) {
    let s = this.sources.get(id);
    if (!s) { s = new FrameSource({ id, ...this.options(id) }); this.sources.set(id, s); }
    return s;
  }

  watch(id, viewer, send) { this.source(id).watch(viewer, send); }
  ack(id, viewer) { const s = this.sources.get(id); if (s) { s.ack(viewer); } }
  unwatch(id, viewer) { const s = this.sources.get(id); if (s) { s.unwatch(viewer); } }
  /** Every source a viewer (a window that went away) was watching. */
  unwatchAll(viewer) { for (const s of this.sources.values()) { if (s.viewers.has(viewer)) { s.unwatch(viewer); } } }
  watched(id) { const s = this.sources.get(id); return !!(s && s.watched); }
  /** The newest frame of a device being watched, if any. */
  latest(id) { const s = this.sources.get(id); return s && s.running ? s.last : null; }
  stop(id) { const s = this.sources.get(id); if (s) { s.viewers.clear(); s.stop(); this.sources.delete(id); } }
  stopAll() { for (const id of [...this.sources.keys()]) { this.stop(id); } }
}

/** A screenshot read into memory, through a temporary file (simctl writes only to files). */
async function shotBuffer(take, id) {
  const dir = path.join(os.tmpdir(), 'faustian-devices');
  fs.mkdirSync(dir, { recursive: true });
  const file = path.join(dir, `${String(id).replace(/[^\w-]/g, '')}-${process.pid}-${Math.random().toString(36).slice(2, 8)}.jpg`);
  try { await take(file); return fs.readFileSync(file); } finally { fs.rmSync(file, { force: true }); }
}

module.exports = { MjpegCutter, FrameSource, Screens, shotBuffer };
