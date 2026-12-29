---
id: 6ywhky
parent: wzrxzy
order: t
title: "Kabuk adası: sayfaların taşınması ve yeni tasarıma uyarlanması"
status: running
flags: [p1, ui, sonnet]
blockedBy: [3d71k6, yz9pm4]
createdBy: agent Planlayıcı
created: 2026-12-24T10:00:56Z
updated: 2026-12-27T23:56:16Z
rev: 6
account: claude-retrocket
effort: high
mode: auto
model: sonnet
reviewAccount: claude-altay-ea-claude
reviewModel: opus
size: L
tool: claude
---
Bugünkü kabuk ve sohbetler web adasında maddesinin alt işi.

Alt işler:
- **UI-1.18** Kabuk adası: sayfaların taşınması ve yeni tasarıma uyarlanması — L, P1; bağlı: UI-1.14, D-G

Kaynak: üst madde (wzrxzy); plan/15 Tur 3 bölme kuralı. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-ravenboard` (Altay Gmail). Tur 4f: retrocket haftalık sınırda, P0/D/P1 işleri ondan alındı.
- Gözden geçiren: `opus` (Opus 5.5) · `claude-altay-ea-claude` (Altay EA Claude); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Ada yöneticisi (canlı/ılık/donuk, bütçe) ve kö… (3d71k6); Kapı D-G: sahip tasarımı inceler ve onaylar (yz9pm4)
- Bunu bekleyenler: Sohbet · Sol listede yalnız sahibin sohbetleri… (kji5r2); Kapı G1: iç kullanım tamam (w8cq5q); Sohbet geçmişi, hızlı arama (⌘⌥J), Notlar ve y… (7mbds8); Projeler ve iş maddeleri hizmeti faustiand'da:… (dvvkc0); Ajan adları, hoş geldin sayfası ve kurulum reh… (q80vmy); Bilgisayarlar sayfası ve Link yönetimi: yetkil… (2fv6gv)
- Dalga: 13 (P1) · süre: ~1,5 kişi-hafta (insan ölçeği) · **ajan ~50 saat** (aralık 17–123 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] UI-1.18: her sayfa kendi sahnesiyle açılıyor — bekliyor: İşler, Notlar, Eşleştirme, Pano (sahneleri maddeleriyle gelir); var olan sayfalar #1111 ile
- [ ] Pano, Ajanlar, Hesaplar, İşler, Projeler, Notlar ve Ayarlar sayfaları v2'nin shell-ajanlar, shell-isler, shell-projeler, shell-panels, shell-panels-audit, shell-fixes testlerini v3 kabuğunda geçiyor
