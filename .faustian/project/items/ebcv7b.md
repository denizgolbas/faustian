---
id: ebcv7b
parent: hexhor
order: "dm"
title: "MCP giriş kartı yalnız alan adını gösteriyor"
status: accepted
flags: [gorunen]
createdBy: agent Uşak 100 (koordinatör)
pr: https://github.com/denizgolbas/faustian/pull/1172
created: 2026-12-29T05:27:12Z
updated: 2026-12-29T05:27:12Z
rev: 1
account: claude-retrocket
---
#1172 (v3 cd2f7215): bir MCP sunucusu giriş isteyince sohbette kart çıkıyor; kartta yalnız giriş sayfasının alan adı yazıyor ("Giriş sayfası: mcp.linear.example"). "Giriş yap" sayfayı varsayılan tarayıcıda açıyor, kart "Tarayıcıdaki giriş bekleniyor" diyor; sunucunun aracı kullanılınca "Giriş yapıldı; araçları hazır." oluyor. "Geç" kartı atlıyor; ajanı biten kart "Süresi doldu; /mcp ile yeniden dene." diyor. Tam adres sayfada, olaylarda ve Faustian'ın diskinde yok.
