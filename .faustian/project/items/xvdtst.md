---
id: xvdtst
parent: sks0er
order: zzzzzzzn
title: "Ses · Ölçüm: faustian voice stats ve gece testi"
status: todo
flags: [p1, ses, test, sonnet]
blockedBy: [7sveb0, 2f13h8, knsxff]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T07:58:25Z
updated: 2026-12-24T10:59:21Z
rev: 5
account: claude-ravenbord
effort: medium
mode: auto
model: sonnet
reviewAccount: claude-ravenboard
reviewModel: opus
size: M
tool: claude
---
B30–B36 her gece ölçülür. Ses kapısı (G1'e ek): sahip sesli modu 2 hafta kullandı; B30, B31 ve B34 tutuyor; gece testi yeşil.

Alt işler:
- **SES-16** Ölçüm: `faustian voice stats`, gece testi (kayıtlı söz + kafe gürültüsü) — M, P1; bağlı: S12, SES-V0

Kaynak: plan/14-sesli-mod-ve-baglanti-tr.md; görev tablosu: plan/arastirma-ses/03-etkilesim-tasarimi.md. Yalnız ücretsiz yöntemler (plan/13, ek karar). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: medium` · `mode: auto`
- Hesap: `claude-ravenbord` (ravenbord). Tur 4f: retrocket haftalık sınırda, P0/D/P1 işleri ondan alındı.
- Gözden geçiren: `opus` (Opus 5.5) · `claude-ravenboard` (Altay Gmail); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Deneme S12: ölçüm düzeneği, v2 temel ölçümü ve… (7sveb0); Ses · Deneme S16: yerel ses yığını (sahibin se… (2f13h8); Ses · Durum makinesi, barge-in, yankı giderme … (knsxff)
- Bunu bekleyenler: Kapı G1: iç kullanım tamam (w8cq5q)
- Dalga: 20 (P1) · süre: ~0,8 kişi-hafta (insan ölçeği) · **ajan ~20 saat** (aralık 7–48 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] SES-16: S-1…S-11 her gece hesaplanır; T2–T3 yanlış işlem > 0 olursa gece kırmızı.
