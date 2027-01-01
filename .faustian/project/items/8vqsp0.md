---
id: 8vqsp0
parent: p62aa8
order: "y"
title: "Dondurma: anlık görüntü önbelleği, ada üstünde yerel açılır pencere"
status: done
flags: [p0, ui, sonnet]
blockedBy: [wqeph2]
createdBy: agent Planlayıcı
owner: agent Uşak 94
pr: https://github.com/denizgolbas/faustian/pull/172
created: 2026-12-24T10:00:56Z
updated: 2027-01-01T14:40:00Z
rev: 9
account: claude-altay-ea-claude
effort: high
mode: auto
model: sonnet
reviewAccount: claude-ravenboard
reviewModel: opus
size: S
tool: claude
---
Deneme S1-b: odak devri, IME ve pano matrisi, dondurma, Wayland için WPE ve S1 raporu maddesinin alt işi.

Alt işler:
- **UI-S1.9** Dondurma: anlık görüntü önbelleği, ada üstünde yerel açılır pencere — S, P0; bağlı: UI-S1.6

Kaynak: üst madde (p62aa8); plan/15 Tur 3 bölme kuralı. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude). Tur 4f: retrocket haftalık sınırda, P0/D/P1 işleri ondan alındı.
- Gözden geçiren: `opus` (Opus 5.5) · `claude-ravenboard` (Altay Gmail); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: sıralı — Deneme S1-b alt işleri
- Önce bitmesi gerekenler: Köprü v0: zarf, hello/init/ready/ping, CSP, ge… (wqeph2)
- Bunu bekleyenler: Kapı G0: yapıma geç / geçme (pekyk9); S1 raporu ve işletim sistemi başına karar (d264ax); tree-sitter: anlık görüntü üzerinde arka pland… (a2nmkz); Büyük dosya görüntüleyici prototipi: pread blo… (1p6q73) ve 3 madde daha
- Dalga: 4 (P0) · süre: ~0,4 kişi-hafta (insan ölçeği) · **ajan ~10 saat** (aralık 4–21 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [x] UI-S1.9: açılır pencere aynı karede çıkıyor, titreme yok, odak geri dönüyor
- [x] Açılır kart sınırı (varsayılan 24) limit kaydından okunuyor (test)

#1188 (v3 90d40ec4, c98tv5): s1-freeze kart sınırını faustiand'ın kendi limit kaydındaki ui.popupCards satırından okuyor (varsayılan 24, aralık 4–100, sınıf N); testleri yerinde değişti.
