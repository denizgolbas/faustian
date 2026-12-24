---
id: rc0bns
parent: gwwwkc
order: zzn
title: "CLI cihaz, Docker, ajan tarayıcısı ve önizleme komutları"
status: todo
flags: [p2, cli, sonnet, dgw]
blockedBy: [n7aczp, w8cq5q, egt6g1]
createdBy: agent
draft: true
created: 2026-12-23T23:39:37Z
updated: 2026-12-24T10:58:00Z
rev: 5
account: claude-ravenboard
effort: medium
mode: auto
model: sonnet
reviewAccount: claude-altay-ea-claude
reviewModel: opus
size: M
tool: claude
---
Yaklaşık 30 cihaz işlemi ve cihaz çalıştırmaları; Docker'ın okuma, işletme ve yok etme katmanları (yok etme her zaman bir insana sorar) ve `docker shell` (faustian-term'de `docker exec`); terminalden ajan tarayıcısı (`--chat`, kartta "terminalden sürülüyor") ve kullanıcının önizlemesi (`preview …`, uygulama yoksa çıkış 9).

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 2,4 kişi-hafta):
- **CLI-2.3** Cihazlar ve cihaz çalıştırmaları komutları — M, P2; bağlı: CLI-1.19
- **CLI-2.4** Docker komutları ve `docker shell` — M, P2; bağlı: CLI-1.19
- **CLI-2.5** Ajan tarayıcısı ve önizleme komutları — M, P2; bağlı: agent browser (P2-4)

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/11-cli-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: medium` · `mode: auto`
- Hesap: `claude-ravenboard` (Altay Gmail)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-altay-ea-claude` (Altay EA Claude); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Ajan tarayıcısı tamam (8 araç) (n7aczp); Kapı G1: iç kullanım tamam (w8cq5q); CLI çekirdeği: komut ağacı, çıktı katmanı, çık… (egt6g1)
- Bunu bekleyenler: Kapı G2: kapalı beta tamam (dfcm3g); Docker · Hizmet genişletme: imaj, volume, ağ, … (zzkypd)
- Dalga: 24 (CLI) · süre: ~2,4 kişi-hafta (insan ölçeği) · **ajan ~53 saat** (aralık 19–134 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] CLI-2.3: All ~30 device ops are reachable. `device run logs -f` streams. erase/delete ask a person. The live simulator test boots, screenshots and shuts down from the CLI on the Mac runner.
- [ ] CLI-2.4: Read, operate and destroy tiers behave as `docker/ops.js` says (destroy always asks a person). `docker shell` opens an interactive TTY. `docker logs -f` streams. Live Docker test nightly.
- [ ] CLI-2.5: `browser open/read/screenshot --chat` works headless against the hub's Chromium. `preview open` gives 9 without the app and works with it. The card shows "driven from the terminal".
