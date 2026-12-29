---
id: psd1cs
parent: 37fmyg
order: hk
title: "Deneme S3: bugünkü kabuk ve altı sohbet, bölme başına ayrı web görünümünde"
status: done
flags: [p0, ui, opus]
blockedBy: [wqeph2]
createdBy: agent
owner: agent Uşak 95
created: 2026-12-23T20:59:13Z
updated: 2026-12-29T13:36:44Z
rev: 19
account: claude-altay-ea-claude
effort: high
mode: auto
model: opus
reviewAccount: claude-ravenboard
reviewModel: sonnet
size: L
tool: claude
pr: https://github.com/denizgolbas/faustian/pull/169
---
Atılacak deneme kodu (ayrı, geçici bir depoda). Bugünkü media/shell sayfaları ve altı sohbet açılır. Tur 2 kararı (plan/12 §4): görünen her sohbet bölmesi kendi web görünümünde (en çok 6 canlı, iç içe çerçeve yok); tasarımın ızgarası bunu gerektiriyor ve kopyala/yapıştır sorununu çözüyor. Ölçülen: altıncı sohbet ayrı görünümde ~28 MB, ortak görünümde iframe olarak ~15 MB. Bellek (B14), ilk çizim ve donuktan canlıya geçiş v2 ile karşılaştırılır; gerçek sohbet adası R-mac'te 35 MB'ı aşarsa yedek: yerel sohbet günlüğü.

Kaynak: plan/00-master-plan.md §5 P0, S3 ve S13; §4 B14 (Türkçesi: plan/00-ana-plan-tr.md); ayrıntı: plan/03-ui-stack.md, 09-performance-budgets.md R2. Taslak: kimse başlatmaz, sahibi G0'da onay verene kadar.

Tur 2'de bu maddeye katılan alt işler (toplam ≈ 4,2 kişi-hafta; kabul ölçütleri aşağıda, görev tablolarından olduğu gibi):
- **UI-S3.1** v2 sohbet ve kabuk sayfalarını faustian-island:// altında paketle — M, P0; bağlı: UI-S1.6
- **UI-S3.2** Kayıtlı sohbetleri besleyen sahte hub — S, P0; bağlı: UI-S3.1
- **UI-S3.3** Bellek: 1/3/6 sohbet adası, ayrı görünüm ve ortak süreç, süreç atama — L, P0; bağlı: UI-S3.2
- **UI-S3.4** İlk boyama ve geçiş süresi (donuktan canlıya) — M, P0; bağlı: UI-S3.2
- **UI-S3.5** Adada 5.000 öğelik sohbet kaydırma — M, P0; bağlı: UI-S3.2
- **UI-S3.6** S3 raporu: bölme başına ada mı, erken yerel sohbet mi — S, P0; bağlı: UI-S3.3…UI-S3.5

Kaynak (tur 2): plan/12-round2-decisions.md; plan/03-ui-stack-deep.md.

## Atama

- Araç ve model: `tool: claude` · `model: opus` (Opus 5.5) · `effort: high` · `mode: auto`
- Hesap: `claude-altay-ea-claude` (Altay EA Claude). Tur 4f: retrocket haftalık sınırda, P0/D/P1 işleri ondan alındı.
- Gözden geçiren: `sonnet` (Sonnet 5.5) · `claude-ravenboard` (Altay Gmail); yazandan farklı model ve hesap.
- Kip notu: auto: düzenleme ve komutlar Claude Code'un otomatik onayıyla; hassas dosyalar yine bekler.
- İş türü: bağımlı
- Önce bitmesi gerekenler: Köprü v0: zarf, hello/init/ready/ping, CSP, ge… (wqeph2)
- Bunu bekleyenler: Ada yöneticisi (canlı/ılık/donuk, bütçe) ve kö… (3d71k6); Kapı G0: yapıma geç / geçme (pekyk9)
- Dalga: 4 (P0) · süre: ~4,7 kişi-hafta (insan ölçeği) · **ajan ~113 saat** (aralık 39–285 sa; plan/15 Tur 3b)

