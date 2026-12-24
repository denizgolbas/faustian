---
id: gehhva
parent: sks0er
order: zzzz
title: "Üretim sürüm hattı: hedef başına yayın, üç Mac havuzu, imzalama ve noter"
status: todo
flags: [p1, release, opus]
blockedBy: [580fxe, y92dkr]
createdBy: agent
draft: true
created: 2026-12-23T23:39:37Z
updated: 2026-12-24T07:54:00Z
rev: 2
size: L
---
Her platform güncelleme akışına kendi başına çıkar (Mac kuyruğu Linux ve Windows'u bekletmez); macOS üç havuzda (barındırılan arm64, barındırılan Intel, kendi Mac'imiz) aynı anda derlenir, ilk biten yükler; Mac yoksa imzalama ve noter Linux'ta rcodesign ile.

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 2,6 kişi-hafta):
- **REL-1.1** Üretim sürüm hattı: ortamlar, sccache, taslak sürüm, hedef başına yayın — L, P1; bağlı: REL-0.1, REL-0.7
- **REL-1.2** Kendi barındırılan sürüm Mac'i: kurulum, etiket, güvenlik kuralları — S, P1; bağlı: Q1 answered
- **REL-1.3** macOS imzalama ve noterleştirme: yetki dosyaları, DMG, çevrimdışı hata yolu — M, P1; bağlı: REL-1.1

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/08-platforms-release-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Model: Opus 5.5 (Claude Code) · efor: high
- Hesap önerisi: Altay Gmail (yedek: retrocket). Başlatırken haftalık kotaya bakılır.
- Gözden geçiren: Fable 5.2 (efor: high), retrocket hesabında; yazandan farklı model ve hesap.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Sahibin ★ kararları (580fxe); Deneme S8: imzalı yayın hattı (y92dkr)
- Bunu bekleyenler: Kapı G1: iç kullanım tamam (w8cq5q); Çökme raporlama (onaylı, temizlenmiş) ve sembo… (xq2je7); Preview paketleri ve sürüm duman testleri: Lin… (z3gr7n)
- Dalga: 6 (P1)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md

## Acceptance

- [ ] REL-1.1: Preview tags publish all 6 targets. The `mac-signing`, `feed`, `store` and `apt` environments exist, with the reviewer rule for stable. A tag goes live on Linux/Windows within 40 min warm. Re-running any job is idempotent.
- [ ] REL-1.2: The runner serves only tag builds of the v3 repo (fork PRs refused in config). It auto-updates and is monitored. One tag run is won by the self pool while the hosted pools are blocked on purpose.
- [ ] REL-1.3: The app, `faustiand`, CLI and term each carry exactly their §3.5 entitlements (checked by `codesign -d --entitlements`). DMG and zip are notarized and stapled. A notary outage (simulated) retries 3 times and does not block Linux/Windows.
