---
id: b5s5ej
parent: gwwwkc
order: w
title: "CLI v2 eşliği I: okuma, follow, gönderme/bekleme ve sohbet seçenekleri"
status: todo
flags: [p1, cli, sonnet]
blockedBy: [egt6g1, b353bx, vbcdsh, pekyk9]
createdBy: agent
draft: true
created: 2026-12-23T23:39:37Z
updated: 2026-12-24T07:54:00Z
rev: 2
size: L
---
v2'nin en çok kullanılan komutları Rust'ta: status, chat list/show, follow (seq ile sürdürme), send/start/stop/wait, `--on-permission`, mode/model/effort/auto-approve. 05'in "Rust CLI v2 eşliği" işi burada birleşti (aynı iş).

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 3,2 kişi-hafta):
- **CLI-1.4** Okuma komutları: status, chat list/show, perm list, account list, project list — S, P1; bağlı: CLI-1.3
- **CLI-1.5** `chat follow` akışı: seq ile sürdürme, yeniden bağlanma — M, P1; bağlı: CLI-1.4, P1-4
- **CLI-1.6** Yönlendirme: chat send/start/stop/wait, `--wait`, `--on-permission` — M, P1; bağlı: CLI-1.5
- **CLI-1.8** Sohbet seçenekleri: mode/model/effort/auto-approve ve onaylar — S, P1; bağlı: CLI-1.4
- **HUB-35** Rust faustian CLI: v2 komutlarıyla eşlik, JSON v1, çıkış kodları — L, P1; bağlı: HUB-11

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/11-cli-deep.md, plan/05-agents-terminal-hub-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Model: Sonnet 5.5 (Claude Code) · efor: high
- Hesap önerisi: Altay EA Claude (yedek: ravenbord). Başlatırken haftalık kotaya bakılır.
- Gözden geçiren: Opus 5.5 (efor: high), ravenbord hesabında; yazandan farklı model ve hesap.
- İş türü: sıralı — CLI çekirdek zinciri: CLI çekirdeği → **bu iş** → CLI v2 eşliği II → CLI yönetim komutları
- Önce bitmesi gerekenler: CLI çekirdeği: komut ağacı, çıktı katmanı, çık… (egt6g1); faustiand: oturumlar hub'a taşınır, UI protoko… (b353bx); Protokol crate'leri ve faustiand yaşam döngüsü… (vbcdsh); Kapı G0: yapıma geç / geçme (pekyk9)
- Bunu bekleyenler: CLI daemon ve hub komutları: başsız kip, servi… (460n92); CLI güvencesi: v2 sözleşme takımı, başsız işle… (ap8j9e); CLI yönetim komutları: hesaplar ve kullanım, a… (gw19d6); Kapı G1: iç kullanım tamam (w8cq5q); CLI v2 eşliği II: izin kartları, işler ve bilg… (zzn1p8)
- Dalga: 9 (CLI)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md

## Acceptance

- [ ] CLI-1.4: The v2 compat corpus passes for these commands. Read commands never start the hub (exit 3).
- [ ] CLI-1.5: Port of v2's `Printer`: no item missed or printed twice while the app and a fake phone watch. Killing and restarting the hub mid-stream resumes with `[reconnected]`. A 5,000-item chat streams with bounded memory (≤ 20 MB RSS).
- [ ] CLI-1.6: v2 `cli.test.js` send/start cases pass. `--on-permission reject` rejects every card. Ctrl+C → 130 with messageId, and `chat wait --message` resumes. No window is needed.
- [ ] CLI-1.8: Typing the nickname is required on a TTY and `--yes` in scripts. An agent caller is refused (exit 5). v2 cases pass.
- [ ] HUB-35: `cli.test.js` passes against the Rust binary; `cli/schema.json` v1 shapes unchanged
