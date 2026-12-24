# S9: MSIX breakaway: rapor (2n1p85; REL-0.3, REL-0.8, T-0.7)

## Kısa yanıt

**Evet. Sonuç A.** Yalnızca `runFullTrust` isteyen, hiçbir dışlama ve `unvirtualizedResources`
içermeyen bir paketten başlatılan kabuklarda `npm i -g`, `pip install --user`, `setx` ve
`gh` gerçek profile yazıyor. Bu, ölçülen dört düzenin hepsinde böyle: x64 ve arm64, her ikisinde
yönetici ve standart kullanıcı. Düzenler arasında tek fark güncelleme denetiminde (7).

Seçilen manifest:
[`spikes/2n1p85/msix/AppxManifest.xml`](../../spikes/2n1p85/msix/AppxManifest.xml). Yalnızca
`runFullTrust` istiyor, dışlama yok, `MinVersion 10.0.17763.0`.

Ölçülen davranış, planın varsaydığından biraz farklı:

1. **Süreci paketin içinde ya da dışında tutan, exe'nin nerede durduğu.** Paket içindeki bir süreç
   paket dışındaki bir exe'yi (`cmd.exe`, `node`, `python`, `gh`, `setx`) başlattığında, bu exe
   **hiç bayrak verilmeden de** paket dışında çalışıyor: paket kimliği yok, yazmaları gerçek
   profile gidiyor. Paketin kendi exe'leri ise hangi bayrakla başlatılırsa başlatılsın paket
   kimliğini taşıyor.
2. **`ENABLE_PROCESS_TREE` bayrağı varsayılanı açıkça yazıyor.** `DISABLE_PROCESS_TREE` ise etkili.
   Hub `DISABLE` ile başlatılınca, onun başlattığı paket dışı exe'ler de pakette kalıyor ve
   yazmaları sanallaştırılıyor. Bu ayar torunlara da geçiyor. Yani `faustiand`'a `ENABLE` vermek
   bedelsiz bir sigorta: miras kalmış bir `DISABLE`'ı geçersiz kılıyor.
3. **Kontrol ancak "taze" klasörde ayırt ediyor.** MSIX, paket dışında zaten var olan bir klasöre
   ya da kayıt anahtarına yapılan yazmayı paket içinden de gerçek profile bırakıyor. Yeni
   oluşturulan klasör ve anahtarlar sanallaştırılıyor. Bu yüzden:
   - `npm` ve `pip` yalnızca klasörleri önceden silinmiş koşularda ayırt edici. Yeni bir hesapta
     da durum bu.
   - `setx` (`HKCU\Environment` hep var) ve `gh config set` (`%APPDATA%\GitHub CLI` oturum
     dosyası yüzünden var) paket içinde tutulduğunda bile gerçek profile yazdı. Bu ikisi için
     kontrol ayırt etmiyor.

## Düzenek

- Tek bir Rust exe'si (`s9.exe`, bağımlılık yok) bütün rolleri oynuyor:
  - `launch`: paketli `Faustian.exe`.
  - `hub`: `faustiand`.
  - `term`: `faustian-term`, ConPTY.
  - `probe` ve `beat`.
- Zincir: paket dışındaki PowerShell → takma ad `faustian-s9.exe` → `launch` →
  (`PROC_THREAD_ATTRIBUTE_DESKTOP_APP_POLICY` ile) `hub` → denetim komutları.
  - `direct`: `hub → cmd.exe /c …`
  - `conpty`: `hub → s9.exe term → ConPTY → cmd.exe /c …`
  - `attr-<p>`: hub `cmd.exe`'yi doğrudan `<p>` ilkesiyle başlatır.
  - `attr-inside` (`OVERRIDE|DISABLE_PROCESS_TREE`) komutu pakette tutan **kontroldür**.
- **Sondalar.** Her sonda paket kimliği olup olmadığını söylüyor, `%APPDATA%\S9Probe` altına bir
  dosya ve `HKCU\Software\S9Probe` altına bir değer yazıyor. Paketin exe'si de, aynı exe'nin
  paket dışındaki kopyası da sonda olarak çalışıyor; dış kopya ayrıca dört ilkenin her biriyle
  başlatılıyor. Torunları da ölçülüyor.
- Denetimi [`scripts/checks.ps1`](../../spikes/2n1p85/scripts/checks.ps1) yapıyor (T-0.7):
  - Paketin dışında koşuyor.
  - Gerçek `%APPDATA%` ve `HKCU`'ya, bir de paketin özel kopyasına
    (`%LOCALAPPDATA%\Packages\<PFN>\LocalCache\Roaming`) bakıyor.
  - Toplam 16 koşu yapıyor. Bunların 5'i "taze": `%APPDATA%\npm` ve `%APPDATA%\Python` önce siliniyor.
