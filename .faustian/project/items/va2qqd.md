---
id: va2qqd
parent: zy2eac
order: zzzzt
title: "Cihazlar, çalıştırma yapılandırmaları, Docker ve Kaynaklar hizmetleri faustiand'da"
status: todo
flags: [p2, hub, sonnet, dgw]
blockedBy: [srgfc4]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T10:24:03Z
updated: 2026-12-24T10:58:00Z
rev: 4
account: claude-altay-ea-claude
effort: medium
mode: auto
model: sonnet
reviewAccount: claude-ravenbord
reviewModel: opus
size: L
tool: claude
---
v2'de `devices/*` (simülatörler, çalıştırmalar, bellek bütçesi, PATH ara katmanları), `docker/*` ve `resources/*` eklenti sürecindeydi. d3yj51 yalnız ekranları kapsıyordu; hizmetlerin evi yoktu.

Kapsadığı eşitlik satırları: PRV-04, PRV-05, PRV-06, PRV-07, PRV-08 (acceptance/v2-parity.yaml). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: medium` · `mode: auto`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-ravenbord` (ravenbord); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Oturumları hub'a taşı (session.js, acp.js, age… (srgfc4)
- Bunu bekleyenler: Kapı G2: kapalı beta tamam (dfcm3g); CLI v2 eşliği III-b: proje, iş, bilgisayar, ci… (z0a793); Docker · Hizmet genişletme: imaj, volume, ağ, … (zzkypd)
- Dalga: 23 (P2) · süre: ~2,0 kişi-hafta (insan ölçeği) · **ajan ~45 saat** (aralık 16–113 sa; plan/15 Tur 3b)

Kaynak: plan/17-v2-v3-esitlik-denetimi-tr.md (Tur 4). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] v2 devices, devices-hub, device-shims, docker testleri faustiand'a karşı geçiyor
- [ ] Xcode, Expo, React Native ve Gradle çalıştırmaları başlıyor, duruyor, uygulama yeniden yükleniyor; kayıt alınabiliyor (sahte araç testi)
- [ ] devices.* ayarları (bellek bütçesi, açık cihaz sınırı, boşta kapanma, FPS, Android SDK) uygulanıyor (birim testi)
- [ ] Kaynaklar: ajan, konteyner ve simülatör belleği ile uyuyan sohbetlerin bıraktığı bellek görünüyor; RAM göstergesi aynı sayıyı veriyor (test)
- [ ] devices.* sınırları (bellek bütçesi, açık cihaz, boşta kapanma, FPS, kayıt süresi 10 dk) limit kaydından okunuyor (test)
