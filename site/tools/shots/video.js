// Short videos for the website, with nothing installed: the frames come from Chrome's own screencast
// of a page (CDP's Page.startScreencast: the page only, so no menu bar, no notifications, no other
// apps), and Chrome encodes them too, as it does the WebP stills. A canvas plays the frames back at
// their recorded times and two MediaRecorders write it at once:
//
//   name.mp4   H.264, for Safari (the iPhone above all) and everything else
//   name.webm  VP9, for a browser without H.264
//   name-poster.webp, name-poster-1x.webp   the last frame, which is what shows before it plays
//
// Neither file has a sound track. A video longer than 15 seconds or heavier than 2 MB is not saved.
const fs = require('fs');
const path = require('path');
const { saveWebp } = require('./capture');

const MAX_SECONDS = 15;
const MAX_BYTES = 2e6;

/**
 * Starts recording a page through its CDP session. `width`×`height` is the size of the frames
 * (the page's size in CSS pixels, whatever its device scale).
 * Returns { mark(x, y, down), stop() }: mark() notes where the pointer is, for the dot the video
 * shows (the screencast has no cursor); stop() resolves with the recording.
 */
async function startRecording(cdp, { width, height, quality = 88 }) {
  const frames = [];
  const pointer = [];
  const onFrame = (f) => {
    frames.push({ t: f.metadata.timestamp, data: f.data });
    cdp.send('Page.screencastFrameAck', { sessionId: f.sessionId }).catch(() => {});
  };
  cdp.on('Page.screencastFrame', onFrame);
  await cdp.send('Page.startScreencast', { format: 'jpeg', quality, maxWidth: width, maxHeight: height, everyNthFrame: 1 });
  const started = Date.now() / 1000;
  return {
    mark(x, y, down = false) { pointer.push({ t: Date.now() / 1000, x, y, down }); },
    async stop() {
      const ended = Date.now() / 1000;
      await cdp.send('Page.stopScreencast').catch(() => {});
      cdp.off('Page.screencastFrame', onFrame);
      return { frames, pointer, started, ended, width, height };
    },
  };
}

/** Moves the real mouse of a Playwright page (none: a finger) and notes its way for the video's dot. */
async function glide(page, rec, from, to, { ms = 320 } = {}) {
  const t0 = Date.now();
  for (;;) {
    const k = Math.min(1, (Date.now() - t0) / ms);
    const e = k * k * (3 - 2 * k);
    const x = from.x + (to.x - from.x) * e;
    const y = from.y + (to.y - from.y) * e;
    if (page) { await page.mouse.move(x, y); }
    rec.mark(x, y, false);
    if (k >= 1) { return; }
    await new Promise((r) => setTimeout(r, 16));
  }
}

/** Notes a press at a point: the dot shows a ring for a moment. */
async function press(rec, at, ms = 160) {
  rec.mark(at.x, at.y, true);
  await new Promise((r) => setTimeout(r, ms));
  rec.mark(at.x, at.y, false);
}

/**
 * Encodes recordings into name.mp4, name.webm and the poster, in `dir`.
 * - `parts` is one recording, or several drawn side by side on one canvas (the window and the
 *   phone): [{ rec, crop: {x, y, width, height}, at: {x, y, width, height}, radius }], where
 *   `crop` is in the recording's own pixels and `at` on the canvas.
 * - `size` is the canvas, in pixels. A part's `poster` is a PNG of its page at the end, at twice
 *   the recording's size: with one for every part the poster is sharp on 2× screens too.
 * - `cuts` are stretches of time left out, as [from, to] in seconds since 1970 (Date.now() / 1000).
 * `page` is any page of a Chrome that Playwright drives: it does the encoding.
 */
