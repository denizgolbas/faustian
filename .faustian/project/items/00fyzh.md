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
updated: 2026-12-24T07:54:00Z
rev: 2
size: L
---
Tek eylem kaydı tuş haritasını, komut paletini, web adalarını ve CLI'yi (`faustian ui actions`, `ui run`) besler. VS Code'un varsayılan tuşları (MIT) taban, tasarımın tuşları üstte, kullanıcının `keymap.json` dosyası VS Code söz diziminde; çakışma denetimi.

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 2,8 kişi-hafta):
- **UI-1.9** Eylem kaydı, üst veri ve `ui actions` dökümü — M, P1; bağlı: UI-1.1
- **UI-1.10** Kısayol motoru: VS Code tabanı, when → GPUI bağlamı, akorlar — L, P1; bağlı: UI-1.9
- **UI-1.11** Kullanıcı keymap.json, çakışma denetimi, ipucu kipi, F6 bölgeleri — M, P1; bağlı: UI-1.10

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/03-ui-stack-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Model: Opus 5.5 (Claude Code) · efor: high
- Hesap önerisi: Altay EA Claude (yedek: ravenbord). Başlatırken haftalık kotaya bakılır.
- Gözden geçiren: Sonnet 5.5 (efor: medium), ravenbord hesabında; yazandan farklı model ve hesap.
- İş türü: sıralı — kısayol zinciri: Belirteç hattı, zorunlu a11y/t → **bu iş** → Komut paleti ve bildirim/onay/
- Önce bitmesi gerekenler: Belirteç hattı, zorunlu a11y/test_id'li bileşe… (v57vpn)
- Bunu bekleyenler: Komut paleti ve bildirim/onay/seçici bileşenleri (gymy0f); UiControl, hub'da ui.* işlemleri ve faustian u… (p6ps4v); Kapı G1: iç kullanım tamam (w8cq5q)
- Dalga: 9 (P1)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md

## Acceptance

- [ ] UI-1.9: her eylemin TR/EN başlığı, yüzeyleri ve şeması var; altın döküm testi
- [ ] UI-1.10: bütün `cmd+k *` akorları çalışıyor; kapsam raporu üretiliyor
- [ ] UI-1.11: içe aktarılan VS Code dosyası çalışıyor; `keymap check` JSON veriyor
