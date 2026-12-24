---
id: f49pby
parent: sks0er
order: zzzzz
title: "Taşıma güvencesi: iş taşıma, ek-yalnız kural denetimi, migrate komutları, devir provası iskeleti"
status: todo
flags: [p1, release, cli, sonnet]
blockedBy: [057pss, egt6g1, 3r3s9w, xbk5ff]
createdBy: agent
draft: true
created: 2026-12-23T23:39:37Z
updated: 2026-12-24T07:54:00Z
rev: 2
size: L
---
İşler iki zamanlayıcı arasında kilitle taşınır ve her biri tam bir kez çalışır; v3'ün yazdığı dosyalar v2'nin kendi okuyucularıyla denetlenir (ek-yalnız kural); `faustian migrate plan|import|status|adopt|rollback` ve `job move`; sahte v2 kurulumuyla devir ve geri dönüş iskeleti.

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 2,7 kişi-hafta):
- **MIG-1.7** İş taşıma (`job move`) ve iki zamanlayıcıyla bir kez çalışma testi — M, P1; bağlı: V2G-4, MIG-1.1
- **MIG-1.8** Ek-yalnız kural denetimi: v2 okuyucularıyla gidiş-dönüş testleri — M, P1; bağlı: MIG-1.2
- **MIG-1.9** `faustian migrate plan|import|status` ve `job move` komutları, JSON şeması — S, P1; bağlı: MIG-1.1, CLI-1.3
- **MIG-1.10** Devir provası iskeleti: `migrate adopt` ve `migrate rollback` (sahte v2 kurulumuyla) — M, P1; bağlı: MIG-1.8, REL-1.7

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/08-platforms-release-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Model: Sonnet 5.5 (Claude Code) · efor: high
- Hesap önerisi: Altay EA Claude (yedek: ravenbord). Başlatırken haftalık kotaya bakılır.
- Gözden geçiren: Opus 5.5 (efor: high), ravenbord hesabında; yazandan farklı model ve hesap.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Faustian Preview kimliği ve içe aktarıcı (057pss); CLI çekirdeği: komut ağacı, çıktı katmanı, çık… (egt6g1); Hazırla-değiştir kurulumu ve delta güncellemel… (3r3s9w); v2 koruma sürümü V2G (ilk açık v3 derlemesinde… (xbk5ff)
- Bunu bekleyenler: Kapı G1: iç kullanım tamam (w8cq5q)
- Dalga: 14 (P1)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md

## Acceptance

- [ ] MIG-1.7: `faustian-preview job move` and "Move back" work with the lock. Fake-clock test: both hubs over 7 simulated days with moves in the middle; every occurrence runs exactly once. A move during a run exits 11.
- [ ] MIG-1.8: A CI job runs v2's own readers (accounts, jobs validator, workitems parser, backup restore, devices runs) on files written by v3. All parse; strict files are untouched; sidecars are ignored. Runs on every PR that touches `faustian-migrate` or the hub's file writers.
- [ ] MIG-1.9: Commands as §4.4 with golden tests, the JSONL progress shape in `schema/cli-output.v1.json`, and the exit codes listed. Headless on 3 OSes.
- [ ] MIG-1.10: On a VM with a v2-shaped home and v2's app: adopt takes the slots in order and writes `owner.json`. Rollback restores exactly the three rewritten files and the slots; v2 then starts, keeps its pairings and runs a job once. (The full rehearsal is a P3 gate item.)
