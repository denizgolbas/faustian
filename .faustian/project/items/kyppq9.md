---
id: kyppq9
parent: zy2eac
order: zy
title: "Dosya izleyici ve DiskSync: diskten yeniden yükleme, çakışma"
status: todo
flags: [p2, editor, sonnet]
blockedBy: [bq3236, egez71]
createdBy: agent
draft: true
created: 2026-12-23T23:39:37Z
updated: 2026-12-24T10:07:40Z
rev: 4
account: claude-ravenbord
effort: high
mode: auto
model: sonnet
reviewAccount: claude-altay-ea-claude
reviewModel: opus
size: M
tool: claude
---
notify ile izleyici (debounce, yeniden adlandırma, atomik kayıt, taşma); diskteki değişiklik kirli tampona `apply_at` ile birleşir, çakışma sessizce çözülmez.

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 1,6 kişi-hafta):
- **ED-M1-24** `kod_fs` izleyici: notify, debounce, yeniden adlandırma, atomik kayıt, taşma — M, P2; bağlı: ED-M1-07
- **ED-M1-25** `DiskSync`: diskten yeniden yükleme `apply_at` ile, çakışma, aynı hash'i atlama — M, P2; bağlı: ED-M1-24, ED-M1-04

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/04-editor-core-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-ravenbord` (ravenbord)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-altay-ea-claude` (Altay EA Claude); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Yükle/kaydet: arka planda yükleme, atomik kayd… (bq3236); Seçmeli geri alma: undo_transaction, undo_ops,… (egez71)
- Bunu bekleyenler: Kapı G2: kapalı beta tamam (dfcm3g); Yan yana diff, ajan işaretleri ve satır içi ça… (p7tnh0); Uygulamada izleyici atfı: hub araç çağrısı ola… (a8g8xb)
- Dalga: 27 (P2) · süre: ~1,6 kişi-hafta (insan ölçeği) · **ajan ~36 saat** (aralık 13–91 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] ED-M1-24: `FakeFs` and real-FS tests: atomic-rename save = one `Changed`; case-only rename on macOS/Windows; `Rescan` on overflow
- [ ] ED-M1-25: F-REV-6 (external change while hunks are pending) passes. Same-hash writes cause no transaction. K2 shows held edits
