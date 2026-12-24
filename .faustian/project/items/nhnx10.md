---
id: nhnx10
parent: srypwa
order: uu
title: WASM eklenti sistemi (v3.1) ve web panelleri (v3.2)
status: todo
flags: [opus]
createdBy: agent
draft: true
created: 2026-12-23T20:59:13Z
updated: 2026-12-24T10:24:03Z
rev: 5
account: claude-altay-ea-claude
effort: high
mode: auto
model: opus
reviewAccount: claude-ravenbord
reviewModel: fable
size: L
tool: claude
---
Wasmtime + WIT, kullanıcının verdiği yetenekler, Git tabanlı kayıt ve CI ile derleme; sonra kum havuzlu HTML panelleri.

Kaynak: plan/00-master-plan.md §5 P5 (Türkçesi: plan/00-ana-plan-tr.md); ayrıntı: plan/06-extensions-plugins.md §4.5, §5. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude)
- Gözden geçiren: `fable` (Fable 5.2) · `claude-ravenbord` (ravenbord); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımsız
- Dalga: 41 (P5) · süre: ~2,0 kişi-hafta (insan ölçeği) · **ajan ~45 saat** (aralık 16–113 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] Eklentiler hesap anahtarlarına ve hub anahtarlarına asla erişemiyor
- [ ] Faustian'ın isteğe bağlı bir modülü eklenti API'siyle çalışıyor