- **Standart kullanıcı.** İş akışı yeni bir yerel hesap açıyor: yönetici değil, bütünlük düzeyi
  Medium. Bir zamanlanmış görevle o hesapta oturum açıyor. Paket o hesaba kuruluyor ve
  `checks.ps1` orada koşuyor.
- Paket atılacak bir sertifikayla imzalandı. Sertifikaya yalnızca o koşucuda güveniliyor.

| | x64 | arm64 |
|---|---|---|
| Koşucu | `windows-2025` | `windows-11-arm` |
| İşletim sistemi | Windows Server 2025 Datacenter 10.0.26100 | Windows 11 Enterprise 10.0.26200 |
| node / npm | 22.24.0 / 10.9.9 | 24.24.0 / 11.21.3 |
| Python | 3.12.10 | 3.13.17 |
| gh | 2.107.0 | 2.107.0 |

Kaynak koşu: `denizgolbas/faustian`, `s9-msix` iş akışı, koşu 51624334879. Ham çıktılar
[`s9/run2/`](s9/run2) altında, her düzen için `summary.md` ve `results.json`:
[`x64`](s9/run2/x64), [`x64-user`](s9/run2/x64-user), [`arm64`](s9/run2/arm64),
[`arm64-user`](s9/run2/arm64-user).
İlk koşunun (51616054011, eski özel depo) çıktıları [`s9/run1/`](s9/run1) altında. Onun bulguları bu
koşuyla tutarlı ama kontrolü yoktu.

## 8 denetimin çıktısı

Aşağıdaki tablo taze koşulara göre. "Gerçek", yazmanın gerçek profilde bulunduğu anlamına geliyor.
Dört düzenin (x64, x64 standart kullanıcı, arm64, arm64 standart kullanıcı) hepsinde aynı.

| # | Denetim | ENABLE `direct` | ENABLE `conpty` | Bayraksız | Kontrol (pakette tutulan) | Sonuç |
|---|---|---|---|---|---|---|
| 1 | `npm i -g cowsay` → `%APPDATA%\npm` | gerçek | gerçek | gerçek | **özel kopya** | geçti |
| 2 | `pip install --user cowsay` → `%APPDATA%\Python` | gerçek | gerçek | gerçek | **özel kopya** | geçti |
| 3 | `setx` → `HKCU\Environment` | gerçek | gerçek | gerçek | gerçek | gerçeğe yazıyor; kontrol ayırt etmiyor |
| 4a | `gh auth status` gerçek `hosts.yml` dosyasını okur | okudu | okudu | — | — | geçti |
| 4b | `gh config set` → `%APPDATA%\GitHub CLI` | gerçek | gerçek | gerçek | gerçek | gerçeğe yazıyor; kontrol ayırt etmiyor |
| 5 | Kabuk ConPTY altında çalışır | — | çıkış 0, çıktı okundu | | | geçti |
| 6 | Hub, `C:\Program Files\WindowsApps\…` içindeki exe'yi yoluyla çalıştırır | çalıştı (torunu da) | çalıştı | | | geçti |
| 7 | Güncelleme sırasında çalışan çocuklar | aşağıda | | | | kısmen |
| 8 | WACK | x64 ve arm64 paketi: WARNING, engelleyici hata yok | | | | geçti |

`gh auth status` bütün koşularda 1 ile çıktı. Sahte bir jeton kullanıldığı için bu beklenen sonuç;
çıktıdaki hesap adı, gerçek `hosts.yml` dosyasının okunduğunu gösteriyor.

### Sondalar: kim pakette?

`P` paket kimliği olan süreç, `-` paket kimliği olmayan süreç. Sonraki iki harf dosya ve HKCU
yazmasının nereye düştüğünü gösteriyor: `R` gerçek profil, `V` sanallaştırılmış. 16 koşunun ve
4 düzenin hepsinde tablo aynı.

