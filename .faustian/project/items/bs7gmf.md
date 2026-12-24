---
id: bs7gmf
parent: zy2eac
order: "y"
title: "Tampon dayanıklılığı: geçmiş sıkıştırma, kodlama, atomik kayıt, kurtarma, IME"
status: todo
flags: [p2, editor]
createdBy: agent
draft: true
created: 2026-12-23T23:39:37Z
updated: 2026-12-24T10:01:40Z
rev: 4
account: claude-ravenbord
effort: medium
mode: plan
model: opus
size: L
tool: claude
---
Uzun oturumda bellek büyümez; kodlama ve satır sonu bayt bayt korunur; kayıt atomik, izinler ve xattr korunur; çökmede kaydedilmemiş tamponlar geri gelir; IME işaretli metni işlem sayılmaz.

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 3,5 kişi-hafta):
- **ED-M1-05** Tombstone sıkıştırma ve geçmiş sınırları; 8 saatlik yazma bellek testi — M, P2; bağlı: ED-M1-04
- **ED-M1-06** Kodlama ve satır sonu: algılama, BOM, CRLF/karışık koruma, gidiş-dönüş derlemi — M, P2; bağlı: ED-M1-01
- **ED-M1-07** Yükle/kaydet: arka planda yükleme, atomik kaydetme, izin ve xattr koruma — M, P2; bağlı: ED-M1-06
- **ED-M1-08** Kaydedilmemiş tampon kurtarma günlüğü — M, P2; bağlı: ED-M1-07
- **ED-M1-09** IME işaretli metin katmanı — S, P2; bağlı: ED-M1-02

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/04-editor-core-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

Tur 3'te bölündü: alt işlerin her biri ayrı bir alt madde oldu (5 madde), böylece kritik yolda paralel yürüyebilirler.

## Atama

- Kapsayıcı: kendi işi yok, 5 alt madde ayrı ayrı atandı.
- Planlayıcı alanları: `tool: claude`, `model: opus` (Opus 5.5), `effort: medium`, `mode: plan`, `account: claude-ravenbord` (ravenbord). Yalnız alt madde eklemek için.

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] Bütün alt maddeler kabul edildi; üst maddenin kendi işi yok
