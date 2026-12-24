---
id: vbcdsh
parent: sks0er
order: "y"
title: "Protokol crate'leri ve faustiand yaşam döngüsü: faustian-proto, faustian-link, tek kopya"
status: todo
flags: [p1, hub, cli]
createdBy: agent
draft: true
created: 2026-12-23T23:39:37Z
updated: 2026-12-24T10:01:40Z
rev: 5
account: claude-altay-ea-claude
effort: medium
mode: plan
model: opus
size: L
tool: claude
---
Zarf, hata kodları, NDJSON ve çerçeveli codec (`faustian-proto`); uygulama, CLI, MCP ve röle için ortak istemci (`faustian-link`; 05'te `faustian-hub-client` adıyla geçiyor): bağlan, gerekirse hub'ı başlat, çağır, abone ol, kopunca kaldığı yerden sürdür. Unix soketi, Windows borusu ve `ssh … dial-stdio` üzerinden. faustiand yaşam döngüsü de burada (tek kopya kilidi, `hub.json`, boşta kapanma, log döndürme), çünkü istemcinin "gerekirse başlat" kuralı ona dayanır.

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 3,2 kişi-hafta):
- **HUB-10** faustian-proto crate'i: zarf, hata kodları, NDJSON ve çerçeveli codec — M, P1; bağlı: HUB-06
- **HUB-11** faustian-hub-client: bağlan, ensure_running, call, abonelik, resume — M, P1; bağlı: HUB-10, HUB-12
- **HUB-12** faustiand yaşam döngüsü: kilit, hub.json, boşta kapanma, log döndürme — M, P1; bağlı: HUB-05
- **CLI-1.1** `faustian-proto` ve `faustian-link` crate'leri (unix, boru, ssh) — M, P1; bağlı: CLI-0.2, CLI-0.5

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/05-agents-terminal-hub-deep.md, plan/11-cli-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

Tur 3'te bölündü: alt işlerin her biri ayrı bir alt madde oldu (4 madde), böylece kritik yolda paralel yürüyebilirler.

## Atama

- Kapsayıcı: kendi işi yok, 4 alt madde ayrı ayrı atandı.
- Planlayıcı alanları: `tool: claude`, `model: opus` (Opus 5.5), `effort: medium`, `mode: plan`, `account: claude-altay-ea-claude` (Altay EA Claude). Yalnız alt madde eklemek için.

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] Bütün alt maddeler kabul edildi; üst maddenin kendi işi yok
