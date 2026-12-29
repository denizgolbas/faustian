---
id: gqmexy
parent: nyy0ch
order: "n"
title: "Deneme deposunda kod_* çalışma alanını kur, gpui_sum_tree'yi içe al, cargo-deny lisans denetimini ekle"
status: accepted
flags: [p0, editor, opus]
owner: agent Lahanacı Kazım
pr: https://github.com/denizgolbas/faustian-v3/pull/2
createdBy: agent Planlayıcı
created: 2026-12-24T10:00:56Z
updated: 2026-12-29T12:43:02Z
rev: 11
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
- **ED-S4-01** Deneme deposunda `kod_*` çalışma alanını kur, `gpui_sum_tree`'yi içe al, `cargo-deny` lisans denetimini ekle — S, P0

Kaynak: üst madde (nyy0ch); plan/15 Tur 3 bölme kuralı. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-ravenbord` (ravenbord)
- Gözden geçiren: `fable` (Fable 5.2) · `claude-altay-ea-claude` (Altay EA Claude); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: sıralı — Deneme S4 alt işleri
- Bunu bekleyenler: Kapı G0: yapıma geç / geçme (pekyk9); kod_rope: parçalı rope, TextSummary, bayt/kara… (6gk242); Büyük dosya görüntüleyici prototipi: pread blo… (1p6q73); Ölçüm takımı: criterion + komut sayımı, 04 §8 … (jb9f44); S4 raporu ve karar: sum-tree mi Ropey mi; eşik… (z68jk3)
- Dalga: 1 (P0) · süre: ~0,4 kişi-hafta (insan ölçeği) · **ajan ~10 saat** (aralık 4–21 sa; plan/15 Tur 3b) · **kritik yolda**

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [x] ED-S4-01: `cargo build` passes on macOS, Windows and Linux. `cargo deny check licenses` is green with the §1 allow-list. A NOTICE file exists for the vendored crate. `cargo tree -i gpui` is empty for every core crate

29 Aralık P0 kapanış denetimi (g19yb1): açık kabul kutusu kalmadı; durum done.
