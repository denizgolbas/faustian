# y92dkr · Deneme S8: imzalı yayın hattı — RAPOR

Tarih: 2026-12-24. Kod: `spikes/y92dkr/` (atılacak deneme çalışma alanı) ve `.github/workflows/s8-*.yml`.
Her şey ücretsiz araçlarla ve **atılacak / kendinden imzalı** malzemeyle yapıldı. Sahibin gerçek imza sırlarına hiç dokunulmadı (§6).

## 1. Özet

- Altı hedefin hepsi CI'da derlendi, paketlendi ve taze makinelerde kurulup açıldı (§3.1).
- macOS'ta iki havuz (arm64, Intel) aynı etikette koştu; yüklemeyi tam biri yaptı. "Claim" yarışı 3 havuz × 10 tur denendi: her turda tam bir kazanan. Bayat claim kurtarıldı (§3.2).
- MSIX, x64'te WACK'ten **PASS** aldı (45 sn). arm64 koşucusunda WACK kurulu değil (§3.3).
- Linux'ta `rcodesign` ile imzalanan `.app`, Mac'te `codesign --verify --deep --strict`'ten geçti ve açıldı. Noter onayı **denenmedi**: sahibin Apple anahtarı gerekir (§3.4).
- Ed25519 zinciri (kök → `keys.json` → sürüm anahtarı → akış) ve çalışan ikilinin kendini takas etmesi üç işletim sisteminde, altı hedefte geçti (§3.5).
- Soğuk derleme süreleri altı hedef için ölçüldü (§3.6). Ilık süreler yalnız macOS arm64 için var.
- **Yarıda kalanlar:** deneme sürerken deponun GitHub Actions kotası bitti (§4). Bu yüzden Linux/Windows'un akışa CI'dan yayını, snap düzeltmesi, ılık süreler ve 10 etiketlik kuyruk ölçümü CI'da doğrulanamadı.

## 2. Ne yapıldı

| Parça | Yer | Ne işe yarar |
|---|---|---|
| `s8-hello` | `crates/s8-hello` | GPUI 0.3.0 pencere (`--version`, `--smoke`, `--hidden`). Hattın taşıdığı yük. Web görünümü **yok** (kapsam dışı bırakıldı, §5). |
| `s8-rel` | `crates/s8-rel` | `xtask feed`'in ve güncelleyicinin doğrula-ve-takas adımının yerine geçen araç: `keygen`, `sign-keys`, `feed-add`, `sign-feed`, `verify`, `apply`. 11 birim testi. |
| Paketleme | `ci/package-*.{sh,ps1}` | tar.gz + deb, zip + MSIX, `.app` + zip + DMG, classic snap. |
| Duman testleri (T-0.7) | `ci/smoke/*` | Paket başına kur → `--version` → pencereyi aç (ilk kare) → kaldır. MSIX için WACK. Güncelleyici takası. |
| İmza | `ci/sign-mac.sh`, `ci/notarize-mac.sh`, `ci/mac-keychain.sh`, `ci/rcodesign.sh` | İçten dışa imza, noter + zımba (anahtar varsa), Linux'ta rcodesign. |
| Yayın | `ci/release.sh`, `ci/claim.sh`, `ci/feed-publish.sh`, `ci/times.sh` | Taslak sürüm, Mac claim'i, hedef başına akış yayını, iş süreleri tablosu. |
| İş akışları | `s8-release.yml` → `s8-target.yml` (hedef başına), `s8-mac.yml`, `s8-claim-test.yml`, `s8-queue-probe.yml`, `s8-finalize.yml` | `s8-v*` etiketi altı hedefi başlatır. |

Hedef başına hat (`s8-target.yml`): **derle → taze makinede duman → akışa yayınla**. Dört Linux/Windows hedefi birbirinden ve Mac'ten bağımsız zincirlerdir.

## 3. Ölçümler

Koşular: `s8-v0.0.1` (51611575426, 51611575350), `s8-v0.0.2-cold` (51615396997, 51615396830), claim testi (51604950902), kuyruk yoklaması (51615420992).

### 3.1 Altı yapıt: kurulum ve açılış (koşu `s8-v0.0.1`)

