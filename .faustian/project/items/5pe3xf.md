---
id: 5pe3xf
parent: 3j7e6v
order: w
title: "Kullanıcı geri al/yinele: 300 ms gruplama, yazara göre yığın"
status: todo
flags: [p2, editor, opus]
blockedBy: [e1yyhy]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T10:00:56Z
updated: 2026-12-24T10:07:40Z
rev: 2
account: claude-ravenbord
effort: high
mode: auto
model: opus
reviewAccount: claude-altay-ea-claude
reviewModel: fable
size: M
tool: claude
---
Editör çekirdeği M1: tampon API'si, kullanıcı geri alma ve seçmeli geri alma maddesinin alt işi.

Alt işler:
- **ED-M1-03** Kullanıcı geri al/yinele: 300 ms gruplama, yazara göre yığın — M, P2; bağlı: ED-M1-02

Kaynak: üst madde (3j7e6v); plan/15 Tur 3 bölme kuralı. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-ravenbord` (ravenbord)
- Gözden geçiren: `fable` (Fable 5.2) · `claude-altay-ea-claude` (Altay EA Claude); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: sıralı — Editör çekirdeği M1 alt işleri
- Önce bitmesi gerekenler: kod_text Buffer API'sini sabitle: Patch, Subsc… (e1yyhy)
- Bunu bekleyenler: Kapı G2: kapalı beta tamam (dfcm3g); Uygulamada izleyici atfı: hub araç çağrısı ola… (a8g8xb); ReviewStore: durumlar, kararlar, çakışmalar, ü… (mx7ft0); Red bildirimi (kuyruğa alınmış) ve Sor / Düzel… (30t1z4) ve 7 madde daha
- Dalga: 25 (P2) · süre: ~0,8 kişi-hafta (insan ölçeği) · **ajan ~20 saat** (aralık 7–48 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] ED-M1-03: Unit tests: grouping with a fake clock. Cmd-Z never undoes an agent transaction (K14). Redo is cleared after a new user edit
