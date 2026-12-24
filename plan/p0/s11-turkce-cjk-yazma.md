# Deneme S11 (n1h102): Türkçe ve CJK yazma

Soru: GPUI metin alanında ve web adasında Türkçe, Japonca ve Çince giriş üç işletim sisteminde çalışır mı? Plan: `plan/03-ui-stack.md` "Verify first" madde 6.

## 1. Sonuç

| Kabul ölçütü | Durum |
|---|---|
| macOS, Windows, Linux'ta Türkçe ve Japonca **gerçek IME** ile 20 cümlelik yazma, hata sayısı | **Yapılmadı: sahibin klavye başında olması gerekiyor.** Gerçek IME, odaklı bir pencere ve gerçek klavye ister; sahibin makinesinde pencere öne getirmek yasak (RULES.md). Deneme programı ve web sayfası hazır, sonuç satırları §5'te boş. |
| Alanın IME sözleşmesi, 3 dilde 20'şer cümle, 4 platform davranışı | **Geçti: 0 hata** (§3). Bu, gerçek IME'nin yerine geçmez; alan kodunun doğru olduğunu gösterir. |

Dürüst özet: "GPUI alanı doğru yazar" kısmı başsız ölçüldü ve temiz. "Üç işletim sisteminde gerçek IME ile çalışır" kısmı **ölçülmedi**.

## 2. Ne yapıldı

`crates/s11-ime/` (kök çalışma alanının üyesi, GPUI 0.3.0 sabit):

```
src/model.rs     TextModel: UTF-16 aralıklı IME protokolü (commit, preedit, unmark), grapheme'e göre Backspace/oklar
src/turkish.rs   Türkçe büyük/küçük harf (İ i, I ı); Rust std'si yanlış yapıyor
src/corpus.rs    20 Türkçe, 20 Japonca, 20 Çince cümle (okuma:yazı parçalarıyla)
src/ime_sim.rs   sahte IME: macOS, Windows, Wayland, X11 çağrı dizileri
src/score.rs     hata sayısı = NFC karakterlerde düzenleme uzaklığı
src/field.rs     GPUI TextField: EntityInputHandler + canvas ile handle_input, altı çizili preedit, aday penceresi sınırları
src/main.rs      faustian-ime-trial: gerçek pencerede elle deneme (sahip için)
tests/field.rs   GPUI'nin başsız test platformunda alan testleri
manual/typing-test.html   aynı 20 cümle, web adası için (WebView içinde ya da tarayıcıda)
```

Sahte IME'nin çağrı dizileri, sabitlenmiş `gpui_platform_{macos,windows,linux}` 0.3.0 kaynağından okunan şeyi yansıtır: macOS `setMarkedText`/`insertText`/`unmarkText` (kana Return'ü `unmarkText`); Windows `GCS_RESULTSTR` sonra `lparam == 0` iletisi (`replace_text_in_range(None, "")`); Wayland `commit` sonra preedit temizleme; X11 preedit temizleme sonra commit. Çince için hem kelime kelime hem tüm cümlenin pinyin'i preedit'te durup seçildikçe kısalan kip var. Her dizi, preedit içinde düzeltilen yazım hatalarıyla da koşulur (yanlış tuş, geri silme, Esc).

Türkçe için üç tuş kipi: doğrudan harf, ölü tuş (aksan preedit olarak görünür, sonra birleşik harfe dönüşür), ve NFD (taban harf ile birleştirici işaret iki ayrı commit).

Hiçbir test pencere açmaz; GPUI'nin başsız test platformu kullanılır, odak hiçbir yere gitmez.

## 3. Ölçüm (başsız; `cargo test -p s11-ime -- matrix --nocapture`)

Her satır 20 cümle. Hata = metin farkı (NFC). `not_exact` = bayt bayt aynı olmayan cümle.

| Dil / kip | Karakter | Hata (4 platform × yazım hatalı ve hatasız) | Not |
|---|---|---|---|
| Türkçe, doğrudan | 659 | 0 | |
| Türkçe, ölü tuş | 659 | 0 | |
| Türkçe, NFD iki commit | 659 | 0 | 20/20 cümle bayt olarak NFC'den farklı |
| Japonca | 232 | 0 | 𠮷 (BMP dışı) ve tam genişlik Ａ dahil |
| Çince, kelime kelime | 156 | 0 | |
| Çince, tüm cümle | 156 | 0 | |

