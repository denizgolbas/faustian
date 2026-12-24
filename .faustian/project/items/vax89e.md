---
id: vax89e
parent: sks0er
order: zt
title: "Sayfalama istemcilerde: telefon, sohbet adası, eski telefon yolu, geri basınç"
status: todo
flags: [p1, hub, sonnet]
blockedBy: [drtzqw, 53gdeb, xrt7x3, zzweap, fpbz85]
createdBy: agent
draft: true
created: 2026-12-23T23:39:37Z
updated: 2026-12-24T10:07:40Z
rev: 5
account: claude-altay-ea-claude
effort: high
mode: auto
model: sonnet
reviewAccount: claude-ravenbord
reviewModel: opus
size: L
tool: claude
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

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-ravenbord` (ravenbord); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Transkript deposu ve günlük (hafif/tam biçim, … (drtzqw); Sayfalama işlemleri: chat.subscribe/page/body/… (53gdeb); Yeniden bağlanmada devam (halka, resume jetonu) (xrt7x3); faustiand tel katmanı ve gözlem: çerçeveler, ş… (zzweap); faustian-term üretim: term.* işlemleri, ikili … (fpbz85)
- Bunu bekleyenler: Ses · Telefon ses ucu (metin taşır, STT/TTS ci… (mxwbn9); Kapı G1: iç kullanım tamam (w8cq5q)
- Dalga: 17 (P1) · süre: ~3,6 kişi-hafta (insan ölçeği) · **ajan ~76 saat** (aralık 27–193 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] HUB-20: A v2 phone app opens a 1,800-item chat with first frame after ≤ 0.2 s hub time; no `deflateSync` in the hub (lint)
- [ ] HUB-21: jest tests for subscribe, page, deltas, reset; the Maestro chat flow passes; ui-1 path kept for old hubs
- [ ] HUB-22: The island scrolls a 5,000-item chat holding ≤ 300 items; B8 scenario passes
- [ ] HUB-37: Hub RSS bounded with a non-reading client; a card reaches a 50 KB/s phone within 1 s; flood test passes
- [ ] HUB-40: The scenario runs in 09's harness against v2 and v3 and records H-B1…H-B5
