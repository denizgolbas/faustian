---
id: 5xfp0y
parent: gwwwkc
order: zzw
title: "faustian-server paketi, imzalı kurulum betikleri ve konteyner imajı"
status: todo
flags: [p2, cli, release, opus]
blockedBy: [w8cq5q, 6z0rqg, 460n92, nbhdjh, y92dkr]
createdBy: agent
draft: true
created: 2026-12-23T23:39:37Z
updated: 2026-12-24T10:52:21Z
rev: 5
account: claude-ravenboard
effort: high
mode: acceptEdits
model: opus
reviewAccount: claude-altay-ea-claude
reviewModel: fable
size: M
tool: claude
---
Pencere olmadan çalışan paket: `faustian` + `faustiand` + sabit Node. P1'de altı hedef için derlenir ve imzalanır, `install.sh` / `install.ps1` imzayı denetler (iç kullanım); P2'de konteyner imajı ve kapalı betaya açılır (plan/12 §5 ve sahip sorusu).

Alt işler (tur 2 görev tabloları; S ≤ 2 gün, M 3–5 gün, L 1–2 hafta; toplam ≈ 1,6 kişi-hafta):
- **REL-1.13** `faustian-server` paketi ve `install.sh`/`install.ps1` imza denetimiyle — M, P1; bağlı: REL-1.4, CLI-1.11, HUB-05
- **CLI-2.10** Sunucu paketi (`faustian-server`) ve konteyner imajı — M, P2; bağlı: CLI-1.11, S8

Kaynak: plan/12-round2-decisions.md; görevler ve kabul ölçütleri: plan/08-platforms-release-deep.md, plan/11-cli-deep.md ("New project tasks"; ölçütler olduğu gibi alındı, çoğu İngilizce). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: acceptEdits`
- Hesap: `claude-ravenboard` (Altay Gmail)
- Gözden geçiren: `fable` (Fable 5.2) · `claude-altay-ea-claude` (Altay EA Claude); yazandan farklı model ve hesap.
- Kip notu: acceptEdits: düzenlemeler kendiliğinden, komutlar sahibin onayıyla (güvenlik, imza ya da hassas dosya işi).
- İş türü: bağımlı
- Önce bitmesi gerekenler: Kapı G1: iç kullanım tamam (w8cq5q); Güncelleyici: imzalı akış, kanallar, sürdürüle… (6z0rqg); CLI daemon ve hub komutları: başsız kip, servi… (460n92); Deneme S5: uygulama paketinde Node hub ve Rust… (nbhdjh); Deneme S8: imzalı yayın hattı (y92dkr)
- Bunu bekleyenler: deb deposu, Store başvurusu ve v2 yuvaları lis… (4htd99); CLI dağıtımı ve olgunluk: Homebrew, winget, Tü… (5h9ca0); Kapı G2: kapalı beta tamam (dfcm3g); CLI · Ekransız sunucu kabul hattı: Docker'da t… (6nq8bx)
- Dalga: 23 (CLI) · süre: ~1,6 kişi-hafta (insan ölçeği) · **ajan ~36 saat** (aralık 13–91 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] REL-1.13: The server bundle is built and signed for 6 targets. `curl … install.sh | sh` and `irm … install.ps1 | iex` verify the signature, resume a cut download, and install without root. `faustian daemon run --ephemeral -- true` works after install on fresh VMs.
- [ ] CLI-2.10: A tarball per arch (≤ 45 MB compressed) and a container image. `docker run … faustian daemon run` plus a stub scenario passes in CI. Signed like the app.
- [ ] Pencere paketi olmadan yalnız `faustian` + `faustiand`: macOS (pkg/brew), Linux (deb, rpm, tar, `curl … | sh`) ve Windows (`install.ps1`, winget) için ayrı paket; kurulu paket pencere dosyası içermiyor (CI denetimi)
