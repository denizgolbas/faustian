# Proje koşucusu (7yk7kf)

Bir maddenin ajanı, maddenin kendi ön bilgisindeki `tool`, `model`, `effort`, `mode` ve `account` alanlarıyla başlar. İnceleyen ajan `reviewModel` ve `reviewAccount` ile başlar.

- **Tek kaynak:** `schema/hub/item-run.json`. Araç başına geçerli model, efor ve kip burada yazılı. Maddeden asla alınmayan değerler de burada (`bypassPermissions`).
- **Altın dosya:** `schema/hub/item-run.cases.json`. 24 test maddesi ve beklenen sonuçları var. JS hub ve Rust crate ikisi de bu dosyayı aynen üretmek zorunda.
- **JS (alfa hub, Node):** `hub/item-run`.
  - `resolve(kind, input)` seçenekleri çözer. `kind` `start` ya da `review` olur.
  - `run(kind, input, {driver, log})` seçenekleri `start_agent` sürücüsüne geçirir. Uyarıları ve retleri log'a yazar.
  - Test: `node --test hub/item-run/item-run.test.js`. Altın dosyayı yenilemek için başına `UPDATE_GOLDEN=1` ekle.
- **Rust (`faustian item start`, Rust hub portu):** `crates/faustian-item-run`.
  - `resolve(Kind, &Value)` JS ile aynı girdiyi alır, aynı çıktıyı verir.
  - Test: `cargo test`.

## Kurallar

1. **Hesap sırası:** çağıranın açıkça verdiği `account`, sonra maddenin alanı, sonra maddenin son kullandığı hesap, sonra proje varsayılanı.
2. **Diğer alanlar:** önce maddenin değeri, yoksa proje varsayılanı. Proje varsayılanı yoksa `tool: claude`. Kip Claude'da `default`, DeepSeek'te `build`.
3. **Ret:** araca uymayan model, efor ya da kip reddedilir. Bilinmeyen araç da, başka araca ait hesap da, projenin grubunda olmayan hesap da reddedilir. Bütün sorunlar tek seferde listelenir. Her ileti alan adını ve geçerli değerleri söyler.
4. **`mode: bypassPermissions`:** maddeden ya da proje varsayılanından asla alınmaz. Araç varsayılan kipte başlar ve log'a uyarı düşer.
5. **Hesap limiti dolu:** limitin sıfırlanacağı zaman söylenir ve kullanılabilecek hesaplar listelenir. Başka hesaba kendiliğinden geçilmez. Limitin dolduğunu yalnız araç başlarken fark ederse de aynısı olur.
6. **İnceleme:** araç, inceleme hesabının aracından gelir. Örneğin bir DeepSeek maddesini Claude inceleyebilir. İnceleyen, yazanla aynı model ve hesaptaysa uyarı düşer.

## v2'ye bağlama (bu PR'da yapılmadı; v2 deposuna commit yasak)

1. **`extension/workitems/service.js`:**
   - `start()` içinde `account` hesaplanmadan önce `require('…/item-run').resolve('start', { item: it, project: { group, defaults }, accounts, args, lastAccount: r.account })` çağrılır.
   - Sonuç `ok` değilse `fail(r.message)` çağrılır ve `kind: 'refused'` log'a yazılır.
   - Uyarılar `kind: 'warning'` olarak log'a yazılır.
   - Dönen nesneye `options` eklenir.
   - `review.start` için de aynısı `'review'` ile yapılır.
2. **Seçenekleri ajana geçirme:**
   - `window.js` ve `link/ops.js` `item.start` / `review.start` sonucu `options.model`, `effort` ve `mode` değerlerini `start_agent`'a geçirir.
   - `start_agent` model, efor ve kip seçeneğini tyoqxi maddesiyle kazanır.
   - O gelene kadar `chat.setOption` ilk turdan önce çağrılır.
3. **`link/ops.js`:** `item.start` argümanlarının açıklaması, hesabın artık maddeden geldiğini söyler.
