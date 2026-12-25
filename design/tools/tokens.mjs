// design/tokens/tokens.json → design/tokens.css (web adaları, maketler) ve crates/faustian-tokens/src/generated.rs (GPUI teması).
// `--check`: iki dosyadan biri güncel değilse çık 1. Rust dosyasına da aynı kaynak yazar; elle düzenlenmez.
import { readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';
const root = join(dirname(fileURLToPath(import.meta.url)), '..');
// FAUSTIAN_TOKENS_JSON / FAUSTIAN_TOKENS_CSS: başka dosyayla çalış (selftest.mjs bozuk kopyayla dener)
const T = JSON.parse(readFileSync(process.env.FAUSTIAN_TOKENS_JSON || join(root, 'tokens', 'tokens.json'), 'utf8'));
// "$extends": bir temanın renklerini başka bir temadan miras al; "$" ile başlayan anahtarlar açıklamadır.
for (const [name, cols] of Object.entries(T.color)) {
  const base = cols.$extends ? T.color[cols.$extends] : {};
  T.color[name] = Object.fromEntries(Object.entries({ ...base, ...cols }).filter(([k]) => !k.startsWith('$')));
}
const L = [];
L.push('/* ÜRETİLDİ: design/tokens/tokens.json → node design/tools/tokens.mjs. Elle düzenlemeyin. */', ':root {');
L.push(`  --font-ui: ${T.font.ui};`, `  --font-mono: ${T.font.mono};`);
for (const [k, [s, lh]] of Object.entries(T.type)) L.push(`  --t-${k}: ${s}px; --lh-${k}: ${lh}px;`);
for (const [k, v] of Object.entries(T.weight)) L.push(`  --w-${k}: ${v};`);
for (const [k, v] of Object.entries(T.space)) L.push(`  --s${k}: ${v}px;`);
for (const [k, v] of Object.entries(T.radius)) L.push(`  --r-${k}: ${v}px;`);
for (const [k, v] of Object.entries(T.size)) L.push(`  --h-${k}: ${v}px;`);
for (const [k, v] of Object.entries(T.motion)) L.push(typeof v === 'number' ? `  --d-${k}: ${v}ms;` : `  --${k}: ${v};`);
L.push('}');
for (const [theme, cols] of Object.entries(T.color)) {
  L.push(theme === 'dark' ? ':root, [data-theme="dark"] {' : `[data-theme="${theme}"] {`, `  color-scheme: ${theme.startsWith('light') ? 'light' : 'dark'};`);
  for (const [k, v] of Object.entries(cols)) L.push(`  --${k}: ${v};`);
  L.push('}');
}
for (const [d, vals] of Object.entries(T.density)) {
  if (d.startsWith('$')) continue;
  L.push(`[data-density="${d}"] {`);
  for (const [k, v] of Object.entries(vals)) L.push(`  --h-${k}: ${v}px;`);
  L.push('}');
}
L.push('@media (prefers-reduced-motion: reduce) { :root { --d-hover: 0ms; --d-state: 0ms; --d-panel: 0ms; --d-layout: 0ms; --d-pulse: 0ms; } }');
L.push('[data-motion="reduce"] { --d-hover: 0ms; --d-state: 0ms; --d-panel: 0ms; --d-layout: 0ms; --d-pulse: 0ms; }');
const out = L.join('\n') + '\n';
const file = process.env.FAUSTIAN_TOKENS_CSS || join(root, 'tokens.css');

// ---------- Rust ----------
const snake = k => k.replace(/-/g, '_');
const up = k => snake(k).toUpperCase();
const f = n => (Number.isInteger(n) ? `${n}.0` : String(n));
function rgba(hex) {
  const m = /^#([0-9a-f]{6})([0-9a-f]{2})?$/i.exec(hex);
  if (!m) throw new Error(`renk çözülemedi: ${hex}`);
  const n = parseInt(m[1], 16);
  return `Rgba::new(0x${((n >> 16) & 255).toString(16).padStart(2, '0')}, 0x${((n >> 8) & 255).toString(16).padStart(2, '0')}, 0x${(n & 255).toString(16).padStart(2, '0')}, 0x${(m[2] || 'ff').toLowerCase()})`;
}
function shadow(v) {
  // "0 8px 24px -6px #000000b3, 0 0 0 1px #ffffff0f" → katmanlar (x, y, bulanıklık, yayılma, renk)
  const layers = v.split(/,(?![^(]*\))/).map(l => l.trim()).map(l => {
    const parts = l.split(/\s+/);
    const color = parts.pop();
    const nums = parts.map(x => parseFloat(x));
    const [x, y, blur = 0, spread = 0] = nums;
    return `ShadowLayer { x: ${f(x)}, y: ${f(y)}, blur: ${f(blur)}, spread: ${f(spread)}, color: ${rgba(color)} }`;
  });
  return `&[${layers.join(', ')}]`;
}
const bez = v => { const m = /cubic-bezier\(([^)]*)\)/.exec(v); return `[${m[1].split(',').map(x => f(parseFloat(x))).join(', ')}]`; };
const rs = [];
rs.push('// ÜRETİLDİ: design/tokens/tokens.json → node design/tools/tokens.mjs. Elle düzenlemeyin; CI (design.yml) güncelliğini denetler.', '// GENERATED from design/tokens/tokens.json by `node design/tools/tokens.mjs`. Do not edit by hand.', '');
rs.push('/// Straight (non-premultiplied) 8-bit RGBA, as written in the token file.', '#[derive(Clone, Copy, Debug, PartialEq, Eq)]', 'pub struct Rgba {', '    pub r: u8,', '    pub g: u8,', '    pub b: u8,', '    pub a: u8,', '}', '', 'impl Rgba {', '    pub const fn new(r: u8, g: u8, b: u8, a: u8) -> Self {', '        Self { r, g, b, a }', '    }', '', '    /// `0xRRGGBBAA`, the form GPUI\'s `rgba()` takes.', '    pub const fn to_rgba_u32(self) -> u32 {', '        ((self.r as u32) << 24) | ((self.g as u32) << 16) | ((self.b as u32) << 8) | self.a as u32', '    }', '}', '');
rs.push('/// One layer of a box shadow.', '#[derive(Clone, Copy, Debug, PartialEq)]', 'pub struct ShadowLayer {', '    pub x: f32,', '    pub y: f32,', '    pub blur: f32,', '    pub spread: f32,', '    pub color: Rgba,', '}', '');
rs.push('/// A text style: size and line height in logical pixels.', '#[derive(Clone, Copy, Debug, PartialEq)]', 'pub struct TextStyle {', '    pub size: f32,', '    pub line: f32,', '}', '');
rs.push('pub mod font {', `    pub const UI: &str = ${JSON.stringify(T.font.ui)};`, `    pub const MONO: &str = ${JSON.stringify(T.font.mono)};`, '}', '');
rs.push('pub mod text {', '    use super::TextStyle;');
for (const [k, [s, lh]] of Object.entries(T.type)) rs.push(`    pub const ${up(k)}: TextStyle = TextStyle { size: ${f(s)}, line: ${f(lh)} };`);
rs.push('}', '', 'pub mod weight {');
for (const [k, v] of Object.entries(T.weight)) rs.push(`    pub const ${up(k)}: u16 = ${v};`);
rs.push('}', '', '/// Spacing scale (`--s*`), logical pixels.', 'pub mod space {');
for (const [k, v] of Object.entries(T.space)) rs.push(`    pub const S${k}: f32 = ${f(v)};`);
rs.push('}', '', 'pub mod radius {');
for (const [k, v] of Object.entries(T.radius)) rs.push(`    pub const ${up(k)}: f32 = ${f(v)};`);
rs.push('}', '', '/// Sizes at the default (comfortable) density.', 'pub mod size {');
for (const [k, v] of Object.entries(T.size)) rs.push(`    pub const ${up(k)}: f32 = ${f(v)};`);
rs.push('}', '');
const dens = Object.entries(T.density).filter(([d]) => !d.startsWith('$'));
rs.push('/// Sizes that change with density; the rest of `size` stays as is.', '#[derive(Clone, Copy, Debug, PartialEq)]', 'pub struct DensitySizes {');
const dkeys = [...new Set(dens.flatMap(([, v]) => Object.keys(v)))];
for (const k of Object.keys(T.size)) if (dkeys.includes(k)) rs.push(`    pub ${snake(k)}: f32,`);
rs.push('}', '', 'pub mod density {', '    use super::DensitySizes;', '    pub const COMFORTABLE: DensitySizes = DensitySizes {');
for (const k of Object.keys(T.size)) if (dkeys.includes(k)) rs.push(`        ${snake(k)}: super::size::${up(k)},`);
rs.push('    };');
for (const [d, vals] of dens) {
  rs.push(`    pub const ${up(d)}: DensitySizes = DensitySizes {`);
  for (const k of Object.keys(T.size)) if (dkeys.includes(k)) rs.push(`        ${snake(k)}: ${f(vals[k] !== undefined ? vals[k] : T.size[k])},`);
  rs.push('    };');
}
rs.push('}', '', '/// Durations in milliseconds. With reduced motion every duration is 0 (see `reduced`).', 'pub mod motion {');
for (const [k, v] of Object.entries(T.motion)) if (typeof v === 'number') rs.push(`    pub const ${up(k)}_MS: u32 = ${v};`);
for (const [k, v] of Object.entries(T.motion)) if (typeof v !== 'number') rs.push(`    pub const ${up(k)}: [f32; 4] = ${bez(v)};`);
rs.push('}', '');
const cnames = Object.keys(T.color.dark);
rs.push('/// Every color token of one theme (`color.<theme>` in the token file; `$extends` already applied).', '#[derive(Clone, Copy, Debug, PartialEq)]', 'pub struct Palette {');
for (const k of cnames) rs.push(`    pub ${snake(k)}: ${/^shadow/.test(k) ? '&\'static [ShadowLayer]' : 'Rgba'},`);
rs.push('}', '', '#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]', 'pub enum ThemeId {');
const themeIds = Object.keys(T.color);
const pas = k => k.split('-').map(x => x[0].toUpperCase() + x.slice(1)).join('');
for (const th of themeIds) rs.push(`    ${pas(th)},`);
rs.push('}', '', 'impl ThemeId {', `    pub const ALL: [ThemeId; ${themeIds.length}] = [${themeIds.map(t => 'ThemeId::' + pas(t)).join(', ')}];`, '', '    /// The name used in `data-theme` and in the token file.', '    pub const fn name(self) -> &\'static str {', '        match self {');
for (const th of themeIds) rs.push(`            ThemeId::${pas(th)} => "${th}",`);
rs.push('        }', '    }', '', '    pub const fn palette(self) -> &\'static Palette {', '        match self {');
for (const th of themeIds) rs.push(`            ThemeId::${pas(th)} => &${up(th)},`);
rs.push('        }', '    }', '}', '');
for (const [th, cols] of Object.entries(T.color)) {
  rs.push(`pub static ${up(th)}: Palette = Palette {`);
  for (const k of cnames) rs.push(`    ${snake(k)}: ${/^shadow/.test(k) ? shadow(cols[k]) : rgba(cols[k])},`);
  rs.push('};', '');
}
let rsOut = rs.join('\n');
// bileşen tablosu (design/catalogue/components.json): aynı dosyada, rol ve test_id kuralını Rust tarafına taşır;
// tarayıcı için de catalogue/components.data.js (katalog ekranı file:// altında JSON okuyamaz)
const cat = JSON.parse(readFileSync(process.env.FAUSTIAN_COMPONENTS_JSON || join(root, 'catalogue', 'components.json'), 'utf8'));
const dataJs = `/* ÜRETİLDİ: design/catalogue/components.json → node design/tools/tokens.mjs. Elle düzenlemeyin. */\nwindow.__COMPONENTS = ${JSON.stringify(cat.components)};\nwindow.__GROUPS = ${JSON.stringify(cat.groups)};\n`;
const dataFile = process.env.FAUSTIAN_COMPONENTS_JS || join(root, 'catalogue', 'components.data.js');
{
  const R = [];
  R.push('/// One entry of the component catalogue (`design/catalogue/components.json`).', '#[derive(Clone, Copy, Debug, PartialEq, Eq)]', 'pub struct Component {', '    /// Catalogue id, also the middle segment of an instance\'s `test_id`.', '    pub id: &\'static str,', '    /// WAI-ARIA role (the AccessKit role is derived from it in the UI crate).', '    pub role: &\'static str,', '    pub interactive: bool,', '    /// Where the accessible name comes from: `text` (the visible text), `aria-label`, `label` (a field label) or `none` (no name needed).', '    pub name: &\'static str,', '    /// AccessKit role name (`gpui.role`), e.g. `Button`; `None` for decoration.', '    pub gpui_role: &\'static str,', '    /// How the text reaches AccessKit: `label`, `value` (static text, zna5th) or `none`.', '    pub gpui_text: &\'static str,', '}', '', `pub const STATES: [&str; 6] = ${JSON.stringify(cat.states)};`, '', '/// The `test_id` pattern (`components.json` › `testIdPattern`); `fa-ui` checks its parser against it.', `pub const TEST_ID_PATTERN: &str = ${JSON.stringify(cat.testIdPattern)};`, '', 'pub const COMPONENTS: &[Component] = &[');
  for (const c of cat.components) R.push(`    Component { id: "${c.id}", role: "${c.role}", interactive: ${!!c.interactive}, name: "${c.name}", gpui_role: "${c.gpui.role}", gpui_text: "${c.gpui.text}" },`);
  R.push('];', '');
  rsOut += '\n' + R.join('\n');
}
const rsFile = process.env.FAUSTIAN_TOKENS_RS || join(root, '..', 'crates', 'faustian-tokens', 'src', 'generated.rs');

if (process.argv.includes('--check')) {
  let bad = false;
  for (const [name, path, want, cmd] of [['tokens.css', file, out], ['crates/faustian-tokens/src/generated.rs', rsFile, rsOut + '\n'], ['catalogue/components.data.js', dataFile, dataJs]]) {
    let cur = ''; try { cur = readFileSync(path, 'utf8'); } catch {}
    if (cur !== want) { console.error(`${name} güncel değil: node design/tools/tokens.mjs`); bad = true; }
  }
  if (bad) process.exit(1);
  console.log('tokens.css, generated.rs ve components.data.js güncel');
} else {
  writeFileSync(file, out); writeFileSync(rsFile, rsOut + '\n'); writeFileSync(dataFile, dataJs);
  console.log('yazıldı: design/tokens.css, crates/faustian-tokens/src/generated.rs, design/catalogue/components.data.js');
}
