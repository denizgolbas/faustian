# S1 raporu, odak devri parçası: focus.enter/leave, ayrılmış kısayollar, F6 (h5mf9j; UI-S1.7)

S1 raporunun bütünü d264ax'in (UI-S1.11). Bu dosya yalnız odak devrinin payı: işletim sistemi başına sonuç ve sonraki işlere kalan sorunlar. Ayrıntı ve yöntem: [`spikes/h5mf9j/RAPOR.md`](../../spikes/h5mf9j/RAPOR.md). PR: #171.

## Sonuç

Klavye odağı yerel kabuk ile bir web adası arasında üç barındırıcıda da gidip geliyor: Tab yerel → ada → yerel (Shift+Tab ile tersi), F6 ile bölgeler, ada odaktayken uygulamanın ayrılmış tuşları. Ortak mantık `crates/s1-focus` (`Handover`, `focus.js`, tek test betiği); barındırıcıya özgü olan yalnız klavyeyi taşıyan işletim sistemi çağrıları.

- Linux ve Windows: CI'da, gerçek tuş basışlarıyla, x64 ve arm64, iki tuş tablosuyla (koşu 51823965550, baş 6977a22).
- **macOS: one local hidden run, no CI, no regression guard.** Bu Mac'te yerel gizli koşu (Apple M5, macOS 26.5.1); tuşlar HID'den değil, sayfanın "klavye bende" bildirimi denetlenmedi, ⌘'li tuşlar GPUI kancasıyla.
- Testin kendisi sınandı: sekiz kasıtlı hata Linux'ta iki tabloyla, iki mimaride; hepsi yakalandı.

## İşletim sistemi başına

| | Klavye nasıl el değiştiriyor | Ada odaktayken ayrılmış tuş | Kanıt |
|---|---|---|---|
| Linux (WebKitGTK, X11 ve XWayland) | `XSetInputFocus` (web görünümünün kendi penceresi / GPUI penceresi) + GTK'ya elle odak olayı + yereldeyken adada tuş maskesi kapalı | sayfadan `key.chord` | CI: beş ekransız oturum × x64 ve arm64; `klavye` 40/40, `plan03` 39/39 |
| Windows (WebView2) | `MoveFocus` / `SetFocus` | sayfadan `key.chord` | CI: `windows-2025` x64 ve `windows-11-arm` arm64; `klavye` 32/32, `plan03` 31/31 |
| macOS (WKWebView, GPUI `NativeView`) | GPUI odak tutamaçları | GPUI `reserve_action` kancası (sayfa tuşu görmez) | **yerel gizli koşu, CI değil**: `klavye` 32/32, `plan03` 31/31 |

## Sorunlar (odak devri)

1. **Linux'ta X odağını, GTK'nın odak bilgisini ve tuş maskesini barındırıcı yönetmek zorunda**; wry ve GTK bunu yapmıyor (ada pencere yöneticisinin müşterisi değil). Dördü de `crates/s1-focus/src/host/linux.rs`'te; ürünün ada yöneticisi (3d71k6) aynısını yapmalı.
2. **macOS'ta ayrılmış tuşlar için GPUI'nin `reserve_action` kancası kullanılmalı**: sayfaya bağlı değil, takılmış sayfa uygulama tuşlarını engelleyemez.
3. **Sayfa yolu (`key.chord`) güven sınırı değil**: klavyesi olan sayfa tuşa basılmadan ayrılmış tuş yollayabilir. Windows'ta `AcceleratorKeyPressed`, Linux'ta GTK tuş olayı ile barındırıcı kancası ayrı bir iş.
4. **macOS gizli kipte sayfa odaklı sayılmıyor** (pencere anahtar pencere olamıyor): `focus.changed.has` ve ⌘'li tuşların sayfa yolu macOS'ta doğrulanmadı; macOS CI'ı da yok.
5. **WebKitGTK Shift+Tab'ı adsız bildiriyor** (`key: "Unidentified"`); tuş adını `code`'dan almak gerekiyor.
6. **GPUI odak dinleyicileri kareye bağlı**; adası klavyede olan X11 penceresi saniyelerce kare çizmeyebiliyor.
7. **Tuş tablosu veri**: yürürlükteki `klavye.json` (plan/13, D-G), ikinci tablo `plan03.json`; tek satır `--keys-file` ile yeniden derlemeden değişiyor.
8. **Windows'ta gerçek tuşla sürülen test öndeki pencere olmak zorunda**; `windows-11-arm` koşucu görüntüsünde önde sistem arayüzü ("Microsoft account" penceresi, Arama paneli) duruyor ve sıradan bir süreç önü ondan alamıyor. CI adımı `crates/s1-focus/ci/clear-front.ps1` bunu testten önce kapatıyor (sürücü işi yf99c9'a not).
9. Tek ada, katman yok, pencere etkinleşince geri yükleme yok: sonraki işlere.
