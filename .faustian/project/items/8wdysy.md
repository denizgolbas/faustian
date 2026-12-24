---
id: 8wdysy
parent: e5c8ag
order: "n"
title: "Ajan değişiklikleri: changes list/show/diff/accept/reject/ask"
status: todo
flags: [p2, cli, editor, sonnet, dgw]
blockedBy: [580fxe, a8g8xb, xk18c4, mx7ft0, 30t1z4, w8cq5q, z8sqwq]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T10:00:56Z
updated: 2026-12-24T10:58:00Z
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
- **CLI-2.1** Ajan değişiklikleri: changes list/show/diff/accept/reject/ask — M, P2; bağlı: hub change-set service (04/05-deep), Q1

Kaynak: üst madde (e5c8ag); plan/15 Tur 3 bölme kuralı. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-ravenbord` (ravenbord)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-altay-ea-claude` (Altay EA Claude); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Sahibin ★ kararları (580fxe); Uygulamada izleyici atfı: hub araç çağrısı ola… (a8g8xb); Yeniden oynatma: defter zinciri → tampon işlem… (xk18c4); ReviewStore: durumlar, kararlar, çakışmalar, ü… (mx7ft0) ve 3 madde daha
- Bunu bekleyenler: Ses · Kod, fark ve hatayı sesle anlatma (392tnq); Kapı G2: kapalı beta tamam (dfcm3g)
- Dalga: 29 (CLI) · süre: ~0,8 kişi-hafta (insan ölçeği) · **ajan ~20 saat** (aralık 7–48 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] CLI-2.1: With no app open, accept and reject work. Reject on a changed file gives 11 and leaves the file intact. With the app open and unsaved edits, the reject goes through the app buffer. `diff` prints a valid unified diff.
