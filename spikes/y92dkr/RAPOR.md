# y92dkr · Deneme S8: imzalı yayın hattı — RAPOR

Tarih: 2026-12-24. Kod: `spikes/y92dkr/` (atılacak deneme çalışma alanı) ve `.github/workflows/s8-*.yml`.
Her şey ücretsiz araçlarla ve **atılacak / kendinden imzalı** malzemeyle yapıldı. Sahibin gerçek imza sırlarına hiç dokunulmadı (§6).

**Okurken dikkat:** §3'teki bütün ölçümler eski özel depoda (`denizgolbas/faustian-v3`) alındı. v3 sonradan herkese açık `denizgolbas/faustian` deposunun `v3` dalına taşındı; iş akışları orada güvenlik için baştan düzenlendi (§9) ve **o hâliyle CI'da hiç koşmadı** (§10).

## 1. Özet

- Altı hedefin hepsi CI'da derlendi, paketlendi ve taze makinelerde kurulup açıldı (§3.1).
- macOS'ta iki havuz (arm64, Intel) aynı etikette koştu; yüklemeyi tam biri yaptı. "Claim" yarışı 3 havuz × 10 tur denendi: her turda tam bir kazanan. Bayat claim kurtarıldı (§3.2).
- MSIX, x64'te WACK'ten **PASS** aldı (45 sn). arm64 koşucusunda WACK kurulu değil (§3.3).
- Linux'ta `rcodesign` ile imzalanan `.app`, Mac'te `codesign --verify --deep --strict`'ten geçti ve açıldı. Noter onayı **denenmedi**: sahibin Apple anahtarı gerekir (§3.4).
- Ed25519 zinciri (kök → `keys.json` → sürüm anahtarı → akış) ve çalışan ikilinin kendini takas etmesi üç işletim sisteminde, altı hedefte geçti (§3.5).
- Soğuk derleme süreleri altı hedef için ölçüldü (§3.6). Ilık süreler yalnız macOS arm64 için var.
- **Yarıda kalanlar:** deneme sürerken özel deponun GitHub Actions kotası bitti (§4). Bu yüzden Linux/Windows'un akışa CI'dan yayını, snap düzeltmesi, ılık süreler ve kuyruk ölçümü CI'da doğrulanamadı. Taşınmadan sonra yapılan güvenlik düzenlemesi de koşmadı: sahip v3'ü beta.22 çıkana kadar durdurdu (§10).

## 2. Ne yapıldı

| Parça | Yer | Ne işe yarar |
|---|---|---|
| `s8-hello` | `crates/s8-hello` | GPUI 0.3.0 pencere (`--version`, `--smoke`, `--hidden`). Hattın taşıdığı yük. Web görünümü **yok** (kapsam dışı bırakıldı, §5). |
| `s8-rel` | `crates/s8-rel` | `xtask feed`'in ve güncelleyicinin doğrula-ve-takas adımının yerine geçen araç: `keygen`, `sign-keys`, `feed-add`, `sign-feed`, `verify`, `apply`. 11 birim testi. |
| Paketleme | `ci/package-*.{sh,ps1}` | tar.gz + deb, zip + MSIX, `.app` + zip + DMG, classic snap. |
| Duman testleri (T-0.7) | `ci/smoke/*` | Paket başına kur → `--version` → pencereyi aç (ilk kare) → kaldır. MSIX için WACK. Güncelleyici takası. |
| İmza | `ci/sign-mac.sh`, `ci/notarize-mac.sh`, `ci/mac-keychain.sh`, `ci/rcodesign.sh` | İçten dışa imza, noter + zımba (anahtar varsa), Linux'ta rcodesign. |
| Yayın | `ci/release.sh`, `ci/claim.sh`, `ci/feed-publish.sh`, `ci/feed-check.sh`, `ci/times.sh`, `ci/cleanup.sh` | Taslak sürüm, Mac claim'i, hedef başına akış yayını, iş süreleri tablosu. |
| İş akışları | `s8-release.yml` → `s8-target.yml` (hedef başına), `s8-mac.yml` → `s8-mac-pool.yml` (havuz başına), `s8-claim-test.yml`, `s8-queue-probe.yml`, `s8-finalize.yml` | `s8-v*` etiketi altı hedefi başlatır. |

