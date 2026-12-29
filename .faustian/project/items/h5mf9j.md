---
id: h5mf9j
parent: p62aa8
order: t
title: "Odak devri: focus.enter/leave, ayrılmış kısayollar, F6"
status: accepted
flags: [p0, ui, opus]
blockedBy: [wqeph2]
createdBy: agent Planlayıcı
owner: agent Uşak 93
pr: https://github.com/denizgolbas/faustian/pull/171
created: 2026-12-24T10:00:56Z
updated: 2026-12-29T12:43:02Z
rev: 10
account: claude-altay-ea-claude
effort: high
mode: auto
model: opus
reviewAccount: claude-ravenboard
reviewModel: sonnet
size: M
tool: claude
---
Deneme S1-b: odak devri, IME ve pano matrisi, dondurma, Wayland için WPE ve S1 raporu maddesinin alt işi.

Alt işler:
- **UI-S1.7** Odak devri: focus.enter/leave, ayrılmış kısayollar, F6 — M, P0; bağlı: UI-S1.6

Kaynak: üst madde (p62aa8); plan/15 Tur 3 bölme kuralı. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude). Tur 4f: retrocket haftalık sınırda, P0/D/P1 işleri ondan alındı.
- Gözden geçiren: `sonnet` (Sonnet 5.5) · `claude-ravenboard` (Altay Gmail); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: sıralı — Deneme S1-b alt işleri
- Önce bitmesi gerekenler: Köprü v0: zarf, hello/init/ready/ping, CSP, ge… (wqeph2)
- Bunu bekleyenler: Kapı G0: yapıma geç / geçme (pekyk9); Deneme S2: GPUI ile ekran okuyucu (zna5th); IME ve pano matrisi (iç içe çerçeveye karşı de… (y78ybh); S1 raporu ve işletim sistemi başına karar (d264ax) ve 5 madde daha
- Dalga: 4 (P0) · süre: ~0,8 kişi-hafta (insan ölçeği) · **ajan ~20 saat** (aralık 7–48 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [x] UI-S1.7: Tab yerel → ada → yerel dönüyor; ada içindeyken ⌘K çalışıyor (3 işletim sistemi)

29 Aralık P0 kapanış denetimi (g19yb1): UI-S1.7 karşılandı, koşu 52244613829.

29 Aralık önbellek ölçümü (Uşak 93, #1178 sonrası 08:46–10:46 UTC): PR koşuları 'Cache restored' alıyor; ci-pr-full Linux derlemesi 5m31→1m07–1m53, ci-pr-fast 1m40–2m31→24–37 s, Windows 2/2 derlemesi ~11 dk→3m58. #1178 öncesinden kalan 7 eski v3 anahtarı (4.7 GB) silindi; toplam 6.10 GB, v3'te 5 kalıcı anahtar 5.5 GB. #1174 Windows parçaları önbelleksiz 19.7/18.1/16.4 dk.
