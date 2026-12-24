---
id: p6ps4v
parent: sks0er
order: zzzw
title: "UiControl, hub'da ui.* işlemleri ve faustian ui komutları"
status: todo
flags: [p1, ui, cli, sonnet]
blockedBy: [00fyzh]
createdBy: agent
draft: true
created: 2026-12-23T23:39:37Z
updated: 2026-12-24T07:54:00Z
rev: 2
size: M
---
Uygulama hub'a `ui` istemcisi olarak katılır ve güvenli bir `ui.*` işlem kümesi sunar: durum, anlamsal ağaç, açma, odak, düzen, eylem çalıştırma, ekran görüntüsü, olay bekleme. `faustian ui …` ve `faustian open` bunları kullanır; uygulama yoksa çıkış 9 (11 §4.4). Ajanlara ve diğer bilgisayarlara ekran görüntüsü ve ağaç içeriği varsayılan olarak kapalı.

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 1,6 kişi-hafta):
- **UI-1.24** UiControl arayüzü ve hub `ui.*` işlemleri şemada — M, P1; bağlı: UI-1.9
- **UI-1.25** CLI `faustian ui …`: JSON, çıkış kodları, --start, --machine — M, P1; bağlı: UI-1.24

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/03-ui-stack-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Model: Sonnet 5.5 (Claude Code) · efor: high
- Hesap önerisi: Altay EA Claude (yedek: ravenbord). Başlatırken haftalık kotaya bakılır.
- Gözden geçiren: Opus 5.5 (efor: high), ravenbord hesabında; yazandan farklı model ve hesap.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Eylem kaydı, VS Code tabanlı kısayol motoru ve… (00fyzh)
- Bunu bekleyenler: Test T-1.4: E2E Harness, sahneler ve ilk işlev… (amv2br); Kapı G1: iç kullanım tamam (w8cq5q)
- Dalga: 10 (P1)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md

## Acceptance

- [ ] UI-1.24: işlemler hub, CLI ve MCP'ye üretiliyor; şema altın testi
- [ ] UI-1.25: her komut CI'da betikle çıkış kodu denetimiyle sınanıyor
