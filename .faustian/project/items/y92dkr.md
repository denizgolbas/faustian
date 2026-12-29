---
id: y92dkr
parent: 37fmyg
order: qq
title: "Deneme S8: imzalı yayın hattı"
status: done
pr: https://github.com/denizgolbas/faustian/pull/118
owner: agent Sonnet 5.5 (devralan)
flags: [p0, release, opus]
createdBy: agent
created: 2026-12-23T20:59:13Z
updated: 2026-12-29T14:10:42Z
rev: 15
account: claude-altay-ea-claude
effort: high
mode: acceptEdits
model: opus
reviewAccount: claude-retrocket
reviewModel: fable
size: M
tool: claude
---
Atılacak deneme kodu (ayrı, geçici bir depoda). CI altı hedef için imzalı (macOS noter onaylı) bir merhaba-dünya üretir; MSIX WACK testinden geçer; classic snap yalnız CI'da derlenip kurulur (P4'e kadar yayımlanmaz, plan/12 §5); Ed25519 imzalı güncelleyici takası.

Kaynak: plan/00-master-plan.md §5 P0, S8 (Türkçesi: plan/00-ana-plan-tr.md); ayrıntı: plan/08-platforms-release.md. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

Tur 2'de bu maddeye katılan alt işler (toplam ≈ 2,1 kişi-hafta; kabul ölçütleri aşağıda, görev tablolarından olduğu gibi):
- **REL-0.1** Altı hedefli merhaba-dünya sürüm hattı: release/mac/finalize iş akışları, hedef başına yayın — L, P0; bağlı: S8
- **REL-0.2** Linux'ta rcodesign ile imzala, noterleştir, zımbala — S, P0; bağlı: REL-0.1
- **REL-0.7** Rust sürüm derleme sürelerini havuz başına ölç (soğuk/ılık) — S, P0; bağlı: REL-0.1

Kaynak (tur 2): plan/12-round2-decisions.md; plan/08-platforms-release-deep.md.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: acceptEdits`
- Hesap: `claude-ravenboard` (Altay Gmail)
- Gözden geçiren: `fable` (Fable 5.2) · `claude-retrocket` (retrocket); yazandan farklı model ve hesap.
- Kip notu: acceptEdits: düzenlemeler kendiliğinden, komutlar sahibin onayıyla (güvenlik, imza ya da hassas dosya işi).
- İş türü: bağımsız
- Bunu bekleyenler: CLI uygulamayı açma, kabuk tamamlama, man sayf… (3j15ct); faustian-server paketi, imzalı kurulum betikle… (5xfp0y); Üretim sürüm hattı: hedef başına yayın, üç Mac… (gehhva); Kapı G0: yapıma geç / geçme (pekyk9)
- Dalga: 1 (P0) · süre: ~2,3 kişi-hafta (insan ölçeği) · **ajan ~63 saat** (aralık 22–156 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] Altı yapıt temiz makinelerde kuruluyor ve açılıyor (kanıt depoda yok: eski özel depodaki koşu numaralarına dayanıyor; RAPOR §3.1/§7)
- [x] MSIX WACK testini geçti
- [x] Sürüm derleme süresi ölçüldü
- [x] T-0.7: her paket için kurulum duman testi betiği ve WACK çalıştırması var
- [ ] REL-0.1: A GPUI + web view hello-world tag builds 6 targets. Linux and Windows go live in the test feed without waiting for Mac. 3 Mac pools run; exactly one uploads (claim test: start all 3 at once, 10 times). A stale claim is recovered. The run summary shows each pool's queue and run times.
- [ ] REL-0.2: An unsigned hello-world `.app` from a Mac job is signed, notarized and stapled on `ubuntu-latest` with our p12 and API key. On a clean Mac, `spctl --assess` passes and the app opens with no warning. Times recorded.
- [ ] REL-0.7: Cold and warm release-build times for each of the 6 targets and 3 Mac pools, recorded in this file's §3.3. Queue times from 10 tag runs.

29 Aralık, sahip: Apple imzalama hazır. Depoda gerçek sırlar var (MACOS_CERT_P12_BASE64, MACOS_CERT_PASSWORD, APPLE_NOTARY_KEY_ID, APPLE_NOTARY_ISSUER_ID, APPLE_NOTARY_KEY_P8_BASE64; 19 Aralık). S8 deneme iş akışları bilerek başka adlar okuyordu. Koordinatör kararı (sahip 'diğer şeyleri sen yap'): REL-0.2 bu sırlarla, yalnız elle başlatılan (workflow_dispatch) bir koşuda, v3 dalından, imzasız hello-world üzerinde kanıtlanacak; PR koşularına sır verilmez.
