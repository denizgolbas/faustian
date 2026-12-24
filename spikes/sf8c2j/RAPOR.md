# Deneme S7: CDP ile ajan tarayıcısı — rapor

Madde: `sf8c2j`. Plan: `plan/05-agents-terminal-hub.md` §5, `plan/00-ana-plan-tr.md` P0 S7.
Kod: `spikes/s7/` (ayrı, geçici Cargo çalışma alanı; atılabilir). Ölçüm çıktıları: `spikes/sf8c2j/olcum/`.

## Soru

v3'te Electron ve VS Code'un Playwright servisi yok. Hub kendi başlattığı bir Chromium'u **yalnız CDP ile**
sürerek v2'nin ajan tarayıcısı araçlarını (`read_page`, `click_element`) ve önizlemedeki ekran akışını
verebilir mi?

## Kısa cevap

**Evet.** ~1.000 satır Rust, birim testleri dahil (bağımlılık: `serde_json`, `base64`, `libc`), Playwright yok, Node yok:

- `read_page` ve `click_element` gerçek sayfalarda çalıştı (example.com → iana.org; Wikipedia
  "Chromium" → "Blink" makalesi).
- `Page.startScreencast` boyandıkça JPEG kareleri gönderiyor; kareler kaydedilip bir HTML'de
  oynatıldı. **Canlı v3 önizleme yüzeyi henüz yok**, bu yüzden ikinci kabul maddesi yarım (aşağıda).
- Tarayıcı başsız ve geçici profille çalıştı. Son ölçüm koşusunun tamamında (iki sayfa, 17:57:12–17:58:31,
  saniyede bir, zaman damgalı `olcum/on-uygulama.log`) ön plandaki uygulama bir kez bile bu Chrome olmadı.

## Ne yapıldı

| Parça | Nasıl |
|---|---|
| Başlatma | Kullanıcının Chrome'u (yoksa Edge/Chromium, `FAUSTIAN_CHROME`) `--headless --remote-debugging-pipe`, geçici `--user-data-dir`, `--use-mock-keychain --password-store=basic`. **Port açılmaz**; tek giriş hub'ın elindeki boru (fd 3 yazma, fd 4 okuma, NUL ile ayrılmış JSON). |
| Sohbet yalıtımı | Her sayfa `Target.createBrowserContext { disposeOnDetach }` ile kendi bellek içi bağlamında; çerez ve oturumlar sohbete özel, kullanıcının tarayıcısına hiç dokunulmaz (plan/13: ayrı ve geçici profil). |
| Oturumlar | `Target.attachToTarget { flatten: true }`: bütün sayfalar tek boruda, `sessionId` ile. |
| `read_page` (outline) | `Accessibility.getFullAXTree` → v2'nin Playwright anlık görüntüsü biçiminde girintili liste: `- link "Learn more" [ref=e23]`. Sarmalayıcılar (generic, none …) ve `InlineTextBox` atılır; ebeveyninin adını tekrarlayan metin atılır; başlıkta `[level=n]`, kutularda değer. |
| `read_page` (text) | `Runtime.evaluate("document.body.innerText")`. |
| Ref | `e` + `backendDOMNodeId`. Tablo tutmaya gerek yok, ref düğümü doğrudan adlar. |
| `click_element` | Ref'in okunduğu belge hâlâ aynı mı (ana çerçevenin `loaderId`'si), düğüm hâlâ bağlı mı (`isConnected`) → `DOM.scrollIntoViewIfNeeded` → `DOM.getContentQuads` ortası → `Input.dispatchMouseEvent` moved/pressed/released. Gerçek bir fare tıklaması gibi isabet testinden geçer. |
| `screenshot_page` | `Page.captureScreenshot` JPEG. |
| Ekran akışı | `Page.startScreencast` (JPEG q70, en çok 1280×800), her kareye `screencastFrameAck`; kareler bir geri çağırmaya verilir (hub bunu uygulamaya yollar). Her kare geldiği `Instant`'ı taşır, akışın başlangıcı `Screencast::start`'ta; çağıranın işaretleri aynı saatle karşılaştırılır. |
| Temizlik | `Page` düşünce sekmesini kapatır (`Target.closeTarget`) ve bağlamını atar (`Target.disposeBrowserContext`); `Browser` düşünce Chrome kapanır ve geçici profil silinir. |

