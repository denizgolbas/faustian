---
id: zzweap
parent: sks0er
order: z
title: "faustiand tel katmanı ve gözlem: çerçeveler, şeritler, parçalama, hub doctor"
status: toReview
owner: agent Opus 5.5 (zzweap)
flags: [p1, hub, opus]
blockedBy: [s0dggk, vymb19]
createdBy: agent
created: 2026-12-23T23:39:37Z
updated: 2026-12-25T17:26:17Z
rev: 8
pr: https://github.com/denizgolbas/faustian/pull/179
account: claude-altay-ea-claude
effort: high
mode: auto
model: opus
reviewAccount: claude-ravenbord
reviewModel: fable
size: M
tool: claude
---
Çerçeve algılama (ilk bayt `{` ise bugünkü NDJSON), büyük satırları O(n) okuma, öncelik şeritleri (izin kartı büyük gövdenin arkasında beklemez) ve parçalama, istemci başına bayt sınırı; `hub.metrics` ve `faustian doctor` (eski kilit, yanlış şema özeti, eksik yan süreç, çalışan v2 hub'ı).

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 1,3 kişi-hafta):
- **HUB-13** Tel katmanı: çerçeve algılama, imleçli okuyucu, şeritler, parçalama — L, P1; bağlı: HUB-10
- **HUB-39** Gözlem: hub.metrics, faustian hub doctor, yapılandırılmış log — S, P1; bağlı: HUB-12

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/05-agents-terminal-hub-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude)
- Gözden geçiren: `fable` (Fable 5.2) · `claude-ravenbord` (ravenbord); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: sıralı — hub çekirdek zinciri
- Önce bitmesi gerekenler: faustian-proto crate'i: zarf, hata kodları, ND… (s0dggk); faustiand yaşam döngüsü: kilit, hub.json, boşt… (vymb19)
- Bunu bekleyenler: faustian-term üretim: term.* işlemleri, ikili … (fpbz85); Oturumları hub'a taşı (session.js, acp.js, age… (srgfc4); Sayfalama istemcilerde: telefon, sohbet adası,… (vax89e); Kapı G1: iç kullanım tamam (w8cq5q); Rust hub iskeleti ve paralel port (`hub-*` cra… (2mwct1)
- Dalga: 12 (P1) · süre: ~1,9 kişi-hafta (insan ölçeği) · **ajan ~56 saat** (aralık 19–140 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] HUB-13: A 50 MB line is read in O(n); a 5 MB body never delays an `ask` by more than 50 ms; per-client byte caps enforced
- [ ] HUB-39: `hub doctor` finds a stale lock, wrong schema hash, missing sidecar, running v2 hub; metrics list per-client queue bytes
