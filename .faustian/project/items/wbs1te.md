---
id: wbs1te
parent: 37fmyg
order: zy
title: "Deneme: sürdürülebilir güncelleyici, dosya başına delta ve çökme yakalama"
status: todo
flags: [p0, release, opus]
createdBy: agent
draft: true
created: 2026-12-23T23:39:37Z
updated: 2026-12-24T07:54:00Z
rev: 2
size: M
---
Atılacak deneme kodu (ayrı, geçici bir depoda). 8 MB'lık Range parçalarıyla kaldığı yerden süren indirme, her 250 ms'de ilerleme, 30 sn takılma zaman aşımı, Ed25519 imza; dosya başına ikili delta (Zed sürümlerinde tam indirmenin %12–40'ı); süreç dışı minidump ile çökme yakalama.

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 1,9 kişi-hafta):
- **REL-0.4** Sürdürülebilir güncelleyici prototipi: Range parçaları, ilerleme, takılma zaman aşımı, Ed25519 — M, P0
- **REL-0.5** Dosya başına ikili delta (bsdiff türü + zstd): CI üretimi ve istemcide yeniden kurma — M, P0; bağlı: REL-0.4
- **REL-0.6** Çökme yakalama denemesi: süreç dışı minidump, panik, Windows arm64 boşluğu — S, P0

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/08-platforms-release-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Model: Opus 5.5 (Claude Code) · efor: high
- Hesap önerisi: Altay Gmail (yedek: retrocket). Başlatırken haftalık kotaya bakılır.
- Gözden geçiren: Fable 5.2 (efor: high), retrocket hesabında; yazandan farklı model ve hesap.
- İş türü: bağımsız
- Bunu bekleyenler: Hazırla-değiştir kurulumu ve delta güncellemel… (3r3s9w); Güncelleyici: imzalı akış, kanallar, sürdürüle… (6z0rqg); Kapı G0: yapıma geç / geçme (pekyk9); Çökme raporlama (onaylı, temizlenmiş) ve sembo… (xq2je7)
- Dalga: 1 (P0)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md

## Acceptance

- [ ] REL-0.4: Against GitHub's asset host: kill the network at 50% and resume with ≤ 8 MB lost. `tc`/`pfctl` throttled to 1 Mbit/s shows progress within 1 s and updates at least every 250 ms. A 30 s stall triggers a retry. A feed with a bad signature is refused. Notes in the bench folder.
- [ ] REL-0.5: A Rust crate (`qbsdiff` or `bidiff`, licence checked) reproduces the bench: ≤ 15% for the Zed hotfix pair and ≤ 45% for the weekly pair. The delta applies into a staging tree and every file's sha256 matches. On macOS, a signed app rebuilt from a delta passes `codesign --verify` and `spctl`.
- [ ] REL-0.6: Panic, segfault and hang are each captured on 3 OSes (plus Windows arm64 with the fallback). The report is scrubbed (a test home path never appears). A Sentry test project symbolicates the trace.
