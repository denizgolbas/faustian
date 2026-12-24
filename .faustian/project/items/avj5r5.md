---
id: avj5r5
parent: zy2eac
order: zzt
title: "Yeniden oynatma, ReviewStore, atıf ve red bildirimi"
status: todo
flags: [p2, editor]
createdBy: agent
draft: true
created: 2026-12-23T23:39:37Z
updated: 2026-12-24T10:01:40Z
rev: 4
account: claude-ravenbord
effort: medium
mode: plan
model: opus
size: L
tool: claude
---
Defter zinciri + disk farkı → yazarlı tampon işlemleri (canlı, başsız ve yeniden başlatmada tek yol, kararlı hunk kimlikleri); durumlar, kararlar ve üst üste binen yığınlar; kabuk aracıyla yazan ajanın atfı; red bildirimi ajana kuyrukla gider; Sor / Düzelt / Test yaz / Açıkla.

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 3,1 kişi-hafta):
- **ED-M1-32** Uygulamada izleyici atfı: hub araç çağrısı olaylarıyla eşleştirme, çiftleri ayıklama — M, P2; bağlı: ED-M1-31, ED-M1-25
- **ED-M1-33** Yeniden oynatma: defter zinciri → tampon işlemleri (canlı ve başsız), kararlı `HunkId` — L, P2; bağlı: ED-M1-29, ED-M1-04, ED-M1-26
- **ED-M1-34** `ReviewStore`: durumlar, kararlar, çakışmalar, üst üste binen yığınlar — L, P2; bağlı: ED-M1-33
- **ED-M1-36** Red bildirimi (kuyruğa alınmış) ve Sor / Düzelt / Test yaz / Açıkla — S, P2; bağlı: ED-M1-34

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/04-editor-core-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

Tur 3'te bölündü: alt işlerin her biri ayrı bir alt madde oldu (4 madde), böylece kritik yolda paralel yürüyebilirler.

## Atama

- Kapsayıcı: kendi işi yok, 4 alt madde ayrı ayrı atandı.
- Planlayıcı alanları: `tool: claude`, `model: opus` (Opus 5.5), `effort: medium`, `mode: plan`, `account: claude-ravenbord` (ravenbord). Yalnız alt madde eklemek için.

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] Bütün alt maddeler kabul edildi; üst maddenin kendi işi yok
