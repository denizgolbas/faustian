# S9: MSIX breakaway — rapor (2n1p85, REL-0.3, REL-0.8, T-0.7)

Durum: **ara rapor.** Bir CI koşusu tamamlandı (x64 ve arm64). İkinci koşu, deponun GitHub Actions
kotası dolduğu için başlamadı; aşağıda "Eksik" başlığında ne kaldığı yazıyor.

## Soru ve kısa yanıt

**Soru:** Paketli (MSIX) bir uygulamanın başlattığı süreçlerin `npm i -g`, `pip install --user`,
`setx` ve `gh` yazmaları, hiçbir dışlama (`unvirtualizedResources`) olmadan gerçek profile düşer mi?

**Yanıt: evet** — ölçülen iki sistemde (yapı 26100 x64 ve 26200 arm64), yalnızca `runFullTrust`
isteyen manifestle. Ama beklenen nedenle değil:

- `BREAKAWAY_ENABLE_PROCESS_TREE` bayrağı **gözlenebilir bir fark yaratmadı**. Bayraksız, `ENABLE`,
  `DISABLE` ve `OVERRIDE` koşularının hepsi aynı sonucu verdi.
- Belirleyici olan sürecin **exe'sinin nerede durduğu**:
  - Paketin içindeki exe (`s9.exe`, yani ileride `faustiand.exe`, `faustian-term.exe`): hangi
    bayrakla başlatılırsa başlatılsın paket kimliğini taşıyor, yazmaları sanallaştırılıyor.
  - Paketin dışındaki exe'ler (`cmd.exe` ve altındaki `node`, `python`, `setx`, `gh`): yazmaları
    gerçek profile düşüyor.

**Geçici sonuç: A** (breakaway yeterli; dışlama gerekmiyor). Seçilen manifest:
[`spikes/2n1p85/msix/AppxManifest.xml`](../../spikes/2n1p85/msix/AppxManifest.xml) — yalnızca
`runFullTrust`, dışlama yok, `MinVersion 10.0.17763.0`.

"Geçici" çünkü: bayrağın etkisi ayırt edilemedi, gerçek bir "paket içinde tutulan" kontrol koşusu
henüz yok, koşucu süreçleri yönetici yetkisiyle çalışıyor ve Windows 10 hiç ölçülmedi. Bunlar
kapanmadan A kesinleşmiş sayılmamalı (bkz. "Eksik").

## Düzenek

- Tek bir Rust exe'si (`s9.exe`, bağımlılıksız) her rolü oynar: `launch` (paketli `Faustian.exe`),
  `hub` (`faustiand`), `term` (`faustian-term`, ConPTY), `probe`, `beat`.
- Zincir: paket dışındaki PowerShell → uygulama takma adı `faustian-s9.exe` → `launch` →
  (`PROC_THREAD_ATTRIBUTE_DESKTOP_APP_POLICY` ile) `hub` → denetim komutları.
  - `direct`: `hub → cmd.exe /c …`
  - `conpty`: `hub → s9.exe term → ConPTY → cmd.exe /c …`
- Denetimi paket dışında koşan [`scripts/checks.ps1`](../../spikes/2n1p85/scripts/checks.ps1)
  yapar: gerçek `%APPDATA%` ve `HKCU` ile paketin özel kopyasına
  (`%LOCALAPPDATA%\Packages\<PFN>\LocalCache\Roaming`) bakar.
- Paket atılacak bir sertifikayla imzalandı ve yalnızca o koşucuda güvenilir kılındı.

| | x64 | arm64 |
|---|---|---|
| Koşucu | `windows-2025` | `windows-11-arm` |
| İşletim sistemi | Windows Server 2025 Datacenter 10.0.26100 | Windows 11 Enterprise 10.0.26200 |
| node / npm | 22.24.0 / 10.9.9 | 24.24.0 / 11.21.3 |
| Python | 3.12.10 | 3.13.17 |
| gh | 2.107.0 | 2.107.0 |

Not: x64 koşucusu Windows 11 istemcisi değil, aynı yapının (26100) sunucu sürümü. Plan "Windows 11
24H2 x64" diyordu; GitHub'ın barındırdığı x64 Windows 11 istemci koşucusu yok.

Koşu: `s9-msix` iş akışı, koşu 51616054011, commit `63a1b73`. Ham çıktılar:
[`s9/run1/x64`](s9/run1/x64) ve [`s9/run1/arm64`](s9/run1/arm64) (`summary.md`, `results.json`,
doldurulmuş `AppxManifest.xml`, WACK raporu).

## 8 denetimin çıktısı

x64 ve arm64'te sonuçlar birebir aynı. "Gerçek" = yazma gerçek profilde bulundu.

