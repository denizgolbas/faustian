---
id: gg70kv
parent: sks0er
order: zzzzzzn
title: "Ses · İzin sorusu ve sesli cevap; tekrar, anlamadım ve belirsizde işlem yok"
status: todo
flags: [p1, ses, opus]
blockedBy: [ptvskp, zzn1p8, c5jpnq, 4s209w]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T07:58:25Z
updated: 2026-12-24T10:07:40Z
rev: 4
account: claude-altay-ea-claude
effort: high
mode: auto
model: opus
reviewAccount: claude-ravenbord
reviewModel: fable
size: M
tool: claude
---
Sahibin 2. ve 3. önceliği. Sorunun kendisi onaydır (T1); belirsiz cevapla hiçbir işlem yapılmaz, soru kaybolmaz.

Alt işler:
- **SES-02** İzin sorusu ve sesli cevap (evet / hayır / sonra / detay) — M, P1; bağlı: HUB-24, CLI-1.7
- **SES-03** Tekrar ve açıklama: tekrar, anlamadım (3 basamak), yavaş, kısaca, detay — S, P1; bağlı: SES-01, SES-02
- **SES-05** Belirsiz cevapta işlem yok: güven eşiği, karışık evet/hayır, dolgu, sessizlik — S, P1; bağlı: SES-02

Kaynak: plan/14-sesli-mod-ve-baglanti-tr.md; görev tablosu: plan/arastirma-ses/03-etkilesim-tasarimi.md. Yalnız ücretsiz yöntemler (plan/13, ek karar). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude)
- Gözden geçiren: `fable` (Fable 5.2) · `claude-ravenbord` (ravenbord); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Oturum durum makinesi, izin kartları v3, kalıc… (ptvskp); CLI v2 eşliği II: izin kartları, işler ve bilg… (zzn1p8); Ses · Bitti cümlesi: "ne bitti, senden ne isti… (c5jpnq); Ses · Sabit gramer: Türkçe komutlar, karışık t… (4s209w)
- Bunu bekleyenler: Ses · Güvenlik katları T0–T3, okuma-geri ve ka… (5j249t); Kapı G1: iç kullanım tamam (w8cq5q)
- Dalga: 20 (P1) · süre: ~1,6 kişi-hafta (insan ölçeği) · **ajan ~33 saat** (aralık 12–80 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] SES-02: Kart p50 ≤ 1,0 sn'de okunur; "evet" `permission.answer` çağırır ve `decidedBy: voice` yazar; başka istemci önce cevaplarsa ses sessizce düşer; ikinci bir onay sorusu sorulmaz.
- [ ] SES-03: 12 tekrar ifadesinin her biri gramerde tanınır; ikinci "anlamadım" çekirdek biçimi, üçüncüsü telefona yazar; hiçbir basamak işlem yapmaz.
- [ ] SES-05: Kayıtlı 300 belirsiz söz örneğinde yanlış işlem 0; belirsizde tek "Evet mi, hayır mı?" sonra park; sessizlik hiçbir zaman cevap sayılmaz.
