---
id: b5s5ej
parent: gwwwkc
order: w
title: "CLI v2 eşliği I: okuma, follow, gönderme/bekleme ve sohbet seçenekleri"
status: todo
flags: [p1, cli]
createdBy: agent
draft: true
created: 2026-12-23T23:39:37Z
updated: 2026-12-24T10:01:40Z
rev: 4
account: claude-ravenboard
effort: medium
mode: plan
model: opus
size: L
tool: claude
---
v2'nin en çok kullanılan komutları Rust'ta: status, chat list/show, follow (seq ile sürdürme), send/start/stop/wait, `--on-permission`, mode/model/effort/auto-approve. 05'in "Rust CLI v2 eşliği" işi burada birleşti (aynı iş).

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 3,2 kişi-hafta):
- **CLI-1.4** Okuma komutları: status, chat list/show, perm list, account list, project list — S, P1; bağlı: CLI-1.3
- **CLI-1.5** `chat follow` akışı: seq ile sürdürme, yeniden bağlanma — M, P1; bağlı: CLI-1.4, P1-4
- **CLI-1.6** Yönlendirme: chat send/start/stop/wait, `--wait`, `--on-permission` — M, P1; bağlı: CLI-1.5
- **CLI-1.8** Sohbet seçenekleri: mode/model/effort/auto-approve ve onaylar — S, P1; bağlı: CLI-1.4
- **HUB-35** Rust faustian CLI: v2 komutlarıyla eşlik, JSON v1, çıkış kodları — L, P1; bağlı: HUB-11

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/11-cli-deep.md, plan/05-agents-terminal-hub-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

Tur 3'te bölündü: alt işlerin her biri ayrı bir alt madde oldu (5 madde), böylece kritik yolda paralel yürüyebilirler.

## Atama

- Kapsayıcı: kendi işi yok, 5 alt madde ayrı ayrı atandı.
- Planlayıcı alanları: `tool: claude`, `model: opus` (Opus 5.5), `effort: medium`, `mode: plan`, `account: claude-ravenboard` (Altay Gmail). Yalnız alt madde eklemek için.

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] Bütün alt maddeler kabul edildi; üst maddenin kendi işi yok