Hedef başına hat (`s8-target.yml`): **derle → taze makinede duman → akışa yayınla**. Dört Linux/Windows hedefi birbirinden ve Mac'ten bağımsız zincirlerdir.

## 3. Ölçümler

Koşular (hepsi eski özel depoda, `denizgolbas/faustian-v3`): `s8-v0.0.1` (51611575426, 51611575350), `s8-v0.0.2-cold` (51615396997, 51615396830), claim testi (51604950902), kuyruk yoklaması (51615420992).

### 3.1 Altı yapıt: kurulum ve açılış (koşu `s8-v0.0.1`)

> **Kanıt durumu (inceleme düzeltmesi):** bu bölümdeki PASS sonuçları yazarın eski özel depodaki CI koşularından aktarılmıştır. O koşuların günlükleri, duman çıktıları ve WACK özeti **bu depoya ya da bu dala konmadı**; elimizde yalnız koşu numaraları var ve onlar eski depoda, bu inceleme ortamından açılamıyor. Dalda bu sonuçları destekleyen hiçbir dosya yok. Bu yüzden kabul kutusu **işaretsiz** bırakıldı (§7). Kutu, bir `s8-v*` koşusunun duman çıktıları ve WACK özeti `spikes/y92dkr/kanit/` altına (yollar kısaltılmış) konunca işaretlenebilir.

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
| Kazanan havuz | 10/10 turda **arm64** |

**Sınanmayan durum:** on turun onunu da aynı havuz (arm64) kazandı; gerçek etiket koşusunda da arm64 kazandı. Yani "tam bir kazanan" kanıtlandı, ama **başka bir havuzun kazandığı** hiç görülmedi. Intel'in ya da kendi Mac'imizin kazanıp yüklediği yol denenmemiş sayılmalı.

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

Depo özel olduğu için barındırılan koşucular dakikayla ücretlenir (macOS 10 kat, Windows 2 kat). Aynı anda başka maddelerin iş akışları da aynı hatayı aldı. Koordinatöre haber verildi. Plan (08-deep §3.3) zaten "public repo" koşucularını varsayıyor; özel depoda bu hat sürdürülemez.

**Sonrası:** sahip v3'ü herkese açık `denizgolbas/faustian` deposunun `v3` dalına taşıdı (Actions orada ücretsiz). Orada ittiğim ilk etiket (`s8-v0.0.3-cold`) derlemenin ikinci dakikasında koordinatörce durduruldu: iş akışları, üçüncü taraf derleme kodunu ürün deposuna yazabilen bir jetonla koşturuyordu. Bu düzeltildi (§9). Ardından sahip v3'ü beta.22 çıkana kadar durdurdu; o yüzden düzeltilmiş hâl hiç koşmadı (§10).

## 5. Bulgular (plana işlenmeli)

1. **Claim sıfır bayt olamaz.** GitHub boş varlığı reddediyor (`400 Bad Content-Length`). Claim'e sahibini yazıyoruz (havuz, koşu, saat).
2. **Kaybeden çoğunlukla 422 değil 404 görür.** Kazananı yüklemenin çıkış koduna göre değil, **claim'i geri okuyarak** belirleyin (`ci/claim.sh` böyle yapıyor). Yoksa kaybolan bir yanıt kazananı kaybeden yapar.
3. **`mac.claim` silinmemeli.** Plandaki "claim'i `mac.done` ile değiştir" adımı, geç gelen bir ayağa yeniden claim atma penceresi açar. İkisi de kalır; ayak önce `mac.done`'a bakar.
4. **Taslak sürüm açmak atomik değil.** "Etikete göre sürüm getir" API'si taslakları döndürmez ve aynı etiket adıyla iki taslak açılabilir. Taslağı yalnız `plan` açar; diğer iş akışları bekler ve sürüm kimliğiyle çalışır.
5. **Matris ayakları tek tek iptal edilemez.** Kaybeden Intel ayağı 15 dakika boşuna derledi. Öneri: her havuz ayrı bir koşu olsun (`plan` üç `workflow_dispatch` başlatsın), `finalize` kaybedenleri `gh run cancel` ile kessin. Şimdilik ayak derlemeden önce `mac.done`'a bakıyor.
6. **`workflow_run` ve `schedule` yalnız deponun varsayılan dalındaki dosyalar için ateşlenir; `workflow_dispatch` de dosyayı orada ister.** Taşınmadan sonra varsayılan dal `main`, yani v2; v3 ise `v3` dalında. Bu yüzden `s8-finalize.yml` **`v3`'e birleştirilince de çalışmaz**: v3 varsayılan dal olana kadar (ya da v3 kendi deposuna dönene kadar) hiç tetiklenmez. Hiç koşmadı; yalnız claim mantığı (`ci/claim.sh recover`) `s8-claim-test.yml` ile sınandı. Üretim tasarımı bu kısıtı hesaba katmalı: "finalize" ya etiket itmesiyle başlayan ve yoklayan bir iş olmalı, ya da yayın iş akışları varsayılan dalda durmalı.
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

