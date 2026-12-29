---
id: 4q2zwf
parent: 63sd4d
order: w
title: Windows ada barındırıcısı (WebView2)
status: accepted
flags: [p0, ui, opus]
owner: agent 4q2zwf-windows
blockedBy: [esk68f]
pr: https://github.com/denizgolbas/faustian/pull/127
createdBy: agent Planlayıcı
created: 2026-12-24T10:00:56Z
updated: 2026-12-29T12:43:02Z
rev: 13
account: claude-ravenboard
effort: high
mode: auto
model: opus
reviewAccount: claude-altay-ea-claude
reviewModel: sonnet
size: M
tool: claude
---
Deneme S1: GPUI penceresinde web görünümü adası maddesinin alt işi.

Alt işler:
- **UI-S1.3** Windows ada barındırıcısı (WebView2) — M, P0; bağlı: UI-S1.1

Kaynak: üst madde (63sd4d); plan/15 Tur 3 bölme kuralı. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-ravenboard` (Altay Gmail). Tur 4f: retrocket haftalık sınırda, P0/D/P1 işleri ondan alındı.
- Gözden geçiren: `sonnet` (Sonnet 5.5) · `claude-altay-ea-claude` (Altay EA Claude); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: sıralı — Deneme S1 alt işleri
- Önce bitmesi gerekenler: GPUI sürümünü sabitle; 6 hedefte merhaba pence… (gnqk3g)
- Bunu bekleyenler: Kapı G0: yapıma geç / geçme (pekyk9); S1 raporu ve işletim sistemi başına karar (d264ax); Köprü v0: zarf, hello/init/ready/ping, CSP, ge… (wqeph2)
- Dalga: 2 (P0) · süre: ~0,8 kişi-hafta (insan ölçeği) · **ajan ~20 saat** (aralık 7–48 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [x] UI-S1.3: %100/%150/%200 DPI'da çalışır; R-win'de gecikme ≤ 2 kare - Koordinatör notu: R-win alınmayacak (sahip kararı, plan/13); ölçüt ücretsiz Windows CI koşucularında değerlendirildi. Üç ölçek çalışıyor; gecikme p95 8 koşunun hepsinde 1,44–1,68 kare. En yüksek değer 2 koşuda 2 kareyi aştı (5,74 ve 2,14). %175 ek ölçeği 2 piksel şaşıyor (uyarı).

29 Aralık P0 kapanış denetimi (g19yb1): açık kabul kutusu kalmadı; durum done.
