# Güncelleme anahtarı töreni (REL-1.4)

Kaynaklar: `plan/08-platforms-release-deep.md` §3.5 (D6), `plan/13` sahip kararları **39** (akışta sıra numarası, 30 günlük geçerlilik, CI yeniden imzalar), **40** (kök anahtar: donanım anahtarı, kâğıt yedek ve ayrı yerde ikinci donanım anahtarı) ve **44** (Preview ve Stable anahtarları ayrı; Preview yalnız sahibin imzalı git etiketiyle).

Bu belge töreni yalnız **anlatır**; hiçbir şey üretmez. **Tören henüz yapılmadı.** Yapacak olan sahiptir; hiçbir ajan gerçek kök ya da sürüm anahtarı üretmez, istemez, görmez.

Durum: **yazıldı · yapılmadı.** Yapıldığında en alttaki kayıt doldurulur ve madde 6z0rqg'deki "done once" kutusu işaretlenir.

## Neden iki düzey

```
kök anahtar (Ed25519, donanım anahtarında, yalnız sahip)
   └─ imzalar: keys.json {v:1, serial, generated, keys:[{id, ed25519, notAfter, channels}], revoked, sig}
        ├─ "rel-stable-<yıl>"  channels: [stable]            (CI ortamı feed-stable)
        └─ "rel-preview-<yıl>" channels: [preview, nightly]  (CI ortamı feed-preview)
             └─ imzalar: feed/v1/<kanal>.json {seq, generated, expires, …}
```

- Uygulamanın içinde **yalnız kökün açık anahtarı** vardır (`faustian_update::client::Client::roots`).
- Her sürüm anahtarı `keys.json`'da **bağlı olduğu kanallarla** listelenir (karar 44). İstemci, stable akışını preview anahtarıyla imzalanmışsa reddeder; tersi de aynı (`tests/chain.rs`, `a_key_signs_only_the_channels_keys_json_binds_it_to`). Stable'a bağlı bir anahtar başka hiçbir kanala bağlanamaz.
- Sürüm anahtarları her yıl değişir. Biri çalınırsa kök, onu `revoked` listesine koyan yeni bir `keys.json` imzalar; istemciler o anahtarın imzaladığı akışı reddeder.
- İstemci `keys.json`'un `serial`'ını ve her kanalın akış `seq`/`generated` değerini hatırlar; eskisi yeniden sunulursa reddeder. Bir kanalın `seq` tabanı onu koyan anahtara aittir: `keys.json` o anahtarı iptal edince, listeden çıkarınca ya da `notAfter`'ı geçince bırakılır.
- `keys.json` en çok 400 gün geçerlidir (`expires`). Uygulama, derlemede gömülü bir en düşük serial taşır (`MIN_KEYS_SERIAL`), altındaki listeyi ilk kurulumda bile kabul etmez.
- Akış en çok 30 gün geçerlidir (`expires`, karar 39). CI her akışı süresi dolmadan yeniden imzalar (`xtask feed resign`); süresi geçmiş akış istemci için yalnız "güncelleme yok" demektir.

## Kök anahtar nerede durur (karar 40)

Kökün gizli yarısı yalnız üç yerde bulunur:

1. **Donanım anahtarı 1** (günlük kasa): kök burada, dışarı alınamaz biçimde.
2. **Donanım anahtarı 2**, **ayrı bir yerde**: aynı kök.
3. **Kâğıt yedek**: kökün 32 baytlık tohumu, elle yazılmış, ikinci donanım anahtarından da ayrı bir yerde.

Kök tohumu **hiçbir zaman** bir USB belleğe, diske, buluta, CI'a, depoya ya da sohbete dosya olarak konmaz. Tören sırasında yalnız kalıcı depolaması olmayan bir sistemin belleğinde (RAM) bulunur ve sistem kapanınca yok olur.

Donanım anahtarı Ed25519 imzalayabilmeli ve dışarıdan Ed25519 anahtarı içeri alabilmelidir (iki donanım anahtarına aynı kökün konabilmesi ve kâğıt yedeğin aynı kök olması için). Örneğin PIV'de Ed25519 destekleyen bir anahtar ve ücretsiz PKCS#11 araçları (OpenSC ya da üreticinin aracı). Hangi model alınacağı sahibin kararıdır.

