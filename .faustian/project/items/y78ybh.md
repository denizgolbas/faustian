---
id: y78ybh
parent: p62aa8
order: w
title: IME ve pano matrisi (iç içe çerçeveye karşı derinlik 0)
status: toReview
flags: [p0, ui, opus]
blockedBy: [h5mf9j]
createdBy: agent Planlayıcı
created: 2026-12-24T10:00:56Z
updated: 2027-01-01T21:40:00Z
rev: 8
account: claude-ravenboard
owner: agent g19yb1
effort: high
mode: auto
model: opus
reviewAccount: claude-altay-ea-claude
reviewModel: sonnet
size: M
tool: claude
---
Deneme S1-b: odak devri, IME ve pano matrisi, dondurma, Wayland için WPE ve S1 raporu maddesinin alt işi.

Alt işler:
- **UI-S1.8** IME ve pano matrisi (iç içe çerçeveye karşı derinlik 0) — M, P0; bağlı: UI-S1.7

Kaynak: üst madde (p62aa8); plan/15 Tur 3 bölme kuralı. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-ravenboard` (Altay Gmail). Tur 4f: retrocket haftalık sınırda, P0/D/P1 işleri ondan alındı.
- Gözden geçiren: `sonnet` (Sonnet 5.5) · `claude-altay-ea-claude` (Altay EA Claude); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: sıralı — Deneme S1-b alt işleri
- Önce bitmesi gerekenler: Odak devri: focus.enter/leave, ayrılmış kısayo… (h5mf9j)
- Bunu bekleyenler: Kapı G0: yapıma geç / geçme (pekyk9); S1 raporu ve işletim sistemi başına karar (d264ax); tree-sitter: anlık görüntü üzerinde arka pland… (a2nmkz); Büyük dosya görüntüleyici prototipi: pread blo… (1p6q73) ve 3 madde daha
- Dalga: 5 (P0) · süre: ~0,8 kişi-hafta (insan ölçeği) · **ajan ~20 saat** (aralık 7–48 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [x] UI-S1.8: derinlik 0'da TR/JA/ZH/KO ve kopyala/yapıştır hücrelerinin hepsi geçiyor; sonuç tablosu yazıldı

29 Aralık: g19yb1 başladı. Linux düzeneği PR #1186'da (IBus: Türkçe Q/F, Çince, Korece; Japonca motoru runner'da kayıtlı çıkmadı, bakılıyor). Sonra Linux pano, Windows TSF, GPUI alanı ve rapor; toplam ~20 ajan saati. macOS gerçek IME insan oturumunda.

A birleşti (#1186, 7a66940b): Linux'ta IBus iki adaya da GTK girişiyle karşılaştırmalı yazıyor, matris 82 hücre yeşil. Linux ölçütü yalnız doğru metin; IBus/WebKitGTK sayfaya compositionupdate vermediği için isComposing koruması Linux'ta sınanamıyor, koruma kırmızıları C'de (Windows) gösterilecek. Sync kipi kalıyor (IBUS_ENABLE_SYNC_MODE=1). Sırada B: Linux pano hücreleri.