| Hedef | Derleme koşucusu | Paketler | Duman testi (taze makine) | Sonuç |
|---|---|---|---|---|
| linux-x64 | ubuntu-22.04 (glibc 2.35) | tar.gz 13,0 MB, deb 9,4 MB | tar: ubuntu-24.04 koşucusu; deb: `ubuntu:22.04`, `ubuntu:24.04`, `debian:12` temiz kapsayıcıları | hepsi PASS |
| linux-arm64 | ubuntu-22.04-arm | tar.gz 13,4 MB, deb 9,4 MB | aynısı, arm64 | hepsi PASS |
| win32-x64 | windows-2025 | zip 5,4 MB, MSIX 5,3 MB | zip aç + çalıştır; MSIX imzala (atılacak sertifika) → kur → takma adla çalıştır → WACK → kaldır | PASS |
| win32-arm64 | windows-11-arm | zip 5,1 MB, MSIX 5,0 MB | aynısı (WACK hariç) | PASS |
| darwin-arm64 | macos-15 (ve macos-15-intel'de çapraz) | zip 4,3 MB, DMG 4,9 MB | zip ve DMG'den çıkar, `codesign --verify --deep --strict`, çalıştır | PASS |
| darwin-x64 | aynı işte çapraz derleme | zip 4,6 MB, DMG 5,2 MB | arm64 koşucuda Rosetta ile ve Intel koşucuda doğrudan | PASS |

- "Açılıyor" = `--smoke` penceresi ilk kareyi bildiriyor (Linux'ta Xvfb + lavapipe; macOS'ta `--hidden`, öne gelmez).
- deb'in `Depends` listesi tamdır: çıplak kapsayıcıda yalnız paket + test donanımı (xvfb, mesa-vulkan-drivers) ile açıldı.
- macOS yapıtları bu koşuda **ad hoc** imzalıydı (sertifika yok). `spctl --assess` bu yüzden "rejected" dedi; bu beklenen sonuç ve kaydedildi. Gerçek sertifika + noter gelince `S8_EXPECT_GATEKEEPER=1` bunu zorunlu kılar.
- Intel Mac arm64 ikilisini çalıştıramaz (betik "SKIP" der); arm64 koşucu ikisini de çalıştırır.
- **Snap:** derlendi ve kuruldu, ama çalışmadı: `libxkbcommon-x11.so.0` koşucuda yok. Classic snap ev sahibinin kitaplıklarına güvenemez. Düzeltme yazıldı (`stage-packages` + `enable-patchelf`), **CI'da koşturulamadı** (§4).

### 3.2 Mac havuzları ve claim (REL-0.1)

**Gerçek koşu (`s8-v0.0.1`):** arm64 ve Intel havuzu aynı etikette başladı. arm64 145 sn'de bitti, claim'i aldı, 4 dosyayı + `mac.done`'ı yükledi, iki Mac hedefini akışa koydu. Intel 915 sn sonra bitti, claim'i kaybetti ve yeşil "superseded" olarak çıktı. Taslak sürümde tek `mac.claim`, tek dosya takımı var.

**Yarış testi (`s8-claim-test.yml`):** üç havuz aynı saniyeye senkronlanıp aynı taslağa claim attı, 10 tur.

| Ölçüm | Sonuç |
|---|---|
| Tur başına kazanan | 10/10 turda tam 1 |
| Tur başına `mac.claim` varlığı | 10/10 turda tam 1 |
| Üç denemenin ateşlenme farkı | 2–3 ms (30 denemenin hepsi zamanında) |
| Kaybedenin gördüğü HTTP kodu | 20 kayıptan 19'u **404**, 1'i 422 |
| Hata ile biten deneme | 0 |

Üç havuz burada Linux işleridir: claim düz GitHub API'sidir, işletim sisteminden bağımsızdır, ve Mac dakikası harcamamak için böyle yapıldı. Gerçek Mac ayakları aynı `ci/claim.sh`'ı kullanır.

**Bayat claim:** kazananı hiç bitmeyen turda sırayla: genç claim → `fresh`; araya giren ayak → `lost`; yaş sınırı aşılınca → `recovered` (claim silindi); yeniden başlatılan ayak → `won`; `mac.done` sonrası → `done`, geç gelen ayak → `lost`. Altı adımın altısı beklendiği gibi.

**İkinci koşu (`s8-v0.0.2-cold`):** Intel koşucusu 18 dakika boyunca hiç gelmedi; arm64 havuzu 37 sn kuyruk + 233 sn ile bitirip yayınladı. Tasarımın karşılamak istediği durum tam buydu ve hiçbir şey Intel'i beklemedi.

### 3.3 MSIX ve WACK

- win32-x64 (windows-2025): **WACK genel sonuç PASS, 45 sn.** 24 testten 23'ü PASS; tek FAIL isteğe bağlı "Blocked executables" testi (`CreateProcessW`, `ShellExecuteW`, `cmd.exe`, `PowerShell`, `reg` dizgileri). Yani bu uyarı Electron'a özgü değil, saf Rust + GPUI ikilisinde de çıkıyor.
- win32-arm64 (windows-11-arm): `appcert.exe` koşucu imajında yok → WACK koşmadı. Kurulum, takma ad ve pencere geçti.
- Paket: `makepri` + `makeappx`, imzasız üretilir; test için koşucuda yapılan ve iş bitince silinen kendinden imzalı sertifikayla imzalanır.

### 3.4 Linux'ta rcodesign (REL-0.2)

`ubuntu-latest` üzerinde `rcodesign 0.29.0` (sha256 ile sabitlendi), Mac işinden gelen imzasız `.app`:

| Adım | Sonuç |
|---|---|
| İmzalama süresi | darwin-arm64 0 sn, darwin-x64 1 sn (uygulama ~13 MB) |
| Mac'te `codesign --verify --deep --strict` | geçti (iki mimari) |
| `codesign -dvvv` | `flags=0x10000(runtime)`, Apple zaman damgası var, yetkiler (`audio-input`, `camera`, `apple-events`) gömülü |
| Mac'te çalıştırma | ilk kare geldi (arm64 doğrudan, x64 Rosetta ile) |
| `spctl --assess` | **rejected** (kendinden imzalı "S8 Throwaway" sertifikası; beklenen) |
| Noter + zımba | **denenmedi** (Apple API anahtarı yok) |

Yani imzanın biçimi Apple araçlarınca geçerli sayılıyor; "temiz Mac'te uyarısız açılır" cümlesi ancak sahibin Developer ID p12'si ve API anahtarıyla kanıtlanabilir. Betik bu yolu içeriyor (`--p12-file`, `notary-submit --staple`) ama o yol hiç koşmadı.

### 3.5 Ed25519 zinciri ve takas

- Birim testleri (11): iyi zincir; oynanmış akış; oynanmış `keys.json`; yanlış kök; süresi dolmuş anahtar; iptal edilmiş anahtar; listede olmayan anahtar; sha256/boyut uyuşmazlığı; takas; başarısız takasta eski dosyanın kalması.
- `ci/smoke/swap.sh`, altı hedefin hepsinde PASS: kurulu `s8-rel` imzalı akışı doğrular, **çalışırken kendi dosyasını** yeni sürümle değiştirir. Önce oynanmış akış ve bozuk indirme reddedilir ve dosya değişmez.
- Windows'ta çalışan `.exe`'nin üzerine yazılamaz ama yeniden adlandırılabilir: `exe → exe.old`, `exe.new → exe`; `.old` bir sonraki açılışta silinir. x64 ve arm64'te geçti.
- **Akış yayını:** `s8-feed` dalı, `feed/v1/test.json` + `.sig`. Mac hedefleri CI'dan iki koşuda yayınlandı. Linux/Windows yayın adımı CI'da bir betik hatasıyla düştü (`ls` + `pipefail`); düzeltme gönderildi ama kota bittiği için CI'da yeniden koşmadı. Aynı betik bu Mac'ten dört hedef için **aynı anda** çalıştırıldı: dördü de yayına girdi (1, 2, 3 ve 4. denemede; 6 push reddedildi ve yeniden kuruldu, hiçbir güncelleme kaybolmadı). Sonuçtaki akış altı hedefi de içeriyor ve depodaki kök açık anahtarla `s8-rel verify`'dan geçiyor.

### 3.6 Derleme süreleri (REL-0.7)

`cargo build --release` (thin LTO, `s8-hello` + `s8-rel`), sccache GitHub önbelleğiyle. "Soğuk" = önbellek isabeti ≈ 0.

| Hedef | Koşucu | Soğuk 1 | Soğuk 2 | Ilık |
|---|---|---:|---:|---:|
| linux-x64 | ubuntu-22.04 | 12 dk 16 sn | 11 dk 38 sn | ölçülmedi |
| linux-arm64 | ubuntu-22.04-arm | 8 dk 56 sn | 8 dk 16 sn | ölçülmedi |
| win32-x64 | windows-2025 | 6 dk 42 sn | 6 dk 56 sn | ölçülmedi |
| win32-arm64 | windows-11-arm | 8 dk 38 sn | 8 dk 03 sn | ölçülmedi |
| darwin-arm64 | macos-15 (arm64 havuzu) | 1 dk 25 sn | — | 42 sn (%79 isabet) |
| darwin-x64 | macos-15 (arm64 havuzu, çapraz) | 1 dk 06 sn | — | 42 sn (%79 isabet) |
| darwin-arm64 | macos-15-intel (Intel havuzu, çapraz) | ölçülmedi | — | 6 dk 15 sn (%40 isabet) |
| darwin-x64 | macos-15-intel (Intel havuzu) | ölçülmedi | — | 7 dk 04 sn (%40 isabet) |
| darwin-* | kendi barındırdığımız Mac | koşucu yok | — | — |

- Linux/Windows'ta "Soğuk 1" `s8-v0.0.1`, "Soğuk 2" `s8-v0.0.2-cold`'dur; iki ölçüm birbirine yakın.
- macOS'taki "ılık" değerler tam ılık değil: önbelleği yarıda kesilen ilk denemem doldurmuştu.
- Sonu `-cold` olan etiket sccache'e kendi ad alanını verir; böylece soğuk ölçüm her zaman yinelenebilir.
- Plandaki tahminler (08-deep §3.3: 15–30 dk) bu merhaba-dünya için kötümser kaldı; ama ürün bundan çok daha büyük olacak, tahmini bununla değiştirmeyin.

**Uçtan uca iş süreleri (kuyruk + koşu), `s8-v0.0.1`:**

| İş | Kuyruk | Koşu |
|---|---:|---:|
| build linux-x64 / linux-arm64 | 8 sn / 17 sn | 833 sn / 641 sn |
| build win32-x64 / win32-arm64 | 2 sn / 2 sn | 470 sn / 604 sn |
| smoke linux-x64 / linux-arm64 | 2 sn / 4 sn | 89 sn / 85 sn |
| smoke win32-x64 / win32-arm64 | 2 sn / 2 sn | 76 sn / 44 sn |
| mac havuzu arm64 / Intel | 2 sn / 4 sn | 145 sn / 915 sn |
| rcodesign (Linux) + Mac'te doğrulama | 6 sn + 2 sn | 11 sn + 13 sn |

**Kuyruk süreleri:** 10 etiket hedefleniyordu; kota yüzünden **3 örnek** var (iki etiket koşusu + bir yoklama).

| Koşucu | Gözlenen kuyruk |
|---|---|
| ubuntu-22.04 / 24.04 (x64) | 2–61 sn |
| ubuntu-22.04-arm / 24.04-arm | 4–70 sn |
| windows-2025 | 2–85 sn |
| windows-11-arm | 2–22 sn |
| macos-15 (arm64) | 2–37 sn |
| macos-15-intel | 4 sn; sonra iki işte **> 11 dk ve > 18 dk**, koşucu hiç gelmedi |

Uzun kuyruklar, aynı anda başka maddelerin işlerinin de koştuğu pencerede ölçüldü. Bu bir dağılım değil, üç nokta.

## 4. Engel: GitHub Actions kotası bitti

2026-12-24 ~15:42 UTC'den sonra depodaki hiçbir iş başlamadı. İşlerin ek açıklaması:

> The job was not started because recent account payments have failed or your spending limit needs to be increased.

Depo özel olduğu için barındırılan koşucular dakikayla ücretlenir (macOS 10 kat, Windows 2 kat). Aynı anda başka maddelerin iş akışları da aynı hatayı aldı. Koordinatöre haber verildi. Plan (08-deep §3.3) zaten "public repo" koşucularını varsayıyor; özel depoda bu hat sürdürülemez. Karar sahibindir (§6).

## 5. Bulgular (plana işlenmeli)

1. **Claim sıfır bayt olamaz.** GitHub boş varlığı reddediyor (`400 Bad Content-Length`). Claim'e sahibini yazıyoruz (havuz, koşu, saat).
2. **Kaybeden çoğunlukla 422 değil 404 görür.** Kazananı yüklemenin çıkış koduna göre değil, **claim'i geri okuyarak** belirleyin (`ci/claim.sh` böyle yapıyor). Yoksa kaybolan bir yanıt kazananı kaybeden yapar.
3. **`mac.claim` silinmemeli.** Plandaki "claim'i `mac.done` ile değiştir" adımı, geç gelen bir ayağa yeniden claim atma penceresi açar. İkisi de kalır; ayak önce `mac.done`'a bakar.
4. **Taslak sürüm açmak atomik değil.** "Etikete göre sürüm getir" API'si taslakları döndürmez ve aynı etiket adıyla iki taslak açılabilir. Taslağı yalnız `plan` açar; diğer iş akışları bekler ve sürüm kimliğiyle çalışır.
5. **Matris ayakları tek tek iptal edilemez.** Kaybeden Intel ayağı 15 dakika boşuna derledi. Öneri: her havuz ayrı bir koşu olsun (`plan` üç `workflow_dispatch` başlatsın), `finalize` kaybedenleri `gh run cancel` ile kessin. Şimdilik ayak derlemeden önce `mac.done`'a bakıyor.
6. **`workflow_run` ve `schedule` yalnız varsayılan daldaki dosyalar için ateşlenir.** `s8-finalize.yml` bu yüzden birleştirilmeden denenemedi; claim mantığı `s8-claim-test.yml` ile sınandı.
7. **Akış için `concurrency` grubu kullanılmaz.** Grup bekleyen tek işi tutar, diğerlerini iptal eder. Onun yerine git push'un "fast-forward değilse reddet" kuralı karşılaştır-ve-değiştir olarak kullanıldı; çakışmada yeniden kurup deniyor.
8. **`GITHUB_TOKEN` izinleri:** `contents: write` yazınca diğer izinler kapanır; iş sürelerini okumak için `actions: read` gerekir.
9. **Metal Toolchain (gnqk3g, PR #3 notu):** `macos-15` ve `macos-15-intel` imajlarında (Xcode 16.4) `xcrun metal` hazır (32023.620). Hat her koşuda denetliyor; yoksa `xcodebuild -downloadComponent MetalToolchain` deniyor, yine yoksa **hata veriyor** (yayın derlemesi çalışma zamanı shader'ına düşmemeli). Kurma yolu hiç tetiklenmedi, çünkü bileşen hep vardı; Xcode 26 imajında denenmeli.
10. **Linux yedeği DMG üretemez.** `rcodesign` DMG'yi imzalar ama oluşturamaz. Linux'ta imzalanan sürüm zip olarak çıkar, ya da DMG için ayrı bir araç gerekir.
11. **`.app` içinde tek ikiliyi takas etmek mührü bozar.** macOS güncelleyicisi bütün paketi değiştirmeli. (Takas testi paket dışındaki kopyada yapıldı.)
12. **sccache `windows-11-arm`'da çalışıyor** (274 derleme isteği önbelleğe yazıldı).
13. **Classic snap kitaplıklarını yanında taşımalı** (§3.1).

## 6. Sahibin sağlaması gerekenler

| Ne | Nereye | Ne için |
|---|---|---|
| Actions kapasitesi: faturalama sınırını düzeltmek **ya da** derlemeleri herkese açık bir depoda koşturmak | GitHub ayarları | Hattın koşabilmesi (§4) |
| Developer ID Application sertifikası, p12 | `MAC_CERT_P12_BASE64`, `MAC_CERT_PASSWORD` | Gerçek imza (Mac'te ve Linux'ta rcodesign ile) |
| App Store Connect API anahtarı | `APPLE_API_KEY_P8_BASE64`, `APPLE_API_KEY_ID`, `APPLE_API_ISSUER` | Noter onayı ve zımba |
| Kendi barındırdığınız Apple silicon Mac, etiketler `self-hosted, macOS, ARM64, release` | depo değişkeni `S8_SELF_POOL=1` | Üçüncü havuz |
| Gerçek kök anahtar (çevrimdışı üretilir, CI'a hiç girmez) ve sürüm anahtarı | sürüm anahtarı `feed` ortamına | Akış imzası |
| Partner Center kimliği | `MSIX_IDENTITY_NAME`, `MSIX_PUBLISHER` | Store paketi (REL-0.8, madde 2n1p85) |

Üretimde bu sırlar depo sırrı olarak değil, `mac-signing` ve `feed` **ortamlarında** durmalı (08-deep §3.3). Deneme, sırlar yokken ad hoc / kendinden imzalı malzemeye düşer ve bunu günlükte söyler.

**Denemenin bıraktığı atılacak malzeme** (gözden geçirme bitince silinebilir):
- depo sırrı `S8_TEST_FEED_KEY` (test sürüm anahtarı; hiçbir şeyi korumaz),
- `s8-feed` dalı,
- taslak sürümler `s8-v0.0.1`, `s8-v0.0.2-cold`,
- etiketler `s8-v0.0.1`, `s8-v0.0.2-cold`, `s8-claim-1`, `s8-q-1`.

Test kök anahtarının özel yarısı `keys.json` imzalandıktan sonra silindi.

## 7. Kabul ölçütleri

| Ölçüt | Durum |
|---|---|
| Altı yapıt temiz makinelerde kuruluyor ve açılıyor | **Evet** (§3.1). macOS yapıtları ad hoc imzalıydı. |
| MSIX WACK testini geçti | **Evet**, x64'te. arm64 koşucusunda WACK yok. |
| Sürüm derleme süresi ölçüldü | **Evet**, altı hedef için soğuk (§3.6). |
| T-0.7: paket başına duman betiği ve WACK çalıştırması | **Evet.** Snap betiği var ama snap'in kendisi henüz geçmedi. |
| REL-0.1 | **Kısmen.** Eksikler: web görünümü yok; Linux/Windows akış yayını CI'da değil bu Mac'ten doğrulandı; 3 değil 2 Mac havuzu koştu (kendi Mac'imiz yok); 10 turluk yarış Linux işleriyle yapıldı; `finalize` birleştirilmeden denenemez. |
| REL-0.2 | **Hayır.** İmza Linux'ta yapıldı ve Mac'te doğrulandı, ama kendinden imzalı sertifikayla; noter ve `spctl` geçişi sahibin anahtarlarını bekliyor. |
| REL-0.7 | **Kısmen.** Soğuk süreler tamam; ılık süreler yalnız macOS; 3. havuz yok; 10 yerine 3 kuyruk örneği. |

## 8. Bekleyen ölçümler

Aşağıdakilerin hepsi için neden aynı: **özel depoda Actions engelli** (§4). Engel kalkınca her biri tek adımda yeniden koşar. Komutlar `item/y92dkr` dalının ucunda (ya da birleştirildiyse `main`'de) çalıştırılır; etiket iş akışlarını kendisi başlatır.

| Bekleyen ölçüm | Komut | Nereye bakılır |
|---|---|---|
| Linux/Windows hedeflerinin akışa CI'dan yayını (dört `publish` işi) | `git tag s8-v0.0.3 && git push origin s8-v0.0.3` | `s8-release` koşusunun özeti: "live in the test feed … s" satırları |
| Snap düzeltmesi (`stage-packages` + `enable-patchelf`): kur ve aç, x64 + arm64 | aynı etiket (`s8-v0.0.3`) | `snap linux-x64`, `snap linux-arm64` işleri |
| Ilık derleme süreleri: linux-x64, linux-arm64, win32-x64, win32-arm64, darwin-arm64, darwin-x64 | aynı etiket (`s8-v0.0.3`; önbellek `s8-v0.0.1`'den dolu) | iş özetlerindeki "release build … s; sccache hits" satırı |
| Intel havuzunda gerçek soğuk derleme (darwin-arm64, darwin-x64) | `git tag s8-v0.0.4-cold && git push origin s8-v0.0.4-cold` | `mac pool intel` özeti (isabet 0 olmalı) |
| Kuyruk süreleri, 10 örnekten kalan 7'si | `for n in 2 3 4 5 6 7 8; do git tag s8-q-$n && git push origin s8-q-$n; sleep 1800; done` | `GH_REPO=denizgolbas/faustian-v3 spikes/y92dkr/ci/times.sh <koşu kimlikleri>` |
| 10 etiket koşusundan kuyruk süreleri (REL-0.7'nin tam metni; 2 var) | `s8-v0.0.3` … `s8-v0.0.10` etiketleri, yukarıdaki gibi | her koşunun `times` işi |
| `windows-11-arm`'da WACK | komut yok: imajda `appcert.exe` bulunmuyor; Actions açılsa da koşmaz | — |

Actions engeline bağlı **olmayan** kalanlar:

1. Noter onayı ve Gatekeeper geçişi (REL-0.2): sahibin Apple sırları §6'daki adlarla eklenince herhangi bir `s8-v*` etiketi yeter; `S8_EXPECT_GATEKEEPER=1` kendiliğinden devreye girer.
2. Üçüncü Mac havuzu: koşucu kurulup `S8_SELF_POOL=1` değişkeni konunca aynı etiket koşusu.
3. `s8-finalize.yml`: birleştirmeden sonra `gh workflow run s8-finalize.yml -f stale_seconds=10` ile bayat claim'in `s8-mac.yml`'i yeniden başlattığını görmek.
4. Havuzları ayrı koşulara bölmek (bulgu 5) ve merhaba-dünyaya web görünümü eklemek.
