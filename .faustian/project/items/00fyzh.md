---
id: 00fyzh
parent: sks0er
order: zzw
title: "Eylem kaydı, VS Code tabanlı kısayol motoru ve keymap.json"
status: todo
flags: [p1, ui, cli, opus]
blockedBy: [v57vpn]
createdBy: agent
draft: true
created: 2026-12-23T23:39:37Z
updated: 2026-12-24T11:51:23Z
rev: 8
account: claude-ravenboard
effort: high
mode: auto
model: opus
reviewAccount: claude-altay-ea-claude
reviewModel: sonnet
size: L
tool: claude
---
Tek eylem kaydı tuş haritasını, komut paletini, web adalarını ve CLI'yi (`faustian ui actions`, `ui run`) besler. VS Code'un varsayılan tuşları (MIT) taban, tasarımın tuşları üstte, kullanıcının `keymap.json` dosyası VS Code söz diziminde; çakışma denetimi.

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 2,8 kişi-hafta):
- **UI-1.9** Eylem kaydı, üst veri ve `ui actions` dökümü — M, P1; bağlı: UI-1.1
- **UI-1.10** Kısayol motoru: VS Code tabanı, when → GPUI bağlamı, akorlar — L, P1; bağlı: UI-1.9
- **UI-1.11** Kullanıcı keymap.json, çakışma denetimi, ipucu kipi, F6 bölgeleri — M, P1; bağlı: UI-1.10

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/03-ui-stack-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-ravenboard` (Altay Gmail)
- Gözden geçiren: `sonnet` (Sonnet 5.5) · `claude-altay-ea-claude` (Altay EA Claude); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: sıralı — kısayol zinciri
- Önce bitmesi gerekenler: Belirteç hattı, zorunlu a11y/test_id'li bileşe… (v57vpn)
- Bunu bekleyenler: Komut paleti ve bildirim/onay/seçici bileşenleri (gymy0f); UiControl, hub'da ui.* işlemleri ve faustian u… (p6ps4v); Kapı G1: iç kullanım tamam (w8cq5q); Esnek arayüz · Özelleştirme: her kısayolu yeni… (m2d5mg)
- Dalga: 14 (P1) · süre: ~3,1 kişi-hafta (insan ölçeği) · **ajan ~83 saat** (aralık 28–210 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] UI-1.9: her eylemin TR/EN başlığı, yüzeyleri ve şeması var; altın döküm testi
- [ ] UI-1.10: bütün `cmd+k *` akorları çalışıyor; kapsam raporu üretiliyor
- [ ] UI-1.11: içe aktarılan VS Code dosyası çalışıyor; `keymap check` JSON veriyor
- [ ] v2 kısayolları aynı: ⌘J ve ⌘⇧J yeni sohbet, ⌘⌥J sohbet araması, ⌘K ve ⌘⇧P komut çubuğu (Windows/Linux Ctrl karşılıkları; tuş testi)
