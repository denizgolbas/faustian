---
id: vwzzjz
parent: bgrx3g
order: hk
title: WASM ile yüklenen gramerler
status: todo
flags: [sonnet]
createdBy: agent
draft: true
created: 2026-12-23T20:59:13Z
updated: 2026-12-24T10:24:03Z
rev: 6
account: claude-altay-ea-claude
effort: medium
mode: auto
model: sonnet
reviewAccount: claude-ravenbord
reviewModel: opus
size: S
tool: claude
---
Paketteki ~20 dilin dışındakiler için isteğe bağlı indirilen WASM tree-sitter gramerleri; her gramerin lisansı listede.

Kaynak: plan/00-master-plan.md §3 C3, §5 P3 madde 2 (Türkçesi: plan/00-ana-plan-tr.md); ayrıntı: plan/06-extensions-plugins.md §4.1. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: medium` · `mode: auto`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-ravenbord` (ravenbord); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımsız
- Bunu bekleyenler: Kapı G3: açık beta tamam, geçişe hazır (k6wbhb)
- Dalga: 34 (P3) · süre: ~0,5 kişi-hafta (insan ölçeği) · **ajan ~13 saat** (aralık 5–32 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] Paket dışı bir dil açılınca grameri indirilip renklendiriliyor
- [ ] Gramer lisans listesi depoda
- [ ] T-3.2: WASM gramer yükleme testleri
