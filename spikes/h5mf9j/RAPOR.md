# UI-S1.7 raporu: odak devri (focus.enter/leave, ayrılmış kısayollar, F6)

Madde: h5mf9j (üst: p62aa8, Deneme S1-b). Kod: `crates/s1-focus` (ortak mantık, sayfa tarafı, test ve üç barındırıcı tek ikilide: `faustian-focus`). Temel: köprü v0 (`crates/s1-bridge`, wqeph2). CI: `.github/workflows/s1-focus.yml`. PR: denizgolbas/faustian #171. Plan: plan/03-ui-stack-deep.md §3.5, §4.4, §4.6; plan/13 (D-G kararı).

## Soru

Klavye odağı yerel kabuk (GPUI) ile bir web adası arasında gidip gelebiliyor mu: Tab yerel öğeden adaya girip adanın son öğesinden sonra yerele dönüyor mu, ada odaktayken uygulamanın tuşları (⌘K / Ctrl+K, F6) çalışıyor mu? Üç işletim sisteminde, gerçek tuş basışlarıyla.

## Kısa yanıt

**Linux ve Windows'ta evet: CI'da, gerçek tuş basışlarıyla, iki tuş tablosuyla. macOS'ta da evet, ama yalnız bu Mac'teki gizli koşuda ve iki sınırla; macOS'un CI'ı yok.** (Kod başı 6977a22, koşu 51823965550.)

- **Linux** (WebKitGTK, GPUI penceresinin X11 çocuğu): beş ekransız oturumun beşinde (X11 çıplak, mutter X11, kwin X11, mutter Wayland/XWayland, kwin Wayland/XWayland), x64 ve arm64'te, `klavye` tablosuyla 40 denetimin 40'ı, `plan03` ile 39'un 39'u.
- **Windows** (WebView2): `windows-2025` x64 ve `windows-11-arm` arm64'te `klavye` ile 32/32, `plan03` ile 31/31. arm64 koşucusunda testten önce öndeki sistem arayüzünü kapatan bir CI adımı gerekiyor (bulgu 13).
- **macOS** (WKWebView): **yalnız yerel gizli koşu, CI yok, gerileme koruması yok.** Bu Mac'te `klavye` ile 32/32, `plan03` ile 31/31; uygulama hiç öne gelmedi. Sınırlar: gizli pencere anahtar pencere olamadığı için sayfanın "klavye bende" bildirimi denetlenmedi, ve ⌘K sayfadan `key.chord` ile değil GPUI'nin kancasıyla çalışıyor (bulgu 3 ve 4).
- **Kabul cümlesinin iki yarısı:** "Tab yerel → ada → yerel" üç sistemde de dönüyor, Shift+Tab ile ters yönde de. "Ada içindeyken ⌘K": Linux ve Windows'ta Ctrl+K sayfadan `key.chord` ile gelip `palette.open`'ı tam bir kez çalıştırıyor; macOS'ta ⌘K'yı GPUI web görünümünden önce alıyor, eylem yine tam bir kez çalışıyor. F6 üç sistemde bölgeleri geziyor ve her bölgede en son durağa dönüyor.
- **Denetimlerin kendisi sınandı:** sekiz kasıtlı hata, iki tablo, iki mimari: 32 koşunun 32'sinde o hatayı koruyan denetim koşup kırmızı oldu, raporda denetim eksilmedi.
- **Tuş tablosu veri:** yürürlükteki `klavye` ve ikinci tablo `plan03` aynı testten geçiyor; `klavye.json`'ın tek satırı değişmiş bir kopyası yeniden derleme olmadan aynı ikiliyle 40/40 geçti ve değişen satır davranışı değiştirdi.

## Sonuçlar

Kaynak: CI koşusu 51823965550 (iş akışı `s1-focus`, baş 6977a22, bitti ve yeşil; dört iş: Linux x64 ve arm64, Windows x64 ve arm64). macOS satırları CI değil: bu Mac'te (Apple M5, macOS 26.5.1) aynı başın koduyla yerel gizli koşu; çıktıları `spikes/h5mf9j/macos-yerel/6977a22/`.

**Tuş tablosu `klavye`**

| Yer | Denetim | hazır (ms) | Tab yerel → ada | Tab ada → yerel | adada palet tuşu | adada F6 |
|---|---|---|---|---|---|---|
| Linux `x11-bare`, x64, CI | 40/40 | 461,927 | 10,15 | 10,186 | 10,14 | 11,171 |
| Linux `x11-mutter`, x64, CI | 40/40 | 307,853 | 10,148 | 10,173 | 10,592 | 11,024 |
| Linux `x11-kwin`, x64, CI | 40/40 | 269,329 | 10,812 | 10,306 | 11,995 | 10,161 |
| Linux `wayland-mutter`, x64, CI | 40/40 | 317,203 | 10,156 | 10,148 | 10,126 | 10,148 |
| Linux `wayland-kwin`, x64, CI | 40/40 | 265,05 | 10,157 | 11,37 | 10,14 | 10,158 |
| Linux `x11-bare`, arm64, CI | 40/40 | 883,454 | 12,474 | 12,722 | 11,764 | 12,52 |
| Linux `x11-mutter`, arm64, CI | 40/40 | 240,933 | 10,221 | 16,113 | 14,474 | 14,831 |
| Linux `x11-kwin`, arm64, CI | 40/40 | 223,917 | 10,184 | 15,175 | 10,157 | 11,883 |
| Linux `wayland-mutter`, arm64, CI | 40/40 | 222,242 | 11,291 | 12,931 | 10,186 | 10,191 |
| Linux `wayland-kwin`, arm64, CI | 40/40 | 221,223 | 10,29 | 13,048 | 10,831 | 12,916 |
| Windows (WebView2), x64, CI | 32/32 | 10468,939 | 30,952 | 10,875 | 15,818 | 10,323 |
| Windows (WebView2), arm64, CI | 32/32 | 3115,904 | 61,307 | 18,165 | 15,97 | 19,714 |
| macOS (WKWebView), arm64, **yerel gizli koşu, CI değil** | 32/32 | 1235,134 | 12,064 | 13,147 | 14,469 | 14,083 |

