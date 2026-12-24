---
id: esk68f
parent: 63sd4d
order: t
title: "macOS ada barındırıcısı (WKWebView, özel şema, köprü v0)"
status: toReview
flags: [p0, ui, opus]
blockedBy: [gnqk3g]
createdBy: agent Planlayıcı
owner: agent esk68f
pr: https://github.com/denizgolbas/faustian/pull/126
draft: true
created: 2026-12-24T10:00:56Z
updated: 2026-12-24T16:35:46Z
rev: 5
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

- [ ] UI-S1.2: yerel üst çubuğun altında ada; R-mac'te canlı boyutlandırmada gecikme ≤ 1 kare

## Açık noktalar (v3 duraklatıldı, taslak PR #126)

- Kabul kutusu işaretlenmedi:
  - yerel çerçeve 0 kare geride (geçti);
  - sayfa içeriği gecikmesi yalnız yüklü makinede, debug derlemede ve gizli pencerede ölçüldü (p50 32,9 ms, ölçülen kare 33,6 ms);
  - ekranda görülen gecikme ölçülmedi, çünkü görünür pencere gerekiyor.
- Ada üst çubuğun altında: sayısal olarak gösterildi (y=40); görüntü yok.
- Sakin makinede release derlemeyle 60/120 Hz koşusu yapılacak.
- CI (crates.yml, üç işletim sistemi) bekleniyor.
- Ayrıntı: spikes/esk68f/RAPOR.md.