| Sonda | Hub: bayraksız / ENABLE / OVERRIDE | Hub: DISABLE | `cmd` pakette tutulunca (`attr-inside`) |
|---|---|---|---|
| `launch`, `hub`, paket exe'si ve torunu | P V V | P V V | P V V |
| paket dışı exe ve torunu (doğrudan ya da `cmd.exe` üzerinden) | **- R R** | P V V | P V V |
| dış exe, `ENABLE` ile başlatılmış | - R R | - R R | - R R |
| dış exe, `DISABLE` ile başlatılmış | P V V | P V V | P V V |
| dış exe, `OVERRIDE` ile başlatılmış | P V V | P V V | P V V |
| ↳ onun torunu | - R R | P V V | - R R |
| dış exe, `OVERRIDE\|DISABLE` ile başlatılmış (ve torunu) | P V V | P V V | P V V |

Windows'un kendi aracı da aynı resmi veriyor. `Invoke-CommandInDesktopPackage` dış exe'yi pakette
başlatıyor (`P V V`), ama onun torunu paketten çıkıyor (`- R R`). `-PreventBreakaway` verilince
torun da pakette kalıyor.

Bu tablo planın iki açık sorusunu kapatıyor (§3.6):
- Sayfadaki "ENABLE, ilke verilmemiş süreçlerin varsayılanıdır" satırı **doğru**.
- `OVERRIDE` süreci pakete **sokuyor**, yani dışarı çıkarmıyor. Tur 2'deki düzeltme doğru:
  `OVERRIDE` yalnızca o sürece uygulanıyor, torunu yine dışarı çıkıyor.

STORE.md'deki "breakaway, sanallaştırmadan çıkış yolu olarak belgelenmemiştir" uyarısı ise
ölçümle cevaplandı. Paket dışı exe'ler paketten çıkıyor ve gerçek profile yazıyor; bunu
`DISABLE` ve `OVERRIDE` ile tersine çevirmek de mümkün.

### Denetim 7: güncelleme sırasında çalışan alt süreçler

Ölçüm düzeni şöyle: `launch → hub` çalışıyor. Hub'ın altında beş çocuk var ve her biri saniyede
bir satır yazıyor:
- paket exe'si,
- dış exe,
- `cmd.exe` döngüsü,
- paket exe'sinin barındırdığı ConPTY kabuğu,
- dış exe'nin barındırdığı ConPTY kabuğu.

Bu sırada paket `0.0.1.0` sürümünden `0.0.2.0` sürümüne güncelleniyor.

| | Yönetici (x64, arm64) | Standart kullanıcı (x64, arm64) |
|---|---|---|
| `Add-AppxPackage` (zorlamasız) | **reddedildi** `0x80073D02` | **başarılı** |
| `-ForceApplicationShutdown` | gerekti, başarılı | gerekmedi |
| `launch`, `hub`, paket exe'si çocuk | **öldürüldü** | yaşıyor |
| paket exe'sinin barındırdığı ConPTY kabuğu | **öldü** (barındıran öldüğü için) | yaşıyor |
| dış exe, `cmd.exe`, dış exe'nin ConPTY kabuğu | yaşıyor | yaşıyor |
| eski paket exe'si kendi exe yolunu yeniden başlatabiliyor mu | ölmeden önce evet | **hayır** (`err 3`, eski klasör yok) |
| güncellemeden sonra takma ad | yeni sürümü çalıştırıyor | **açılamıyor** ("dosya başka bir süreç tarafından kullanılıyor"), eski süreçler sürdükçe |

v3 için anlamı:
- Paket dışı süreçler (kabuklar, ajanlar, `npm`, `git`) güncellemeden etkilenmiyor.
- Paketin kendi süreçleri iki şekilde etkileniyor:
  - Zorla güncellemede öldürülüyorlar. `faustian-term` paket içinde olduğu için onun ConPTY
    kabukları da ölüyor.
  - Zorlamasız güncellemede yaşıyorlar, ama kendi exe yollarını artık başlatamıyorlar ve takma ad
    kullanılamıyor.
- Sonuç olarak güncellemeden sonra `faustiand` yeniden başlatılmalı. Yeni süreçler takma ad
  üzerinden, eski süreçler kapandıktan sonra açılmalı.
- `faustian-term`'ü paket dışına kopyalamak, kabukları güncellemeye dayanıklı kılıyor: dış exe'nin
  barındırdığı ConPTY kabuğu her durumda yaşadı. Bu bir tasarım sorusu (bkz. "Başka maddeye").

Yönetici ile standart kullanıcı arasındaki farkın nedeni ölçülmedi.

### Denetim 8: WACK

`appcert.exe test` x64 koşucusunda koştu. arm64 imajında WACK yok, `winget` de yok; bu yüzden
arm64 paketi x64'te çapraz derlenip denetlendi. İki pakette sonuç aynı: **WARNING**, 24 testin 22'si
geçti.

