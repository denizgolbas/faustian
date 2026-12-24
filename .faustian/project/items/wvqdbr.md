---
id: wvqdbr
parent: zy2eac
order: zz
title: "kod_diff: belirlenimli diff, artımlı diff ve git tabanları"
status: todo
flags: [p2, editor, opus]
blockedBy: [3j7e6v]
createdBy: agent
draft: true
created: 2026-12-23T23:39:37Z
updated: 2026-12-24T07:54:00Z
rev: 2
size: M
---
imara-diff histogram ile belirlenimli diff (üç işletim sisteminde aynı hunk kimlikleri), artımlı yeniden diff ve ekrandaki hunk'lar için kelime farkı (B20, B21), gix ile HEAD, index, ref ve merge-base tabanları.

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 2,4 kişi-hafta):
- **ED-M1-26** `kod_diff`: imara-diff histogram, belirlenimli `diff_texts`, yalnız satır sonu algılama — M, P2; bağlı: ED-M1-01
- **ED-M1-27** Artımlı yeniden diff ve görünür hunk'lar için kelime farkı — M, P2; bağlı: ED-M1-26
- **ED-M1-28** Git tabanları (gix): HEAD, index, ref, merge-base, blob önbelleği — M, P2; bağlı: ED-M1-26

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/04-editor-core-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Model: Opus 5.5 (Claude Code) · efor: high
- Hesap önerisi: ravenbord (yedek: Altay EA Claude). Başlatırken haftalık kotaya bakılır.
- Gözden geçiren: Sonnet 5.5 (efor: medium), Altay EA Claude hesabında; yazandan farklı model ve hesap.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Editör çekirdeği M1: tampon API'si, kullanıcı … (3j7e6v)
- Bunu bekleyenler: Yeniden oynatma, ReviewStore, atıf ve red bild… (avj5r5); Kapı G2: kapalı beta tamam (dfcm3g); faustian diff, open --wait, proje maddesi komu… (hsshy9); Yan yana diff, ajan işaretleri ve satır içi ça… (p7tnh0); Test T-2.3: tampon için özellik testleri ve fu… (tk0f9a)
- Dalga: 18 (P2)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md

## Acceptance

- [ ] ED-M1-26: The determinism golden on 3 OSes is green. K13 is one hunk. The fuzz target runs nightly
- [ ] ED-M1-27: B20 bench: main-thread cost ≤ 0.05 ms. The result of `update` equals a full `compute` (proptest)
- [ ] ED-M1-28: Fixture repo tests for each `DiffBase`. Changed paths equal the output of `git diff --name-status` for 20 cases
