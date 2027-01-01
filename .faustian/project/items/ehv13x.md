---
id: ehv13x
parent: sks0er
order: "zzzzzzzzzzy"
title: "Uygulama hızlı yeniden açılınca kanıtsız kalabiliyor: yer boşalınca bir kez yeniden bağlanmalı (plan/19)"
status: done
flags: [p2, ui, hub, opus, gorunen]
createdBy: agent Uşak 100 (koordinatör)
pr: https://github.com/denizgolbas/faustian/pull/1286
created: 2026-12-31T09:00:00Z
updated: 2027-01-01T16:15:00Z
rev: 3
account: claude-ravenbord
---
#1279 stress'inde (dvvkc0, 31 Ara) testte görülen yarışın üründeki karşılığı. Hub aynı anda tek kanıtlı ui kabul ediyor (hub-wire server.rs:22-26). Uygulama kanıtı yalnız bağlanırken bir kez soruyor (faustian-app hub.rs:277, :472, proven_ui), yeniden denemiyor. Yeni pencere, eski bağlantı okumayı bırakmadan gelirse (eskisini kapatmadan yenisini başlatan bir yeniden başlatma ya da takılan bir kapanış), bağlantı boyunca kanıtsız kalır; çekmece yanlışlıkla "Bu pencere hub'ı başlatmadı" der, terminaller ve madde kararları kapanır.

- [x] Uygulama kanıtsız kalırsa ve kanıtlı yer boşsa ya da boşalınca bir kez yeniden bağlanıp kanıt istiyor; kural gevşemiyor (gerçekten başka bir kanıtlı pencere varken kanıtsız kalıyor)
- [x] Test: eski bağlantı kapanmadan açılan pencere, eskisi gidince kanıtlı oluyor (kırmızı: bugün kanıtsız kalıyor); 3 işletim sisteminde