Bu sırlar depo sırrı değil, **`release` adlı GitHub ortamının** (environment) sırları olmalı; iş akışları onları yalnız `environment: release` bildiren işlerde okur (aşağıya bakın). Deneme, sırlar yokken ad hoc / kendinden imzalı malzemeye düşer ve bunu günlükte söyler.

**Sırlar `release` ortamında (inceleme düzeltmesi).** Depo herkese açık; depo düzeyindeki bir sır, o depoda `s8-v*` etiketi itebilen herkesin (düzenlenmiş betiklerle) okuyabileceği bir sırdır. Bu yüzden imza ve noter sırlarının hepsi (`MAC_CERT_P12_BASE64`, `MAC_CERT_PASSWORD`, `APPLE_API_KEY_P8_BASE64`, `APPLE_API_KEY_ID`, `APPLE_API_ISSUER`) ve akış imza anahtarı (`S8_TEST_FEED_KEY`) artık yalnız **`environment: release`** bildiren işlerde okunur:

| İş | Dosya | Okuduğu sır |
|---|---|---|
| `sign` (Mac, havuz başına) | `s8-mac-pool.yml` | p12 + parola, API anahtarı (adım düzeyinde) |
| `claim` (Linux, havuz başına) | `s8-mac-pool.yml` | `S8_TEST_FEED_KEY` |
| `rcodesign` (Linux) | `s8-mac.yml` | p12 + parola, API anahtarı. Çıktısı yalnız "noter için anahtar var mı: 1/0"; `rcodesign-verify` bunu `needs` ile alır, sır görmez ve imzalı uygulamayı çalıştırırken sırra ulaşamaz. |
| `publish` (Linux, hedef başına) | `s8-target.yml` | `S8_TEST_FEED_KEY` |

Çağıran iş akışlarındaki (`s8-release.yml`, `s8-mac.yml`) `secrets:` aktarımları ve çağrılan iş akışlarındaki `secrets:` bildirimleri kaldırıldı; sırlar artık çağıranın depo sırrı bağlamından geçmiyor. İşlerin `permissions` değerleri değişmedi. Değişiklik **CI'da sınanmadı** (hiçbir iş akışı tetiklenmedi); YAML ayrıştırması geçti. Çağrılan iş akışındaki bir işin `environment` bildirip ortam sırlarını doğrudan okuması GitHub'ın belgelenmiş davranışıdır, ama ilk gerçek koşuda doğrulanmalı.

**Gerçek anahtar eklenmeden ÖNCE depo ayarlarında açılması gereken iki ayar** (Settings → Environments → `release` ve Settings → Rules/Tags):
1. **`release` ortamında "Required reviewers"** (en az bir kişi; mümkünse "Prevent self-review"). Sırlar bu ortama eklenir; onaysız hiçbir iş onları görmez. Not: ortamı bildiren her iş onay bekler (bir etiket koşusunda 2 `sign` + 2 `claim` + 1 `rcodesign` + 4 `publish` = 9 onay; GitHub bunları tek tıkla toplu onaylatır).
2. **`s8-v*` için etiket koruması** (tag protection / tag ruleset): yalnız yetkili hesaplar bu kalıpta etiket oluşturabilsin. Aksi hâlde yazma izni olan biri etiketi kendi dalındaki düzenlenmiş betiklerle itebilir. Ek olarak ortamın "Deployment branches and tags" ayarı `s8-v*` etiketleriyle sınırlanmalıdır (üçüncü, isteğe bağlı kilit; `workflow_dispatch` için de geçerli).