**Tuş tablosu `plan03`**

| Yer | Denetim | hazır (ms) | Tab yerel → ada | Tab ada → yerel | adada palet tuşu | adada F6 |
|---|---|---|---|---|---|---|
| Linux `x11-bare`, x64, CI | 39/39 | 251,596 | 10,175 | 10,257 | 10,145 | 10,172 |
| Linux `x11-mutter`, x64, CI | 39/39 | 298,178 | 11,424 | 12,377 | 21,631 | 10,615 |
| Linux `x11-kwin`, x64, CI | 39/39 | 236,125 | 10,163 | 10,835 | 10,138 | 11,129 |
| Linux `wayland-mutter`, x64, CI | 39/39 | 279,223 | 10,144 | 10,132 | 10,136 | 11,82 |
| Linux `wayland-kwin`, x64, CI | 39/39 | 226,399 | 10,394 | 11,408 | 10,134 | 10,145 |
| Linux `x11-bare`, arm64, CI | 39/39 | 208,651 | 10,179 | 13,909 | 12,801 | 10,674 |
| Linux `x11-mutter`, arm64, CI | 39/39 | 251,688 | 11,439 | 10,274 | 10,161 | 10,582 |
| Linux `x11-kwin`, arm64, CI | 39/39 | 225,632 | 13,11 | 13,316 | 20,293 | 10,21 |
| Linux `wayland-mutter`, arm64, CI | 39/39 | 330,029 | 11,405 | 10,193 | 10,173 | 10,207 |
| Linux `wayland-kwin`, arm64, CI | 39/39 | 208,329 | 11,052 | 10,622 | 12,837 | 12,733 |
| Windows (WebView2), x64, CI | 31/31 | 449,402 | 24,109 | 10,68 | 15,681 | 10,642 |
| Windows (WebView2), arm64, CI | 31/31 | 563,741 | 10,571 | 18,729 | 15,887 | 19,152 |
| macOS (WKWebView), arm64, **yerel gizli koşu, CI değil** | 31/31 | 359,232 | 14,375 | 11,814 | 15,242 | 15,757 |

**Tek satırı değişmiş tablo (`ci/row-change.sh`, Linux `x11-bare`)**

- x64: tablo `klavye-ctrl-j-free`, 40/40
- arm64: tablo `klavye-ctrl-j-free`, 40/40

**Kasıtlı hatalar (`ci/mutations.sh`, Linux `x11-bare`)**

| Kasıtlı hata | x64, `klavye` | x64, `plan03` | arm64, `klavye` | arm64, `plan03` |
|---|---|---|---|---|
| (hata yok) | 40/40 yeşil | 39/39 yeşil | 40/40 yeşil | 39/39 yeşil |
| `no-leave` | 24/40 kırmızı | 23/39 kırmızı | 24/40 kırmızı | 23/39 kırmızı |
| `no-keyboard-in` | 35/40 kırmızı | 34/39 kırmızı | 35/40 kırmızı | 34/39 kırmızı |
| `no-keyboard-out` | 23/40 kırmızı | 22/39 kırmızı | 23/40 kırmızı | 22/39 kırmızı |
| `empty-reserved` | 17/40 kırmızı | 16/39 kırmızı | 17/40 kırmızı | 16/39 kırmızı |
| `reserve-extra` | 1/40 kırmızı | 1/39 kırmızı | 1/40 kırmızı | 1/39 kırmızı |
| `trust-unfocused` | 1/40 kırmızı | 1/39 kırmızı | 1/40 kırmızı | 1/39 kırmızı |
| `region-is-stop` | 14/40 kırmızı | 13/39 kırmızı | 14/40 kırmızı | 13/39 kırmızı |
| `island-keeps-keys` | 38/40 kırmızı | 37/39 kırmızı | 38/40 kırmızı | 37/39 kırmızı |

- **Denetim:** geçen / toplam. Linux'ta imleç ve tıklama adımları da var (8 denetim fazla); `klavye` tablosu ⇧F6'yı ayırdığı için bir adım fazla.
- **hazır:** uygulama başından sayfa hazır, pencere klavyede ve yerel n1 odakta olana kadar. Windows x64'teki 10,5 s WebView2'nin koşucudaki ilk açılışı (aynı işte ikinci koşu 0,45 s); wqeph2'nin 9. sorunuyla aynı şey.
- **Süre sütunları:** testin tuşu istediği andan beklenenin gözlendiği ana kadar. Test 10 ms'de bir baktığı için çözünürlük 10 ms; değerlerin çoğu bu yüzden 10 ms'nin hemen üstünde. Her değer tek koşudan; Linux'ta `xdotool` sürecinin başlaması dahil. Bunlar bütçe ölçümü değil; söyledikleri tek şey devrin bir bakış aralığı içinde bittiği.
- **Kasıtlı hatalar:** kırmızı sayısına hatadan sonra hiç koşmayan adımlar da dahil (art arda üç düşüşten sonra kalanlar "koşmadı" yazılır). Her hücrede o hatayı koruyan denetimin kendisi koşup düştü; `mutations.sh` bunu ayrıca denetliyor ve dört işte de 8/8 yakalandı.
- **Klavye satırı** (testin ilk denetimi): Linux'ta "X input focus … after XSetInputFocus on the window …" (ikisi aynı pencere); Windows'ta iki koşucuda da "attempt 1: already the foreground window"; macOS'ta "hidden window, key window: false; test keys are NSEvents handed to the window, not HID events".

