---
id: gnqk3g
parent: 63sd4d
order: "n"
title: GPUI sürümünü sabitle; 6 hedefte merhaba penceresi
status: accepted
flags: [p0, ui, sonnet]
createdBy: agent Planlayıcı
created: 2026-12-24T10:00:56Z
updated: 2026-12-29T12:43:02Z
rev: 12
account: claude-ravenbord
effort: high
mode: auto
model: sonnet
owner: agent Kayıkçı Nuri alt ajanı (gnqk3g)
pr: https://github.com/denizgolbas/faustian-v3/pull/3
reviewAccount: claude-ravenboard
reviewModel: opus
size: S
tool: claude
---
Deneme S1: GPUI penceresinde web görünümü adası maddesinin alt işi.

Alt işler:
- **UI-S1.1** GPUI sürümünü sabitle; 6 hedefte merhaba penceresi — S, P0

Kaynak: üst madde (63sd4d); plan/15 Tur 3 bölme kuralı. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-ravenbord` (ravenbord). Tur 4f: retrocket haftalık sınırda, P0/D/P1 işleri ondan alındı.
- Gözden geçiren: `opus` (Opus 5.5) · `claude-ravenboard` (Altay Gmail); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: sıralı — Deneme S1 alt işleri
- Bunu bekleyenler: Kapı G0: yapıma geç / geçme (pekyk9); Deneme S2: GPUI ile ekran okuyucu (zna5th); macOS ada barındırıcısı (WKWebView, özel şema,… (esk68f); Windows ada barındırıcısı (WebView2) (4q2zwf); Linux ada barındırıcısı (X11 çocuk + XWayland … (a155pd)
- Dalga: 1 (P0) · süre: ~0,4 kişi-hafta (insan ölçeği) · **ajan ~10 saat** (aralık 4–21 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [x] UI-S1.1: macOS arm64/x64, Windows x64/arm64, Linux x64/arm64 ikilileri CI'da açılıp ekran görüntüsü veriyor

29 Aralık P0 kapanış denetimi (g19yb1): açık kabul kutusu kalmadı; durum done.
