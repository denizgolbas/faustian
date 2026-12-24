---
id: 7mjda6
parent: 4a7j7c
order: t
title: LLM niyet katmanı ve ayrı özetleyici (istem enjeksiyonuna kapalı)
status: todo
flags: [p1, ses, opus]
blockedBy: [4s209w, nn6yff]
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
- **SES-11** LLM niyet katmanı ve ayrı özetleyici (istem enjeksiyonuna kapalı) — M, P1; bağlı: SES-10, HUB-27

Kaynak: üst madde (4a7j7c); plan/15 Tur 3 bölme kuralı. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude)
- Gözden geçiren: `fable` (Fable 5.2) · `claude-ravenbord` (ravenbord); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Ses · Sabit gramer: Türkçe komutlar, karışık t… (4s209w); Hesap devri, çökme kurtarma ve yerinde güncell… (nn6yff)
- Bunu bekleyenler: Kapı G1: iç kullanım tamam (w8cq5q)
- Dalga: 20 (P1) · süre: ~0,8 kişi-hafta (insan ölçeği) · **ajan ~20 saat** (aralık 7–48 sa; plan/15 Tur 3b)
- Açık soru (sahibe): bu katman P2'ye kayarsa G1'i beklemez. Etkisi plan/15 Tur 3'te.

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] SES-11: Ayrıştırıcı ajan metni görmez (test); özetleyici işlem öneremez; ajan metnindeki enjeksiyon örneklerinde işlem 0; limitte gramer kipine düşer.
