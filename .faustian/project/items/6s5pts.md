---
id: 6s5pts
parent: e5c8ag
order: "y"
title: faustian changes record ve changes wait (CI)
status: todo
flags: [p2, cli, editor, sonnet]
blockedBy: [580fxe, a8g8xb, xk18c4, mx7ft0, 30t1z4, w8cq5q, kjexwx]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T10:00:56Z
updated: 2026-12-24T10:07:40Z
rev: 2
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
- **ED-M1-44** `faustian changes record` ve `changes wait` (CI) — M, P2; bağlı: ED-M1-41

Kaynak: üst madde (e5c8ag); plan/15 Tur 3 bölme kuralı. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-ravenbord` (ravenbord)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-altay-ea-claude` (Altay EA Claude); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: sıralı — faustian changes alt işleri
- Önce bitmesi gerekenler: Sahibin ★ kararları (580fxe); Uygulamada izleyici atfı: hub araç çağrısı ola… (a8g8xb); Yeniden oynatma: defter zinciri → tampon işlem… (xk18c4); ReviewStore: durumlar, kararlar, çakışmalar, ü… (mx7ft0) ve 3 madde daha
- Bunu bekleyenler: Kapı G2: kapalı beta tamam (dfcm3g); faustian diff, open --wait, proje maddesi komu… (hsshy9)
- Dalga: 29 (CLI) · süre: ~0,8 kişi-hafta (insan ölçeği) · **ajan ~20 saat** (aralık 7–48 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] ED-M1-44: Contract test: `changes record -- ./gen.sh` creates one change set with the expected hunks. `wait --until idle` returns when the stub chats go idle and exits 124 on timeout with pending hunks