Testler: 5 birim testi (taşıma: NUL ile ayrılmış istek biçimi, yanıt/hata/olay yönlendirme, oturum süzme,
kapanınca hata; taslak biçimi; ref ayrıştırma),
1 canlı test (`tests/live.rs`: yerel HTTP sunucusu, sayaç düğmesine iki tıklama, bağlantıyla ikinci
sayfa, bayat ref reddi, akışta kare, JPEG ekran görüntüsü). Chromium yoksa canlı test not düşüp geçer.
`cargo fmt --check`, `cargo clippy -D warnings`, `cargo deny check` temiz.

## Ölçümler

**Uyarı: sayılar yük altında alındı.** Ölçüm sırasında makinede başka ajanların derlemeleri vardı, yük
ortalaması 10 çekirdekte **~100–110** (koşu başına `olcum/*/olcum.json` → `load_avg`, `olcum/yuk.txt`). Süreler bu yüzden boş bir makinedekinin kat kat
üstünde; mutlak süre olarak kullanılmamalı. Boyutlar, sayılar ve bellek yükten etkilenmez.

Chrome 159.0.8154.113, macOS (Apple Silicon), `cargo run --release --bin s7`.

| | example.com → iana.org | Wikipedia "Chromium" → "Blink" |
|---|---|---|
| Başlatma → ilk yanıt | 10,1 s | 15,1 s |
| Yeni bağlam + sayfa | 5,0 s | 8,8 s |
| Gezinme → load | 3,3 s | 4,3 s |
| `read_page` 1 (süre) | 1,4 s | 4,2 s |
| `read_page` 1: AX düğümü / satır / ref / bayt | 38 / 13 / 7 / 1.511 | 8.079 / 2.658 / 1.567 / 101.811 |
| `click_element` çağrısı | 1,2 s | 2,5 s |
| Tıklama → sonraki sayfa load | 4,3 s | 4,0 s |
| mouseReleased onayı → akıştaki ilk kare | 117 ms | 22 ms |
| `read_page` 2: satır / ref / bayt | 102 / 88 / 3.965 | 497 / 364 / 19.334 |
| Akış: kare / süre / ort. kare | 9 / 10,8 s / 50,1 KB | 39 / 15,5 s / 105,9 KB |
| Chrome süreç ağacı RSS (sonda) | 1.224 MiB | 1.158 MiB |

"mouseReleased onayı → ilk kare": `click_element` Chrome'un mouseReleased'ı onaylamasıyla döner; sayaç
oradan başlar, aynı saatle damgalanmış ilk kareye kadar. Bu, tıklamanın **ilk boyamasıdır** (bağlantının
basılı görünümü, odak halkası ya da yeni sayfa); sayfa yüklemesi değil. mouseMoved'ın üzerine gelme boyaması
ve tıklamadan önceki kareler sayılmaz. (İlk sürümde iki işaret farklı saatlerdeydi ve tıklamadan önceki
kareler de sayılabiliyordu; o sayılar atıldı.)

Aynı koşunun yüksüz bir tekrarı bu raporda yok. Bir ön deneme 3 başlatmadan birinde 40 s içinde yanıt
alamadı (yük 370 iken); başlatma beklemesi bu yüzden 120 s yapıldı.

## Bulgular

