---
id: npw0wm
parent: zy2eac
order: ir
title: "Dosya ağacı, dosya bulucu ve proje araması"
status: todo
flags: [p2, editor, sonnet]
blockedBy: [3j7e6v, kf6mbg]
createdBy: agent
draft: true
created: 2026-12-23T20:59:13Z
updated: 2026-12-24T07:54:00Z
rev: 3
size: M
---
Yalnız değişenler süzgeci ve ajan rozetleri olan dosya ağacı; dosya adı bulucu; ripgrep crate'leriyle proje araması (kaydedilmemiş tamponlar dahil).

Kaynak: plan/00-master-plan.md §5 P2 madde 3 (Türkçesi: plan/00-ana-plan-tr.md); ayrıntı: plan/01-inventory.md §3.6, §3.11. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

Tur 2'de bu maddeye katılan alt işler (toplam ≈ 2,4 kişi-hafta; kabul ölçütleri aşağıda, görev tablolarından olduğu gibi):
- **ED-M1-37** `kod_search`: kaydedilmemiş tampon katmanıyla proje araması, akışlı sonuç — M, P2; bağlı: ED-M1-02
- **ED-M1-38** Değiştir: önizleme planı, dosya başına transaction, geri alma — M, P2; bağlı: ED-M1-37, ED-M1-14
- **ED-M1-54** Dosya içi bul/değiştir ve dosya bulucu (nucleo) — M, P2; bağlı: ED-M1-37

Kaynak (tur 2): plan/12-round2-decisions.md; plan/04-editor-core-deep.md.

## Atama

- Model: Sonnet 5.5 (Claude Code) · efor: medium
- Hesap önerisi: ravenbord (yedek: Altay EA Claude). Başlatırken haftalık kotaya bakılır.
- Gözden geçiren: Opus 5.5 (efor: high), Altay EA Claude hesabında; yazandan farklı model ve hesap.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Editör çekirdeği M1: tampon API'si, kullanıcı … (3j7e6v); Ajan incelemesi: parça parça kabul · ret · sor (kf6mbg)
- Bunu bekleyenler: Kapı G2: kapalı beta tamam (dfcm3g)
- Dalga: 22 (P2)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md

## Acceptance

- [ ] Büyük bir depoda arama süresi ölçüldü
- [ ] Ajan rozetleri görünüyor
- [ ] ED-M1-37: Fixture tree: results equal `rg` output. A dirty buffer's text wins over disk. Cancellation ≤ 50 ms
- [ ] ED-M1-38: Unit test: replace in 20 files is undoable per file. Closed files are written atomically
- [ ] ED-M1-54: View tests. The finder returns results for a 100k-file index in ≤ 16 ms per keystroke (bench). The watcher keeps the index current
