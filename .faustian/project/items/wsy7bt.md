---
id: wsy7bt
parent: p62aa8
order: "n"
title: WPE WebKit dmabuf → GPUI dokusu denemesi (Wayland)
status: accepted
flags: [p0, ui, opus]
blockedBy: [a155pd]
createdBy: agent Planlayıcı
owner: agent Tavşan Mehmet
created: 2026-12-24T10:00:56Z
updated: 2026-12-29T12:43:02Z
rev: 10
pr: https://github.com/denizgolbas/faustian/pull/160
account: claude-altay-ea-claude
effort: high
mode: auto
model: opus
reviewAccount: claude-ravenboard
reviewModel: sonnet
size: L
tool: claude
---
Deneme S1-b: odak devri, IME ve pano matrisi, dondurma, Wayland için WPE ve S1 raporu maddesinin alt işi.

Alt işler:
- **UI-S1.5** WPE WebKit dmabuf → GPUI dokusu denemesi (Wayland) — L, P0; bağlı: UI-S1.4

Kaynak: üst madde (p62aa8); plan/15 Tur 3 bölme kuralı. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude). Tur 4f: retrocket haftalık sınırda, P0/D/P1 işleri ondan alındı.
- Gözden geçiren: `sonnet` (Sonnet 5.5) · `claude-ravenboard` (Altay Gmail); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: sıralı — Deneme S1-b alt işleri
- Önce bitmesi gerekenler: Linux ada barındırıcısı (X11 çocuk + XWayland … (a155pd)
- Bunu bekleyenler: Kapı G0: yapıma geç / geçme (pekyk9); S1 raporu ve işletim sistemi başına karar (d264ax); tree-sitter: anlık görüntü üzerinde arka pland… (a2nmkz); Büyük dosya görüntüleyici prototipi: pread blo… (1p6q73) ve 3 madde daha
- Dalga: 3 (P0) · süre: ~1,5 kişi-hafta (insan ölçeği) · **ajan ~50 saat** (aralık 17–123 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [x] UI-S1.5: sayfa doku olarak çiziliyor, tık ve yazı ulaşıyor; yazılı devam/dur kararı (sınır: dmabuf gösterilmedi, kareler SHM + CPU kopyası, EGL denemesinde web süreci wl_shm'e döndü; sıfır kopya gösterilmedi, GPUI 0.3.0'da Linux için dış doku içe aktarma API'si yok; Debian trixie kabı, yazılım çizimi, GPU yok; tık/yazı ve piksel kanıtı yalnız mutter; spikes/wsy7bt/RAPOR.md)

29 Aralık P0 kapanış denetimi (g19yb1): açık kabul kutusu kalmadı; durum done.
