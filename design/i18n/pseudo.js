/* Sözde dil (en-XA): İngilizce metin, aksanlı harfler, %40 uzun (harf sayısına göre), köşeli parantezli; harfsiz metin değişmez; kırpılan metin görünür olur.
   crates/fa-ui/src/i18n.rs `pseudo()` ile aynı algoritma; ikisi de design/i18n/pseudo-cases.json'u sınar
   (tools/selftest.mjs ve cargo test -p fa-ui). */
(function (g) {
  const FROM = 'abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ';
  const TO = 'áƀçđéƒğħíĵķłɱñóþqřšťúvŵxýžÅßÇĐÉFĜĤÍĴĶĿMÑÖÞQŘŠŢÛVŴXÝŽ';
  const FROM_A = [...FROM], TO_A = [...TO];
  function pseudo(en) {
    // Yalnız rakam ve noktalama olan metin (#212, 62%, ⌘K) dile bağlı değildir: değişmez.
    let out = '[', inPh = false, letters = 0;
    for (const c of en) {
      if (c === '{') inPh = true;
      if (inPh || c === '}') out += c; else { const i = FROM_A.indexOf(c); out += i >= 0 ? TO_A[i] : c; if (i >= 0) letters++; }
      if (c === '}') inPh = false;
    }
    if (letters === 0) return en;
    // Dolgu üçerli gruplar hâlinde, aralarında sıfır genişlikli boşlukla: uzun metin dolguda satır kırabilir (gerçek sözcükler gibi).
    const pad = Math.ceil((letters * 2) / 5);
    let fill = '';
    for (let i = 0; i < pad; i++) fill += (i && i % 3 === 0 ? '\u200b' : '') + '~';
    return out + fill + ']';
  }
  /** Bir alt ağacın görünen metin düğümleri sözde dile çevrilir (öznitelikler değil). */
  function pseudoizeDom(root) {
    const tw = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
    const nodes = [];
    for (let n; (n = tw.nextNode());) if (n.textContent.trim() && !n.parentElement.closest('script, style, .kbd')) nodes.push(n);
    for (const n of nodes) {
      const m = /^(\s*)([\s\S]*?)(\s*)$/.exec(n.textContent);
      n.textContent = m[1] + pseudo(m[2]) + m[3];
    }
  }
  g.pseudo = pseudo; g.pseudoizeDom = pseudoizeDom;
  if (g.F) { g.F.pseudo = pseudo; g.F.pseudoizeDom = pseudoizeDom; }
  if (typeof module !== 'undefined') module.exports = { pseudo };
})(typeof window !== 'undefined' ? window : globalThis);
