---
id: 0irpet
parent: hexhor
order: "bq"
title: "Klavye ve ekran okuyucu: ⌘J, ⌘N, ⌘Q, ⌘W, odak, okunan satırlar"
status: accepted
flags: [gorunen]
createdBy: agent Düdüklü Vahit
pr: https://github.com/denizgolbas/faustian/pull/681
created: 2026-12-27T13:45:25Z
updated: 2026-12-29T01:40:50Z
rev: 4
account: claude-altay-ea-claude
---


Birleşen PR'lar: #532, #535, #545, #558, #561, #562, #630, #681.

#1129 (v3 08f03d50): Tab ile sayfaya girip çubuğa dönüş üç sistemde; Windows'ta pencere etkinken yazılan tuşlar klavyenin geçtiği sayfaya gidiyor.

#1155 (v3 652f6f98): Windows'ta gerçek tuşlarla kanıtlandı: etkin pencerede Tab'ın gittiği sayfaya yazılanlar ulaşıyor. Linux'ta aynı açık var (sayfa klavyeyi almıyor); düzeltmesi Uşak 93'te.

#1159 (v3 71135174): Linux'ta da Tab'la ya da tıklamayla sayfaya geçince yazılanlar sayfaya gidiyor, Shift+Tab'la pencereye dönülüyor; CI'da gerçek tuşlarla kanıtlandı. Gerçek GNOME/KDE oturumunda denenmedi (CI'da pencere yöneticisi yok).