1. **Boru yeterli, port gerekmiyor.** `--remote-debugging-pipe` ile başka bir süreç tarayıcıya bağlanamaz;
   güvenlik açısından WebSocket portundan iyi. Unix'te fd 3/4'e yerleştirmenin bir tuzağı var: borunun
   uçları zaten 3 ya da 4 olabilir, düz `dup2` birini ezer (ilk denemede Chrome hemen çıktı, "Broken
   pipe"). Çözüm: önce 10'un üstüne kopyala, sonra 3 ve 4'e taşı.
2. **`backendDOMNodeId` belgeler arasında yeniden kullanılıyor.** example.com'da `e23` "Learn more"
   bağlantısıydı; tıklanınca açılan iana.org sayfasında `e23` "Protocols" bağlantısı oldu
   (`olcum/example/outline-*.txt`). Denetim olmasa eski ref'e tıklayan ajan **yanlış öğeye** tıklardı.
   Spike ref'i okunduğu belgeye (`loaderId`) bağlıyor ve düğümün hâlâ bağlı olduğunu soruyor; değilse "ref
   artık sayfada yok, yeniden oku" diyor. Ürün bunu korumalı (ya da Playwright gibi okuma başına numara).
3. **Büyük sayfanın taslağı büyük.** Wikipedia makalesi ~100 KB / 2.658 satır / 1.567 ref. Bir ajan
   bağlamı için çok. v2'de de benzer; ürün için öneri: kesme sınırı + "devamı" sayfalaması, ya da yalnız
   görünür alan / etkileşimli öğeler kipi.
4. **Akış boyamaya bağlı.** Kareler yalnız sayfa boyandıkça geliyor (example.com 10,8 s'de 9 kare; durgun
   sayfa kare üretmiyor), bu bant genişliği için iyi. Kare ortalama 50–106 KB (JPEG q70, 1280×800);
   sürekli kayan bir sayfada 60 fps ≈ 3–6 MB/s olur, önizleme küçükse `maxWidth/maxHeight` düşürülmeli.
5. **Bellek.** Başsız Chrome süreç ağacı ~1,0–1,2 GiB RSS (paylaşılan sayfalar dahil, `ps` toplamı;
   gerçek ek yük daha az). S12 düzeneğiyle yüksüz ölçülmeli.
6. **Başsızken ekrana çıkmıyor.** Chrome `--headless` iken LaunchServices'e ön plan uygulaması olarak
   kaydolmuyor; Dock simgesi ve pencere yok. Son ölçüm koşusu boyunca (iki sayfa da, 17:57:12–17:58:31)
   saniyede bir zaman damgasıyla alınan ön plan uygulaması hiç bu Chrome olmadı: 53 örneğin hepsi
   sahibin kendi uygulaması (`olcum/on-uygulama.log`, `olcum/yuk.txt` ile karşılaştırılabilir). Canlı
   test (`tests/live.rs`) için ayrıca bir ön plan kaydı tutulmadı.

## Kabul maddeleri

- [x] **İki araç gerçek bir sayfada çalışıyor.** `read_page` ve `click_element`, example.com ve
  Wikipedia'da; çıktı `olcum/example/`, `olcum/wiki/` (`outline-1/2.txt`, `olcum.json`, `son.jpg`).
- [ ] **Ekran görüntüsü akışı önizlemede görünüyor.** Yarım: akış çalışıyor ve kareler alınıyor; kayıt,
  kareleri geldikleri zamanlamayla oynatan bir HTML sayfasına yazılıyor (`olcum/example/onizleme.html`). Bu
  sayfanın bir önizleme panelinde açıldığı kayıt altına alınmadı. Karelerin **canlı**
  olarak uygulamanın önizlemesine gitmesi denenmedi, çünkü v3'te önizleme yüzeyi yok (GPUI web adası S1,
  doku olarak kare S10). Bunu S1/S10 sonrası bağlamak kalıyor.

## Kalanlar (ürün için, bu spike'ta yapılmadı)

- Sekiz aracın kalan beşi: `open_browser_page`, `list_browser_pages`, `navigate_page`, `type_in_page`
  (`Input.insertText` + `dispatchKeyEvent`), `close_browser_page`. Hepsi doğrudan CDP çağrısı; risk yok.
- Ref'siz hedefleme: v2 araçları Playwright seçicisi kabul ediyor (`link/browser.js:14`). v3'te ya CSS
  seçici (`DOM.querySelector`) ya küçük bir seçici motoru gerekir.
- Windows: boru tutamaçları fd 3/4 ile değil, `--remote-debugging-io-pipes=<in>,<out>` ve kalıtılan
  tutamaçlarla verilir; Linux Unix yoluyla aynı ama denenmedi.
- Chrome yoksa "Chrome for Testing" indirme kararı (plan/05 açık soru 6).
- Akışın canlı önizlemeye bağlanması (yukarıda) ve kullanıcının denetimi geri alması.
- Süre ve bellek sayılarının yüksüz bir makinede (S12 referans makineleri) yeniden alınması.
- Spike düzeyinde bilinen eksikler: `Browser` düşerken sayfalar hâlâ yaşıyorsa onları kapatmaz (Chrome
  kapanınca zaten giderler); `onizleme.html` adres ve ref'i HTML'e kaçışlı yazar ama sayfa yerel bir
  dosyadır, güvenilmeyen içerik sunmak için tasarlanmadı.

## Yeniden üretme

```sh
cd spikes/s7
cargo test --workspace
cargo run --release --bin s7 -- https://example.com/ "learn more" /tmp/s7-example
cargo run --release --bin s7 -- "https://en.wikipedia.org/wiki/Chromium_(web_browser)" blink /tmp/s7-wiki
```
