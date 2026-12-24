// WCAG 2.2 kontrast hesabı. Saydam renk, altındaki zemine karıştırılır.
export function parse(hex) {
  const h = hex.trim().replace('#', '');
  const n = h.length === 3 || h.length === 4 ? [...h].map(c => c + c).join('') : h;
  return { r: parseInt(n.slice(0, 2), 16), g: parseInt(n.slice(2, 4), 16), b: parseInt(n.slice(4, 6), 16), a: n.length === 8 ? parseInt(n.slice(6, 8), 16) / 255 : 1 };
}
export function over(top, base) {
  const a = top.a;
  return { r: top.r * a + base.r * (1 - a), g: top.g * a + base.g * (1 - a), b: top.b * a + base.b * (1 - a), a: 1 };
}
function lin(c) { c /= 255; return c <= 0.03928 ? c / 12.92 : Math.pow((c + 0.055) / 1.055, 2.4); }
export function lum(c) { return 0.2126 * lin(c.r) + 0.7152 * lin(c.g) + 0.0722 * lin(c.b); }
export function ratio(fg, bg) {
  const f = fg.a < 1 ? over(fg, bg) : fg;
  const a = lum(f), b = lum(bg);
  return (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
}