| # | Denetim | ENABLE, `direct` | ENABLE, `conpty` | Bayraksız | Sonuç |
|---|---|---|---|---|---|
| 1 | `npm i -g cowsay` → gerçek `%APPDATA%\npm` | gerçek | gerçek | gerçek | geçti |
| 2 | `pip install --user cowsay` → gerçek `%APPDATA%\Python` | gerçek | gerçek | gerçek | geçti |
| 3 | `setx` → gerçek `HKCU\Environment` | gerçek | gerçek | gerçek | geçti |
| 4 | `gh auth status` gerçek `%APPDATA%\GitHub CLI\hosts.yml` dosyasını okur; `gh config set` gerçek `config.yml` dosyasına yazar | okudu, gerçek | okudu, gerçek | okudu, gerçek | geçti |
| 5 | Ayrılmış kabuk ConPTY altında çalışır | — | çalıştı (çıkış 0, çıktı okundu) | çalıştı | geçti |
| 6 | Hub, kurulum klasöründeki (`C:\Program Files\WindowsApps\…`) exe'yi yoluyla çalıştırır | çalıştı | çalıştı | çalıştı | geçti |
| 7 | MSIX güncellemesinden sonra çalışan alt süreçler | aşağıda | | | **kısmen** |
| 8 | WACK | aşağıda | | | x64: UYARI (engelleyici hata yok); arm64: **koşmadı** |

Hiçbir koşuda yazma paketin özel kopyasına düşmedi (npm, pip, gh için `private = False`).

**Kontrol hakkında dürüst not.** Plan "bayraksız koşu kontrol olsun" diyordu. Bayraksız koşu da
gerçek profile yazdığı için kontrol işlevi görmedi: 1–4. denetimler bayrağın işe yaradığını
**göstermiyor**, yalnızca bu zincirde yazmaların sanallaştırılmadığını gösteriyor.
Sanallaştırmanın açık olduğunun kanıtı aynı koşuların içinde: paketin kendi exe'si (`launch`, `hub`,
`probe`) `%APPDATA%\S9Probe` ve `HKCU\Software\S9Probe` altına yazdı; altı koşunun hepsinde dosya
özel kopyaya düştü, gerçek profilde dosya da kayıt değeri de yoktu.

### Süreç kimliği (altı koşu, iki mimari, hepsi aynı)

| Süreç | Exe | Paket kimliği | Kendi dosya yazması | Kendi HKCU yazması |
|---|---|---|---|---|
| `launch` | paket içi | var | özel kopya | gerçekte yok |
| `hub` (ENABLE / bayraksız / OVERRIDE / DISABLE) | paket içi | var | özel kopya | gerçekte yok |
| hub'ın çocuğu `probe` | paket içi | var | özel kopya | gerçekte yok |
| onun çocuğu `probe` | paket içi | var | özel kopya | gerçekte yok |
| `cmd.exe` ve altındakiler | paket dışı | ölçülmedi | gerçek | gerçek |

v3 tasarımı için anlamı:
- `faustiand.exe` ve `faustian-term.exe` paketin içinde durduğu sürece **paketin içinde kalır**
  (`ENABLE` onları dışarı çıkarmaz). Kendi yazmaları `%APPDATA%` altına giderse sanallaştırılır;
  `~\.faustian` altına yazdıkları için sorun değil (plan §3.6).
- Kabuklar, ajan CLI'ları, `npm`, `git` paket dışı exe'ler olduğundan gerçek profili görür.

### Denetim 7: güncelleme sırasında çalışan alt süreçler

`launch → hub` çalışırken ve hub'ın iki çocuğu saniyede bir satır yazarken `0.0.1.0 → 0.0.2.0`:

| Adım | x64 ve arm64 |
|---|---|
| `Add-AppxPackage` (zorlamasız) | **başarısız**: `0x80073D02` (kaynaklar kullanımda) |
| `Add-AppxPackage -ForceApplicationShutdown` | başarılı |
| `launch`, `hub` (paket içi exe) | **öldürüldü** |
| hub'ın çocuğu, paket içi exe (`s9.exe beat`) | **öldürüldü** (son satırı 8. saniyede; o ana dek kendi exe'sini başlatabiliyordu) |
| hub'ın çocuğu, `cmd.exe` döngüsü | **yaşıyor**, her turda yeni süreç (`ping`) başlatabiliyor |
| Eski kurulum klasörü | silindi |
| Takma ad | yeni sürümü çalıştırıyor (`…_0.0.2.0_…`) |

Yani "çalışan çocuklar yeniden başlatmaya kadar çalışır" yalnızca **paket dışı exe'ler** için doğru.
Zorla güncellemede paketin kendi exe'leri (`faustiand`, `faustian-term`) kapatılır. `faustian-term`
kapanınca altındaki ConPTY kabuklarına ne olduğu **ölçülmedi** (ikinci koşunun işiydi).
Mağaza güncellemeleri uygulama çalışırken zorlamaz; zorlamasız güncelleme burada da reddedildi.

### Denetim 8: WACK (x64)

`appcert.exe test`, genel sonuç **WARNING**. 24 testin 22'si geçti.

