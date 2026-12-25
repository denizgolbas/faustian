// design/index.html: bütün ekranlar ve durumlar (shots/ webp önizlemeleri + canlı bağlantılar). Çıktı statik HTML.
import { chromium } from 'playwright';
import { writeFileSync, existsSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';
import { catalogue, open } from './shoot.mjs';
const design = join(dirname(fileURLToPath(import.meta.url)), '..');
const b = await chromium.launch(); const p = await open(b); const cat = await catalogue(p); await b.close();
const label = await (async () => {
  const L = { normal: ['Normal', 'Normal'], bos: ['Boş', 'Empty'], yukleniyor: ['Yükleniyor', 'Loading'], hata: ['Hata', 'Error'], cok: ['Çok veri', 'Lots of data'] };
  return (s, st) => (L[st] || s.extra[st] || [st, st]);
})();
const esc = s => String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;');
let total = 0;
const sections = cat.filter(s => !s.hidden).map(s => {
  const cards = s.states.map(st => {
    total++;
    const [tr, en] = label(s, st);
    const shots = [['dark', 'tr', 'Koyu · TR'], ['light', 'en', 'Açık · EN'], ['dark', 'en', 'Koyu · EN'], ['light', 'tr', 'Açık · TR']]
      .filter(([th, l]) => existsSync(join(design, 'shots', s.id, `${st}.${th}.${l}.webp`)));
    const img = shots.length ? `shots/${s.id}/${st}.${shots[0][0]}.${shots[0][1]}.webp` : '';
    const links = [['dark', 'tr', 'Koyu TR'], ['dark', 'en', 'Koyu EN'], ['light', 'tr', 'Açık TR'], ['light', 'en', 'Açık EN']]
      .map(([th, l, n]) => `<a href="view.html?screen=${s.id}&amp;state=${st}&amp;theme=${th}&amp;lang=${l}">${n}</a>`).join(' · ');
    const imgs = shots.map(([th, l, n]) => `<a href="shots/${s.id}/${st}.${th}.${l}.webp">${n}</a>`).join(' · ');
    return `<figure class="st">${img ? `<a href="${img}"><img src="${img}" alt="${esc(s.title[0])}, ${esc(tr)}" loading="lazy" width="360" height="225"></a>` : '<div class="noimg">görüntü yok</div>'}
      <figcaption><b>${esc(tr)}</b> <span>/ ${esc(en)}</span><br><span class="l">canlı: ${links}</span>${imgs ? `<br><span class="l">görüntü: ${imgs}</span>` : ''}</figcaption></figure>`;
  }).join('');
  return `<section id="${s.id}"><h2><span class="no">${s.no}</span> ${esc(s.title[0])} <span class="en">/ ${esc(s.title[1])}</span></h2><div class="grid">${cards}</div></section>`;
}).join('\n');
const toc = cat.map(s => `<a href="#${s.id}">${s.no} ${esc(s.title[0])}</a>`).join('');
writeFileSync(join(design, 'index.html'), `<!doctype html>
<html lang="tr" data-theme="dark"><head><meta charset="utf-8"><title>Faustian v3 · Tasarım (k4asqg)</title>
<link rel="stylesheet" href="tokens.css"><link rel="stylesheet" href="ui.css">
<style>
body{overflow:auto;background:var(--bg-1)} .wrap{max-width:1560px;margin:0 auto;padding:32px}
header p{color:var(--tx-2);max-width:820px;margin-top:8px;font-size:var(--t-read);line-height:var(--lh-read)}
nav.toc{display:flex;flex-wrap:wrap;gap:6px;margin:20px 0 8px} nav.toc a,.docs a{padding:4px 8px;border-radius:6px;background:var(--bg-3);color:var(--tx-1);font-size:var(--t-meta)}
.docs{display:flex;flex-wrap:wrap;gap:6px;margin-top:12px}
section{margin-top:36px} h2{font-size:var(--t-h2);line-height:var(--lh-h2);margin-bottom:12px} h2 .no{font-family:var(--font-mono);color:var(--tx-2)} h2 .en{color:var(--tx-2);font-weight:400}
.grid{display:grid;grid-template-columns:repeat(auto-fill,minmax(340px,1fr));gap:16px}
figure.st{background:var(--bg-2);border:1px solid var(--line-1);border-radius:12px;padding:8px}
figure.st img{width:100%;height:auto;border-radius:8px;display:block;border:1px solid var(--line-1)}
figcaption{padding:8px 4px 2px;font-size:var(--t-ui)} figcaption span{color:var(--tx-2)} figcaption .l{font-size:var(--t-meta)} figcaption a{color:var(--tx-1);text-decoration:underline}
.noimg{aspect-ratio:16/10;display:grid;place-items:center;color:var(--tx-2);background:var(--bg-3);border-radius:8px}
</style></head><body><div class="wrap">
<header><h1 class="t-h1">Faustian v3 · Tasarım</h1>
<p>k4asqg: bütün ana ekranlar ve durumları, açık ve koyu, Türkçe ve İngilizce. ${cat.length} ekran, ${total} durum. Görüntüler <code>shots/</code> altında (her durum koyu·TR ve açık·EN; normal durum dört birleşim). Her birleşim "canlı" bağlantıyla tarayıcıda açılır. Üretildi: <code>node design/tools/gallery.mjs</code>.</p>
<div class="docs"><a href="README.md">README</a><a href="KLAVYE.md">Klavye ve odak sırası</a><a href="TASLAK.md">Taslaktan alınan / atılan</a><a href="VARYANTLAR.md">Sahibin seçimi: varyantlar</a><a href="DEVIR.md">0mf43w'ye devir</a><a href="denetim/OZET.md">Denetim özeti</a><a href="denetim/ADLAR.md">Erişilebilir adlar</a><a href="tokens/tokens.json">tokens/tokens.json</a></div></header>
<nav class="toc" aria-label="Ekranlar">${toc}</nav>
${sections}
</div></body></html>
`);
console.log(`index.html: ${cat.length} ekran, ${total} durum`);