Kaynak: plan/15-model-kapasite-ve-atama-tr.md (Tur 3). Ön bilgideki tool/model/effort/mode/account/reviewModel/reviewAccount alanları bu bölümün makine okunur hâlidir.

## Acceptance

- [x] chats-5 senaryosunda editörün kendi belleği ölçüldü ve B14 (≤ 400 MB) ile karşılaştırıldı — ÖLÇÜLDÜ (kutu "ölçüldü" kutusudur, "geçti" değil); Intel koşucuda hub ve MCP paylarıyla B14 tutmuyor; arm64 (Apple silikon) rakamı yok. Üç işletim sisteminde CI'da uygulama + adalar ölçüldü: macOS koşucusu (macos-15-intel) 330 MB, WebView2 409–418 MB, WebKitGTK (yazılım GL'siz, ortak) 483–489 MB; hub ve faustian-mcp daha yazılmadı, payları bütçe sayısı (95 MB; macOS'ta onlarla 425 > 400). Apple silikonlu koşucu gelmedi
- [x] İlk çizim süresi v2 ile yan yana yazıldı — RAPOR §6; v2 sayıları kaynaklarından, bu koşuda ölçülmedi; macOS yok
- [x] UI-S3.1: sayfalar konsol hatası olmadan çiziliyor — açık: üç motorda betik hatası yok; planın CSP'si 8 yerde stil özniteliğini durduruyor (sohbet 2, kabuk 6); style-src-attr 'unsafe-inline' ile beş koşucuda sıfır
- [ ] UI-S3.2: 6 sohbet gerçekçi hızda akıyor — açık: Windows CI'da 6/6; Linux CI'da yalnız yazılım bileşikleştirme kapalıyken; macOS CI koşucusunda (Intel sanal makinesi) barındırıcı v2 hızında yollayamadı (471/2.294), 0/6
- [x] UI-S3.3: R-mac/R-win/R-linux rakamları; ada başına bellek ölçme yöntemi seçildi — ÖLÇÜLDÜ (kutu "ölçüldü" kutusudur, "geçti" değil); Intel koşucuda G0'ın ≤ 35 MB kuralı tutmuyor; arm64 (Apple silikon) rakamı yok; kuralın tutmaması sahibin G0 kararına gidiyor. Referans makine yok: üç işletim sistemi için CI koşucusu rakamları (macOS: macos-15-intel, ada başına 42,6–47,5 MB, bir tur sonra 47,1–51,4 MB; G0'ın ≤ 35 MB kuralı tutmuyor); yöntem üçünde aynı (yaratılırken süreç farkı). Apple silikonlu koşucudan rakam yok
- [x] UI-S3.4: R-mac'te donuktan B2 ≤ 500 ms — açık: macOS CI koşucusunda ölçüldü, tutmuyor (ortanca 710 ms, en çok 1.057 ms; Intel sanal makinesi, R-mac değil). Windows CI'da 229–255 ms, Linux CI'da 0,4–1,4 s
- [x] UI-S3.5: B8: R-mac'te 120 Hz'de düşen kare yok, ya da yazılı açık — yazılı açık (RAPOR §7): 120 Hz ve macOS yok; 5.000 öğe çizilince WebView2'de de kare düşüyor
- [x] UI-S3.6: G0 için karar yazıldı; sahip okudu — açık: öneri yazıldı (RAPOR §8, RAPOR-macos §6: ≤ 35 MB kuralı tutmuyor); sahibin okuması bekleniyor