Aynı 48 koşu (4 platform × 6 kip × yazım hatası var/yok) hem çıplak modelde hem GPUI `TextField` üzerinden (`EntityInputHandler` çağrılarıyla) koşuldu: ikisinde de 0 hata. 29 birim testi, 7 GPUI alan testi geçti; `clippy -D warnings` temiz. GPUI testleri: tuşlar `handle_input` üzerinden alana ulaşıyor (`ç ğ ı İ ö ş ü`), Backspace NFD `ğ`'yi tek basışta siliyor, preedit açıkken Return gönderme yapmıyor, işaretli aralık UTF-16 olarak doğru bildiriliyor, `bounds_for_range` cevap veriyor.

## 4. Bulgular (alan tasarımı için)

1. **Rust std büyük/küçük harfi Türkçe için yanlış:** `"İstanbul".to_lowercase()` = `i̇stanbul` (iki skaler), `"I".to_lowercase()` = `i` (olmalı `ı`). `turkish.rs` dört harfi kendisi eşliyor; editörde "büyük/küçük harfe çevir" ve büyük/küçük harf duyarsız arama bunu kullanmalı.
2. **NFD gelirse alan bayt olarak NFC'den farklı kalır.** Ekranda aynı görünür, Backspace tek basışta siler (grapheme), ama arama/karşılaştırma NFC'ye çevirmeden eşleşmez. Karar gerekiyor: alan girişi NFC'ye çevirsin mi, yoksa yalnız arama/karşılaştırma anahtarı mı (öneri: yalnız anahtar; kullanıcının yazdığı bayt dizisi dosyada olduğu gibi kalsın).
3. **UTF-16 sınırı:** 𠮷 gibi BMP dışı bir karakterin ortasına denk gelen platform aralığı, panik yerine karakter başına sıkıştırılıyor (testli). Windows `GCS_CURSORPOS` ve macOS `NSRange` UTF-16 olduğundan alan her yerde UTF-16 konuşmalı.
4. **Windows `lparam == 0` iletisi:** GPUI bunu `replace_text_in_range(None, "")` olarak iletiyor. Preedit açıkken bu iptal demek (doğru); preedit yokken ve seçim varken **seçimi siler**. Japonca IME'nin bu iletiyi seçim varken göndermesi gerçek makinede doğrulanmalı (sahip denemesi, §5). Model bunu testle kayda geçirdi.
5. **Return ve IME:** `Submit` eylemi preedit açıkken yok sayılıyor. Gerçek makinede macOS/Windows'ta Return'ün IME'ye mi yoksa tuş bağına mı önce gittiği doğrulanmalı; web sayfasında bu `isComposing`/`keyCode 229` ile korunuyor.
6. GPUI 0.3.0'ın `examples/input.rs` örneği yalnız bir örnek; bu alan onun yerine `canvas` ile aynı çizgide `handle_input` kaydeder, daha az kod.

## 5. Sahibin yapacağı gerçek deneme (sonuçlar boş)

Her işletim sisteminde bir kez; yaklaşık 10 dakika. Uygulama pencere açar ve odak alır, bu yüzden sahip başındayken koşulmalı.

```
cargo run --release -p s11-ime --features runtime-shaders --bin faustian-ime-trial -- --lang tr --ime "Turkish Q"
cargo run --release -p s11-ime --features runtime-shaders --bin faustian-ime-trial -- --lang ja --ime "Kotoeri"
cargo run --release -p s11-ime --features runtime-shaders --bin faustian-ime-trial -- --lang zh --ime "Pinyin"
```

(`runtime-shaders` yalnız macOS'ta Metal Toolchain yoksa gerekir.) 20 cümle yazılır, her cümleden sonra Return (preedit açıkken değil). Sonunda stdout'a bir JSON satırı çıkar. Aynı cümleler `crates/s11-ime/manual/typing-test.html` sayfasında da var; web adasındaki WebView'de ya da tarayıcıda aç, JSON satırını kopyala.

| İşletim sistemi | IME | Dil | Alan: hata / yanlış cümle | Web adası: hata / yanlış cümle |
|---|---|---|---|---|
| macOS | | tr | | |
| macOS | | ja | | |
| macOS | | zh | | |
| Windows | | tr | | |
| Windows | | ja | | |
| Windows | | zh | | |
| Linux (X11) | | tr | | |
| Linux (X11) | | ja | | |
| Linux (Wayland) | | ja | | |
| Linux | | zh | | |

Bu denemenin pencere-yerleşimi (aday penceresinin imleç yanında çıkması, `bounds_for_range`) gözle bakılır; başsız ortamda doğrulanamaz.

## 6. Eksik / sonraki

- Üç işletim sisteminde gerçek IME sonuçları (§5): sahip başında.
- Web adası bu işte denenmedi: S1'in WebView'i (gpui-wry) henüz bu depoda yok; sayfa hazır.
- Test CI'da `crates.yml` ile macOS, Windows ve Linux'ta koşar (kök çalışma alanı, `--all-features`).
