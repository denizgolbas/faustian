---
id: qkzqje
parent: srypwa
order: kk
title: Editör M2–M3
status: todo
flags: [opus]
createdBy: agent
draft: true
created: 2026-12-23T20:59:13Z
updated: 2026-12-24T10:58:00Z
rev: 7
account: claude-altay-ea-claude
effort: high
mode: auto
model: opus
reviewAccount: claude-ravenbord
reviewModel: fable
size: L
tool: claude
---
Dosya başına birden çok LSP sunucusu, yapışkan kaydırma, 3 yollu birleştirme, mini harita, isteğe bağlı vim kipi.

Kaynak: plan/00-master-plan.md §5 P5 (Türkçesi: plan/00-ana-plan-tr.md); ayrıntı: plan/04-editor-core.md §4. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

Tur 2 (plan/12 §4): kalıcı değişiklik kümeleri M1'e taşındı (hub'daki inceleme defteri); 1 GB görüntüleyici mmap değil `pread` kullanır, mmap yalnız `ByteSource` arkasında bir seçenek.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude)
- Gözden geçiren: `fable` (Fable 5.2) · `claude-ravenbord` (ravenbord); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımsız
- Dalga: 42 (P5) · süre: ~2,0 kişi-hafta (insan ölçeği) · **ajan ~45 saat** (aralık 16–113 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] Her parça için talep ölçüldü ve sırası belirlendi