| Sonuç | Test | Not |
|---|---|---|
| FAIL (isteğe bağlı test) | Blocked executables | `s9.exe` içinde `CreateProcessW` ve `cmd.exe` başvurusu var. v2 paketi de aynı uyarıyı alıyor; tam güvenli masaüstü uygulamaları bu teste bağlı değil. |
| WARNING | DPIAwarenessValidation | Deneme exe'sinde DPI bildirimi yok. Gerçek uygulamada olacak. |

Raporlar: [`s9/run2/x64/wack-report.xml`](s9/run2/x64/wack-report.xml),
[`s9/run2/arm64/wack-report.xml`](s9/run2/arm64/wack-report.xml).

## REL-0.8: "Faustian Preview" kimliği

| Ölçüt | Durum |
|---|---|
| Ad Partner Center'da ayrıldı | **Yapılmadı.** Sahibin Partner Center hesabı gerekiyor. |
| Kimlik değerleri CI değişkeni olarak tanımlı | **Yapılmadı** (ad ayrılmasına bağlı). İş akışı `MSIX_PREVIEW_IDENTITY_NAME`, `MSIX_PREVIEW_PUBLISHER` ve `MSIX_PREVIEW_PUBLISHER_DISPLAY_NAME` değişkenlerini okuyor; tanımlı değilse yer tutucu kullanıyor. |
| Hello-world MSIX'i WACK'ten geçiyor | Evet, x64 ve arm64. Sonuç WARNING, engelleyici hata yok. Yer tutucu kimlikle denendi. |
| Preview PFN kaydedildi | **Hayır.** `Faustian.Preview.Local_v294ztbcsr9pr` yer tutucu kimliğin PFN'si. |

Sahibin yapacakları şunlar:
1. Partner Center'da "Faustian Preview" adını ayırmak.
2. Ürün kimliği sayfasındaki üç değeri `denizgolbas/faustian` deposuna değişken olarak eklemek.
3. `s9-msix` iş akışını yeniden koşmak. Gerçek PFN, `Install` adımının çıktısında görünür.

## Ölçülemeyenler

- **Windows 10.** Barındırılan Windows 10 koşucusu yok. `MinVersion 10.0.17763.0` iddiası (00 Q27)
  doğrulanmadı. API 1703'ten beri belgeli, ama davranış eski yapılarda ölçülmedi.
- **x64'te Windows 11 istemcisi.** Plan "Windows 11 24H2 x64" diyor. Ölçüm aynı yapının (26100)
  sunucu sürümünde yapıldı. arm64 tarafı gerçek bir Windows 11 istemcisi.
- **Mağaza sertifikasyonu.** WACK yerel bir ön denetim. Mağaza'nın bu paket için ne diyeceği ancak
  gönderimle öğrenilir.
- **Etkileşimli oturum.** Standart kullanıcı toplu iş oturumunda (zamanlanmış görev) koştu, masaüstü
  oturumunda değil.

## Öneriler

1. **P1'de A manifesti kullanılsın.** B manifesti (v2'nin dışlamaları) yedek olarak dursun.
   Windows 10 kararı (Q27) önce Windows 10'da bir ölçüm gerektiriyor.
2. **`faustiand` hep `ENABLE_PROCESS_TREE` ile başlatılsın.** Varsayılanı açıkça yazıyor ve miras
   kalmış bir `DISABLE`'a karşı koruyor.
3. **Paket içindeki süreçler kendileri `%APPDATA%` ya da `HKCU` altında yeni klasör veya anahtar
   açmasın.** Açılan her şey özel kopyaya gidiyor ve başka programlar onu görmüyor. `~\.faustian`
   altına yazmak sorun değil.
4. **Güncelleme akışı:** önce `faustiand` yeniden başlatılsın, yeni süreçler takma ad üzerinden
   açılsın.

## Başka maddeye notlar (bu maddenin işi değil)

- **REL-1.12 / güncelleyici:** `faustian-term` paket dışına kopyalanırsa kabuklar zorla güncellemeyi
  atlatıyor. Ama o zaman o kopyanın güncellenmesi ve imzası ayrı bir iş olur. Tartışılmalı.
- **v2:** v2'nin dışlamalarından `HKCU\Environment` ve `%APPDATA%\GitHub CLI` gibi önceden var olan
  yerler büyük olasılıkla gereksiz. Gerekli olanlar, yeni hesapta henüz var olmayan klasörler
  (`npm`, `Python`). Aynı betik v2'nin `MSIX_VIRTUALIZATION=full` derlemesinde koşturulursa bu
  kesinleşir.
