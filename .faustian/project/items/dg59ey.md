---
id: dg59ey
parent: zy2eac
order: zzzzznnnnn
title: "Esnek arayüz · Kayıtlı ve betiklenebilir düzenler: adlı düzenler, proje varsayılanı, tek tuşla geçiş, `faustian ui layout`, MCP"
status: todo
flags: [p2, cli, sonnet, secici]
blockedBy: [ccnvz3, p6ps4v, g19yb1, 0zx3k0]
createdBy: agent Planlayıcı
draft: true
created: 2026-12-24T11:51:23Z
updated: 2026-12-24T11:51:23Z
rev: 1
account: claude-ravenboard
effort: medium
mode: auto
model: sonnet
reviewAccount: claude-altay-ea-claude
reviewModel: opus
size: M
tool: claude
---
Adlı düzenler, proje başına varsayılan düzen ve tek tuşla geçiş. Düzenler CLI'den ve MCP'den betiklenir; ajan sahibin isteğiyle arayüzü yeniden düzenleyebilir.

Kapsadığı eşitlik satırları:  (acceptance/v2-parity.yaml). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: medium` · `mode: auto`
- Hesap: `claude-ravenboard` (Altay Gmail)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-altay-ea-claude` (Altay EA Claude); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Esnek arayüz · Serbest yerleştirme: her panel … (ccnvz3); UiControl, hub'da ui.* işlemleri ve faustian u… (p6ps4v); Ortak faustian-mcp (Rust) ve tek ikili: `faust… (g19yb1); Limit kaydı: tek tablo, Ayarlar/CLI/MCP/telefo… (0zx3k0)
- Bunu bekleyenler: Kapı G2: kapalı beta tamam (dfcm3g)
- Dalga: 24 (P2) · süre: ~1,0 kişi-hafta (insan ölçeği) · **ajan ~24 saat** (aralık 9–59 sa; plan/15 Tur 3b)

Kaynak: plan/13 'Karar: esnek arayüz' ve plan/03 sahip kararı (Tur 4h). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] Adlı düzen kaydediliyor, yükleniyor, yeniden adlandırılıyor, siliniyor; proje açılınca o projenin varsayılan düzeni geliyor (E2E)
- [ ] Düzenler arasında tek tuşla geçiş; tuş yeniden eşlenebilir (test)
- [ ] `faustian ui layout save/load/list/apply/rm --json` ve MCP `list_layouts`, `apply_layout`, `save_layout` aynı kayda yazıyor; ajanın sahibin düzenini silmesi ya da üstüne yazması kart istiyor (test)
- [ ] Düzen dosyası okunabilir JSON; başka bilgisayara taşınabiliyor, eksik panel türü varsa yerine boş yer tutucu geliyor (test)
