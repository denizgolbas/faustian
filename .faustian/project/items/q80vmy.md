---
id: q80vmy
parent: zy2eac
order: zzzzw
title: "Ajan adları, hoş geldin sayfası ve kurulum rehberi; güvenilmeyen klasörde çalışma"
status: todo
flags: [p2, ui, haiku]
blockedBy: [6ywhky]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T10:24:03Z
updated: 2026-12-24T10:24:03Z
rev: 1
account: claude-retrocket
effort: low
mode: auto
model: haiku
reviewAccount: claude-ravenboard
reviewModel: sonnet
size: S
tool: claude
---
v2'deki ajan adları (`names.js`: editör dili, sekiz dil, mitoloji, özel liste), hoş geldin sayfası ve 'Ajanlarını kur' rehberi v3'te adlı maddeye sahip değildi.

Kapsadığı eşitlik satırları: HES-12, AYR-07 (acceptance/v2-parity.yaml). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: haiku` (Haiku 5.5) · `effort: low` · `mode: auto`
- Hesap: `claude-retrocket` (retrocket)
- Gözden geçiren: `sonnet` (Sonnet 5.5) · `claude-ravenboard` (Altay Gmail); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Kabuk adası: sayfaların taşınması ve yeni tasa… (6ywhky)
- Bunu bekleyenler: Kapı G2: kapalı beta tamam (dfcm3g)
- Dalga: 23 (P2) · süre: ~0,5 kişi-hafta (insan ölçeği) · **ajan ~13 saat** (aralık 5–32 sa; plan/15 Tur 3b)

Kaynak: plan/17-v2-v3-esitlik-denetimi-tr.md (Tur 4). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] agentNames ve agentNamesCustom ayarları v2 ile aynı adları veriyor; @Temel: ve tam ad ile hitap çalışıyor (birim testi)
- [ ] Hoş geldin sayfası ve kurulum rehberi açılıyor; v2 shell-welcome testi v3 kabuğunda geçiyor
- [ ] Güvenilmeyen klasörde Faustian görünüyor; ajan yalnız istenince başlıyor (E2E)
