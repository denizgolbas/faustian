---
id: nn6yff
parent: sks0er
order: zy
title: "Hesap devri, çökme kurtarma ve yerinde güncelleme"
status: todo
flags: [p1, hub, opus]
blockedBy: [srhsf7, vbcdsh, b02v7z]
createdBy: agent
draft: true
created: 2026-12-23T23:39:37Z
updated: 2026-12-24T07:58:44Z
rev: 3
size: M
---
`chat.handover` (özet ya da transkriptle başka hesaba geçiş); hub çökünce sohbetler "uyuyor" olarak transkriptiyle geri gelir, üst üste çökmede güvenli kip; yerinde güncelleme: boşalt → uyut → günlüğe yaz → devret, terminaller faustian-term sayesinde yaşar.

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 2,4 kişi-hafta):
- **HUB-27** Hesap değiştirme: chat.handover (özet/transkript) — M, P1; bağlı: HUB-16
- **HUB-28** Çökme kurtarma ve güvenli mod — M, P1; bağlı: HUB-16, HUB-12
- **HUB-29** Yerinde güncelleme: boşalt, uyut, devret; terminalleri geri al — M, P1; bağlı: HUB-28, HUB-33

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/05-agents-terminal-hub-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Model: Opus 5.5 (Claude Code) · efor: high
- Hesap önerisi: Altay EA Claude (yedek: ravenbord). Başlatırken haftalık kotaya bakılır.
- Gözden geçiren: Sonnet 5.5 (efor: medium), ravenbord hesabında; yazandan farklı model ve hesap.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Transkript deposu ve sayfalama: chat.subscribe… (srhsf7); Protokol crate'leri ve faustiand yaşam döngüsü… (vbcdsh); faustian-term: terminaller hub'da, giriş kartı… (b02v7z)
- Bunu bekleyenler: Hazırla-değiştir kurulumu ve delta güncellemel… (3r3s9w); Ses · Kalabalık ve steril kip; isteğe bağlı LL… (4a7j7c); Kapı G1: iç kullanım tamam (w8cq5q)
- Dalga: 12 (P1)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md

## Acceptance

- [ ] HUB-27: UI, CLI and phone hand over; a blocked chat uses the transcript mode; the old chat gets a notice
- [ ] HUB-28: `kill -9` mid-turn → chats come back sleeping with transcript; 3 crashes in 5 min → safe mode shown in `hub status`
- [ ] HUB-29: Upgrade with a running turn and an open terminal: the turn ends, the terminal survives, nothing queued is lost
