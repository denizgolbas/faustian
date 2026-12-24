---
id: vpqs1k
parent: nyy0ch
order: "y"
title: "kod_text: fragment ağacı, Anchor, yazar etiketli işlemler, Lamport saati"
status: running
flags: [p0, editor, fable]
blockedBy: [6gk242]
createdBy: agent Planlayıcı
owner: agent Keşkekçi Ahmet
pr: https://github.com/denizgolbas/faustian/pull/138
created: 2026-12-24T10:00:56Z
updated: 2026-12-24T18:34:04Z
rev: 4
account: claude-ravenbord
effort: high
mode: auto
model: fable
reviewAccount: claude-altay-ea-claude
reviewModel: opus
size: L
tool: claude
---
Deneme S4: editör çekirdeği (rope, çapalar, çoklu imleç) maddesinin alt işi.

Alt işler:
- **ED-S4-04** `kod_text`: fragment ağacı, `Anchor`, yazar etiketli işlemler, Lamport saati — L, P0; bağlı: ED-S4-02

Kaynak: üst madde (nyy0ch); plan/15 Tur 3 bölme kuralı. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: fable` (Fable 5.2) · `effort: high` · `mode: auto`
- Hesap: `claude-ravenbord` (ravenbord)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-altay-ea-claude` (Altay EA Claude); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: sıralı — Deneme S4 alt işleri
- Önce bitmesi gerekenler: kod_rope: parçalı rope, TextSummary, bayt/kara… (6gk242)
- Bunu bekleyenler: Deneme S4-b: seçmeli geri alma, apply_at, deft… (mnn733); Kapı G0: yapıma geç / geçme (pekyk9); Çoklu imleç: 10 ve 100 imleçte tek işlemle yaz… (c82jnn); tree-sitter: anlık görüntü üzerinde arka pland… (a2nmkz) ve 3 madde daha
- Dalga: 3 (P0) · süre: ~1,5 kişi-hafta (insan ölçeği) · **ajan ~50 saat** (aralık 17–123 sa; plan/15 Tur 3b) · **kritik yolda**

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] ED-S4-04: proptest: after 1,000 random edits, each anchor stays next to the same character (the model tracks it). Resolving 10,000 anchors takes ≤ 2 ms on R-mac
