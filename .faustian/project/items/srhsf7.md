---
id: srhsf7
parent: sks0er
order: zn
title: "Transkript deposu ve sayfalama: chat.subscribe/page/body/find, deltalar, devam"
status: todo
flags: [p1, hub]
createdBy: agent
draft: true
created: 2026-12-23T23:39:37Z
updated: 2026-12-24T10:01:40Z
rev: 5
account: claude-altay-ea-claude
effort: medium
mode: plan
model: opus
size: L
tool: claude
---
Hub her sohbetin transkriptini kendi deposunda tutar (bellekte hafif öğeler, diskte gövdeler). İstemci son 50 öğeyi hafif biçimde alır, yukarı kaydırınca sayfa ister, farkı ancak açınca çeker, sonra yalnız değişiklikleri (akan metinde yalnız yeni harfleri) alır. Kopunca halka arabellekten devam eder.

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 3,6 kişi-hafta):
- **HUB-16** Transkript deposu ve günlük (hafif/tam biçim, items.log, gövdeler) — L, P1; bağlı: HUB-14
- **HUB-17** Sayfalama işlemleri: chat.subscribe/page/body/find ve deltalar — L, P1; bağlı: HUB-16
- **HUB-18** Akan metin deltaları ve abone başına birleştirme — M, P1; bağlı: HUB-17
- **HUB-19** Yeniden bağlanmada devam (halka, resume jetonu) — M, P1; bağlı: HUB-17

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/05-agents-terminal-hub-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

Tur 3'te bölündü: alt işlerin her biri ayrı bir alt madde oldu (4 madde), böylece kritik yolda paralel yürüyebilirler.

## Atama

- Kapsayıcı: kendi işi yok, 4 alt madde ayrı ayrı atandı.
- Planlayıcı alanları: `tool: claude`, `model: opus` (Opus 5.5), `effort: medium`, `mode: plan`, `account: claude-altay-ea-claude` (Altay EA Claude). Yalnız alt madde eklemek için.

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] Bütün alt maddeler kabul edildi; üst maddenin kendi işi yok
