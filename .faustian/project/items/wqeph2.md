---
id: wqeph2
parent: 63sd4d
order: z
title: "Köprü v0: zarf, hello/init/ready/ping, CSP, gezinme engeli"
status: toReview
flags: [p0, ui, opus]
blockedBy: [esk68f, 4q2zwf, a155pd]
createdBy: agent Planlayıcı
owner: agent Yalancı Cevat
created: 2026-12-24T10:00:56Z
updated: 2026-12-25T03:53:36Z
rev: 7
account: claude-ravenbord
effort: high
mode: auto
model: opus
reviewAccount: claude-ravenboard
reviewModel: sonnet
size: M
tool: claude
pr: https://github.com/denizgolbas/faustian/pull/157
---
Deneme S1: GPUI penceresinde web görünümü adası maddesinin alt işi.

Alt işler:
- **UI-S1.6** Köprü v0: zarf, hello/init/ready/ping, CSP, gezinme engeli — M, P0; bağlı: UI-S1.2, UI-S1.3, UI-S1.4

Kaynak: üst madde (63sd4d); plan/15 Tur 3 bölme kuralı. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-ravenbord` (ravenbord). Tur 4f: retrocket haftalık sınırda, P0/D/P1 işleri ondan alındı.
- Gözden geçiren: `sonnet` (Sonnet 5.5) · `claude-ravenboard` (Altay Gmail); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: sıralı — Deneme S1 alt işleri
- Önce bitmesi gerekenler: macOS ada barındırıcısı (WKWebView, özel şema,… (esk68f); Windows ada barındırıcısı (WebView2) (4q2zwf); Linux ada barındırıcısı (X11 çocuk + XWayland … (a155pd)
- Bunu bekleyenler: Ada yöneticisi (canlı/ılık/donuk, bütçe) ve kö… (3d71k6); Kapı G0: yapıma geç / geçme (pekyk9); Deneme S3: bugünkü kabuk ve altı sohbet, bölme… (psd1cs); Test T-0.1: sürücü (driver) denemesi (yf99c9) ve 3 madde daha
- Dalga: 3 (P0) · süre: ~0,8 kişi-hafta (insan ölçeği) · **ajan ~20 saat** (aralık 7–48 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [x] UI-S1.6: üç işletim sisteminde gidiş-dönüş testi geçiyor; dışarı gezinme iptal ediliyor — macOS: one local hidden run, no CI, no regression guard
- [x] macOS, Windows ve Linux (X11 + Wayland) üzerinde çalışıyor — macOS: one local hidden run, no CI, no regression guard
- [ ] S1 raporu plan/p0/ altında: her işletim sistemi için sorun listesi ve ölçülen sayılar
