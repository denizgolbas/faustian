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
updated: 2026-12-24T11:51:23Z
rev: 5
account: claude-ravenboard
effort: high
mode: auto
model: sonnet
reviewAccount: claude-altay-ea-claude
reviewModel: opus
size: M
tool: claude
---
Uygulama hub'a `ui` istemcisi olarak katılır ve güvenli bir `ui.*` işlem kümesi sunar: durum, anlamsal ağaç, açma, odak, düzen, eylem çalıştırma, ekran görüntüsü, olay bekleme. `faustian ui …` ve `faustian open` bunları kullanır; uygulama yoksa çıkış 9 (11 §4.4). Ajanlara ve diğer bilgisayarlara ekran görüntüsü ve ağaç içeriği varsayılan olarak kapalı.

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 1,6 kişi-hafta):
- **UI-1.24** UiControl arayüzü ve hub `ui.*` işlemleri şemada — M, P1; bağlı: UI-1.9
- **UI-1.25** CLI `faustian ui …`: JSON, çıkış kodları, --start, --machine — M, P1; bağlı: UI-1.24

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/03-ui-stack-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-ravenboard` (Altay Gmail)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-altay-ea-claude` (Altay EA Claude); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Eylem kaydı, VS Code tabanlı kısayol motoru ve… (00fyzh)
- Bunu bekleyenler: Test T-1.4: E2E Harness, sahneler ve ilk işlev… (amv2br); Kapı G1: iç kullanım tamam (w8cq5q); Esnek arayüz · Kayıtlı ve betiklenebilir düzen… (dg59ey)
- Dalga: 15 (P1) · süre: ~1,6 kişi-hafta (insan ölçeği) · **ajan ~36 saat** (aralık 13–91 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] UI-1.24: işlemler hub, CLI ve MCP'ye üretiliyor; şema altın testi
- [ ] UI-1.25: her komut CI'da betikle çıkış kodu denetimiyle sınanıyor