### CI koşuları (yalnız bitmiş koşular, iş akışı `s1-focus`)

| Koşu | Baş | Sonuç | Ne gösterdi |
|---|---|---|---|
| 51791313415 | 9fb0605 | iptal (sonraki itme); biten işlerden biri kırmızı | Windows x64 ilk denemede 32/32 ve 31/31; Linux arm64 beş oturum, iki tablo yeşil. Windows arm64: test penceresi öne gelemedi, hiç başlamadı. Linux x64 koşucu alamadan iptal oldu |
| 51800059918 | fa49ced | iptal; biten işlerden biri kırmızı | Windows arm64: önü almanın beş yolu da reddedildi; tanı satırı öndekinin "Microsoft account" penceresi olduğunu gösterdi. Linux arm64 yeşil |
| 51808926818 | 0b33da0 | iptal; biten tek iş kırmızı | Windows arm64: o pencere `WM_CLOSE` ile kapandı, arkasından Arama paneli öndeydi |
| 51814769363 | 249dd0e | yeşil | Dört iş de yeşil; Windows arm64'te sistem arayüzü kapatıldıktan sonra pencere açılır açılmaz öndeydi. Linux x64 ilk kez koştu |
| **51823965550** | **6977a22** | **yeşil** | Son kod (yalnız test klavyeyi kendine alıyor): dört iş yeşil; bu rapordaki bütün sayılar |

Aynı başta öteki iş akışları: `s1-bridge`, `s1-island-linux` (x64 dahil; bilinen kırmızı artık yok), `s1-island-win`, `s1-hello`, `s2-a11y`, `t02-headless` ve ötekiler yeşil. Yeşil olmayanlar: `ci-pr-fast`'in "Sleep lint" adımı `crates/faustian-update/tests/` altındaki sekiz satırda kırmızı (bu PR o dosyalara dokunmuyor; iş akışı ve o crate taban dalla geldi; aynı iş akışının fmt, clippy, birim testleri ve cargo-deny işleri yeşil); `ci-pr-full` rapor yazılırken koşuyordu, `oracle` kuyruktaydı.

## Mekanizma

Pencere bir **durak halkası**: Tab sırasıyla yerel duraklar ve ada, F6 için bölgelere ayrılmış. Deneme penceresinde: bölge "bar" (yerel n1, n2), bölge "pane" (ada: Bir düğmesi, Alan metin alanı, İki düğmesi), bölge "foot" (yerel n3). Kimin klavyeye sahip olduğunu tek bir yer bilir: `s1_focus::handover::Handover`. İçinde pencere kodu yok; barındırıcı ona üç şey verir (yerel içeriğe ulaşan tuşlar, adanın `focus.*` ve `key.*` iletileri, tıklamayla değişen yerel odak) ve döndürdüğü etkileri uygular (yerel durağa odak ver, adaya klavyeyi ver ve `focus.enter` yolla, eylemi çalıştır).

İletiler plan §4.4'teki gibi, köprü v0'ın zarfıyla:

| İleti | Yön | Ne zaman |
|---|---|---|
| `focus.enter {entry: first·last·restore·composer}` | barındırıcı → sayfa | web görünümü klavyeyi aldıktan sonra. Tab ile girişte `first`, Shift+Tab ile `last`, F6 ile `restore` |
| `focus.leave {dir: next·prev·escape}` | sayfa → barındırıcı | Tab son öğeden sonra, Shift+Tab ilk öğeden önce, kimsenin kullanmadığı Esc |
| `focus.changed {has, editable, role?, label?}` | sayfa → barındırıcı | dördünden biri değişince |
| `key.chord {chord, repeat}` | sayfa → barındırıcı | yalnız ayrılmış listedeki tuşlar; IME sırasında asla (`isComposing` ya da `keyCode 229`) |
| `key.reserved {chords}` | barındırıcı → sayfa | tuş tablosu değişince |
| `sys.init.reserved` | barındırıcı → sayfa | ayrılmış liste ilk kez (köprü v0'ın `Policy`'sine bir alan eklendi) |

