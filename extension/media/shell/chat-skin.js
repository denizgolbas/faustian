// The chat inside the shell: its agent's name and mark (shell/chat-skin.css draws them before each
// answer, as in docs/plans/redesign/2-ajan.html). window.AGENT comes from the shell page. The mark is a
// small picture, so the theme's colours are read from the tokens here and written into it.
(function () {
  'use strict';
  const HEX = /^#[0-9a-f]{3,8}$/i;
  const css = getComputedStyle(document.documentElement);
  const token = (name) => { const v = css.getPropertyValue(name).trim(); return HEX.test(v) ? v : ''; };
  const a = window.AGENT || {};
  const name = String(a.name || '').slice(0, 40);
  const color = HEX.test(a.color || '') ? a.color : token('--a-violet');
  const bg = token('--bg2');
  const under = token('--bg1');
  const initials = name.split(/\s+/).filter(Boolean).map((w) => w[0]).join('').slice(0, 2).toLocaleUpperCase('tr');
  const esc = (s) => String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
  const logo = typeof a.logo === 'string' && /^\s*<svg[\s>]/.test(a.logo) ? `<image x="18.5" y="18.5" width="9" height="9" href="data:image/svg+xml;base64,${btoa(unescape(encodeURIComponent(a.logo)))}"/>` : '';
  const mark = `<svg xmlns="http://www.w3.org/2000/svg" width="30" height="30" viewBox="0 0 30 30">
<rect x="0.5" y="0.5" width="25" height="25" rx="7.5" fill="${bg}"/>
<rect x="0.5" y="0.5" width="25" height="25" rx="7.5" fill="${color}" fill-opacity=".16" stroke="${color}" stroke-opacity=".35"/>
<text x="13" y="17" text-anchor="middle" font-family="-apple-system,'SF Pro Text','Inter','Segoe UI',sans-serif" font-size="10.5" font-weight="600" fill="${color}">${esc(initials)}</text>
${logo ? `<rect x="15.5" y="15.5" width="15" height="15" rx="5" fill="${under}"/>${logo}` : ''}</svg>`;
  const root = document.documentElement.style;
  root.setProperty('--agent-name', JSON.stringify(name));
  root.setProperty('--agent-av', `url("data:image/svg+xml;base64,${btoa(unescape(encodeURIComponent(mark)))}")`);
  if (color) { root.setProperty('--agent-color', color); }
})();
