---
id: z5s6ps
parent: sks0er
order: zzzzzzzw
title: "Bağlantı · Protokol 4'te resume ve seq, taşımadan bağımsız"
status: todo
flags: [p1, baglanti, hub, opus]
blockedBy: [xrt7x3, s0dggk, c98tv5, vymb19, vmsjzd, c436nc]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T07:58:25Z
updated: 2026-12-24T10:07:40Z
rev: 4
account: claude-altay-ea-claude
effort: high
mode: acceptEdits
model: opus
reviewAccount: claude-ravenbord
reviewModel: fable
size: M
tool: claude
---
Oturum katmanı (`sid` + `seq` + `ack` + `cid`) bağlantıdan uzun yaşar; kullanıcı 4 sn'den kısa kopuşu görmez. G2'de B38 kesin kapı.

Alt işler:
- **BAG-21** Protokol 4'te `resume`/`seq`, taşımadan bağımsız — M, P1; bağlı: HUB-19, BAG-04

Kaynak: plan/14-sesli-mod-ve-baglanti-tr.md; görev tablosu: plan/arastirma-baglanti/01-kopmayan-baglanti.md. Yalnız ücretsiz yöntemler (plan/13, ek karar). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: acceptEdits`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude)
- Gözden geçiren: `fable` (Fable 5.2) · `claude-ravenbord` (ravenbord); yazandan farklı model ve hesap.
- Kip notu: acceptEdits: düzenlemeler kendiliğinden, komutlar sahibin onayıyla (güvenlik, imza ya da hassas dosya işi).
- İş türü: bağımlı
- Önce bitmesi gerekenler: Yeniden bağlanmada devam (halka, resume jetonu) (xrt7x3); faustian-proto crate'i: zarf, hata kodları, ND… (s0dggk); faustian-hub-client: bağlan, ensure_running, c… (c98tv5); faustiand yaşam döngüsü: kilit, hub.json, boşt… (vymb19); faustian-proto ve faustian-link crate'leri (un… (vmsjzd); Bağlantı · v2 "kopma görünmesin" paketini v3 h… (c436nc)
- Bunu bekleyenler: Kapı G1: iç kullanım tamam (w8cq5q)
- Dalga: 17 (P1) · süre: ~0,8 kişi-hafta (insan ölçeği) · **ajan ~20 saat** (aralık 7–48 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] BAG-21: Aynı test LAN, WSS röle ve iroh'ta geçer.
- [ ] B38: 30 sn kopuklukta üretilen 500 olayda kayıp 0