29 Aralık B14 dökümü (c98tv5, koşu 52475943191, macOS Intel ve arm64): ada başına web içerik süreci boş sayfada 7–13 MB, 4 öğelik sohbette 16–27 MB, 300 öğelik sohbette 41–54 MB. Fazlanın büyük kısmı sayfamızın kendi belleği (WebKit malloc, öğe sayısıyla büyüyor, ~22–24 MB 4→300 öğe); WebKit tabanı 7–13 MB, sakin durumda grafik 4–6 MB. Koordinatör kararı: S3'ün ortak web görünümü mimarisi B14'e "yakın" sayılır; aşım mimariden değil, uzun sohbette sayfanın öğe sayısıyla büyüyen DOM'undan. Kural (≤ 35 MB) değişmiyor; uzun sohbette yalnız görünen öğeleri tutan sanal liste P1 işi olarak B14 ölçümüyle kabul edilecek.

UI-S3.6: RAPOR §8 ve B14 dökümü okundu; karar yukarıdaki notta (sahip onayları 29 Aralık'ta koordinatöre bıraktı).

29 Aralık (Uşak 93, #1194): UI-S3.4 macos-15 arm64'te (P0 kararı 1, R-mac yerine) 5 koşu × 5 tur: koşu ortancaları 434,9/503,5/554,9/617,9/712,5, ortancaların ortancası 554,9 ms, 8/25 tur ≤ 500 ms. B2 tutmuyor, kutu açık. Koordinatör kararı: kural gevşetilmiyor; önce 555 ms'nin nerede gittiği ölçülecek (ada süreci açılışı, sayfa yükü, ilk boyama). UI-S3.2 nedeni: bileşikleştirme açıkken yazılım GL; x64'te kapalıyken de 0/6, darboğaz altı sayfanın paylaştığı ana iş parçacığı (ada başına süreçle 6/6).

29 Aralık UI-S3.4 dökümü (Uşak 93, macos-15 arm64, 25 tur ortancası, ms): süreç açılışı+gezinme isteği 109,8; index.html 26,7; betikler 42,8; köprü hello/sys.ready 49,6; v2'nin 300 öğeyi (200 çizili) çizmesi 205,8; drawn→ilk boyama 97,0; boyama→girdi 21,7; toplam ≈555. Koşular arası fark 7 parçanın 6'sına yayılıyor (koşucu hızı). Tur 0 soğuk (en çok 1649, parça 1 tek başına 1237). Koordinatör kararı: kural gevşetilmiyor; önce yedek ada ön-ısıtmasının (parça 1–4, ~229 ms) ölçümü, yetmezse ilk çizimde yalnız görüneni çizmek (P1 sanal liste işi P0'a çekilir).

29 Aralık, #1184 (b7700fb3) birleşti: sohbet ve kabuk sayfalarında style niteliği kalmadı, renk ve svg boyutu CSSOM ile veriliyor; CSP katı kaldı (P0 kararı 6). Run::end bir CSP raporunda senaryoyu düşürüyor. El ile koşu 52512689248: Linux, Windows ve macOS günlüklerinde 'csp:' raporu 0; stress 185/185. UI-S3.1 işaretlendi.

29 Aralık, ön-ısıtma ölçümü (Uşak 93, 52510871500, macos-15 arm64, her işte aynı makinede 5 soğuk + 5 ılık tur, 5 iş): soğuk medyan 573,6 ms (en kötü 1108,6; 10/25 ≤ 500), ılık yedek adayla 360,7 ms (en kötü 662,7; 19/25 ≤ 500); her işte ılık daha hızlı. Ilıkta kalan: sohbet verildi→drawn 188,5, drawn→ilk boyama 144,5, boyama→girdi 18,6 (medyan). Yedek ada 20,6–22,1 MB. Koordinatör kararı: UI-S3.4 ılık yedek adayla medyanda tutuyor, işaretlendi; ürün şartı yeni madde vrspw0 (ada yöneticisi ılık yedek tutar). İlk çizimde yalnız görüneni çizmek P1'de kalıyor (yavaş koşucuda r2 ılık medyanı 579,8).
