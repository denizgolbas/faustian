---
id: wzrxzy
parent: sks0er
order: hb
title: Bugünkü kabuk ve sohbetler web adasında
status: running
flags: [p1, ui]
createdBy: agent
draft: true
created: 2026-12-23T20:59:13Z
updated: 2026-12-29T15:10:28Z
rev: 8
account: claude-altay-ea-claude
effort: medium
mode: plan
model: opus
size: L
tool: claude
---
media/shell ve chat.js web görünümlerinde açılır (her görünen sohbet bölmesi kendi görünümünde, plan/12 §4): postMessage köprüsü, özel varlık şeması, yeni CSP, tema sınıfları.

Onaylanan tasarıma göre yapılır (Kapı D-G).

Kaynak: plan/00-master-plan.md §5 P1 madde 3 (Türkçesi: plan/00-ana-plan-tr.md); ayrıntı: plan/03-ui-stack.md. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

Tur 2'de bu maddeye katılan alt işler (toplam ≈ 3,2 kişi-hafta; kabul ölçütleri aşağıda, görev tablolarından olduğu gibi):
- **UI-1.17** Sohbet bölmesi: yerel başlık + sohbet adası, chat.* bağdaştırıcısı — L, P1; bağlı: UI-1.14, UI-1.8
- **UI-1.18** Kabuk adası: sayfaların taşınması ve yeni tasarıma uyarlanması — L, P1; bağlı: UI-1.14, D-G
- **UI-1.19** Pano hizmeti: yerel düzen komutları, clip.write, dosya yapıştırma — M, P1; bağlı: UI-1.17

Kaynak (tur 2): plan/12-round2-decisions.md; plan/03-ui-stack-deep.md.

Tur 3'te bölündü: alt işlerin her biri ayrı bir alt madde oldu (3 madde), böylece kritik yolda paralel yürüyebilirler.

## Atama

- Kapsayıcı: kendi işi yok, 3 alt madde ayrı ayrı atandı.
- Planlayıcı alanları: `tool: claude`, `model: opus` (Opus 5.5), `effort: medium`, `mode: plan`, `account: claude-altay-ea-claude` (Altay EA Claude). Yalnız alt madde eklemek için.

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] Bütün alt maddeler kabul edildi; üst maddenin kendi işi yok
