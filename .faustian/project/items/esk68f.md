---
id: esk68f
parent: 63sd4d
order: t
title: "macOS ada barındırıcısı (WKWebView, özel şema, köprü v0)"
status: accepted
flags: [p0, ui, opus]
owner: agent esk68f
blockedBy: [gnqk3g]
pr: https://github.com/denizgolbas/faustian/pull/126
createdBy: agent Planlayıcı
created: 2026-12-24T10:00:56Z
updated: 2026-12-29T12:43:02Z
rev: 12
account: claude-altay-ea-claude
effort: high
mode: auto
model: opus
reviewAccount: claude-ravenboard
reviewModel: sonnet
size: M
tool: claude
---
Deneme S1: GPUI penceresinde web görünümü adası maddesinin alt işi.

Alt işler:
- **UI-S1.2** macOS ada barındırıcısı (WKWebView, özel şema, köprü v0) — M, P0; bağlı: UI-S1.1

Kaynak: üst madde (63sd4d); plan/15 Tur 3 bölme kuralı. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude). Tur 4f: retrocket haftalık sınırda, P0/D/P1 işleri ondan alındı.
- Gözden geçiren: `sonnet` (Sonnet 5.5) · `claude-ravenboard` (Altay Gmail); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: sıralı — Deneme S1 alt işleri
- Önce bitmesi gerekenler: GPUI sürümünü sabitle; 6 hedefte merhaba pence… (gnqk3g)
- Bunu bekleyenler: Kapı G0: yapıma geç / geçme (pekyk9); S1 raporu ve işletim sistemi başına karar (d264ax); Köprü v0: zarf, hello/init/ready/ping, CSP, ge… (wqeph2)
- Dalga: 2 (P0) · süre: ~0,8 kişi-hafta (insan ölçeği) · **ajan ~20 saat** (aralık 7–48 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [x] UI-S1.2: yerel üst çubuğun altında ada; R-mac'te canlı boyutlandırmada gecikme ≤ 1 kare ## Açık noktalar (PR #126, taslak değil) - Kabul kutusu işaretlenmedi: - yerel çerçeve her koşuda 0 kare geride (debug + iki release koşusu); - sayfa içeriği gecikmesi p50 20,9–23,4 ms, ölçülen karenin (~33–37 ms) altında; yük ortalaması ~49 iken ölçüldü; - ekranda görülen gecikme "öne çıkmama" kuralı altında **ölçülemez**. RAPOR'da öneri var: GitHub macOS koşucusunda görünür pencere + yalnız bu pencereden ScreenCaptureKit kaydı; yedek olarak sahibin bilerek başlattığı kısa koşu. Ayrı madde olarak açılmalı (d264ax'e bağlı). - Ada üst çubuğun altında: sayısal olarak gösterildi (y=40); görüntü yok. - CI (30c79bc): 8/10 geçti. `clippy + test macos-15` ve `aarch64-apple-darwin` koşucu kuyruğunda (>1 sa, iki koşuda da). Birleştirmeden önce beklenmeli. - Cargo.lock, #127 ile çakışacak (ikisi de wry =0.58.2 ekliyor). İkinci birleşen yeniden taban alır. - Ayrıntı: spikes/esk68f/RAPOR.md.

29 Aralık P0 kapanış denetimi (g19yb1), koordinatör kararı: UI-S1.2 bugünkü ölçümle kabul. Yerel çerçeve her koşuda 0 kare geride, sayfa p50 20,9–23,4 ms (#126). Ekrandaki gecikme ölçülmedi; bunun için görünür pencere gerekiyor, bilinen sınır olarak kalıyor.
