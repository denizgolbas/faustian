---
id: 7mbds8
parent: sks0er
order: zzzzzzzzu
title: "Sohbet geçmişi, hızlı arama (⌘⌥J), Notlar ve yedekle / geri yükle"
status: todo
flags: [p1, ui, sonnet]
blockedBy: [drtzqw, 6ywhky]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T10:24:03Z
updated: 2026-12-24T10:58:00Z
rev: 3
account: claude-ravenbord
effort: medium
mode: auto
model: sonnet
reviewAccount: claude-ravenboard
reviewModel: opus
size: M
tool: claude
---
v2'de Sohbetler/Geçmiş paneli (`history.js`), ⌘⌥J araması, Notlar görünümü (`notes.js`) ve yedekle / geri yükle (`backup.js`) eklenti sürecindeydi; v3'te adlı maddesi yoktu.

Kapsadığı eşitlik satırları: SOH-20, SOH-21, SOH-22, GNC-10 (acceptance/v2-parity.yaml). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: medium` · `mode: auto`
- Hesap: `claude-ravenbord` (ravenbord). Tur 4e: retrocket haftalık sınırda (Cuma 07:00), P0/P1 ve 6nq8bx ondan alındı.
- Gözden geçiren: `opus` (Opus 5.5) · `claude-ravenboard` (Altay Gmail); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Transkript deposu ve günlük (hafif/tam biçim, … (drtzqw); Kabuk adası: sayfaların taşınması ve yeni tasa… (6ywhky)
- Bunu bekleyenler: Kapı G1: iç kullanım tamam (w8cq5q); CLI v2 eşliği III-a: sohbet ve hesap komutları… (r88avc)
- Dalga: 15 (P1) · süre: ~1,0 kişi-hafta (insan ölçeği) · **ajan ~24 saat** (aralık 9–59 sa; plan/15 Tur 3b)

Kaynak: plan/17-v2-v3-esitlik-denetimi-tr.md (Tur 4). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] Geçmiş paneli bütün hesapların sohbetlerini güne göre, hesap rengiyle listeliyor; ara, hesaba ve klasöre göre süz, Devam et, Klasörü göster çalışıyor (E2E)
- [ ] ⌘⌥J (Windows/Linux: Ctrl+Alt+J) aynı listeyi komut çubuğunda açıyor (E2E)
- [ ] Notlar: ara, düzenle, yenile; v2 shell-notes testi v3 kabuğunda geçiyor
- [ ] Yedekle / geri yükle v2'nin yedek dosyasını okuyor; gidiş-dönüşte ayarlar, sohbetler ve hesaplar aynı (test)
