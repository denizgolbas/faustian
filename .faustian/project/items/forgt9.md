---
id: forgt9
parent: sks0er
order: zzzzzzzzc
title: "Sohbet · Gerçek durumlar: alt işler, yarım kaldı, limit doldu, bitti"
status: todo
flags: [p1, hub, ui, sonnet]
blockedBy: [ptvskp, nn6yff]
createdBy: agent Kayıkçı Nuri
draft: true
created: 2026-12-24T09:42:41Z
updated: 2026-12-24T10:52:21Z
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
Tur bitiş nedenine göre durum: alt işler yürütülüyor, yarım kaldı (yeniden açılışta da), limit doldu (açılış saatiyle, başka hesapla devam), bitti. Bildirim, ses ve sesli mod aynı dili kullanır.

Kaynak: plan/16-sahip-istekleri-beta22-tr.md (v2 beta.22'de yapılan sahip istekleri). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: medium` · `mode: auto`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-ravenbord` (ravenbord); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Oturum durum makinesi, izin kartları v3, kalıc… (ptvskp); Hesap devri, çökme kurtarma ve yerinde güncell… (nn6yff)
- Bunu bekleyenler: Ses · Bitti cümlesi: "ne bitti, senden ne isti… (c5jpnq); İzin kartları işletim sistemi bildirimi olarak (c61vse); Kapı G1: iç kullanım tamam (w8cq5q); CLI · Etkileşimli terminal arayüzü (TUI): sohb… (j2czny)
- Dalga: 16 (P1) · süre: ~1,0 kişi-hafta (insan ölçeği) · **ajan ~24 saat** (aralık 9–59 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] 6 bitiş nedeninin (normal, alt işler sürüyor, uygulama kapandı, ajan öldü, iptal, limit) her biri birim testinde doğru duruma eşleniyor; yeniden açılışta 'yarım kaldı' korunuyor
- [ ] 2 alt ajanlı senaryoda alt ajanlar bitmeden 'bitti' bildirimi ve sesi 0 (E2E)
- [ ] Limiti dolan hesapta durum satırı açılış saatini ('07:00'de açılır') ve 'Başka hesapla devam et' düğmesini gösteriyor; düğme devri başlatıyor (E2E)
