---
id: gvqa6a
parent: bs7gmf
order: "n"
title: Tombstone sıkıştırma ve geçmiş sınırları; 8 saatlik yazma bellek testi
status: todo
flags: [p2, editor, opus]
blockedBy: [egez71]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T10:00:56Z
updated: 2026-12-24T10:07:40Z
rev: 2
account: claude-ravenbord
effort: high
mode: auto
model: opus
reviewAccount: claude-altay-ea-claude
reviewModel: fable
size: M
tool: claude
---
Tampon dayanıklılığı: geçmiş sıkıştırma, kodlama, atomik kayıt, kurtarma, IME maddesinin alt işi.

Alt işler:
- **ED-M1-05** Tombstone sıkıştırma ve geçmiş sınırları; 8 saatlik yazma bellek testi — M, P2; bağlı: ED-M1-04

Kaynak: üst madde (bs7gmf); plan/15 Tur 3 bölme kuralı. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-ravenbord` (ravenbord)
- Gözden geçiren: `fable` (Fable 5.2) · `claude-altay-ea-claude` (Altay EA Claude); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Seçmeli geri alma: undo_transaction, undo_ops,… (egez71)
- Bunu bekleyenler: Kapı G2: kapalı beta tamam (dfcm3g)
- Dalga: 26 (P2) · süre: ~0,8 kişi-hafta (insan ölçeği) · **ajan ~20 saat** (aralık 7–48 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] ED-M1-05: After compaction, text and live hunks are unchanged (proptest). The soak scenario grows memory < 10% after the first hour (10 §5)
