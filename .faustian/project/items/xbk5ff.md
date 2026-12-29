---
id: xbk5ff
parent: 37fmyg
order: zz
title: v2 koruma sürümü V2G (ilk açık v3 derlemesinden önce yayında)
status: accepted
flags: [p0, release, sonnet]
owner: agent Fırtına Murat
pr: "https://github.com/denizgolbas/faustian/pull/135, https://github.com/denizgolbas/faustian/pull/136"
createdBy: agent
created: 2026-12-23T20:59:13Z
updated: 2026-12-29T15:03:05Z
rev: 11
account: claude-altay-ea-claude
effort: high
mode: acceptEdits
model: sonnet
reviewAccount: claude-retrocket
reviewModel: opus
size: L
tool: claude
---
Küçük bir 2.x sürümü (v2 işi; G0'ı beklemez, P0 sırasında yapılabilir): güncelleyici ana sürüm atlamaz, owner.json'a uyar, dışa aktarma kancası, iş sahipliği, v2 güncelleyicisinde ilerleme ve kaldığı yerden sürme (sahibin 11 sessiz dakikası). Bu olmadan ilk v3 ön sürümü bütün v2 beta kullanıcılarına gider. G1'den önce yayında olmalı.

Kaynak: plan/00-master-plan.md §5 P1 madde 9 (Türkçesi: plan/00-ana-plan-tr.md); ayrıntı: plan/08-platforms-release.md §3. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

Tur 2'de bu maddeye katılan alt işler (toplam ≈ 2,8 kişi-hafta; kabul ölçütleri aşağıda, görev tablolarından olduğu gibi):
- **V2G-1** v2: v3 için dışa aktarma kancası (`faustian.exportForV3`, Link op) — S, P0
- **V2G-2** v2: `owner.json`'a uy, v3 hub'ını asla değiştirme — S, P0
- **V2G-3** v2: ana sürüm atlamama ve geniş hesap kökleri — S, P0
- **V2G-4** v2: iş sahipliği (`jobs/owners.json`, kilit, `*.v3.json` ayrılmış adlar) — M, P0
- **V2G-5** v2: güncelleyicide ilerleme, sürdürme ve takılma zaman aşımı — S, P0
- **MIG-0.1** v2 dosya envanteri makine biçimi (`migrate/v2-files.toml`) ve v2 biçimli ev üretici — M, P0; bağlı: T-0.9

Kaynak (tur 2): plan/12-round2-decisions.md; plan/08-platforms-release-deep.md.

## Atama

- Araç ve model: `tool: claude` · `model: sonnet` (Sonnet 5.5) · `effort: high` · `mode: acceptEdits`
- Hesap: `claude-ravenboard` (Altay Gmail)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-retrocket` (retrocket); yazandan farklı model ve hesap.
- Kip notu: acceptEdits: düzenlemeler kendiliğinden, komutlar sahibin onayıyla (güvenlik, imza ya da hassas dosya işi).
- İş türü: bağımlı
- Önce bitmesi gerekenler: Test T-0.9: "her v2 özelliği hâlâ çalışıyor" l… (73tcpn)
- Bunu bekleyenler: Faustian Preview kimliği ve içe aktarıcı (057pss); Taşıma güvencesi: iş taşıma, ek-yalnız kural d… (f49pby); Taşıma: VS Code durumu ve ayarları, Store ayar… (nxx60h); Kapı G1: iç kullanım tamam (w8cq5q)
- Dalga: 2 (P0) · süre: ~3,2 kişi-hafta (insan ölçeği) · **ajan ~63 saat** (aralık 23–156 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] V2G yayında ve 14 gün içinde etkin v2 kurulumlarının ≥ %80'i almış (güncelleme sayacı)
- [x] v2 hub'ı bir v3 hub'ını durdurmuyor (test)
- [x] V2G-1: The command writes `~/.faustian/export/<ts>/` with every Faustian-owned file after flushing `open-chats.json`. The tunnel token is written only after consent. v2 tests are green.
- [x] V2G-2: With `owner.json` (`app: faustian3`) and the lock held, a v2 window never sends `quit`/`off` and shows the "managed by Faustian 3" notice with "Roll back". Tested with a fake protocol-4 hub.
- [x] V2G-3: `newerRelease` skips other majors unless the cutover marker is present (unit tests with a `3.0.0-beta.1` in the list). Sign-in and removal accept `~/.faustian-preview/accounts/`.
- [x] V2G-4: v2 skips jobs owned by Preview. The lock is respected and recovered after 30 s if stale. `*.v3.json` is never read as a job. The run-once test (with a fake second scheduler) passes for 7 simulated days.
- [x] V2G-5: `macupdate.js`/`winupdate.js` stream to `.part`, show percent, MB and rate in the notice from the first second, and resume with `Range` after a cut (5 retries). Stall timeout 30 s. A throttled test (1 Mbit/s) shows progress.
- [x] MIG-0.1: Every row of §2.3–2.5 is in the TOML with path pattern, format, strictness and action. A generator builds a v2-shaped home from v2's test fixtures. A test fails on any file it creates that has no row.

29 Aralık, #1205 (ba55e2ca): testing/v2-guard/real-hub-test.js gerçek faustiand'ı geçici HOME'da v2'nin soketinde çalıştırıyor; v2 sürümü pin.json'da sabit (2d752b89, dosya SHA-256'larıyla). owner.json yokken v2 hub.js "another hub is running" deyip 0 ile çekiliyor, pencere V3_OWNS'u duyup quit/off göndermiyor; owner.json app:faustian3 iken pencere "managed by Faustian 3" diyor, sokete ve veri klasörüne hiçbir şey yazmıyor. Her adımdan sonra v3 hub'ı aynı süreç ve whoami'ye cevap veriyor. owner_file.rs: hub ne çalışırken ne kapanınca owner.json yazmıyor; owner.json yalnız faustian-migrate'te (MIG-1.10). Kırmızı kanıt: v2 penceresine boyun eğen hub 10 kontrolde, owner.json yazan kilit owner_file.rs:41 ve :76'da düştü. Sınır: yalnız Linux (ubuntu-24.04); Windows pipe adı ve FAUSTIAN_HOME ölçülmedi, sonraki iş.
