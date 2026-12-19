// Packs PNG pictures into one Windows .ico (each kept as PNG, which Windows reads since Vista).
// Used once to make assets/icon.ico from icon-1024.png scaled to the usual sizes; kept so the icon
// can be made again when it changes:
//   for s in 16 24 32 48 64 128 256; do sips -z $s $s assets/icon-1024.png --out /tmp/ico-$s.png; done
//   node build/windows/make-ico.js assets/icon.ico /tmp/ico-{16,24,32,48,64,128,256}.png
const fs = require('fs');

const [out, ...pngs] = process.argv.slice(2);
if (!out || !pngs.length) { console.error('usage: make-ico.js <out.ico> <png>...'); process.exit(2); }

const images = pngs.map((file) => {
  const data = fs.readFileSync(file);
  if (data.readUInt32BE(0) !== 0x89504e47) { throw new Error(`${file} is not a PNG`); }
  return { data, width: data.readUInt32BE(16), height: data.readUInt32BE(20) };
}).sort((a, b) => a.width - b.width);

const header = Buffer.alloc(6);
header.writeUInt16LE(0, 0); // reserved
header.writeUInt16LE(1, 2); // 1: icon
header.writeUInt16LE(images.length, 4);
const entries = [];
let offset = 6 + 16 * images.length;
for (const img of images) {
  const e = Buffer.alloc(16);
  e.writeUInt8(img.width >= 256 ? 0 : img.width, 0); // 0 means 256
  e.writeUInt8(img.height >= 256 ? 0 : img.height, 1);
  e.writeUInt8(0, 2); // no palette
  e.writeUInt8(0, 3);
  e.writeUInt16LE(1, 4); // planes
  e.writeUInt16LE(32, 6); // bits per pixel
  e.writeUInt32LE(img.data.length, 8);
  e.writeUInt32LE(offset, 12);
  offset += img.data.length;
  entries.push(e);
}
fs.writeFileSync(out, Buffer.concat([header, ...entries, ...images.map((i) => i.data)]));
console.log(`${out}: ${images.map((i) => i.width).join(', ')}`);
