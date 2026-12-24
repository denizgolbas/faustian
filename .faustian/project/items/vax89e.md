---
id: vax89e
parent: sks0er
order: zt
title: "Sayfalama istemcilerde: telefon, sohbet adası, eski telefon yolu, geri basınç"
status: todo
flags: [p1, hub, sonnet]
blockedBy: [srhsf7, zzweap, b02v7z]
createdBy: agent
draft: true
created: 2026-12-23T23:39:37Z
updated: 2026-12-24T07:58:44Z
rev: 3
size: L
---
Telefon uygulaması ve sohbet adası sayfalamayı kullanır; güncellenmemiş telefonlar için hafif yol (eşzamansız sıkıştırma, 200'lük parçalar); yavaş istemci, yavaş telefon ve terminal seli testleri; ölçüm düzeneğinde `phone-open-1800` senaryosu (B25–B29).

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 3,5 kişi-hafta):
- **HUB-20** Eski telefonlar için hafif yol: async deflate, 200'lük parçalar — M, P1; bağlı: HUB-16
- **HUB-21** Telefon uygulamasında sayfalama (mobile/ chat modeli) — M, P1; bağlı: HUB-17, HUB-19
- **HUB-22** Sohbet adasında sayfalama (media/chat.js → chat.page) — M, P1; bağlı: HUB-17
- **HUB-37** Geri basınç testleri: yavaş istemci, yavaş telefon, terminal seli — M, P1; bağlı: HUB-13, HUB-17, HUB-33
- **HUB-40** Sayfalama ölçümünü bench düzeneğine ekle (phone-open-1800) — S, P1; bağlı: HUB-17

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/05-agents-terminal-hub-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Model: Sonnet 5.5 (Claude Code) · efor: high
- Hesap önerisi: Altay EA Claude (yedek: ravenbord). Başlatırken haftalık kotaya bakılır.
- Gözden geçiren: Opus 5.5 (efor: high), ravenbord hesabında; yazandan farklı model ve hesap.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Transkript deposu ve sayfalama: chat.subscribe… (srhsf7); faustiand tel katmanı ve gözlem: çerçeveler, ş… (zzweap); faustian-term: terminaller hub'da, giriş kartı… (b02v7z)
- Bunu bekleyenler: Ses · Telefon ses ucu (metin taşır, STT/TTS ci… (mxwbn9); Kapı G1: iç kullanım tamam (w8cq5q)
- Dalga: 12 (P1)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md

## Acceptance

- [ ] HUB-20: A v2 phone app opens a 1,800-item chat with first frame after ≤ 0.2 s hub time; no `deflateSync` in the hub (lint)
- [ ] HUB-21: jest tests for subscribe, page, deltas, reset; the Maestro chat flow passes; ui-1 path kept for old hubs
- [ ] HUB-22: The island scrolls a 5,000-item chat holding ≤ 300 items; B8 scenario passes
- [ ] HUB-37: Hub RSS bounded with a non-reading client; a card reaches a 50 KB/s phone within 1 s; flood test passes
- [ ] HUB-40: The scenario runs in 09's harness against v2 and v3 and records H-B1…H-B5
