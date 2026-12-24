---
id: kjexwx
parent: e5c8ag
order: t
title: faustian changes list/show/watch
status: todo
flags: [p2, cli, editor, sonnet]
blockedBy: [580fxe, mx7ft0, w8cq5q, kzejng]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T10:00:56Z
updated: 2026-12-24T10:52:21Z
rev: 3
account: claude-ravenbord
effort: high
mode: auto
model: sonnet
reviewAccount: claude-altay-ea-claude
reviewModel: opus
size: M
tool: claude
---
faustian changes: ajan değişikliklerini CLI'den listele, kabul et, reddet, sor, bekle maddesinin alt işi.

Alt işler:
- **ED-M1-41** `faustian changes list/show/watch` — M, P2; bağlı: ED-M1-34, ED-M1-39

Kaynak: üst madde (e5c8ag); plan/15 Tur 3 bölme kuralı. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-ravenbord` (ravenbord)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-altay-ea-claude` (Altay EA Claude); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: sıralı — faustian changes alt işleri
- Önce bitmesi gerekenler: Sahibin ★ kararları (580fxe); ReviewStore: durumlar, kararlar, çakışmalar, ü… (mx7ft0); Kapı G1: iç kullanım tamam (w8cq5q); İnceleme defteri v1 (hub yazar) ve changes.* i… (kzejng)
- Bunu bekleyenler: Kapı G2: kapalı beta tamam (dfcm3g); faustian diff, open --wait, proje maddesi komu… (hsshy9); faustian changes accept/reject/ask: dry-run, ç… (8q00hq); faustian changes record ve changes wait (CI) (6s5pts)
- Dalga: 28 (CLI) · süre: ~0,8 kişi-hafta (insan ölçeği) · **ajan ~20 saat** (aralık 7–48 sa; plan/15 Tur 3b) · **kritik yolda**

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] ED-M1-41: JSON matches the §6.2 schema (golden). Works with the hub down (direct ledger read). `watch` streams NDJSON events from the stub agent
