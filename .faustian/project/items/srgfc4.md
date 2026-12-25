---
id: srgfc4
parent: b353bx
order: "n"
title: "Oturumları hub'a taşı (session.js, acp.js, agents.js)"
status: running
owner: agent Opus 5.5 (srgfc4, zzweap yazarı)
flags: [p1, hub, fable]
blockedBy: [zzweap]
createdBy: agent Planlayıcı
created: 2026-12-24T10:00:56Z
updated: 2026-12-25T18:33:10Z
pr: https://github.com/denizgolbas/faustian/pull/185
rev: 7
account: claude-altay-ea-claude
effort: high
mode: auto
model: fable
reviewAccount: claude-ravenbord
reviewModel: opus
size: L
tool: claude
---
faustiand: oturumlar hub'a taşınır, UI protokolü v4 maddesinin alt işi.

Alt işler:
- **HUB-14** Oturumları hub'a taşı (session.js, acp.js, agents.js) — L, P1; bağlı: HUB-13

Kaynak: üst madde (b353bx); plan/15 Tur 3 bölme kuralı. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: fable` (Fable 5.2) · `effort: high` · `mode: auto`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-ravenbord` (ravenbord); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: sıralı — faustiand alt işleri
- Önce bitmesi gerekenler: faustiand tel katmanı ve gözlem: çerçeveler, ş… (zzweap)
- Bunu bekleyenler: Limit kaydı: tek tablo, Ayarlar/CLI/MCP/telefo… (0zx3k0); Bağlantı · faustian-net üretim: uç nokta, yere… (1kbrgt); CLI daemon ve hub komutları: başsız kip, servi… (460n92); Bağlantı · v2 "kopma görünmesin" paketini v3 h… (c436nc) ve 14 madde daha
- Dalga: 13 (P1) · süre: ~1,5 kişi-hafta (insan ölçeği) · **ajan ~50 saat** (aralık 17–123 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] HUB-14: `session-*`, `sleep`, `stub-agent` tests pass with sessions inside faustiand and no window; the app never spawns an agent (checked)
- [ ] Uyuma süresi (chats.sleepAfterMinutes) limit kaydından okunuyor; 0 uyumayı kapatıyor (sleep testi)
