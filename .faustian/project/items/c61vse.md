---
id: c61vse
parent: zy2eac
order: ri
title: İzin kartları işletim sistemi bildirimi olarak
status: todo
flags: [sonnet]
blockedBy: [forgt9]
createdBy: agent
draft: true
created: 2026-12-23T20:59:13Z
updated: 2026-12-24T10:36:52Z
rev: 5
account: claude-altay-ea-claude
effort: medium
mode: auto
model: sonnet
reviewAccount: claude-ravenbord
reviewModel: opus
size: S
tool: claude
---
Hub tek bir "ask" olayı yayar; uygulama kartı hem sohbette hem İzin ver / Reddet düğmeli bildirimde gösterir; ilk yanıt kazanır.

Kaynak: plan/00-master-plan.md §5 P2 madde 6 (Türkçesi: plan/00-ana-plan-tr.md); ayrıntı: plan/05-agents-terminal-hub.md §3.4. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: medium` · `mode: auto`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-ravenbord` (ravenbord); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Sohbet · Gerçek durumlar: alt işler, yarım kal… (forgt9)
- Bunu bekleyenler: Kapı G2: kapalı beta tamam (dfcm3g)
- Dalga: 23 (P2) · süre: ~0,5 kişi-hafta (insan ölçeği) · **ajan ~13 saat** (aralık 5–32 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] Masaüstü bildiriminden verilen izin yanıtından sonra telefondaki kart 2 sn içinde kapanıyor (E2E)
- [ ] İşletim sistemi bildirimi kanal olarak Ayarlar'dan açılıp kapanıyor; kapalıyken izin sorusu yalnız uygulamada ve telefonda (E2E)