Sayfa tarafı tek dosya: `assets/focus.js` (köprünün `bridge.js`'ine dokunulmadı). İçeriğin başına ve sonuna iki **nöbetçi öğe** koyar; Tab son öğeden nöbetçiye düşünce `focus.leave {next}` yollar ve nöbetçiden odağı kaldırır. Ayrılmış tuşu `window`'un yakalama aşamasında tutar, `preventDefault` ile durdurur ve `key.chord` yollar; sayfanın kendi işleyicileri o tuşu hiç görmez.

Bir sayfa yalnız **isteyebilir**: `focus.leave` ve `key.chord` yalnız ada klavyeye sahipken, `key.chord` yalnız tuş tablosunun ayırdığı tuş için kabul edilir; ötekiler sayılır ve yok sayılır.

## Tuş tablosu veridir

Tuş tablosu kodda değil, `crates/s1-focus/keys/` altında JSON dosyaları. İkilide iki tablo var: `klavye.json` (design/KLAVYE.md) ve `plan03.json` (plan/03 §3.4–3.5).

- **Yürürlükteki tablo `klavye`.** plan/13 "Karar: tasarım kapısı D-G geçti (25 Aralık 2026)": KLAVYE.md plan/03 ile çeliştiği yerde esastır, tuş tablosu veri olarak tutulur ve tek satırı değiştirmek kod değişikliği istemez. Bu karar iş sürerken geldi; o ana kadar ikilinin varsayılan tablosu yoktu, kararla birlikte varsayılan `klavye` oldu.
- **`plan03` ikinci tablo olarak duruyor**, çünkü aynı test iki tabloyla da koşuyor ve iki tablo birbirini tutmuyor: ikisinde de geçmesi, kodun hiçbir tuşu bilmediğini gösteriyor. Tabloya bağlı beklentiler tablodan hesaplanır.
- **Tek satır, yeniden derleme olmadan:** `--keys-file <dosya>` tabloyu dosyadan okur. `ci/row-change.sh` aynı ikiliye `klavye.json`'ın bir satırı değişmiş kopyasını verir (Ctrl+J artık ayrılmış değil) ve odak testinin o tabloyla geçtiğini, sayfaya giden ayrılmış listede Ctrl+J'nin olmadığını, adada basılan Ctrl+J'nin sayfada kaldığını denetler.
- Tablo okunurken denetlenir: her tuş tek yazımla (`ctrl-shift-p`, `cmd-k`, `shift-f6`), aynı tuş bir işletim sisteminde iki eyleme bağlanamaz, bilinmeyen alan reddedilir.

Testin iki tabloda farklı çıkan adımları (ikisi de geçiyor, çünkü beklenti tablodan geliyor):

| Ada odaktayken basılan | `klavye` (yürürlükte) | `plan03` |
|---|---|---|
| ⌘J / Ctrl+J | ayrılmış: `chat.new` çalışır | ayrılmış değil: sayfada kalır |
| ⌘0 / Ctrl+0 | bağlı değil: sayfada kalır | ayrılmış: `area.agents` çalışır |
| ⇧F6 | ayrılmış: `region.prev` çalışır | ayrılmış değil: sayfada kalır; **adadan önceki bölgeye klavyeyle dönülemez** |
| ⌘B / Ctrl+B | ikisinde de bağlı değil: sayfada kalır | |

Windows ve Linux karşılıkları da veride (`other` alanı): `klavye`'de düzen şablonları Alt+Shift+1/2/3, `plan03`'te Ctrl+Alt+1/2/3. Kod hiçbir çeviri kuralını (⌘ → Ctrl gibi) kendisi uygulamaz. `klavye.json`'daki `chat.new`, `chat.search`, `agent.give`, `page.goto`, `notifications.toggle` eylem adları plan/03'te yok; KLAVYE.md satırlarına bu dosyanın verdiği adlar.

## İşletim sistemi başına: klavye nasıl el değiştiriyor

| | Klavyeyi adaya veren | Klavyeyi yerele geri veren | Ada odaktayken ayrılmış tuş uygulamaya nasıl ulaşıyor | Testte tuşlar |
|---|---|---|---|---|
| **Linux** (WebKitGTK, GPUI penceresinin X11 çocuğu; X11 ve XWayland) | web görünümünün kendi X penceresine `XSetInputFocus`, GTK'ya elle odak olayı | GPUI penceresine `XSetInputFocus`, GTK'ya odak kaybı olayı, adanın pencerelerinde tuş olayı maskesi kapalı | sayfadan `key.chord` | X sunucusundan gerçek tuş (XTEST, `xdotool`); imleç ve tıklama da |
| **Windows** (WebView2, çocuk pencere) | denetleyicide `MoveFocus` (wry `focus`) | GPUI penceresine `SetFocus` (wry `focus_parent`) | sayfadan `key.chord` | sistemden gerçek tuş (`SendInput`); pencere öndeki pencere olmalı |
| **macOS** (WKWebView, GPUI `NativeView`) | GPUI odak tutamacı (ilk yanıtlayıcı GPUI'de odağı izliyor) | başka bir GPUI tutamacına odak | **GPUI'nin kancası**: `NativeView::reserve_action`, tuşu web görünümünden önce uygulama alır; sayfa tuşu hiç görmez | uygulamanın kendi penceresine verilen `NSEvent` (HID değil), yalnız gizli kipte |

Üç barındırıcı da aynı `Handover`'ı, aynı `focus.js`'i ve aynı test betiğini kullanıyor; farklı olan yalnız bu tablodaki işletim sistemi çağrıları (`src/host/linux.rs`, `win.rs`, `mac.rs`).

## Test

`faustian-focus --focus-test` her barındırıcıda aynı betiği koşar (`src/test_run.rs`). Her adım **bir tuş basışı** ve o basıştan sonra gözlenenin **tam olarak** beklenen olmasıdır:

- klavye kimde: GPUI'nin odakladığı yerel durak, ya da sayfanın `focus.changed` ile bildirdiği öğe (sayfa ayrıca "klavye bende" demeli: `has`);
- tuş nereye düştü: yerel içeriğe ulaşan tuşların ve sayfanın kendi işleyicisine ulaşan tuşların tam listesi;
- hangi eylem, hangi kaynaktan (yerel tuş, sayfanın `key.chord`'u, barındırıcının kancası) çalıştı, kaç kez;
- `Handover` neyi reddetti.

Bir adım, beklenen sağlandıktan sonra 200 ms boyunca başka bir şey olmazsa geçer; iki tarafa birden düşen bir tuş ya da iki kez çalışan bir eylem adımı düşürür. Art arda üç adım düşerse kalan adımlar "koşmadı" diye kırmızı yazılır; rapor her zaman bütün denetimleri listeler.

Adımlar sırayla: yerel n1'de tuş → Tab n2 → (imleç adanın üstündeyken tuş yine yerelde) → Tab adaya, ilk öğe → adada tuş → Tab Bir→Alan → alana yazı → palet tuşu (⌘K / Ctrl+K) adada → tabloya bağlı iki tuş ve hiç bağlı olmayan bir tuş → Tab Alan→İki → (imleç yerel çubuğun üstündeyken tuş yine adada) → Tab son öğeden sonra: yerel n3 → n3'te tuş ve palet tuşu → Shift+Tab adaya, son öğe → Shift+Tab ×2 → Shift+Tab ilk öğeden önce: yerel n2 → F6 ile bölgeler (adadan n3'e, n3'ten sarıp n2'ye, n2'den adaya ve odak en son odaklanan öğeye) → ⇧F6 (tabloya göre) → Esc: yerel n2 → ⇧F6 ile geri → sayfanın uydurduğu iletiler (ayrılmamış tuş için `key.chord`; klavye yerelde iken `focus.leave` ve `key.chord`) reddediliyor → (tıklama: adaya tıkla, tuş adada; yerel durağa tıkla, tuş yerelde).

Parantez içindeki adımlar yalnız barındırıcının imleci kimseyi rahatsız etmeden oynatabildiği yerde var: Linux'ta (kendi X sunucusu). Denetim sayısı bu yüzden işletim sistemine ve tabloya göre değişir: Linux'ta `klavye` 40, `plan03` 39; Windows ve macOS'ta 32 ve 31 (ilk denetim "sayfa hazır, pencere klavyede, yerel n1 odakta").

Ayrıca: `focus.js` Node'un kendi test koşucusunda sahte bir DOM'a karşı 10 testle (`js/focus.test.mjs`; IME kuralı yalnız burada sınanıyor), `Handover` ve betik pencere olmadan birim testleriyle ve bir barındırıcı-sayfa modeliyle (`tests/`) sınanıyor.

### Denetimlerin öz sınaması

Sekiz kasıtlı hata yalnız `test-hooks` cargo özelliğiyle derlenir (`src/mutate.rs`; özelliksiz derlemede `on()` sabit `false`, `--mutate` bilinmeyen argüman). `ci/mutations.sh` Linux'ta her hatayla testi bir kez koşar; o hatayı koruyan denetim **koşup** kırmızı olmazsa ya da raporda denetim eksilirse adım düşer.

| Kasıtlı hata | Kırmızı olması gereken denetim |
|---|---|
| `no-leave`: barındırıcı `focus.leave`'i yok sayıyor | Tab adanın son öğesinden sonra yerel n3 |
| `no-keyboard-in`: `focus.enter` gidiyor ama klavye web görünümüne verilmiyor | Tab yerel n2 → ada |
| `no-keyboard-out`: yerel durağa odak veriliyor ama klavye web görünümünde kalıyor | n3'te tuş yerel durağa ulaşıyor |
| `empty-reserved`: sayfaya boş ayrılmış liste gidiyor | palet tuşu adada `palette.open`'ı bir kez çalıştırıyor |
| `reserve-extra`: sayfaya tabloda olmayan bir tuş "ayrılmış" deniyor | bağlı olmayan tuş sayfada kalıyor |
| `trust-unfocused`: klavyesi olmayan sayfanın `key.chord`'u çalıştırılıyor | klavyesi olmayan sayfa odağı taşıyamaz, tuş çalıştıramaz |
| `region-is-stop`: F6 bölge yerine bir sonraki durağa gidiyor | F6 n3'ten ilk bölgeye, o bölgenin son durağına (n2) |
| `island-keeps-keys` (yalnız Linux barındırıcısı): yerel klavyedeyken ada pencereleri tuş olayı istemeye devam ediyor | imleç adanın üstündeyken tuş yerel durakta kalıyor |

## Bulgular

Her bulgunun yanında nerede görüldüğü yazıyor. "Geliştirirken ölçüldü" = bu işi yazarken yerel ekransız Linux kapsayıcısında ya da bu Mac'te gizli koşuda görüldü; CI'da ayrı bir denetimi yok.

1. **Linux'ta klavye kendiliğinden el değiştirmiyor; dört şey gerekiyor.** X sunucusu tuşu odak penceresine, imleç odak penceresinin bir torununun içindeyse o toruna yollar; ada, GPUI penceresinin torunu.
   - X odağını kimse taşımıyor: wry ve GTK bunu pencere yöneticisine bırakıyor, ada ise pencere yöneticisinin müşterisi değil. Barındırıcı `XSetInputFocus` çağırıyor.
   - Odak web görünümünün **kendi** X penceresine verilmeli. wry'nin ada için açtığı dış pencereye verilince, imleç adanın dışındayken basılan tuş iki tarafa da ulaşmadı: o pencere GDK için "yabancı" pencere, arkasında parçacık yok, GTK olayı atıyor. (Geliştirirken ölçüldü; şimdi "imleç yerel çubuğun üstündeyken tuş adada kalıyor" denetimi koruyor.)
   - GTK'ya ayrıca söylemek gerekiyor: GDK yabancı pencerelerde odağı izlemiyor, GTK penceresini etkin saymıyor, WebKit de sayfaya odağı bildirmiyor (`document.hasFocus()` hep yanlış, `focus.changed.has` hep `false`). Barındırıcı GTK'ya odak değişti olayını kendisi veriyor (bir XEmbed fişinin yaptığı gibi). (Geliştirirken ölçüldü; şimdi "Tab yerel → ada" denetimi koruyor: `has` beklenenin parçası.)
   - Klavye yereldeyken adanın pencereleri tuş olayı istememeli; isterlerse imleç adanın üstündeyken yerel içeriğin tuşları adaya gidiyor. (CI'da `island-keeps-keys` hatasıyla her koşuda gösteriliyor.)
   - Adaya tıklamak da X odağını taşımıyor; barındırıcı web görünümünün basma olayında klavyeyi adaya veriyor. (Tıklama denetimleri koruyor.)
2. **WebKitGTK Shift+Tab'ın adını vermiyor**: `key: "Unidentified"`, `code: "Tab"` (X bu basış için `ISO_Left_Tab` yolluyor). `focus.js` adı olmayan tuşu konumundan (`code`) adlandırıyor; aksi halde ayrılmış listedeki Shift'li adlı tuşlar Linux'ta hiç eşleşmezdi. (Geliştirirken ölçüldü; Node testinde ve Linux'taki Shift+Tab adımlarında.)
3. **macOS'ta GPUI tuşları web görünümünden önce uygulamaya sunabiliyor.** `NativeView` odaktayken ⌘ ya da ⌃ ile basılan tuş önce web görünümüne "tuş eşdeğeri" olarak gider, sayfa kullanmazsa GPUI'ye geri gelir; `reserve_action` ile işaretlenen eylemlerin tuşları ise web görünümüne hiç gitmeden GPUI'de kalır (gpui 0.3.0 `window/native_view.rs`, `gpui_platform_macos` `window/native_views.rs`; kaynaktan okundu ve gizli koşuda görüldü). Barındırıcı tablodaki her ayrılmış tuşu tek bir eyleme bağlayıp o eylemi ayırıyor; tablo yine veri. Sonuç: macOS'ta ayrılmış tuş sayfaya bağlı değil; takılmış ya da kötü niyetli bir sayfa ⌘K'yı, ⌘Q'yu engelleyemez. Plan §4.6'nın Windows için söylediği "önce barındırıcı görür, daha güvenilir" yolunun macOS karşılığı hazır geliyor.
4. **macOS gizli kipte iki şey doğrulanamıyor.** Hiç gösterilmeyen pencere anahtar pencere olamıyor (`makeKeyWindow` denenince de `isKeyWindow` yanlış kaldı). WebKit sayfaya odağı yalnız anahtar pencerede bildiriyor: gizli kipte `focus.changed.has` hep `false`, bu yüzden macOS koşusunda `has` beklenenin parçası değil (raporda `caps.page_has: false`); tuşun nereye düştüğü, odaklanan öğe ve çalışan eylemler denetleniyor. Aynı nedenle WKWebView gizli pencerede tuş eşdeğeri almıyor: ⌘'li tuşun sayfadan `key.chord` ile dönmesi macOS'ta koşturulamadı; macOS sonucu kancalı yolun sonucudur.
5. **GPUI odak dinleyicileri bir sonraki karede çalışıyor**, ve adası klavyede olan X11 penceresi saniyelerce kare çizmeyebiliyor. Yerel durağa tıklama bu yüzden 3 saniyede fark edilmedi (tıklamadan sonraki ilk başka olaya kadar bekledi); barındırıcı odaklı durağı zamanlayıcıda da okuyor. Olası neden kaynaktan okundu, ölçülmedi: GPUI X11'de `FocusOut` gelince pencereyi etkin değil sayıyor, X odağı kendi çocuğuna geçtiğinde de. (Gecikme geliştirirken ölçüldü; tıklama denetimleri koruyor.)
6. **Sayfa yolu bir güven sınırı değil.** Klavyesi olan bir sayfa, hiçbir tuşa basılmadan da ayrılmış bir tuş için `key.chord` yollayabilir (`app.quit` dahil); barındırıcı bunu gerçek basıştan ayıramaz. Reddedilenler: klavyesi olmayan sayfanın iletileri ve tablonun ayırmadığı tuşlar (ikisi de testte). Güvenilir yol barındırıcının kancası: macOS'ta var (bulgu 3), Windows'ta WebView2'nin `AcceleratorKeyPressed`'i wry 0.58.2'de açık değil ve bu işte bağlanmadı, Linux'ta GTK'nın tuş olayı aynı işi görebilir (denenmedi).
7. **`plan03` tablosunda ⇧F6 ayrılmış değil** (plan/03 §3.5 yalnız F6'yı sayıyor): adadan önceki bölgeye klavyeyle dönülemiyor. Yürürlükteki `klavye` tablosu ⇧F6'yı ayırıyor; fark yalnız veride.
8. **Nöbetçi öğeler odaklanabilir ve `aria-hidden`.** Tab ile bir an odak alıyorlar, sonra odağı bırakıp `focus.leave` yolluyorlar. Ekran okuyucunun bunları atlayıp atlamadığı dinlenmedi (UI-S2.4'e not).
9. **Esc kuralı sayfaya bir yük getiriyor:** bir şeyi Esc ile kapatan sayfa işleyicisi `preventDefault` çağırmalı; çağırmazsa Esc hem kapatır hem adadan çıkarır.
10. **`focus.changed` ile `focus.leave` yarışıyor.** Sayfa çıkarken hâlâ odakta; ertelenmiş bir `focus.changed {has: true}` barındırıcıya `focus.leave`'den sonra varırsa barındırıcı adayı yeniden sahip sanardı. `focus.js` çıkış istediği andan itibaren `has: false` bildiriyor; `Handover` da sahipliği yalnız `has`'ın yanlıştan doğruya geçişinde adaya veriyor.
11. **Yeni belge:** köprü v0 oturumunun belge başına durumu yok (wqeph2 raporu, sorun 13). Ada yeniden yüklenip `sys.hello` derse `Handover` eski sayfanın odak bildirimini unutur; klavye adadaysa yeni sayfaya `focus.enter {restore}` yollar. (Birim testi var; gerçek yeniden yükleme denenmedi.)

12. **Windows'ta WebView2 ile iki çağrı yetti.** Klavyeyi adaya `ICoreWebView2Controller::MoveFocus` (wry `focus`), yerele GPUI penceresine `SetFocus` (wry `focus_parent`) veriyor; wry çocuk web görünümünde üst pencereyi alt sınıflamıyor, yani `SetFocus` odağı adaya geri sektirmiyor (wry 0.58.2 kaynağından okundu, testte görüldü). Sayfa `document.hasFocus()`'u doğru bildiriyor. Barındırıcı WebView2'nin kendi hızlandırıcı tuşlarını kapatıyor (`with_browser_accelerator_keys(false)`); açıkken ne olduğu ölçülmedi.
13. **Windows'ta test penceresi öndeki pencere olmak zorunda, ve bu her koşucuda kendiliğinden olmuyor.** `SendInput` tuşları öndeki pencereye gider. `windows-2025` (x64) koşucusunda pencere açılır açılmaz öndeydi. `windows-11-arm` koşucusunda önde sistem arayüzü duruyordu: önce "Microsoft account" başlıklı bir pencere (süreç `WWAHost`), o kapanınca arkasından Arama paneli ("Search", süreç `SearchHost`); ikisi de `Windows.UI.Core.CoreWindow` sınıfında, giriş masaüstü "Default". Test penceresi bunlardan önü alamadı: ön iş parçacığının girdisine bağlanıp `SetForegroundWindow`, önce bu süreçten bir girdi olayı, Alt basılıyken çağrı, küçültüp geri açma ve `SwitchToThisWindow` denendi, beşi de reddedildi (koşu 51800059918; 51791313415'te yalnız birincisi, 51808926818'de Arama paneline karşı yine birincisi). İşe yaramayan dördü koddan çıkarıldı. CI'da Windows işleri testten önce bu arayüzü kapatıyor (`ci/clear-front.ps1`, yalnız GitHub Actions'ta çalışır): önde bir `CoreWindow` durdukça sırayla Escape, `WM_CLOSE`, en son süreci durdurma; `explorer`'a dokunmaz. Son koşuda (51823965550) "Microsoft account" Escape'e yanıt vermedi, `WM_CLOSE` ile kapandı; Arama paneli Escape ile kapandı; süreç durdurmaya gerek kalmadı. Ardından önde masaüstü kaldı ve test penceresi açılır açılmaz öndeydi. x64 koşucusunda betik hiçbir şeye dokunmadı. Bu bir koşucu görüntüsü durumu, ada ya da odak devri kaynaklı değil; ama gerçek tuşla sürülen her Windows testi için geçerli (sürücü işi yf99c9'a not).

14. **Test gerçek tuş basıyor; bunun için iki emniyet var.** Linux ve Windows'ta `--focus-test` tuşları ve imleci işletim sisteminden yolluyor (XTEST, `SendInput`), yani klavye kimdeyse ona gider. İkili bu yüzden `--real-keys` olmadan testi başlatmıyor, Windows sürücüsü pencere önde değilken tuş basmıyor. Ayrıca yalnız test pencereye klavyeyi kendisi alıyor (X odağı, Windows'ta öne gelme); test dışında pencere sıradan bir pencere gibi davranıyor ve kendini öne çekmiyor. (İlk sürümde test dışında da alıyordu; inceleme sırasında bulundu, son başta düzeltildi.) macOS'ta tuşlar yalnız uygulamanın kendi penceresine verilir ve pencere hiç öne gelmez.

## UI-S2.4 (zna5th) şimdi neyi denetleyebilir

UI-S2.4: "okuyucu bölme adından sonra adaya giriyor; Tab sırası planla aynı". Bu işle hazır olanlar:

- **Tab sırası adayı kapsıyor ve betikle sürülüyor.** `faustian-focus` penceresinde yerel duraklar ve ada tek halkada; `--focus-test` sırayı gerçek tuşlarla yürüyor ve her adımda klavyenin kimde olduğunu doğruluyor. S2.4 aynı pencereyi açıp aynı tuşları basarken işletim sisteminin erişilebilirlik API'sinden (AT-SPI, UIA, AX) odaklı öğeyi okuyabilir: yerel durak → adanın içindeki öğe → yerel durak geçişinde API'nin gösterdiği odak planla aynı mı.
- **Adanın alt ağacı pencerenin altında mı** sorusu artık sorulabilir: pencerede gerçek bir ada (üç öğeli sayfa) ve onun yanında yerel öğeler var. zna5th raporundaki macOS riski (sınır 6: AccessKit adaptörü içerik görünümünün çocuklarını değiştiriyor, WKWebView listelenmeyebilir) bu pencereye AccessKit ağacı eklenince doğrudan görülür.
- **`focus.changed {role, label, editable}`**: ada odaktayken odaklı öğenin rolü ve adı barındırıcıya geliyor; plan §4.4'ün "AccessKit odak aynası" için veri bu.

Eksik olan, S2.4'ün kendi işi: bu pencerenin yerel öğelerinde AccessKit rolleri ve adları yok (duraklar düz `div`), bölme için "grup" düğümü yok. S2.4 ya `crates/s2-a11y`'nin ağacını bu pencereye taşır ya da adayı ve `s1_focus::handover`'ı kendi penceresine alır; ikisi için de barındırıcı kodu `src/host/` altında hazır. Dinleme (VoiceOver, Narrator, NVDA, Orca) yine insan işi. Bulgu 8'deki nöbetçi öğelere okuyucuyla bakılmalı.

## y78ybh (IME ve pano matrisi) için notlar

- Taban hazır: derinlik 0'da bir ada, içinde bir metin alanı, yanında yerel duraklar, klavyeyi ikisi arasında taşıyan barındırıcılar ve üç işletim sisteminde tuş basan sürücüler (`host::Driver`).
- IME kuralı (`isComposing` ya da `keyCode 229` iken ne `key.chord` ne Esc ile `focus.leave`) yalnız Node testinde sınandı; gerçek bir giriş yöntemiyle denenmedi.
- macOS gizli kipte sayfa odaklı sayılmıyor (bulgu 4); imleç, seçim ve pano komutları odağa bağlıysa gizli kip yetmeyebilir.
- Linux'ta klavye adadayken GPUI penceresi "etkin değil" (bulgu 5); yerel metin alanında IME denerken klavyenin gerçekten yerelde olduğu `Handover`'dan okunmalı.
- Pano bu işin dışında; `focus.js` panoya dokunmuyor.

## Denenmeyenler

1. **macOS CI yok.** Çekme isteklerinde macOS işi koşmuyor (ortak kuyruk); iş akışında yalnız `v3`'e itmede ve elle başlatmada koşan bir macOS işi var ve henüz hiç koşmadı. macOS sonucu bu Mac'teki yerel gizli koşudur; birleştirmeden sonra macOS'ta bir bozulmayı o iş koşana kadar hiçbir şey fark etmez.
2. **macOS'ta görünen pencere.** Kural gereği test uygulaması öne gelmedi; anahtar pencerede `has`, ⌘'li tuşların sayfa yolu ve HID'den gelen gerçek tuşlar denenmedi (bulgu 4).
3. **Gerçek masaüstü.** Linux'ta beş ekransız oturum (Xvfb; mutter ve kwin, X11 ve XWayland); gerçek GNOME ya da KDE oturumu, pencere yöneticisinin kendi kısayolları, 1 dışında ölçek denenmedi. Wayland'de yerel WPE yolu (wsy7bt) bu işin dışında.
4. **Windows'ta tıklama ve imleç**; Windows'ta `AcceleratorKeyPressed` kancası (bulgu 6).
5. **Gerçek IME** (y78ybh'nin işi) ve ekran okuyucu (UI-S2.4).
6. **Birden çok ada.** Halka tek ada taşıyor (`Ring::new` bunu zorunlu kılıyor); iki adalı pencere, bir adadan ötekine Tab ve sekme grupları denenmedi.
7. **Katmanlar** (palet, diyalog açıkken odağın içeride kalması ve kapanınca dönmesi) ve pencere etkinleşince son sahibin geri gelmesi (plan §4.6 "Window focus"): yok.
8. **Kasıtlı hata koşuları yalnız Linux'ta.** Windows ve macOS barındırıcıları aynı `Handover`'ı kullanıyor ama kendi bağlantıları bu yolla sınanmadı.
9. `key.mod` ve `key.hints` (ipucu kipi), `focus.enter {composer}`'ın gerçek bir yazma kutusuyla kullanımı. `key.reserved`'ın sayfa tarafı var ve Node'da sınandı; barındırıcı bu denemede onu hiç yollamıyor (tablo koşarken değişmiyor).

## Kabul

- [ ] **UI-S1.7: Tab yerel → ada → yerel dönüyor; ada içindeyken ⌘K çalışıyor (3 işletim sistemi).** Kutu açık bırakıldı: kural "kutu ancak son başın CI koşusu gösteriyorsa işaretlenir" ve macOS CI'da koşmadı.
  - **Linux: gösterildi, CI'da** (koşu 51823965550, baş 6977a22): beş ekransız oturum × x64 ve arm64 × iki tablo, hepsi yeşil; Tab yerel → ada → yerel, Shift+Tab ile geri, adada Ctrl+K `palette.open`'ı bir kez çalıştırıyor, F6 bölgeleri geziyor. Gerçek tuşlar (XTEST).
  - **Windows: gösterildi, CI'da** (aynı koşu): x64 ve arm64 × iki tablo, hepsi yeşil. Gerçek tuşlar (`SendInput`). arm64 koşucusunda testten önce sistem arayüzünü kapatan bir adım gerekiyor (bulgu 13).
  - **macOS: yalnız yerel gizli koşu, CI yok, gerileme koruması yok.** Bu Mac'te (Apple M5, macOS 26.5.1) iki tabloyla bütün denetimler geçti; uygulama hiç öne gelmedi. Sınırları: tuşlar HID'den değil, uygulamanın kendi penceresine verilen `NSEvent`; pencere anahtar pencere olmadığı için sayfanın "klavye bende" bildirimi denetlenmedi; ⌘K sayfadan `key.chord` ile değil, GPUI'nin kancasıyla çalışıyor (bulgu 3 ve 4). İş akışındaki macOS işi yalnız `v3`'e itmede koşar ve henüz hiç koşmadı.

## Yeniden koşmak için

```
cargo test -p s1-focus && cargo test -p s1-focus --features test-hooks
node --test crates/s1-focus/js/focus.test.mjs

# Linux (ekransız; yerelde Docker kapsayıcısında, --cap-add SYS_RESOURCE ile). Test gerçek tuş
# basar: yalnız kendi oturumunda. sessions.sh --real-keys'i kendisi verir.
cargo build --locked --release -p s1-focus
crates/s1-focus/ci/sessions.sh target/release/faustian-focus out/klavye klavye
crates/s1-focus/ci/sessions.sh target/release/faustian-focus out/plan03 plan03
crates/s1-focus/ci/row-change.sh target/release/faustian-focus out/row-change
cargo build --locked --release -p s1-focus --features test-hooks
crates/s1-focus/ci/mutations.sh target/release/faustian-focus out-faults/klavye klavye

# Windows (yalnız kendi oturumunda: SendInput gerçek tuş basar)
cargo build --locked --release -p s1-focus
target/release/faustian-focus.exe --keys klavye --focus-test --real-keys --exit-after-ms 120000 --out report.json

# macOS: yalnız bu betikle (RULES.md UPDATE 2: LSUIElement kopyası, open -g -j, --hidden).
# Metal Toolchain olmayan bir Mac'te runtime-shaders gerekir.
cargo build -p s1-focus --features runtime-shaders
crates/s1-focus/ci/macos.sh target/debug/faustian-focus out-mac/klavye klavye

# Elle bakmak için (test yok, tuş basmaz): faustian-focus [--keys plan03 | --keys-file dosya.json]
```
