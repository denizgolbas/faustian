---
id: kyppq9
parent: zy2eac
order: zy
title: "Dosya izleyici ve DiskSync: diskten yeniden yükleme, çakışma"
status: todo
flags: [p2, editor, sonnet]
blockedBy: [bs7gmf, 3j7e6v]
createdBy: agent
draft: true
created: 2026-12-23T23:39:37Z
updated: 2026-12-24T07:54:00Z
rev: 2
size: M
---
notify ile izleyici (debounce, yeniden adlandırma, atomik kayıt, taşma); diskteki değişiklik kirli tampona `apply_at` ile birleşir, çakışma sessizce çözülmez.

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 1,6 kişi-hafta):
- **ED-M1-24** `kod_fs` izleyici: notify, debounce, yeniden adlandırma, atomik kayıt, taşma — M, P2; bağlı: ED-M1-07
- **ED-M1-25** `DiskSync`: diskten yeniden yükleme `apply_at` ile, çakışma, aynı hash'i atlama — M, P2; bağlı: ED-M1-24, ED-M1-04

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/04-editor-core-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Model: Sonnet 5.5 (Claude Code) · efor: high
- Hesap önerisi: ravenbord (yedek: Altay EA Claude). Başlatırken haftalık kotaya bakılır.
- Gözden geçiren: Opus 5.5 (efor: high), Altay EA Claude hesabında; yazandan farklı model ve hesap.
- İş türü: sıralı — tampon zinciri: Editör çekirdeği M1 → Tampon dayanıklılığı → **bu iş**
- Önce bitmesi gerekenler: Tampon dayanıklılığı: geçmiş sıkıştırma, kodla… (bs7gmf); Editör çekirdeği M1: tampon API'si, kullanıcı … (3j7e6v)
- Bunu bekleyenler: Yeniden oynatma, ReviewStore, atıf ve red bild… (avj5r5); Kapı G2: kapalı beta tamam (dfcm3g); Yan yana diff, ajan işaretleri ve satır içi ça… (p7tnh0)
- Dalga: 19 (P2)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md

## Acceptance

- [ ] ED-M1-24: `FakeFs` and real-FS tests: atomic-rename save = one `Changed`; case-only rename on macOS/Windows; `Rescan` on overflow
- [ ] ED-M1-25: F-REV-6 (external change while hunks are pending) passes. Same-hash writes cause no transaction. K2 shows held edits
