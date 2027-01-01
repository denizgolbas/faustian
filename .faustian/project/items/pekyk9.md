---
id: pekyk9
parent: 37fmyg
order: yb
title: "Kapı G0: yapıma geç / geçme"
status: running
flags: [fable]
blockedBy: [gnqk3g, esk68f, 4q2zwf, a155pd, wqeph2, gqmexy, 6gk242, zw4cd2, vpqs1k, c82jnn, nf7db4, a2nmkz, 1p6q73, jb9f44, j42x8a, z68jk3, wsy7bt, h5mf9j, y78ybh, 8vqsp0, d264ax]
createdBy: agent
created: 2026-12-23T20:59:13Z
updated: 2027-01-01T21:40:00Z
rev: 16
account: claude-altay-ea-claude
effort: high
mode: plan
model: fable
reviewAccount: claude-ravenbord
reviewModel: opus
size: S
tool: claude
---
Sahibin imzaladığı karar noktası. "Hayır" ise: GPUI S1/S2'de kötü kalırsa Tauri v2'ye geçilir ve Kod web editörü olarak yeniden planlanır; sahip GPL isterse Zed çatallama seçeneği yeniden açılır.

Kaynak: plan/00-master-plan.md §5 P0, Gate G0 (Türkçesi: plan/00-ana-plan-tr.md). Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

## Atama

- Araç ve model: `tool: claude` · `model: fable` (Fable 5.2) · `effort: high` · `mode: plan`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude)
- Gözden geçiren: `opus` (Opus 5.5) · `claude-ravenbord` (ravenbord); yazandan farklı model ve hesap.
- Kip notu: plan: yalnız okur ve rapor yazar, dosya değiştirmez.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Sahibin ★ kararları (580fxe); GPUI sürümünü sabitle; 6 hedefte merhaba pence… (gnqk3g); macOS ada barındırıcısı (WKWebView, özel şema,… (esk68f); Windows ada barındırıcısı (WebView2) (4q2zwf) ve 39 madde daha
- Bunu bekleyenler: CLI uygulamayı açma, kabuk tamamlama, man sayf… (3j15ct); CLI daemon ve hub komutları: başsız kip, servi… (460n92); CLI güvencesi: v2 sözleşme takımı, başsız işle… (ap8j9e); CLI çekirdeği: komut ağacı, çıktı katmanı, çık… (egt6g1) ve 12 madde daha
- Dalga: 10 (P0) · süre: ~0,2 kişi-hafta (insan ölçeği) · **ajan ~2 saat** (aralık 2–2 sa; plan/15 Tur 3b) · **kritik yolda**
- Kapı: ajan kanıt raporunu hazırlar; geç / geçme kararı yalnız sahibindir.

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [ ] S1, S4, S5, S8 ve S12 bütün hedeflerde geçti
- [x] S3 (ortak web görünümü) B14'ün altında ya da yakınında
- [ ] S2 için yazılı yanıt var ve sahip kabul etti
- [x] MSIX WACK testini geçti; breakaway yanıtı belli
- [ ] Sürüm derleme süresi ölçüldü
- [x] ★ soruların hepsi yanıtlandı
- [ ] Plan, deneme sayılarıyla yeniden tahmin edildi (09: ~55 kişi-ay, 3 kişiyle 18–20 ay)

29 Aralık: ★ kararları kapandı (580fxe). S10 bitti (tfpc7q, plan/p0/s10-simulator-dokusu.md). Sahip, kendisinden beklenen onayları koordinatöre bıraktı; P0 taslakları taslaktan çıktı. Sahipte kalan tek iş: MSIX için Partner Center (hesap gerektirir).

29 Aralık P0 kapanış denetimi (g19yb1): kutu 4 (MSIX WACK ve breakaway) karşılandı, koşu 51892268435, plan/p0/s9.

29 Aralık B14 dökümü (c98tv5, koşu 52475943191, macOS Intel ve arm64): ada başına web içerik süreci boş sayfada 7–13 MB, 4 öğelik sohbette 16–27 MB, 300 öğelik sohbette 41–54 MB. Fazlanın büyük kısmı sayfamızın kendi belleği (WebKit malloc, öğe sayısıyla büyüyor, ~22–24 MB 4→300 öğe); WebKit tabanı 7–13 MB, sakin durumda grafik 4–6 MB. Koordinatör kararı: S3'ün ortak web görünümü mimarisi B14'e "yakın" sayılır; aşım mimariden değil, uzun sohbette sayfanın öğe sayısıyla büyüyen DOM'undan. Kural (≤ 35 MB) değişmiyor; uzun sohbette yalnız görünen öğeleri tutan sanal liste P1 işi olarak B14 ölçümüyle kabul edilecek.
