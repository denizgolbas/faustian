---
id: tk0f9a
parent: zy2eac
order: wn
title: "Test T-2.3: tampon için özellik testleri ve fuzzing"
status: todo
flags: [p2, editor, test, sonnet]
blockedBy: [avj5r5, wvqdbr, bs7gmf, kzejng]
createdBy: agent
draft: true
created: 2026-12-23T21:36:19Z
updated: 2026-12-24T07:54:00Z
rev: 3
size: M
---
Seçmeli geri alma ve parça kabul/ret için proptest; fuzz hedefleri her gece; kodlama ve satır sonu gidiş-dönüş örnekleri; 50 MB ve 1 GB dosyalar.

Kaynak: plan/00-master-plan.md §5 P2 madde 8 ve §8 (Türkçesi: plan/00-ana-plan-tr.md); ayrıntı: plan/10-testing.md §8. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

Tur 2'de bu maddeye katılan alt işler (toplam ≈ 1,1 kişi-hafta; kabul ölçütleri aşağıda, görev tablolarından olduğu gibi):
- **ED-M1-57** Özellik testleri: seçmeli geri alma, hunk kabul/red, `apply_at`, replay — M, P2; bağlı: ED-M1-34
- **ED-M1-58** Gece fuzz hedefleri: rope, kodlama algılayıcı, diff, defter okuyucu — S, P2; bağlı: ED-M1-29, ED-M1-26, ED-M1-06

Kaynak (tur 2): plan/12-round2-decisions.md; plan/04-editor-core-deep.md.

## Atama

- Model: Sonnet 5.5 (Claude Code) · efor: high
- Hesap önerisi: ravenbord (yedek: Altay EA Claude). Başlatırken haftalık kotaya bakılır.
- Gözden geçiren: Opus 5.5 (efor: high), Altay EA Claude hesabında; yazandan farklı model ve hesap.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Yeniden oynatma, ReviewStore, atıf ve red bild… (avj5r5); kod_diff: belirlenimli diff, artımlı diff ve g… (wvqdbr); Tampon dayanıklılığı: geçmiş sıkıştırma, kodla… (bs7gmf); İnceleme defteri v1 (hub yazar) ve changes.* i… (kzejng)
- Bunu bekleyenler: Kapı G2: kapalı beta tamam (dfcm3g)
- Dalga: 21 (P2)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md

## Acceptance

- [ ] Özellik testleri her PR'da
- [ ] Fuzz her gece, örnek kümesi depoda
- [ ] Kodlama/satır sonu örnekleri değişmeden geri yazılıyor
- [ ] ED-M1-57: 10 T-2.3 is met. Each property runs 10,000 cases in the nightly lane and 500 on PRs
- [ ] ED-M1-58: 4 targets in the nightly lane, 60 s per changed crate on PRs, corpus checked in