## Açık iş: kökle imzalama yolu henüz yok

`xtask feed keys` bugün kökle yalnız bir **anahtar dosyasından** imzalar. Bu yol yalnız testler ve test zincirleri içindir; gerçek kök dosya olarak durmayacağı için tören bu komutla yapılamaz. Törenden önce şu yazılmalıdır: `keys.json`'un kanonik baytlarını (RFC 8785, `sig` olmadan; `faustian_update::canon::signed_bytes`) donanım anahtarına PKCS#11 ile (`CKM_EDDSA`) imzalatan ve sonucu `sig`'e yazan bir komut, ardından `verify_keys` ile doğrulama. Bu madde (6z0rqg) onu yapmadı; sahibin açacağı ayrı bir iştir.

## Gerekenler

- İki donanım anahtarı (yukarıdaki koşulla), kâğıt ve kalem.
- Kalıcı depolaması olmayan, tören boyunca ağa hiç bağlanmayan bir sistem: örneğin bir USB bellekten açılan canlı Linux (yalnız RAM'de çalışır, kapanınca bir şey kalmaz). Bu USB bellekte yalnız sistem ve derlenmiş araçlar bulunur, hiçbir gizli değer yazılmaz.
- Bu depodan derlenmiş `xtask` ve yukarıdaki imzalama komutu (derleme ağ açık başka bir makinede; ikili dosya canlı sisteme taşınır).

## Adımlar

> `<…>` yerleri törende doldurulur. Komut biçimleri açıklama içindir; hiçbiri bu belgeyle çalıştırılmış değildir.

1. **Ağı kes.** Canlı sistemi aç; Wi-Fi ve kablo kapalı. Çalışma klasörü yalnız RAM'de (ör. `tmpfs`).
2. **Kökü RAM'de üret.** `xtask feed keygen --ceremony --id root-1 --out <RAM klasörü>/root-1.key`. Komut kimlikte `test` geçerse reddeder ve var olan dosyanın üzerine yazmaz. Bastığı açık anahtarı (base64, 44 karakter) kâğıda yaz.
3. **İki donanım anahtarına koy.** Kökü donanım anahtarı 1'e ve 2'ye içeri al (üreticinin aracıyla). Her birinden açık anahtarı oku; kâğıttakiyle aynı olmalı.
4. **Kâğıt yedek.** Dosyadaki `ed25519` değerini (tohum, base64) kâğıda elle yaz, iki kez okuyup karşılaştır. Kâğıda kökün kimliğini ve açık anahtarını da yaz (geri yüklerken denetim için).
5. **Dene.** Donanım anahtarı 1 ile sonra 2 ile birer deneme `keys.json` imzala; ikisi de kökün açık anahtarıyla doğrulanmalı.
6. **RAM'deki dosyayı sil ve sistemi kapat.** Kök artık yalnız iki donanım anahtarında ve kâğıtta.
7. **Sürüm anahtarlarını üret** (karar 44: ayrı):

   ```sh
   xtask feed keygen --ceremony --id rel-stable-<yıl>  --out <RAM klasörü>/rel-stable.key
   xtask feed keygen --ceremony --id rel-preview-<yıl> --out <RAM klasörü>/rel-preview.key
   ```

   Sürüm anahtarları çevrimiçi anahtarlardır (CI'da dururlar); yine de yalnız RAM'den CI'ın gizli değerine geçer, başka bir yere yazılmaz.
8. **`keys.json`'u donanım anahtarı 1 ile imzala**, serial 1:

   ```
   keys: rel-stable-<yıl>  = <açık anahtar> @ <notAfter> @ stable
         rel-preview-<yıl> = <açık anahtar> @ <notAfter> @ preview,nightly
   ```

   `keys.json` imzalandığı andan 400 gün geçerlidir (`expires`); istemci süresi dolmuş bir listeyi reddeder (`expired`, bir günlük saat payıyla). Bu yüzden kök onu her yıl, döndürmede yeniden imzalar. Komut yazdığını bir istemci gibi doğrulamalı; hata verirse dur.
9. **Sürüm anahtarlarını CI'a koy.** Ağ açılınca, GitHub'da iki ayrı ortam: `feed-stable` (zorunlu gözden geçiren: sahip) ve `feed-preview` (yalnız sahibin imzalı git etiketi tetikler; etiket imzası SSH anahtarıyla, bir kez kurulur). Her ortamın gizli değeri yalnız kendi anahtarı. RAM'deki dosyaları sil.
10. **Açık anahtarları yayımla.** Kökün açık anahtarı uygulamaya gömülür (bir PR; değer gizli değildir). `keys.json` akış sunucusuna (`<pages>/v3/keys.json`) konur.
11. **Dene.** Her kanala bir akış imzala ve doğrula (`xtask feed new … --keys keys.json --root root-1:<kök açık anahtarı>`, sonra `xtask feed verify`). Preview anahtarıyla stable akışı imzalamayı da dene: reddedilmeli.
12. **Donanım anahtarı 2'yi ve kâğıdı ayrı yerlerine götür.**

## Akışın yenilenmesi (karar 39)

Her kanalın akışı en çok 30 gün geçerlidir. CI, akışları süresi dolmadan (ör. haftada bir) yeniden imzalar: `xtask feed resign --feed <kanal>.json --key <o kanalın anahtarı> --keys keys.json --root root-1:<…>`. Komut önce var olan akışı kökten başlayarak doğrular; doğrulanmayan (elle değiştirilmiş, başka anahtarla imzalanmış) bir akışı imzalamaz. Bu zamanlanmış iş ve yayımlama akışı sürüm işinin parçasıdır; bu madde yalnız komutu sağlar.

## Yıllık döndürme

Her yıl, eski anahtarların `notAfter`'ı dolmadan:

1. Yeni `rel-stable-<yıl>` ve `rel-preview-<yıl>` üret (7. adım gibi, RAM'de).
2. Donanım anahtarı 1 ile `--serial` bir artırılmış `keys.json` imzala: eski anahtarlar `notAfter`'larına kadar listede kalır, yenileri kendi kanallarıyla eklenir. Bu imza listeye yeni 400 gün de verir.
3. CI gizli değerlerini yeni anahtarlarla değiştir ve her kanalın akışını bir kez yeni anahtarla `resign` et. Eski anahtar hâlâ geçerli olduğu için var olan akış doğrulanır; `seq` kaldığı yerden artar ve istemciler hiçbir şey fark etmez.

## Döndürme kaçırılırsa

Eski anahtarın `notAfter`'ı yenisi imzalamaya başlamadan dolduysa:

- İstemciler o anahtarın akışlarını reddeder (`bad-signature: … expired`). Güncelleme sunulmaz, başka bir şey bozulmaz.
- Araç da o akışı yeniden imzalamaz: `resign` girdiyi önce doğrular, girdi süresi dolmuş anahtarla imzalı olduğu için doğrulanmaz ve dosyaya dokunmadan durur. Hata iletisi bu bölümü gösterir.

Kurtarma:

1. Yıllık döndürmenin 1. ve 2. adımları: yeni anahtar ve onu listeleyen, serial'ı bir fazla `keys.json`.
2. Her kanalın eski akışını bir kenara al (silme, kayıt olarak kalsın). Kanalı yeni anahtarla baştan başlat: `xtask feed new --feed <kanal>.json --channel <kanal> --key <yeni anahtar> --keys keys.json --root root-1:<…>`. Akış `seq` 1 ile başlar.
3. Sürümleri sürüm kayıtlarından `xtask feed add` ile geri ekle (her yapıtın boyu ve sha256'sı yapımın kendi kaydından).
4. `keys.json`'u ve akışları birlikte yayımla.

İstemci, yeni `keys.json`'u doğruladığı anda o kanalın `seq` tabanını bırakır, çünkü tabanı koyan anahtar artık o kanalı imzalayamaz. Yeni anahtarın `seq` 1 akışı kabul edilir ve tabanı yeniden o koyar. `generated` tabanı ve sürüm tabanları (kurulu sürüm, `minFrom`, kötü sürümler) kalır.

## Sürüm anahtarı çalınırsa

Çalan biri, anahtar iptal edilene kadar o anahtarın kanallarına geçerli akış imzalayabilir; `seq`'i de en üste (`u64::MAX`) çekebilir. Kurtarma bunu da hesaba katar:

1. **İptal.** Donanım anahtarı 1 ile yeni `keys.json` imzala: serial bir fazlası, yeni anahtar aynı kanallarla, çalınan kimlik `revoked`'da. Çalınan anahtar listede başka bir kimlikle kalamaz; bir açık anahtar tek kimlikle listelenir.
2. **Yeni anahtarı CI'a koy.** Çalınan anahtarın gizli değerini sil.
3. **Kanalları yeniden başlat.** `resign` çalınan anahtarla imzalı akışı yeniden imzalamaz (girdi iptal edilmiş bir anahtarla imzalı, doğrulanmaz). Doğrusu da budur: o akışın içeriğine artık güvenilmez. Çalınan anahtarın her kanalı için: eski akışı bir kenara al, `xtask feed new` ile yeni anahtarla `seq` 1'den başlat, sürümleri akıştan değil sürüm kayıtlarından `xtask feed add` ile geri ekle.
4. **Yayımla.** `keys.json`'u ve yeni akışları birlikte yayımla.
5. **Gömülü tabanı yükselt.** İptalden sonraki ilk sürüm, `FAUSTIAN_MIN_KEYS_SERIAL` ortam değişkenine iptal eden `keys.json`'un serial'ını vererek derlenir (`keys::MIN_KEYS_SERIAL`). O sürümün hiçbir kurulumu, ilk kurulumda bile, iptalden önceki listeyi kabul etmez.

İstemcide olan:

- Yeni `keys.json` doğrulanır doğrulanmaz serial tabanı yükselir ve çalınan anahtarın koyduğu `seq` tabanı bırakılır. Bu, o denetimdeki akış reddedilse bile kaydedilir.
- Yeni anahtarın `seq` 1 akışı kabul edilir. Çalınan anahtarın eski ve yeni her akışı reddedilir (`revoked`). İptalden önceki `keys.json` ise tekrar oynatmadır (`stale`).
- Yeni serial'ı hiç görmemiş bir kurulum (yeni kurulum ya da uzun süre çevrimdışı kalmış biri) iki yoldan korunur:
  - iptalden önceki liste en çok 400 gün sonra kendiliğinden geçersiz olur (`expired`);
  - 5. adımdan sonraki sürümler o listeyi hiç kabul etmez.

  Arada kalan pencere, 5. adımdan önce yapılmış eski sürümlerin, iptalden önceki listenin süresi bitene kadar olan ilk kurulumlarıdır.

## Donanım anahtarı kaybolursa

- Biri kaybolursa: diğeriyle devam; kâğıttan (2–4. adımlar gibi, RAM'de) yeni bir donanım anahtarına geri yükle. Kaybolan anahtar bir PIN ve deneme sınırıyla korunur; çalındığı düşünülüyorsa kökü döndür (yeni kök uygulamaya bir sürümle eklenir; eski ve yeni kök bir süre birlikte gömülü kalır).
- İkisi ve kâğıt birlikte kaybolursa: uygulamaya yeni bir kök gömülür ve herkes elle güncellemek zorunda kalır. Üç kopyanın ayrı yerlerde durmasının nedeni budur.

## Kayıt (tören yapılınca doldurulur)

| Alan | Değer |
|---|---|
| Tarih | — |
| Yapan | — |
| Kök kimliği ve açık anahtarı | — |
| Donanım anahtarları (model; seri numarası yazılmaz) | — |
| Sürüm anahtarları: kimlik, açık anahtar, `notAfter`, kanallar | — |
| `keys.json` serial | — |
| Yedeklerin yeri (yalnız "kasa", "ikinci yer", "kâğıt yeri" gibi) | — |
