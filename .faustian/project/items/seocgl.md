---
id: seocgl
parent: dvvkc0
order: "zzz"
title: "Projeler: üst maddede alt madde ilerlemesi (3/5 ▰▰▰▱▱), Kabul / Yeniden aç ile güncelleniyor"
status: done
flags: [p2, ui, sonnet, gorunen]
createdBy: agent Uşak 100 (koordinatör)
pr: https://github.com/denizgolbas/faustian/pull/1296
created: 2026-12-30T13:20:26Z
updated: 2027-01-01T21:00:00Z
rev: 2
account: claude-ravenbord
---
dvvkc0'dan ayrıldı (30 Ara). Hub `project.snapshot` her maddeye `progress` veriyor ("3/5 ▰▰▰▱▱", done/total, bar; v2 workitems oracle'da yeşil, projects.rs:369 altın test). Uygulama bu alanı göstermiyor (shell/projects.js, fa-shell-pane okumuyor); Projeler satırındaki "2/5" kabul ölçütü sayısı. design/app/screens/projeler.js'te de yok. Hub işi yok: önce design/, sonra ekran PR'ı.

- [x] design/'da üst maddenin alt madde ilerlemesi (açık/koyu, geniş/dar; kabul ölçütü sayısından ayırt ediliyor) ve onay
- [x] Projeler'de ilerleme görünüyor; Kabul et → 1/3'ten 2/3'e, Yeniden aç → geri (drive testi, önce kırmızı; a11y adı)
