---
id: vbcdsh
parent: sks0er
order: "y"
title: "Protokol crate'leri ve faustiand yaşam döngüsü: faustian-proto, faustian-link, tek kopya"
status: todo
flags: [p1, hub, cli, fable]
blockedBy: [vs799w, nbhdjh, nf7db4]
createdBy: agent
draft: true
created: 2026-12-23T23:39:37Z
updated: 2026-12-24T07:58:44Z
rev: 3
size: L
---
Zarf, hata kodları, NDJSON ve çerçeveli codec (`faustian-proto`); uygulama, CLI, MCP ve röle için ortak istemci (`faustian-link`; 05'te `faustian-hub-client` adıyla geçiyor): bağlan, gerekirse hub'ı başlat, çağır, abone ol, kopunca kaldığı yerden sürdür. Unix soketi, Windows borusu ve `ssh … dial-stdio` üzerinden. faustiand yaşam döngüsü de burada (tek kopya kilidi, `hub.json`, boşta kapanma, log döndürme), çünkü istemcinin "gerekirse başlat" kuralı ona dayanır.

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 3,2 kişi-hafta):
- **HUB-10** faustian-proto crate'i: zarf, hata kodları, NDJSON ve çerçeveli codec — M, P1; bağlı: HUB-06
- **HUB-11** faustian-hub-client: bağlan, ensure_running, call, abonelik, resume — M, P1; bağlı: HUB-10, HUB-12
- **HUB-12** faustiand yaşam döngüsü: kilit, hub.json, boşta kapanma, log döndürme — M, P1; bağlı: HUB-05
- **CLI-1.1** `faustian-proto` ve `faustian-link` crate'leri (unix, boru, ssh) — M, P1; bağlı: CLI-0.2, CLI-0.5

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/05-agents-terminal-hub-deep.md, plan/11-cli-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Model: Fable 5.2 (Claude Code) · efor: high
- Hesap önerisi: Altay EA Claude (yedek: ravenbord). Başlatırken haftalık kotaya bakılır.
- Gözden geçiren: Opus 5.5 (efor: high), ravenbord hesabında; yazandan farklı model ve hesap.
- İş türü: sıralı — hub çekirdek zinciri: **bu iş** → faustiand tel katmanı ve gözle → faustiand → Transkript deposu ve sayfalama → Oturum durum makinesi, izin ka
- Önce bitmesi gerekenler: Deneme: sohbet sayfalama prototipi ve tek prot… (vs799w); Deneme S5: uygulama paketinde Node hub ve Rust… (nbhdjh); CLI denemeleri: Rust istemci, v2 altın derlemi… (nf7db4)
- Bunu bekleyenler: CLI v2 eşliği I: okuma, follow, gönderme/bekle… (b5s5ej); CLI çekirdeği: komut ağacı, çıktı katmanı, çık… (egt6g1); Ses · faustian-voice istemcisi: voice rolü, ye… (et1qss); Ortak faustian-mcp (Rust) ve tek ikili: `faust… (g19yb1) ve 5 madde daha
- Dalga: 6 (P1)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md

## Acceptance

- [ ] HUB-10: Round-trip tests for every message; fuzz targets for both codecs run 60 s in CI with no crash; NDJSON v2 Link hello is accepted
- [ ] HUB-11: Integration test against a real faustiand: start on demand, call, subscribe, drop the socket, resume with no lost delta
- [ ] HUB-12: Idle policy table tested with fake clock; log rotates at 10 MB × 3; `faustian hub status --json` shows state
- [ ] CLI-1.1: `Link::connect/call/subscribe/follow` work over the Unix socket, named pipe and `ssh … dial-stdio`. Reconnect with seq resume. Unit and integration tests pass against the Node hub on 3 OSes.
