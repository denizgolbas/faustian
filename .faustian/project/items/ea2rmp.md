---
id: ea2rmp
parent: srhsf7
order: w
title: Akan metin deltaları ve abone başına birleştirme
status: todo
flags: [p1, hub, opus]
blockedBy: [53gdeb]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T10:00:56Z
updated: 2026-12-24T10:07:40Z
rev: 2
account: claude-altay-ea-claude
effort: high
mode: auto
model: opus
reviewAccount: claude-ravenbord
reviewModel: fable
size: M
tool: claude
---
Transkript deposu ve sayfalama: chat.subscribe/page/body/find, deltalar, devam maddesinin alt işi.

Alt işler:
- **HUB-18** Akan metin deltaları ve abone başına birleştirme — M, P1; bağlı: HUB-17

Kaynak: üst madde (srhsf7); plan/15 Tur 3 bölme kuralı. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude)
- Gözden geçiren: `fable` (Fable 5.2) · `claude-ravenbord` (ravenbord); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: sıralı — Transkript deposu ve sayfalama alt işleri
- Önce bitmesi gerekenler: Sayfalama işlemleri: chat.subscribe/page/body/… (53gdeb)
- Bunu bekleyenler: Kapı G1: iç kullanım tamam (w8cq5q)
- Dalga: 16 (P1) · süre: ~0,8 kişi-hafta (insan ölçeği) · **ajan ~20 saat** (aralık 7–48 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] HUB-18: Property test: applying text deltas equals the final text; bytes sent ≤ 2 × text rate