async function encode(page, parts, dir, name, { size, from, to, cuts = [], background = '#0b0b0d', bitrate = 900e3 }) {
  const start = from || Math.max(...parts.map((p) => p.rec.started));
  const end = to || Math.min(...parts.map((p) => p.rec.ended));
  // A cut (a wait nobody wants to watch, such as a build) is left out: the times after it move up.
  const at = (t) => t - start - cuts.reduce((sum, [a, b]) => sum + Math.max(0, Math.min(t, b) - Math.max(start, a)), 0);
  const seconds = at(end);
  if (seconds > MAX_SECONDS) { throw new Error(`${name}: ${seconds.toFixed(1)} s, over the ${MAX_SECONDS} s a site video may last; nothing was saved`); }
  const job = {
    size, background, bitrate, seconds,
    parts: parts.map((p) => ({
      crop: p.crop || { x: 0, y: 0, width: p.rec.width, height: p.rec.height },
      at: p.at || { x: 0, y: 0, width: size.width, height: size.height },
      radius: p.radius || 0,
      poster: p.poster ? p.poster.toString('base64') : null,
      // The last frame from before the start too, so the first moment is not empty; of the frames
      // in a cut (or closer together than the video's 30 a second) only the last one counts.
      frames: p.rec.frames.filter((f, i, all) => f.t <= end && (f.t >= start || !all[i + 1] || all[i + 1].t > start))
        .map((f) => ({ t: Math.max(0, at(f.t)), data: f.data }))
        .filter((f, i, all) => !all[i + 1] || all[i + 1].t - f.t > 1 / 60),
      pointer: p.rec.pointer.filter((m) => m.t >= start && m.t <= end).map((m) => ({ ...m, t: at(m.t) })),
    })),
  };
  // The frames go to the page a few at a time, as JPEG blobs; each is decoded only when its
  // moment is near, so a long recording does not fill the memory.
  const frames = job.parts.map((p) => p.frames);
  for (const p of job.parts) { p.frames = p.frames.map((f) => ({ t: f.t })); }
  await page.evaluate(() => { window.shotFrames = []; });
  for (let part = 0; part < frames.length; part++) {
    for (let i = 0; i < frames[part].length; i += 24) {
      await page.evaluate(async ({ part: n, at: first, list }) => {
        window.shotFrames[n] = window.shotFrames[n] || [];
        for (let k = 0; k < list.length; k++) { window.shotFrames[n][first + k] = await (await fetch(`data:image/jpeg;base64,${list[k]}`)).blob(); }
      }, { part, at: i, list: frames[part].slice(i, i + 24).map((f) => f.data) });
    }
  }
  const out = await page.evaluate(async (j) => {
    const canvas = document.createElement('canvas');
    canvas.width = j.size.width;
    canvas.height = j.size.height;
    const g = canvas.getContext('2d');
    g.imageSmoothingQuality = 'high';
    j.parts.forEach((p, n) => { p.frames.forEach((f, i) => { f.blob = window.shotFrames[n][i]; }); p.shown = null; });
    /** Decodes the frames of the next moments and lets go of the ones that are over. */
    const ready = async (t) => {
      for (const p of j.parts) {
        let current = 0;
        p.frames.forEach((f, i) => { if (f.t <= t) { current = i; } });
        for (let i = 0; i < p.frames.length; i++) {
          const f = p.frames[i];
          const near = i >= current && (i === current || f.t <= t + 0.5);
          if (near && !f.image && !f.loading) { f.loading = createImageBitmap(f.blob).then((b) => { f.image = b; }); }
          if (i < current && f.image && f !== p.shown) { f.image.close(); f.image = null; f.loading = null; }
        }
        await p.frames[current].loading;
      }
    };
    await ready(0);
    const draw = (t) => {
      g.fillStyle = j.background;
      g.fillRect(0, 0, canvas.width, canvas.height);
      for (const p of j.parts) {
        let frame = null;
        for (const f of p.frames) { if (f.t <= t && f.image) { frame = f; } else if (f.t > t) { break; } }
        // Before the first frame's own moment (a still page sends none for a while), the first one.
        frame = frame || p.shown || p.frames[0];
        if (!frame || !frame.image) { continue; }
        p.shown = frame;
        g.save();
        if (p.radius) { g.beginPath(); g.roundRect(p.at.x, p.at.y, p.at.width, p.at.height, p.radius); g.clip(); }
        g.drawImage(frame.image, p.crop.x, p.crop.y, p.crop.width, p.crop.height, p.at.x, p.at.y, p.at.width, p.at.height);
        g.restore();
        // The pointer: a soft dot where the script's mouse (or finger) is, a ring while it presses.
        let m = null;
        for (const q of p.pointer) { if (q.t <= t) { m = q; } else { break; } }
        if (m && t - p.pointer[p.pointer.length - 1].t < 1.2) {
          const x = p.at.x + (m.x - p.crop.x) * p.at.width / p.crop.width;
          const y = p.at.y + (m.y - p.crop.y) * p.at.height / p.crop.height;
          if (x >= p.at.x && x <= p.at.x + p.at.width && y >= p.at.y && y <= p.at.y + p.at.height) {
            g.beginPath(); g.arc(x, y, m.down ? 15 : 9, 0, Math.PI * 2);
            g.fillStyle = m.down ? 'rgba(255, 138, 92, 0.55)' : 'rgba(255, 255, 255, 0.5)'; g.fill();
            g.lineWidth = 2; g.strokeStyle = m.down ? 'rgba(255, 138, 92, 1)' : 'rgba(20, 20, 24, 0.7)'; g.stroke();
          }
        }
      }
    };
    draw(0);
    const stream = canvas.captureStream(30);
    const kinds = { mp4: 'video/mp4;codecs=avc1.640028', webm: 'video/webm;codecs=vp9' };
    const recorders = Object.entries(kinds).map(([ext, mimeType]) => {
      if (!MediaRecorder.isTypeSupported(mimeType)) { throw new Error(`this Chrome cannot record ${mimeType}`); }
      const r = new MediaRecorder(stream, { mimeType, videoBitsPerSecond: j.bitrate });
      const chunks = [];
      r.ondataavailable = (e) => { if (e.data.size) { chunks.push(e.data); } };
      const done = new Promise((resolve) => { r.onstop = () => resolve(new Blob(chunks, { type: mimeType })); });
      return { ext, r, done };
    });
    for (const x of recorders) { x.r.start(); }
    const t0 = performance.now();
    await new Promise((resolve) => {
      const tick = () => {
        const t = (performance.now() - t0) / 1000;
        ready(Math.min(t, j.seconds));
        draw(Math.min(t, j.seconds));
        // A canvas that did not change sends no frame; a pixel that alternates makes it send one.
        g.fillStyle = Math.round(t * 30) % 2 ? 'rgba(0,0,0,0.01)' : 'rgba(255,255,255,0.01)';
        g.fillRect(0, 0, 1, 1);
        if (t >= j.seconds) { resolve(); } else { setTimeout(tick, 1000 / 30); }
      };
      tick();
    });
    for (const x of recorders) { x.r.stop(); }
    const files = {};
    for (const x of recorders) {
      const blob = await x.done;
      const bytes = new Uint8Array(await blob.arrayBuffer());
      let s = '';
      for (let i = 0; i < bytes.length; i += 0x8000) { s += String.fromCharCode.apply(null, bytes.subarray(i, i + 0x8000)); }
      files[x.ext] = btoa(s);
    }
    // The poster: the last moment, from the sharper pictures when every part has one.
    files.sharp = j.parts.every((p) => p.poster);
    if (files.sharp) {
      canvas.width = j.size.width * 2;
      canvas.height = j.size.height * 2;
      g.imageSmoothingQuality = 'high';
      g.fillStyle = j.background;
      g.fillRect(0, 0, canvas.width, canvas.height);
      for (const p of j.parts) {
        const image = await createImageBitmap(await (await fetch(`data:image/png;base64,${p.poster}`)).blob());
        g.save();
        if (p.radius) { g.beginPath(); g.roundRect(p.at.x * 2, p.at.y * 2, p.at.width * 2, p.at.height * 2, p.radius * 2); g.clip(); }
        g.drawImage(image, p.crop.x * 2, p.crop.y * 2, p.crop.width * 2, p.crop.height * 2, p.at.x * 2, p.at.y * 2, p.at.width * 2, p.at.height * 2);
        g.restore();
      }
    } else {
      await ready(j.seconds);
      draw(j.seconds);
    }
    files.last = canvas.toDataURL('image/png').split(',')[1];
    return files;
  }, job);
  const saved = {};
  for (const ext of ['mp4', 'webm']) {
    const bytes = Buffer.from(out[ext], 'base64');
    if (bytes.length > MAX_BYTES) { throw new Error(`${name}.${ext}: ${Math.round(bytes.length / 1000)} KB, over the ${MAX_BYTES / 1e6} MB a site video may weigh; nothing was saved`); }
    saved[ext] = bytes;
  }
  fs.mkdirSync(dir, { recursive: true });
  for (const [ext, bytes] of Object.entries(saved)) {
    fs.writeFileSync(path.join(dir, `${name}.${ext}`), bytes);
    console.log(`saved ${name}.${ext} ${size.width}×${size.height}, ${seconds.toFixed(1)} s (${Math.round(bytes.length / 1024)} KB)`);
  }
  await saveWebp(page, Buffer.from(out.last, 'base64'), dir, `${name}-poster`, 0.72, out.sharp ? [1, 0.5] : [1, 1]);
  return { seconds, width: size.width, height: size.height };
}

module.exports = { startRecording, glide, press, encode, MAX_SECONDS, MAX_BYTES };
