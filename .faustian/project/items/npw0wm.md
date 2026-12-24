---
id: npw0wm
parent: zy2eac
order: ir
title: "Dosya ağacı, dosya bulucu ve proje araması"
status: todo
flags: [p2, editor, sonnet]
blockedBy: [e1yyhy, 9782w1]
createdBy: agent
draft: true
created: 2026-12-23T20:59:13Z
updated: 2026-12-24T10:24:03Z
rev: 6
account: claude-ravenbord
effort: medium
mode: auto
model: sonnet
reviewAccount: claude-altay-ea-claude
reviewModel: opus
size: M
tool: claude
---
Yalnız değişenler süzgeci ve ajan rozetleri olan dosya ağacı; dosya adı bulucu; ripgrep crate'leriyle proje araması (kaydedilmemiş tamponlar dahil).

Kaynak: plan/00-master-plan.md §5 P2 madde 3 (Türkçesi: plan/00-ana-plan-tr.md); ayrıntı: plan/01-inventory.md §3.6, §3.11. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

Tur 2'de bu maddeye katılan alt işler (toplam ≈ 2,4 kişi-hafta; kabul ölçütleri aşağıda, görev tablolarından olduğu gibi):
- **ED-M1-37** `kod_search`: kaydedilmemiş tampon katmanıyla proje araması, akışlı sonuç — M, P2; bağlı: ED-M1-02
- **ED-M1-38** Değiştir: önizleme planı, dosya başına transaction, geri alma — M, P2; bağlı: ED-M1-37, ED-M1-14
- **ED-M1-54** Dosya içi bul/değiştir ve dosya bulucu (nucleo) — M, P2; bağlı: ED-M1-37

Kaynak (tur 2): plan/12-round2-decisions.md; plan/04-editor-core-deep.md.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: medium` · `mode: auto`
- Hesap: `claude-ravenbord` (ravenbord)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-altay-ea-claude` (Altay EA Claude); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: kod_text Buffer API'sini sabitle: Patch, Subsc… (e1yyhy); MultiBuffer üzerinden düzenleme: tampon başına… (9782w1)
- Bunu bekleyenler: Kapı G2: kapalı beta tamam (dfcm3g); Kod alanı eşliği: Kod başlığı, dal görünümü, d… (m9v7bv)
- Dalga: 31 (P2) · süre: ~2,4 kişi-hafta (insan ölçeği) · **ajan ~53 saat** (aralık 19–134 sa; plan/15 Tur 3b) · **kritik yolda**

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] Linux çekirdeği deposunda proje araması p95 ≤ 1 sn (ölçüm raporu)
- [ ] Ajanın değiştirdiği dosyalar ağaçta rozetle görünüyor (görünüm anlık görüntüsü testi)
- [ ] ED-M1-37: Fixture tree: results equal `rg` output. A dirty buffer's text wins over disk. Cancellation ≤ 50 ms
- [ ] ED-M1-38: Unit test: replace in 20 files is undoable per file. Closed files are written atomically
- [ ] ED-M1-54: View tests. The finder returns results for a 100k-file index in ≤ 16 ms per keystroke (bench). The watcher keeps the index current
