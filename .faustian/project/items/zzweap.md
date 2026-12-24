---
id: zzweap
parent: sks0er
order: z
title: "faustiand tel katmanı ve gözlem: çerçeveler, şeritler, parçalama, hub doctor"
status: todo
flags: [p1, hub, opus]
blockedBy: [vbcdsh]
createdBy: agent
draft: true
created: 2026-12-23T23:39:37Z
updated: 2026-12-24T07:54:00Z
rev: 2
size: M
---
Çerçeve algılama (ilk bayt `{` ise bugünkü NDJSON), büyük satırları O(n) okuma, öncelik şeritleri (izin kartı büyük gövdenin arkasında beklemez) ve parçalama, istemci başına bayt sınırı; `hub.metrics` ve `faustian doctor` (eski kilit, yanlış şema özeti, eksik yan süreç, çalışan v2 hub'ı).

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 1,3 kişi-hafta):
- **HUB-13** Tel katmanı: çerçeve algılama, imleçli okuyucu, şeritler, parçalama — L, P1; bağlı: HUB-10
- **HUB-39** Gözlem: hub.metrics, faustian hub doctor, yapılandırılmış log — S, P1; bağlı: HUB-12

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/05-agents-terminal-hub-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Model: Opus 5.5 (Claude Code) · efor: high
- Hesap önerisi: Altay EA Claude (yedek: ravenbord). Başlatırken haftalık kotaya bakılır.
- Gözden geçiren: Fable 5.2 (efor: high), ravenbord hesabında; yazandan farklı model ve hesap.
- İş türü: sıralı — hub çekirdek zinciri: Protokol crate'leri ve faustia → **bu iş** → faustiand → Transkript deposu ve sayfalama → Oturum durum makinesi, izin ka
- Önce bitmesi gerekenler: Protokol crate'leri ve faustiand yaşam döngüsü… (vbcdsh)
- Bunu bekleyenler: faustian-term: terminaller hub'da, giriş kartı… (b02v7z); faustiand: oturumlar hub'a taşınır, UI protoko… (b353bx); Sayfalama istemcilerde: telefon, sohbet adası,… (vax89e); Kapı G1: iç kullanım tamam (w8cq5q)
- Dalga: 7 (P1)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md

## Acceptance

- [ ] HUB-13: A 50 MB line is read in O(n); a 5 MB body never delays an `ask` by more than 50 ms; per-client byte caps enforced
- [ ] HUB-39: `hub doctor` finds a stale lock, wrong schema hash, missing sidecar, running v2 hub; metrics list per-client queue bytes
