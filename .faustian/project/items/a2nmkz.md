---
id: a2nmkz
parent: 8s4v35
order: "n"
title: "tree-sitter: anlık görüntü üzerinde arka planda artımlı ayrıştırma, iptal, pencereli ayrıştırma"
status: accepted
flags: [p0, editor, opus]
blockedBy: [vpqs1k, wsy7bt, h5mf9j, y78ybh, 8vqsp0, d264ax]
owner: agent Kara Lastik Şükrü
createdBy: agent Planlayıcı
created: 2026-12-24T10:00:56Z
updated: 2026-12-29T12:43:02Z
rev: 7
pr: https://github.com/denizgolbas/faustian/pull/139
account: claude-ravenbord
effort: high
mode: auto
model: opus
reviewAccount: claude-altay-ea-claude
reviewModel: fable
size: M
tool: claude
---
Deneme S4-c: tree-sitter, 1 GB görüntüleyici (pread), yazma gecikmesi sondası ve S4 raporu maddesinin alt işi.

Alt işler:
- **ED-S4-08** tree-sitter: anlık görüntü üzerinde arka planda artımlı ayrıştırma, iptal, pencereli ayrıştırma — M, P0; bağlı: ED-S4-04

Kaynak: üst madde (8s4v35); plan/15 Tur 3 bölme kuralı. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

Sonuç (PR #139, spikes/a2nmkz/RAPOR.md): 1 karakterlik düzenlemeden sonra yeniden ayrıştırma, gerçek 50 kLoC TS'de medyan 0,9–1,2 ms, en kötü ~3 ms; iptal 0,03–0,10 ms; ağaç gerçek TS'de 16,5×, yoğun TS'de 41× kaynak (8 MB → 345 MB, 50 MB → 2,14 GB) → öneri `full_parse_max_bytes` = 4 MB; 50 MB'ın ilk ekranı pencereli 0,14–0,25 ms. Kapsam dışı (koordinatör kararı): kod_text'e bağlı kısım, vpqs1k bekleniyor.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-ravenbord` (ravenbord)
- Gözden geçiren: `fable` (Fable 5.2) · `claude-altay-ea-claude` (Altay EA Claude); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: sıralı — Deneme S4-c alt işleri
- Önce bitmesi gerekenler: kod_text: fragment ağacı, Anchor, yazar etiket… (vpqs1k); WPE WebKit dmabuf → GPUI dokusu denemesi (Wayl… (wsy7bt); Odak devri: focus.enter/leave, ayrılmış kısayo… (h5mf9j); IME ve pano matrisi (iç içe çerçeveye karşı de… (y78ybh); Dondurma: anlık görüntü önbelleği, ada üstünde… (8vqsp0); S1 raporu ve işletim sistemi başına karar (d264ax)
- Bunu bekleyenler: Kapı G0: yapıma geç / geçme (pekyk9); Ölçüm takımı: criterion + komut sayımı, 04 §8 … (jb9f44); S4 raporu ve karar: sum-tree mi Ropey mi; eşik… (z68jk3)
- Dalga: 7 (P0) · süre: ~0,8 kişi-hafta (insan ölçeği) · **ajan ~20 saat** (aralık 7–48 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [x] ED-S4-08: Report: reparse time after a 1-char edit in a 50 kLoC TS file; cancellation takes effect in ≤ 5 ms; tree memory per MB for 8 MB and 50 MB files, which sets `full_parse_max_bytes`. A windowed parse of the first screen of a 50 MB file finishes in ≤ 100 ms

29 Aralık P0 kapanış denetimi (g19yb1): açık kabul kutusu kalmadı; durum done.
