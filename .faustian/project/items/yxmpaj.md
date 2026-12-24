---
id: yxmpaj
parent: 4a7j7c
order: "n"
title: "Kalabalık ve steril kip: ton + iki kelime, sonra bekle"
status: todo
flags: [p1, ses, opus]
blockedBy: [e3zy5s, knsxff]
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
Ses · Kalabalık ve steril kip; isteğe bağlı LLM niyet katmanı maddesinin alt işi.

Alt işler:
- **SES-06** Kalabalık ve steril kip: ton + iki kelime, sonra bekle — M, P1; bağlı: SES-04, SES-09

Kaynak: üst madde (4a7j7c); plan/15 Tur 3 bölme kuralı. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude)
- Gözden geçiren: `fable` (Fable 5.2) · `claude-ravenbord` (ravenbord); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Ses · Bekleyen sorular kuyruğu ve çok ajan özeti (e3zy5s); Ses · Durum makinesi, barge-in, yankı giderme … (knsxff)
- Bunu bekleyenler: Kapı G1: iç kullanım tamam (w8cq5q)
- Dalga: 20 (P1) · süre: ~0,8 kişi-hafta (insan ölçeği) · **ajan ~20 saat** (aralık 7–48 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] SES-06: Kalabalık kipte H düzeyi ≤ 2 kelime, B düzeyi sessiz; başka uygulama mikrofonu kullanırken yalnız ton; "söyle" ya da tuş tam cümleyi getirir.
