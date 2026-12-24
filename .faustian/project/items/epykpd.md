---
id: epykpd
parent: zy2eac
order: zzy
title: Görüntü haritası ve editör görünümü (GPUI)
status: todo
flags: [p2, editor, ui]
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
Sekmeler → katlamalar → artımlı satır kaydırma; silinen satırlar ve inceleme düğmeleri için inlay/blok haritası; GPUI editör görünümü (imleçler, seçimler, kaydırma, satır numaraları) B4a ve B7 bütçeleriyle.

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 2,8 kişi-hafta):
- **ED-M1-46** Görüntü haritası: sekmeler → katlamalar → artımlı sarma — L, P2; bağlı: ED-M1-02, ED-M1-17
- **ED-M1-47** Inlay ve blok haritası: silinen satırlar, inceleme düğmeleri — M, P2; bağlı: ED-M1-46
- **ED-M1-48** Editör görünümü (GPUI): imleçler, seçimler, kaydırma, satır numaraları — L, P2; bağlı: ED-M1-46, ED-M1-10

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/04-editor-core-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

Tur 3'te bölündü: alt işlerin her biri ayrı bir alt madde oldu (3 madde), böylece kritik yolda paralel yürüyebilirler.

## Atama

- Kapsayıcı: kendi işi yok, 3 alt madde ayrı ayrı atandı.
- Planlayıcı alanları: `tool: claude`, `model: opus` (Opus 5.5), `effort: medium`, `mode: plan`, `account: claude-ravenbord` (ravenbord). Yalnız alt madde eklemek için.

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] Bütün alt maddeler kabul edildi; üst maddenin kendi işi yok
