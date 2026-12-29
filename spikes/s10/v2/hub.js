// The v2 hub's side of a device stream, as extension/devices/screens.js does it: a frame source
// that has a new JPEG 15 times a second (idb's MJPEG stream), and a viewer that gets the newest
// frame only when it has shown the last one ("frameShown" ack). Each frame goes out as one JSON
// line { t: 'devFrame', device, seq, jpeg: base64 } (devices/service.js), here on stdout.
// usage: node hub.js <frames dir> [fps]
'use strict';
const fs = require('fs');
const path = require('path');
const dir = process.argv[2];
const fps = Number(process.argv[3] || 15);
const files = fs.readdirSync(dir).filter((f) => f.endsWith('.jpg')).sort();
const frames = files.map((f) => fs.readFileSync(path.join(dir, f)));
let newest = -1; let sent = -1; let ready = true; let seq = 0;

function deliver() {
  if (!ready || newest === sent || newest < 0) { return; }
  ready = false; sent = newest;
  const jpeg = frames[newest % frames.length];
  process.stdout.write(JSON.stringify({ t: 'devFrame', device: 'sim', seq: ++seq, jpeg: jpeg.toString('base64') }) + '\n');
}

setInterval(() => { newest++; deliver(); }, 1000 / fps);
let buf = '';
process.stdin.on('data', (d) => {
  buf += d;
  let i;
  while ((i = buf.indexOf('\n')) >= 0) {
    const line = buf.slice(0, i); buf = buf.slice(i + 1);
    if (line === 'ack') { ready = true; deliver(); }
  }
});
process.stdin.on('end', () => process.exit(0));