Bu iki ayar yapılmadan gerçek p12/p8 eklenmemeli. Deneme bu ayarları kurmadı, ortamı oluşturmadı ve gerçek malzemeyle hiçbir şey koşturmadı.

Herkese açık depoda bugün gerçek imza sırları var (`MACOS_CERT_*`, `APPLE_NOTARY_*`; v2'nin yayın hattı için). Deneme iş akışları **bilerek başka adlar** okur (`MAC_CERT_*`, `APPLE_API_KEY_*`), `secrets: inherit` kullanmaz ve sırları adıyla geçirir; yani gerçek sırlar denemenin hiçbir işine ulaşmaz. REL-0.2 için gerçek sırları bu adlara bağlamak sahibin kararıdır ve ancak yukarıdaki ortam kurulduktan sonra yapılmalı.

**Temizlik listesi** (gözden geçirme bitince; `GH_REPO=<depo> ci/cleanup.sh` listeler, `--delete` siler, yalnız taslaklara dokunur):

| Depo | Kalan |
|---|---|
| `denizgolbas/faustian` (herkese açık) | etiket `s8-v0.0.3-cold`; onun taslak sürümü; sır `S8_TEST_FEED_KEY` (`gh secret delete S8_TEST_FEED_KEY -R denizgolbas/faustian`). `s8-feed` dalı orada henüz yok. |
| `denizgolbas/faustian-v3` (eski, özel) | etiketler `s8-v0.0.1`, `s8-v0.0.2-cold`, `s8-claim-1`, `s8-q-1`; taslak sürümler `s8-v0.0.1`, `s8-v0.0.2-cold`; dal `s8-feed`; sır `S8_TEST_FEED_KEY` (eski test anahtarı). |

Kurallar: s8 sürümleri hep **taslak** kalır (`release.sh upload` ve `claim.sh` taslak olmayan sürüme yazmayı reddeder); v2'nin etiketlerine ve sürümlerine hiçbir betik dokunmaz; yapıt adları `s8test-<hedef>-<sürüm>.<uzantı>` biçimindedir ve v2 güncelleyicisinin aradığı son eklerle (`-win32-x64.zip` gibi) eşleşmez.

Test anahtarları iki kez üretildi (özel depo için, sonra herkese açık depo için, commit `3bb1982`). Her seferinde kök anahtarın özel yarısı `keys.json` imzalandıktan sonra, sürüm anahtarının yerel kopyası da sır olarak yüklendikten sonra silindi.

## 7. Kabul ölçütleri

| Ölçüt | Durum |
|---|---|
| Altı yapıt temiz makinelerde kuruluyor ve açılıyor | **İşaretsiz.** §3.1'deki sonuçlar eski özel depodaki koşu numaralarına dayanıyor; günlük/özet dosyası depoda yok (kanıt eklenince işaretlenir). macOS yapıtları ad hoc imzalıydı. |
| MSIX WACK testini geçti | **Evet**, x64'te (eski özel depodaki koşu; kanıt dosyası bu dalda yok). arm64 koşucusunda WACK yok. |
| Sürüm derleme süresi ölçüldü | **Evet**, altı hedef için soğuk (§3.6). |
| T-0.7: paket başına duman betiği ve WACK çalıştırması | **Evet.** Snap betiği var ama snap'in kendisi henüz geçmedi. |
| REL-0.1 | **Kısmen.** Eksikler: web görünümü yok; Linux/Windows akış yayını CI'da değil bu Mac'ten doğrulandı; 3 değil 2 Mac havuzu koştu (kendi Mac'imiz yok); 10 turluk yarış Linux işleriyle yapıldı; `finalize` v3 varsayılan dal olmadıkça hiç tetiklenmez (bulgu 6); yarışı her seferinde aynı havuz kazandı. |
| REL-0.2 | **Hayır.** İmza Linux'ta yapıldı ve Mac'te doğrulandı, ama kendinden imzalı sertifikayla; noter ve `spctl` geçişi sahibin anahtarlarını bekliyor. |
| REL-0.7 | **Kısmen.** Soğuk süreler tamam; ılık süreler yalnız macOS; 3. havuz yok; 10 yerine 3 kuyruk örneği. |

## 8. Bekleyen ölçümler

**Durum:** sahip v3'ü beta.22 çıkana kadar durdurdu; koordinatör iş akışlarını kendisi denetleyip "başla" diyene kadar **hiçbir şey koşturulmayacak**.

**Örneklem kararı (koordinatör):** REL-0.7 "10 etiket koşusundan kuyruk süreleri" ister. Bu **3 etiket koşusuna indirildi**: 1 soğuk, ardından 2 ılık, sırayla. Neden: herkese açık depoda koşucular bütün v3 maddeleriyle paylaşılıyor ve her etiket koşusu 4 Linux/Windows + 2 Mac derlemesi başlatıyor; 10 koşu diğer maddelerin kuyruğunu ölçüm uğruna doldururdu. Sonuç dürüstçe "3 nokta" olarak okunmalı, dağılım olarak değil.

Komutlar `denizgolbas/faustian` deposunda, `item/y92dkr` dalının ucunda (birleştirildiyse `v3`'te) çalıştırılır; asla `main`'de değil. Etiket iş akışlarını kendisi başlatır. Biri bitmeden öbürü itilmez.

| Sıra | Komut | Doğruladığı / ölçtüğü |
|---:|---|---|
| 1 | `git tag s8-v0.0.4-cold && git push origin s8-v0.0.4-cold` | Altı hedefin soğuk süresi herkese açık koşucularda (Intel havuzu dahil); §10'daki denenmemiş her şey: yeni anahtarlar, snap düzeltmesi, Linux/Windows yayını, openssl imzası, yeni iş zincirleri |
| 2 | `git tag s8-v0.0.5 && git push origin s8-v0.0.5` | Altı hedefin ılık süresi; kuyruk örneği 2 |
| 3 | `git tag s8-v0.0.6 && git push origin s8-v0.0.6` | Ilık süre tekrarı; kuyruk örneği 3 |

Süreler: `GH_REPO=denizgolbas/faustian spikes/y92dkr/ci/times.sh <koşu kimlikleri>` ve her koşunun özet sayfası. Akış: `report` işindeki "Test feed" bölümü (`live for <etiket>: 6/6` beklenir; Mac hedefleri `s8-mac` koşusundan gelir).

Etikete bağlı olmayan kalanlar:

1. **`windows-11-arm`'da WACK:** imajda `appcert.exe` yok; koşu açılsa da çalışmaz.
2. **Noter onayı ve Gatekeeper geçişi (REL-0.2):** §6'daki ortam kurulup sahibin Apple sırları bağlanınca herhangi bir `s8-v*` etiketi yeter; `S8_EXPECT_GATEKEEPER=1` kendiliğinden devreye girer.
3. **Üçüncü Mac havuzu:** koşucu kurulup `S8_SELF_POOL=1` değişkeni konunca aynı etiket koşusu.
4. **`s8-finalize.yml`:** v3 varsayılan dal olmadıkça tetiklenemez (bulgu 6).
5. Merhaba-dünyaya web görünümü eklemek.

## 9. Herkese açık depo için güvenlik düzeni

Taşınmadan önce s8 iş akışları her adıma `contents: write` jetonu veriyordu ve `secrets: inherit` kullanıyordu. Herkese açık ürün deposunda bu, crates.io'dan gelen yüzlerce derleme betiğinin `main`'e itebilen ve sürüm açabilen bir jetonla çalışması demekti. Koordinatör koşuyu durdurdu; şu düzen kuruldu:

| Kural | Nasıl |
|---|---|
| Varsayılan salt-okunur | Yedi s8 iş akışının hepsinde iş akışı düzeyinde `permissions: contents: read`; yazma izni yalnız iş düzeyinde verilir. `GH_TOKEN` hiçbir yerde iş akışı ya da iş düzeyinde değil, yalnız onu kullanan adımda tanımlıdır. |
| Üçüncü taraf kodu çalıştıran işler yetkisiz | `build`, `smoke`, `snap`, `lint`, `tool`, Mac `build` ve `sign`, `rcodesign`: salt-okunur jeton, akış anahtarı yok, `persist-credentials: false`. |
| Yazabilen işler yalnız kendi betiklerimizi çalıştırır | `plan` (taslağı açar), hedef başına `publish`, havuz başına `claim` (Linux). Derleme çıktısı hiçbir şeyi **çalıştırmazlar**: yapıtlar yalnız özetlenir ve yüklenir. |
| Akış imzası derlenmiş araca muhtaç değil | `ci/feed-publish.sh` yalnız koşucunun python3 ve openssl'ini kullanır. `s8-rel verify` ayrı, salt-okunur `report` işinde koşar; böylece iki bağımsız uygulama aynı biçimde anlaşmış olur. |
| Sırlar adıyla | `secrets: inherit` yok. İmza ve akış sırları yalnız `environment: release` bildiren işlerde (§6) ve onların ilgili adımlarında okunur; anahtarlık, derlenen uygulama çalıştırılmadan önce silinir. |
| Girdiler kabuğa ifade olarak girmez | `run:` içinde hiç `${{ }}` yok; girdiler `env:` ile geçer. Etiket/sürüm sonu sabitlenmiş düzenli ifadeyle denetlenir. |
| Eylemler sabit | Bütün `uses:` satırları (resmî `actions/*` dahil) commit SHA'sına bağlı. |
| Jeton diske yazılmaz | Akış dalına push `http.extraheader` ile yapılır, yalnız `refs/heads/s8-feed`'e. |

Bu düzen bir bulguyu da değiştirdi: salt-okunur jeton **taslak sürümleri göremez**. Mac ayağının "zaten bitti mi?" ön denetimi artık `mac.done` varlığına değil, herkese açık akışa (bu etiket için iki Mac hedefi yayında mı) bakar. Claim'in kendisi yazabilen `claim` işinde kalır.

## 10. CI'da denenmemiş olanlar

Aşağıdakiler yazıldı ve gönderildi, ama **hiçbir CI koşusunda sınanmadı**. §8'deki 1. koşu hepsini birden sınar.

| Ne | Elimizdeki tek kanıt |
|---|---|
| Yeni test anahtarları (commit `3bb1982`) ve herkese açık depodaki `S8_TEST_FEED_KEY` sırrı | Yok. Sırrın `keys.json`'daki açık anahtarla eşleştiği CI'da doğrulanmadı; `feed-publish.sh` eşleşmezse yayınlamadan durur. |
| Snap düzeltmesi (`stage-packages` + `enable-patchelf`) | Yok. Önceki hâli kuruldu ama açılmadı. |
| Linux/Windows `publish` düzeltmesi | Önceki betik bu Mac'ten elle koştu (§3.5); iş akışındaki hâli koşmadı. |
| openssl ile akış imzası (`ci/feed-publish.sh`'ın yeni hâli) | Yalnız imza çekirdeği yerelde, `ubuntu:24.04` kapsayıcısında denendi (OpenSSL 3.0.13 imzaladı, `s8-rel verify` kabul etti). Betiğin bütünü (klon, CAS, push) bu hâliyle koşmadı. |
| En az yetkili iş zincirleri (§9): `s8-target.yml`'in yeni işleri, `s8-mac-pool.yml`, `report` işi, `ci/feed-check.sh`, `ci/cleanup.sh` | Yok; yalnız YAML ayrıştırması ve `bash -n`. |
| Yeni yapıt adları (`s8test-…`) ile duman betikleri | Yok. |
| Mac "zaten bitti mi?" denetiminin akışa bakan yeni hâli | Yok. |
| Metal Toolchain'i **kurma** yolu | Yok; bileşen her koşuda zaten vardı. |
| Başka bir havuzun claim'i kazanması | Yok (§3.2). |

Herkese açık depodaki tek koşu (`s8-v0.0.3-cold`, 51622143425 ve 51622142691) ikinci dakikada durduruldu ve ölçüm vermedi.

## 11. Üretim tasarımı için notlar (`s8-rel` bir denemedir)

`s8-rel` zincirin biçimini ve takası kanıtlar; üretim güncelleyicisi olarak **yetersizdir**. Gözden geçirmede bulunan açıklar, REL-1.4 (akış biçimi) ve REL-0.4 (güncelleyici) için girdi:

1. **Yeniden oynatma ve sürüm düşürme mümkün.** Akışın son kullanma tarihi ve tekdüze artan bir sayacı yok; `apply` akıştaki sürümü çalışan sürümle karşılaştırmıyor (`crates/s8-rel/src/main.rs`, `apply` kolu). Eski ama geçerli imzalı bir akışı sunabilen biri istemciyi eski, açıklı bir sürüme indirebilir. Üretimde: imzalı `expires`, imzalı artan `sequence`, istemcide "gördüğümden eskisini kabul etme" ve "çalışandan eskiye geçme" kuralları.
2. **`feed-add` sürümü düşürebilir.** Var olan hedef girdisinin üstüne, daha küçük sürümle bile yazar (`main.rs`, `feed-add` kolu). `xtask feed` bunu ancak açık bir "geri çek" komutuyla yapmalı.
3. **`notAfter` dizgi olarak karşılaştırılıyor** (`lib.rs`, `verify_chain`). `YYYY-MM-DD` biçimi bozuksa (ör. `2028-6-30` ya da boş) sonuç sessizce yanlış olur. Üretimde tarih ayrıştırılmalı, ayrışmayan anahtar reddedilmeli.
4. **`entry.file` temizlenmiyor** (`main.rs`, `apply`). İmzalı akıştan gelen ad doğrudan `--dir` ile birleştiriliyor; `../` içeren bir ad dizinin dışını gösterebilir. İmza bunu sınırlıyor ama savunma tek katman kalmamalı: yalnız yalın dosya adı kabul edilmeli.
5. İstemci saatine güveniliyor (`today()`); saat geri alınırsa süresi dolmuş anahtar geçerli görünür. Üretimde son görülen akış zamanı da saklanmalı.

## 12. Lisans taraması (inceleme düzeltmesi)

`spikes/y92dkr/deny.toml` eklendi: `spikes/s4/deny.toml` ile aynı izin listesi (MIT, Apache-2.0, BSD-2/3, ISC, Unicode-3.0, Unicode-DFS-2016, Zlib, CC0-1.0, Unlicense, MPL-2.0); listede olmayan her şey, GPL/AGPL/LGPL/SSPL ve lisanssız sandıklar dahil, reddedilir. CI: `s8-release.yml` içindeki `licences` işi `cargo deny --locked check licenses bans sources` koşar (etiket tetiklidir; bu iş akışı itmede ateşlenmez).

**Yerel sonuç** (cargo-deny 0.22.3, bu Mac, `spikes/y92dkr/Cargo.lock`, GPUI 0.3.0 ağacı dahil, tüm özellikler): `licenses ok, bans ok, sources ok`. Envanter: MIT, Apache-2.0 (± LLVM istisnası), BSD-1/2/3, BSL-1.0, CC0-1.0, ISC, MIT-0, MPL-2.0, Unicode-3.0, Unlicense, Zlib, 0BSD. Listede GPL-2.0-only (`self_cell`) ve LGPL-2.1-or-later (`r-efi`) da görünür, ama ikisi de **VEYA** ifadesinin bir kolu (`Apache-2.0 OR GPL-2.0-only`; `MIT OR Apache-2.0 OR LGPL-2.1-or-later`); izinli kol seçildiği için kabul edildi, yani bu sandıklar GPL/LGPL altında kullanılmıyor. Yalnız-GPL/AGPL bağımlılık yok.

**Güvenlik uyarıları (`advisories`) ayrı ve geçmedi:** `RUSTSEC-2026-0620`, `curve25519-dalek 4.1.3` (`ed25519-dalek 2.2.0` üzerinden `s8-rel`'e gelir); yalnız AVX-512 arka ucunu etkiler. Bu arka uç nightly/özel `--cfg` ya da `target-cpu=native` ister; hat kararlı sürümle ve bu bayraklar olmadan derliyor. `ed25519-dalek 2.2.0` `curve25519-dalek ^4` istediği için bu kilit dosyasında yükseltme yok. Bu yüzden CI kapısı yalnız lisans/yasak/kaynak denetimidir; uyarı ürün kilit dosyası yeniden kullanılmadan önce ele alınmalı (düzeltilmiş bir sürüme geçiş).
