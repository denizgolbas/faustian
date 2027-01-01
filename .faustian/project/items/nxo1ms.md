---
id: nxo1ms
parent: hexhor
order: "dp"
title: "Ajanlar sayfasında sohbet başlığında \"Bağlam N%\" çipi"
status: accepted
flags: [gorunen]
createdBy: agent Uşak 100 (koordinatör)
created: 2026-12-29T16:58:48Z
updated: 2026-12-30T12:03:50Z
rev: 4
account: claude-ravenbord
pr: https://github.com/denizgolbas/faustian/pull/1245
---
s928ih'te görüldü: v2'nin `ajanlar.js`'i satırın `ctx` alanı varsa "Bağlam N%" çipini çiziyor; v3'ün satırı (`fa-shell-pane/src/state.rs` `chat_row`) `ctx` vermiyor, hub'ın listesinde de yok. Bağlam bugün yalnız sohbet sayfasının alt çubuğunda ("Bağlam %26") görünüyor. s928ih çipin yerini v2 biçiminde testte konan bir çiple sınıyor; bu madde gerçek değeri bağlıyor.

- [x] Hub'ın sohbet listesi satırı bağlam yüzdesini taşıyor; shell satırı onu `ctx` olarak v2 biçiminde veriyor (oracle: v2 ile aynı alan ve biçim)
- [x] Ajanlar sayfasında (ve odak düzeninde) sohbet başlığındaki "Bağlam N%" çipi alt çubuğun (uygulamada v2 gibi gizli) `.ctx` değeriyle aynı; çip kesilmiyor (geniş ve dar); değer değişince çip güncelleniyor, sayfa kaymıyor (s928ih'in testi gerçek çiple de geçiyor)
