// The Windows-only part of rebranding VSCodium's Windows build (build.sh does the rest, as for the
// other targets): the executable's name, its visual-elements manifest (Start menu tiles), the
// tile pictures and the icon the installer and file types use, the launchers in bin\ and the
// `faustian` command. Runs on any system; the icon inside the .exe is replaced by brand-exe.ps1,
// which needs Windows. Usage: rebrand.js <folder holding VSCodium.exe>
const fs = require('fs');
const path = require('path');

const dir = process.argv[2];
const ROOT = path.join(__dirname, '..', '..');
const assets = path.join(ROOT, 'assets');
const win32 = path.join(dir, 'resources', 'app', 'resources', 'win32');

// Electron finds its manifest and nothing else by the executable's name, so renaming is enough.
fs.renameSync(path.join(dir, 'VSCodium.exe'), path.join(dir, 'Faustian.exe'));
const manifest = path.join(dir, 'VSCodium.VisualElementsManifest.xml');
if (fs.existsSync(manifest)) {
  const xml = fs.readFileSync(manifest, 'utf8').replace(/ShortDisplayName="[^"]*"/, 'ShortDisplayName="Faustian"').replace(/BackgroundColor="[^"]*"/, 'BackgroundColor="#1b1b1f"');
  fs.writeFileSync(path.join(dir, 'Faustian.VisualElementsManifest.xml'), xml);
  fs.rmSync(manifest);
}
fs.copyFileSync(path.join(assets, 'tile-150.png'), path.join(win32, 'code_150x150.png'));
fs.copyFileSync(path.join(assets, 'tile-70.png'), path.join(win32, 'code_70x70.png'));
fs.copyFileSync(path.join(assets, 'icon.ico'), path.join(win32, 'code.ico'));

// VSCodium's own launchers name its executable; they keep working for `codium` users.
const bin = path.join(dir, 'bin');
const fix = (file, from, to) => { if (fs.existsSync(file)) { fs.writeFileSync(file, fs.readFileSync(file, 'utf8').split(from).join(to)); } };
fix(path.join(bin, 'codium.cmd'), 'VSCodium.exe', 'Faustian.exe');
fix(path.join(bin, 'codium'), 'NAME="VSCodium"', 'NAME="Faustian"');
// The `faustian` command: bin\ is what goes on the PATH.
fs.copyFileSync(path.join(ROOT, 'extension', 'cli', 'faustian.cmd'), path.join(bin, 'faustian.cmd'));
console.log('rebrand: Faustian.exe, tiles, icon and bin\\faustian.cmd in place');