| Sonuç | Test | Not |
|---|---|---|
| FAIL (isteğe bağlı test) | Blocked executables | `s9.exe` içinde `CreateProcessW` ve `cmd.exe` başvurusu. v2 paketi de aynı uyarıyı alıyor; tam güvenli masaüstü uygulamaları buna bağlı tutulmuyor (v2 `windows.yml` notu). |
| WARNING | DPIAwarenessValidation | Deneme exe'sinde DPI bildirimi yok. Gerçek uygulamada olacak. |

Rapor: [`s9/run1/x64/wack-report.xml`](s9/run1/x64/wack-report.xml).

arm64: barındırılan `windows-11-arm` imajında `appcert.exe` yok; WACK orada **koşmadı**. İş akışına
SDK'nın bu özelliğini kurmayı deneyen bir adım eklendi, ama henüz hiç koşmadı.

## REL-0.8: "Faustian Preview" kimliği

| Ölçüt | Durum |
|---|---|
| Ad Partner Center'da ayrıldı | **Yapılmadı.** Sahibin Partner Center hesabı gerekiyor; ajan yapamaz. |
| Kimlik değerleri CI değişkeni | **Yapılmadı** (ayırmaya bağlı). İş akışı şu depo değişkenlerini okumaya hazır: `MSIX_PREVIEW_IDENTITY_NAME`, `MSIX_PREVIEW_PUBLISHER`, `MSIX_PREVIEW_PUBLISHER_DISPLAY_NAME`. Yoksa yer tutucu kullanılır. |
| Hello-world MSIX'i WACK'ten geçer | x64: WARNING, engelleyici hata yok. arm64: koşmadı. |
| Preview PFN kaydedildi | **Hayır.** Koşulardaki `Faustian.Preview.Local_v294ztbcsr9pr` yer tutucu kimliğin PFN'sidir, gerçek değil. Gerçek PFN, ad ayrılınca Partner Center'da görünür. |

## Eksik (kota açılınca)

İkinci koşu (51617854847, commit `ce72331`) başlamadı: "recent account payments have failed or your
spending limit needs to be increased". Aynı anda başka maddelerin koşuları da aynı hatayla düştü.
`ce72331` ile gelen betik ve exe değişiklikleri **CI'da hiç koşmadı**; yalnızca yerelde
`cargo clippy --target x86_64-pc-windows-msvc` ve `cargo test` geçti, PowerShell kısmı hiç denenmedi.

O koşunun yanıtlayacağı sorular:

1. **Gerçek kontrol.** Komut `OVERRIDE|DISABLE_PROCESS_TREE` ile paket içinde tutulunca yazmalar
   özel kopyaya düşüyor mu (`attr-inside`)? Düşüyorsa 1–4 ayırt edici olur.
2. **Paket dışı exe'nin kimliği.** `s9.exe` kopyası paket dışından çalışınca paket kimliği var mı;
   `Invoke-CommandInDesktopPackage` ile `-PreventBreakaway` farkı.
3. **`DISABLE` neden etkisizdi?** Bu koşuda `DISABLE` yalnızca `conpty` ile denendi ve yazmalar
   yine gerçek profile düştü.
4. **Güncellemede ConPTY kabukları:** `faustian-term` paket içinden ve paket dışı bir kopyadan.
5. **arm64 WACK.**

Bu maddede ölçülemeyenler:

- **Yönetici olmayan kullanıcı.** Koşucu süreçleri yükseltilmiş (`runneradmin`) çalışıyor. Sonucun
  sıradan kullanıcıda aynı olduğu ölçülmedi. Bu en önemli açık: v2'nin `STORE.md` dosyası "uygulamanın
  başlattığı programlar sanallaştırmayı devralır" diyor; buradaki ölçüm bunun tersini gösteriyor.
  İkisinden biri yanlış ya da fark yükseltmeden geliyor.
- **Windows 10.** Barındırılan Windows 10 koşucusu yok. `MinVersion 10.0.17763.0` iddiası (00 Q27,
  Windows 10 kullanıcıları geri gelsin) **doğrulanmadı**. `windows-2022` (yapı 20348) bir ara veri
  noktası verebilir.
- **Mağaza sertifikasyonu.** WACK yereldeki ön denetimdir; Mağaza'nın bu pakete ne diyeceği ancak
  gönderimle öğrenilir.

## Öneriler

1. P1 için A manifestiyle ilerleyin; B manifesti (v2'nin dışlamaları) yedek olarak dursun.
2. `ENABLE_PROCESS_TREE` bayrağını yine de geçin: belgeli, bedeli yok. Ama tasarım ona **dayanmasın**;
   ölçüme göre işi yapan şey, kabukların ve ajanların paket dışı exe olması.
3. `faustiand` ve `faustian-term` `%APPDATA%` ya da `HKCU` altına kendi başına yazmasın; yazarsa
   paketin özel kopyasına gider.
4. G0'dan önce yönetici olmayan gerçek bir Windows 11 makinesinde `checks.ps1` bir kez koşulsun.
5. Başka maddeye not (bu maddenin işi değil): v2 paketinin dışlamalara gerçekten ihtiyacı olup
   olmadığı aynı betikle, v2'nin `MSIX_VIRTUALIZATION=full` derlemesinde ölçülebilir.
