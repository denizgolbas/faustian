---
id: 5xfp0y
parent: gwwwkc
order: zzw
title: "faustian-server paketi, imzalı kurulum betikleri ve konteyner imajı"
status: todo
flags: [p2, cli, release]
blockedBy: [w8cq5q]
createdBy: agent
draft: true
created: 2026-12-23T23:39:37Z
updated: 2026-12-23T23:39:37Z
rev: 1
size: M
---
Pencere olmadan çalışan paket: `faustian` + `faustiand` + sabit Node. P1'de altı hedef için derlenir ve imzalanır, `install.sh` / `install.ps1` imzayı denetler (iç kullanım); P2'de konteyner imajı ve kapalı betaya açılır (plan/12 §5 ve sahip sorusu).

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 1,6 kişi-hafta):
- **REL-1.13** `faustian-server` paketi ve `install.sh`/`install.ps1` imza denetimiyle — M, P1; bağlı: REL-1.4, CLI-1.11, HUB-05
- **CLI-2.10** Sunucu paketi (`faustian-server`) ve konteyner imajı — M, P2; bağlı: CLI-1.11, S8

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/08-platforms-release-deep.md, plan/11-cli-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Acceptance

- [ ] REL-1.13: The server bundle is built and signed for 6 targets. `curl … install.sh | sh` and `irm … install.ps1 | iex` verify the signature, resume a cut download, and install without root. `faustian daemon run --ephemeral -- true` works after install on fresh VMs.
- [ ] CLI-2.10: A tarball per arch (≤ 45 MB compressed) and a container image. `docker run … faustian daemon run` plus a stub scenario passes in CI. Signed like the app.
