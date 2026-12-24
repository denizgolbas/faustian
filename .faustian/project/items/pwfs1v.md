---
id: pwfs1v
parent: sks0er
order: es
title: "Pencere, üst çubuk, komut çubuğu, ayarlar, tuşlar"
status: todo
flags: [p1, ui, opus]
blockedBy: [yz9pm4, v57vpn]
createdBy: agent
draft: true
created: 2026-12-23T20:59:13Z
updated: 2026-12-24T07:54:00Z
rev: 4
size: L
---
Yerel pencere ve üst çubuk, sekmeler, komut çubuğu, bildirim/seçici/soru bileşenleri, şemalı ayar deposu, tuş haritası, işletim sistemi dosya pencereleri, tokens.css ile açık ve koyu tema.

Onaylanan tasarıma göre yapılır (Kapı D-G).

Kaynak: plan/00-master-plan.md §5 P1 madde 2 (Türkçesi: plan/00-ana-plan-tr.md); ayrıntı: plan/01-inventory.md §2.1–2.8. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

Tur 2'de bu maddeye katılan alt işler (toplam ≈ 3,6 kişi-hafta; kabul ölçütleri aşağıda, görev tablolarından olduğu gibi):
- **UI-1.4** Uygulama, pencere, Workspace varlıkları; state.json ve geri yükleme — L, P1; bağlı: UI-1.1, D-G
- **UI-1.5** İşletim sistemine göre pencere çerçevesi (trafik ışıkları, başlık düğmeleri, snap, CSD) — M, P1; bağlı: UI-1.4
- **UI-1.6** Üst çubuk: proje seçici, palet alanı, telefon/zil/ayar rozetleri — M, P1; bağlı: UI-1.4
- **UI-1.30** Çoklu pencere, proje seçici, faustian-preview:// açma, tek örnek — M, P1; bağlı: UI-1.4

Kaynak (tur 2): plan/12-round2-decisions.md; plan/03-ui-stack-deep.md.

## Atama

- Model: Opus 5.5 (Claude Code) · efor: high
- Hesap önerisi: retrocket (yedek: Altay Gmail). Başlatırken haftalık kotaya bakılır.
- Gözden geçiren: Sonnet 5.5 (efor: medium), Altay Gmail hesabında; yazandan farklı model ve hesap.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Kapı D-G: sahip tasarımı inceler ve onaylar (yz9pm4); Belirteç hattı, zorunlu a11y/test_id'li bileşe… (v57vpn)
- Bunu bekleyenler: Ray (Filo) ve tuval: Izgara/Yığın/Odak, 6 bölm… (9k7wqw); CLI yönetim komutları: hesaplar ve kullanım, a… (gw19d6); Taşıma: VS Code durumu ve ayarları, Store ayar… (nxx60h); Kapı G1: iç kullanım tamam (w8cq5q)
- Dalga: 9 (P1)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md

## Acceptance

- [ ] v2 üst çubuğundaki her düğme çalışıyor
- [ ] 52 faustian.* ayarı okunuyor
- [ ] Açık ve koyu tema
- [ ] UI-1.4: yeniden başlatınca düzen geri geliyor; bozuk dosyada .bak'a dönülüyor
- [ ] UI-1.5: üç işletim sisteminde doğal görünüm ve davranış listesi geçiyor
- [ ] UI-1.6: rozetler hub kopyalarını izliyor
- [ ] UI-1.30: ikinci açılış var olan uygulamayı öne getirip hedefi açıyor
