// Faustian Light (themes/faustian-light.json): the light twin of Faustian Dark, drawn from the light
// values of Faustian's own colours (20-acik-tema). Run: node test/shell-theme.test.js
const fs = require('fs');
const path = require('path');

let passed = 0;
let failed = 0;
const check = (name, ok, extra) => { if (ok) { passed++; } else { failed++; } console.log(ok ? 'PASS' : 'FAIL', name, ok ? '' : (extra === undefined ? '' : JSON.stringify(extra))); };

const root = path.join(__dirname, '..');
const pkg = JSON.parse(fs.readFileSync(path.join(root, 'package.json'), 'utf8'));
const dark = JSON.parse(fs.readFileSync(path.join(root, 'themes', 'faustian-dark.json'), 'utf8'));
const light = JSON.parse(fs.readFileSync(path.join(root, 'themes', 'faustian-light.json'), 'utf8'));
const own = Object.fromEntries(pkg.contributes.colors.filter((c) => c.id.startsWith('faustian.')).map((c) => [c.id.slice(9), c.defaults.light.toLowerCase()]));

const entry = pkg.contributes.themes.find((t) => t.label === 'Faustian Light');
check('package.json contributes Faustian Light as a light theme', entry && entry.uiTheme === 'vs' && entry.path === './themes/faustian-light.json', entry);
check('Faustian Dark is still contributed and still the default', pkg.contributes.themes.some((t) => t.label === 'Faustian Dark') && JSON.stringify(pkg).includes('"workbench.colorTheme":"Faustian Dark"'));
check('the theme says it is light', light.type === 'light' && light.name === 'Faustian Light');

const dk = Object.keys(dark.colors).sort();
const lk = Object.keys(light.colors).sort();
check('it sets the same editor colours as the dark theme', JSON.stringify(dk) === JSON.stringify(lk), dk.filter((k) => !lk.includes(k)).concat(lk.filter((k) => !dk.includes(k))));
const bad = Object.entries(light.colors).filter(([, v]) => !/^#[0-9a-f]{6}([0-9a-f]{2})?$/i.test(v));
check('every colour is a hex colour', bad.length === 0, bad);
const glow = Object.entries(light.colors).filter(([, v]) => /^#ffffff[0-9a-f]{2}$/i.test(v) && !/^#ffffff00$/i.test(v));
check('no white see-through overlays left over from the dark theme', glow.length === 0, glow);

// Relative luminance, to see light grounds carry dark text.
const lum = (hex) => {
  const c = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255).map((v) => (v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4));
  return 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
};
const contrast = (a, b) => { const [x, y] = [lum(a), lum(b)].sort((p, q) => q - p); return (x + 0.05) / (y + 0.05); };
for (const [bg, fg] of [['editor.background', 'editor.foreground'], ['sideBar.background', 'sideBar.foreground'], ['titleBar.activeBackground', 'titleBar.activeForeground'], ['statusBar.background', 'statusBar.foreground'], ['menu.background', 'foreground']]) {
  const r = contrast(light.colors[bg], light.colors[fg]);
  check(`${fg} reads on ${bg} (${r.toFixed(1)}:1)`, lum(light.colors[bg]) > 0.6 && r >= 4.5, [light.colors[bg], light.colors[fg]]);
}
check('the grounds are Faustian\'s light grounds', light.colors['editor.background'] === own.bg2 && light.colors['sideBar.background'] === own.bg1 && light.colors['titleBar.activeBackground'] === own.top2, [light.colors['editor.background'], light.colors['sideBar.background'], light.colors['titleBar.activeBackground']]);
check('line numbers use the light line-number colour', light.colors['editorLineNumber.foreground'] === own.lineNumber);
check('text in ember uses the darker ember ink', light.colors['textLink.foreground'] === own.emberInk && light.colors['list.highlightForeground'] === own.emberInk);
check('buttons keep the ember fill with dark text on it', light.colors['button.background'] === own.ember && light.colors['button.foreground'] === own.emberOn);

// Code colours follow the light syntax colours of 20-acik-tema.
const scopeColour = (scope) => { const t = light.tokenColors.find((x) => [].concat(x.scope).includes(scope)); return t && t.settings.foreground.toLowerCase(); };
for (const [scope, name] of [['keyword', 'synKeyword'], ['entity.name.function', 'synFunction'], ['string', 'synString'], ['comment', 'synComment'], ['constant.numeric', 'synNumber']]) {
  check(`${scope} is drawn in ${name}`, scopeColour(scope) === own[name], [scopeColour(scope), own[name]]);
}
check('the token rules cover the same scopes as the dark theme', JSON.stringify(light.tokenColors.map((t) => t.scope)) === JSON.stringify(dark.tokenColors.map((t) => t.scope)));
check('semantic colours cover the same kinds', JSON.stringify(Object.keys(light.semanticTokenColors)) === JSON.stringify(Object.keys(dark.semanticTokenColors)));

// Ember as text reads in the light theme through --ember-ink (the same as ember in the dark one).
const css = fs.readFileSync(path.join(root, 'media', 'shell', 'shell.css'), 'utf8');
check('.ember and .tag.ember text use --ember-ink', /^\.ember \{ color: var\(--ember-ink\); \}/m.test(css) && /^\.tag\.ember \{ color: var\(--ember-ink\);/m.test(css));
check('in the dark theme ember ink is ember itself', pkg.contributes.colors.find((c) => c.id === 'faustian.emberInk').defaults.dark === pkg.contributes.colors.find((c) => c.id === 'faustian.ember').defaults.dark);

console.log(`\n${passed} passed, ${failed} failed`);
process.exit(failed ? 1 : 0);
