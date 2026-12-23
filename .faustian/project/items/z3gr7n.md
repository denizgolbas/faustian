---
id: z3gr7n
parent: sks0er
order: zzzzw
title: "Preview paketleri ve sürüm duman testleri: Linux tar, MSIX, altı hedef"
status: todo
flags: [p1, release]
blockedBy: [gehhva, 3r3s9w]
createdBy: agent
draft: true
created: 2026-12-23T23:39:37Z
updated: 2026-12-23T23:39:37Z
rev: 1
size: M
---
Linux tar.gz ve `install.sh` (sürüm klasörleri, `current` bağlantısı, `.desktop`, URL şeması; Preview'da snap yok, plan/12 §5); S9 sonucuna göre MSIX Preview paketi, takma ad doğrudan Rust CLI'ye; her hedefte kur → başlat → CLI → önceki sürümden güncelle → kaldır duman testi.

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 1,9 kişi-hafta):
- **REL-1.11** Linux tar.gz ve install.sh: sürüm klasörleri, `current`, `.desktop`, URL şeması — S, P1; bağlı: REL-1.1
- **REL-1.12** MSIX Preview paketi CI'da: S9 sonucuna göre manifest, takma ad doğrudan Rust CLI — M, P1; bağlı: REL-0.3, REL-0.8
- **REL-1.14** Sürüm duman testleri: kur, başlat, CLI, önceki sürümden güncelle, kaldır — M, P1; bağlı: REL-1.7, REL-1.12

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/08-platforms-release-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Acceptance

- [ ] REL-1.11: On fresh Ubuntu 22.04/24.04 and Fedora VMs: install, `faustian-preview://` links open the app, update swaps `current`, uninstall removes everything except `P`. Missing WebKitGTK prints the exact install line.
- [ ] REL-1.12: The chosen manifest (A/B/C) builds for x64 and arm64 and is bundled. WACK passes. Install with a throwaway cert. The `faustian-preview` alias runs the Rust CLI with the right exit codes. The jobs alarm through the alias survives an MSIX update.
- [ ] REL-1.14: Each of the 6 targets plus MSIX runs `dist/smoke/<os>.sh` in finalize. A failing smoke test blocks that target's feed entry. The update-from-previous step uses a local feed.
