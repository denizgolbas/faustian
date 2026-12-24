---
id: bs7gmf
parent: zy2eac
order: "y"
title: "Tampon dayanıklılığı: geçmiş sıkıştırma, kodlama, atomik kayıt, kurtarma, IME"
status: todo
flags: [p2, editor, opus]
blockedBy: [3j7e6v]
createdBy: agent
draft: true
created: 2026-12-23T23:39:37Z
updated: 2026-12-24T07:54:00Z
rev: 2
size: L
---
Uzun oturumda bellek büyümez; kodlama ve satır sonu bayt bayt korunur; kayıt atomik, izinler ve xattr korunur; çökmede kaydedilmemiş tamponlar geri gelir; IME işaretli metni işlem sayılmaz.

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 3,5 kişi-hafta):
- **ED-M1-05** Tombstone sıkıştırma ve geçmiş sınırları; 8 saatlik yazma bellek testi — M, P2; bağlı: ED-M1-04
- **ED-M1-06** Kodlama ve satır sonu: algılama, BOM, CRLF/karışık koruma, gidiş-dönüş derlemi — M, P2; bağlı: ED-M1-01
- **ED-M1-07** Yükle/kaydet: arka planda yükleme, atomik kaydetme, izin ve xattr koruma — M, P2; bağlı: ED-M1-06
- **ED-M1-08** Kaydedilmemiş tampon kurtarma günlüğü — M, P2; bağlı: ED-M1-07
- **ED-M1-09** IME işaretli metin katmanı — S, P2; bağlı: ED-M1-02

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/04-editor-core-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Model: Opus 5.5 (Claude Code) · efor: high
- Hesap önerisi: ravenbord (yedek: Altay EA Claude). Başlatırken haftalık kotaya bakılır.
- Gözden geçiren: Fable 5.2 (efor: high), Altay EA Claude hesabında; yazandan farklı model ve hesap.
- İş türü: sıralı — tampon zinciri: Editör çekirdeği M1 → **bu iş** → Dosya izleyici ve DiskSync
- Önce bitmesi gerekenler: Editör çekirdeği M1: tampon API'si, kullanıcı … (3j7e6v)
- Bunu bekleyenler: Kapı G2: kapalı beta tamam (dfcm3g); Dosya izleyici ve DiskSync: diskten yeniden yü… (kyppq9); Test T-2.3: tampon için özellik testleri ve fu… (tk0f9a)
- Dalga: 18 (P2)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md

## Acceptance

- [ ] ED-M1-05: After compaction, text and live hunks are unchanged (proptest). The soak scenario grows memory < 10% after the first hour (10 §5)
- [ ] ED-M1-06: A corpus of 40 files (UTF-8 ± BOM, UTF-16 LE/BE, Windows-1254, Shift-JIS, CRLF, mixed) round-trips byte-identical. Save refuses lossy writes
- [ ] ED-M1-07: `FakeFs` tests: ENOSPC leaves the original intact; mode bits and xattrs are kept; a 50 MB load never blocks the main thread (watchdog)
- [ ] ED-M1-08: E2E: kill the app with 3 dirty buffers; on restart it offers to restore them, and the restored text is byte-equal
- [ ] ED-M1-09: Unit test: marked text is not an op and not undoable. K7: an agent edit deleting the composition anchor cancels it cleanly
