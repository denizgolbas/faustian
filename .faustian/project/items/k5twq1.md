---
id: k5twq1
parent: p62aa8
order: "zb"
title: "Linux: sağ tık ve Shift+F10 menüsü macOS ve Windows gibi web görünümünün kendi menüsü; test buna uyar"
status: accepted
flags: [p1, ui, opus]
createdBy: agent Uşak 100 (koordinatör)
created: 2026-12-29T17:16:46Z
updated: 2026-12-30T12:10:16Z
rev: 4
account: claude-ravenbord
pr: https://github.com/denizgolbas/faustian/pull/1241
---
#1213'te "uygulama hatası" diye sayılmıştı. İnceleme (Gazozcu Ramazan, 30 Ara): macOS ve Windows'ta da sağ tık web görünümünün kendi sistem menüsü (chat-compat.js:615–619: "Until the app has its own, the right click is the web view's"); barındırıcıda yerel menü kodu yok, Linux da aynı davranıyor. Koordinatör kararı: Linux'a özel menü yapılmaz; uygulamanın kendi menüsü gelirse üç platforma birlikte, ayrı madde olarak.

- [x] clip testinin iki menu hücresi gerçeğe uyar: web görünümünün kendi menüsü açılıyor, v2'nin chat-clip menüsü açılmıyor; hücreler EXPECTED_RED'den çıkar (kırmızı kanıt: chat-clip menüsü açılınca düşer)
- [x] Linux menüsünde geliştirici ya da sayfa öğesi (Inspect Element, Reload, Back) yok; varsa barındırıcıda context-menu sinyaliyle süzülür
