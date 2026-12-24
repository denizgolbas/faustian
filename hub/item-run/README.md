# Proje koşucusu (7yk7kf)

Bir maddenin ajanı, maddenin kendi ön bilgisindeki `tool`, `model`, `effort`, `mode` ve `account` alanlarıyla başlar. İnceleyen ajan `reviewModel` ve `reviewAccount` ile başlar.

- **Tek kaynak:** `schema/hub/item-run.json`. Araç başına geçerli model, efor ve kip burada yazılı. Maddeden asla alınmayan değerler de burada (`bypassPermissions`).
- **Altın dosya:** `schema/hub/item-run.cases.json`. 77 test maddesi ve beklenen sonuçları var. İki gözden geçirmede iki tarafın ayrıştığı bütün girdiler de içinde. JS hub ve Rust crate ikisi de bu dosyayı aynen üretmek zorunda.
- **Fark testi:** `node hub/item-run/differ.js 20000` (`SEED=…` ile tohum değişir) önce bütün Unicode kod noktalarını iki tarafın katlamasından geçirir, sonra aynı rastgele girdileri iki taraftan geçirir ve farkları sayar. Rust tarafını `examples/resolve.rs` koşar.
- **JS (alfa hub, Node):** `hub/item-run`.
  - `resolve(kind, input)` seçenekleri çözer. `kind` `start` ya da `review` olur.
  - `run(kind, input, {driver, log, cwd, prompt})` seçenekleri sürücüye geçirir. Uyarıları ve retleri log'a yazar.
  - Sürücü sözleşmesi tyoqxi `start_agent`'ı tanımlayana kadar bir taslak:
    1. `start({tool, account, cwd})` oturumu açar, henüz hiçbir şey göndermez. `start()` model, efor ve kipi almaz.
    2. `setOption(id, value)` model, efor ve kipi kurar.
    3. `go(prompt)` ilk turu gönderir.
    4. `stop()` çalışmaması gereken oturumu kapatır.
  - `go` ya da `setOption` olmayan sürücü reddedilir ve oturumu kapatılır, çünkü ilk turu bekletemez.
  - Araç bir seçeneği almazsa oturum kapatılır ve ret alan adıyla log'a yazılır. `setOption`'ın hata vermesi de `false` dönmesi de "almadı" sayılır.
  - `go()` hata verirse oturum kapatılır ve ret log'a yazılır.
  - `ctx` verilmese de `run()` cevap verir. Hata veren bir `log` da ajanın durumunu gizlemez.
  - Test: `node --test hub/item-run/item-run.test.js` (yalnız `node --test hub/item-run` 0 test koşar). Altın dosyayı yenilemek için başına `UPDATE_GOLDEN=1` ekle.
- **Rust (`faustian item start`, Rust hub portu):** `crates/faustian-item-run`.
  - `resolve(Kind, &Value)` JS ile aynı girdiyi alır, aynı çıktıyı verir.
  - Test: `cargo test`.

## Kurallar

1. **Hesap sırası:** çağıranın açıkça verdiği `account`, sonra maddenin alanı, sonra maddenin son kullandığı hesap, sonra proje varsayılanı.
2. **Diğer alanlar:** önce maddenin değeri, yoksa proje varsayılanı. Proje varsayılanı yoksa `tool: claude`. Kip Claude'da `default`, DeepSeek'te `build`.
3. **Ret:** araca uymayan model, efor ya da kip reddedilir. Bilinmeyen araç da, başka araca ait hesap da, projenin grubunda olmayan hesap da reddedilir. Bütün sorunlar tek seferde listelenir. Her ileti alan adını ve geçerli değerleri söyler.
4. **`mode: bypassPermissions`:** maddeden ya da proje varsayılanından asla alınmaz. Araç varsayılan kipte başlar ve log'a uyarı düşer.
5. **Hesap limiti dolu:** limitin sıfırlanacağı zaman söylenir ve kullanılabilecek hesaplar listelenir. Başka hesaba kendiliğinden geçilmez. Limitin dolduğunu yalnız araç başlarken fark ederse de aynısı olur.
6. **Garip girdi (şema `rules`):**
   - `null` her yerde yokla aynıdır.
   - Maddedeki bir alan (ya da `args.account`) metin değilse (sayı, true/false, liste, nesne) alan adıyla reddedilir. Hata sırası her zaman tool, model, effort, mode, account olur.
   - Başka yerdeki metin olmayan değerler yok sayılır: proje varsayılanları, `lastAccount`, hesabın alanları.
   - Metin olarak id'si olmayan hesap kaydı yok sayılır.
   - `limitFull` yalnız yoksa, `null` ya da `false` ise hesap dolu sayılmaz.
   - Boşluk kümesi iki tarafta harfi harfine aynı.
   - Büyük/küçük harf katlaması çalışma ortamının Unicode tablosunu kullanmaz. Yalnız şemadaki `foldTable` uygulanır, onda olmayan her harf olduğu gibi karşılaştırılır. Bu yüzden Node ya da Rust güncellemesi sonucu değiştirmez.
     - `foldTable` şunları kapsar: ASCII, Latin-1, Latin Extended-A (Türkçe Ç Ğ Ö Ş Ü), Yunanca ve Kiril büyük harfler.
     - I, İ ve ı i olur; U+0307 düşer; ς σ olur. Bu yüzden `FAUSTIAN` `Faustian` ile, `İş` `iş` ile eşleşir.
     - Yan etkisi: yalnız I/İ/ı/i ya da noktayla ayrılan iki grup adı (`Işık` ile `İşik`, `AİLE` ile `AILE`) koşucu için aynı gruptur.
     - NFC/NFD dönüşümü yok: birleşik `É` ile ayrık `É` farklı etiketlerdir.
   - Aynı etiketi taşıyan iki hesap varsa ret gelir ve id istenir.
   - Aynı id'yi taşıyan iki hesap kaydı varsa hesap listesinin tamamı reddedilir ve ileti o id'yi söyler. Böylece etiketle aranan bir kayıt, aynı id'li dolu ya da grup dışı kaydın önüne geçemez.
7. **Grubu olmayan proje** yalnız grubu olmayan hesapları kabul eder.
8. **`opus[1m]` gibi adlar** bilerek reddedilir. Yalnız takma adlar ve `claude-…` tam kimlikleri geçer.
9. **Projenin varsayılan kipi** araca uymuyorsa ya da `bypassPermissions` ise kullanılmaz. Varsayılana düşüldüğünde log'a uyarı düşer.
10. **İnceleme:** araç, inceleme hesabının aracından gelir. Örneğin bir DeepSeek maddesini Claude inceleyebilir. İnceleyen, yazanla aynı model ve hesaptaysa uyarı düşer. Hesap etikete göre de çözülür.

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
