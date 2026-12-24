---
id: drtzqw
parent: srhsf7
order: "n"
title: "Transkript deposu ve günlük (hafif/tam biçim, items.log, gövdeler)"
status: todo
flags: [p1, hub, opus]
blockedBy: [srgfc4]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T10:00:56Z
updated: 2026-12-24T10:39:44Z
rev: 4
account: claude-altay-ea-claude
effort: high
mode: auto
model: opus
reviewAccount: claude-ravenbord
reviewModel: fable
size: L
tool: claude
---
Transkript deposu ve sayfalama: chat.subscribe/page/body/find, deltalar, devam maddesinin alt işi.

Alt işler:
- **HUB-16** Transkript deposu ve günlük (hafif/tam biçim, items.log, gövdeler) — L, P1; bağlı: HUB-14

Kaynak: üst madde (srhsf7); plan/15 Tur 3 bölme kuralı. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude)
- Gözden geçiren: `fable` (Fable 5.2) · `claude-ravenbord` (ravenbord); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: sıralı — Transkript deposu ve sayfalama alt işleri
- Önce bitmesi gerekenler: Oturumları hub'a taşı (session.js, acp.js, age… (srgfc4)
- Bunu bekleyenler: Faustian Preview kimliği ve içe aktarıcı (057pss); Sayfalama işlemleri: chat.subscribe/page/body/… (53gdeb); Ses · Bitti cümlesi: "ne bitti, senden ne isti… (c5jpnq); Hesap devri, çökme kurtarma ve yerinde güncell… (nn6yff) ve 4 madde daha
- Dalga: 14 (P1) · süre: ~1,5 kişi-hafta (insan ölçeği) · **ajan ~50 saat** (aralık 17–123 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] HUB-16: 1,800-item chat: light store ≤ 2 MB; journal reloads in ≤ 100 ms; property test: light + bodies = full item
- [ ] Sohbet transkripti saklama süresi (varsayılan 30 gün) limit kaydından okunuyor; kısaltılınca eski kayıtlar bir sonraki temizlikte siliniyor (test)
