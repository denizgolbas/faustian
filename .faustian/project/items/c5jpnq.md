---
id: c5jpnq
parent: sks0er
order: zzzzzz
title: "Ses · Bitti cümlesi: \"ne bitti, senden ne istiyor\" ve tur sonu özeti"
status: todo
flags: [p1, ses, hub, sonnet]
blockedBy: [drtzqw, ptvskp, ktn3hv, forgt9]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T07:58:25Z
updated: 2026-12-24T10:07:40Z
rev: 4
account: claude-altay-ea-claude
effort: medium
mode: auto
model: sonnet
reviewAccount: claude-ravenbord
reviewModel: opus
size: M
tool: claude
---
Sahibin 1. önceliği. Cümleler şablondan gelir, LLM gerekmez (K7). Hub'a `turn.end.summary` eklenir.

Alt işler:
- **SES-01** Bitti cümlesi: şablonlar ve tur sonu özeti alanı — M, P1; bağlı: HUB-16, HUB-23, CLI-1.18

Kaynak: plan/14-sesli-mod-ve-baglanti-tr.md; görev tablosu: plan/arastirma-ses/03-etkilesim-tasarimi.md. Yalnız ücretsiz yöntemler (plan/13, ek karar). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: medium` · `mode: auto`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-ravenbord` (ravenbord); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Transkript deposu ve günlük (hafif/tam biçim, … (drtzqw); Oturum durum makinesi, izin kartları v3, kalıc… (ptvskp); İç gözlem: whoami, doctor, events, call, schem… (ktn3hv); Sohbet · Gerçek durumlar: alt işler, yarım kal… (forgt9)
- Bunu bekleyenler: Ses · Kod, fark ve hatayı sesle anlatma (392tnq); Ses · Bekleyen sorular kuyruğu ve çok ajan özeti (e3zy5s); Ses · İzin sorusu ve sesli cevap; tekrar, anla… (gg70kv); Kapı G1: iç kullanım tamam (w8cq5q)
- Dalga: 18 (P1) · süre: ~0,8 kişi-hafta (insan ölçeği) · **ajan ~20 saat** (aralık 7–48 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] SES-01: Sahte ajan bitince cümle p50 ≤ 1,5 sn'de başlar; 30 örnek cümlenin hepsi ≤ 12 kelime; "istek" alanı varsa öğe kuyruğa girer; tur özeti LLM'siz hesaplanır ve CLI'da `--json` ile görünür.
