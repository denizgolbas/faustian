---
id: zw4cd2
parent: nyy0ch
order: w
title: "Rope'u dosyadan paralel kur; 1 MB / 100 MB açılış ve bellek ölçümü, parça boyu ayarı"
status: toReview
flags: [p0, editor, opus]
blockedBy: [6gk242]
pr: https://github.com/denizgolbas/faustian/pull/134
owner: agent Turşucu Rahmi
createdBy: agent Planlayıcı
created: 2026-12-24T10:00:56Z
updated: 2026-12-24T18:26:17Z
rev: 5
account: claude-ravenbord
effort: high
mode: auto
model: opus
reviewAccount: claude-altay-ea-claude
reviewModel: fable
size: S
tool: claude
---
Deneme S4: editör çekirdeği (rope, çapalar, çoklu imleç) maddesinin alt işi.

Alt işler:
- **ED-S4-03** Rope'u dosyadan paralel kur; 1 MB / 100 MB açılış ve bellek ölçümü, parça boyu ayarı — S, P0; bağlı: ED-S4-02

Kaynak: üst madde (nyy0ch); plan/15 Tur 3 bölme kuralı. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-ravenbord` (ravenbord)
- Gözden geçiren: `fable` (Fable 5.2) · `claude-altay-ea-claude` (Altay EA Claude); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: sıralı — Deneme S4 alt işleri
- Önce bitmesi gerekenler: kod_rope: parçalı rope, TextSummary, bayt/kara… (6gk242)
- Bunu bekleyenler: Kapı G0: yapıma geç / geçme (pekyk9); Ölçüm takımı: criterion + komut sayımı, 04 §8 … (jb9f44); S4 raporu ve karar: sum-tree mi Ropey mi; eşik… (z68jk3)
- Dalga: 3 (P0) · süre: ~0,4 kişi-hafta (insan ölçeği) · **ajan ~10 saat** (aralık 4–21 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] ED-S4-03: Report: open time and memory at CHUNK_MAX 64/128/256/512. 100 MB opens in ≤ 1 s on R-mac. Rope memory is ≤ 1.5× the file at the chosen size
