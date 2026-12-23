---
id: rc0bns
parent: gwwwkc
order: zzn
title: "CLI cihaz, Docker, ajan tarayıcısı ve önizleme komutları"
status: todo
flags: [p2, cli]
blockedBy: [n7aczp, w8cq5q]
createdBy: agent
draft: true
created: 2026-12-23T23:39:37Z
updated: 2026-12-23T23:39:37Z
rev: 1
size: M
---
Yaklaşık 30 cihaz işlemi ve cihaz çalıştırmaları; Docker'ın okuma, işletme ve yok etme katmanları (yok etme her zaman bir insana sorar) ve `docker shell` (faustian-term'de `docker exec`); terminalden ajan tarayıcısı (`--chat`, kartta "terminalden sürülüyor") ve kullanıcının önizlemesi (`preview …`, uygulama yoksa çıkış 9).

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 2,4 kişi-hafta):
- **CLI-2.3** Cihazlar ve cihaz çalıştırmaları komutları — M, P2; bağlı: CLI-1.19
- **CLI-2.4** Docker komutları ve `docker shell` — M, P2; bağlı: CLI-1.19
- **CLI-2.5** Ajan tarayıcısı ve önizleme komutları — M, P2; bağlı: agent browser (P2-4)

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/11-cli-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Acceptance

- [ ] CLI-2.3: All ~30 device ops are reachable. `device run logs -f` streams. erase/delete ask a person. The live simulator test boots, screenshots and shuts down from the CLI on the Mac runner.
- [ ] CLI-2.4: Read, operate and destroy tiers behave as `docker/ops.js` says (destroy always asks a person). `docker shell` opens an interactive TTY. `docker logs -f` streams. Live Docker test nightly.
- [ ] CLI-2.5: `browser open/read/screenshot --chat` works headless against the hub's Chromium. `preview open` gives 9 without the app and works with it. The card shows "driven from the terminal".
