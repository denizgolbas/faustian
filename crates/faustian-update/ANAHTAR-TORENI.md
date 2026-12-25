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
- İstemci `keys.json`'un `serial`'ını ve her kanalın akış `seq`/`generated` değerini hatırlar; eskisi yeniden sunulursa reddeder.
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

   Komut yazdığını bir istemci gibi doğrulamalı; hata verirse dur.
9. **Sürüm anahtarlarını CI'a koy.** Ağ açılınca, GitHub'da iki ayrı ortam: `feed-stable` (zorunlu gözden geçiren: sahip) ve `feed-preview` (yalnız sahibin imzalı git etiketi tetikler; etiket imzası SSH anahtarıyla, bir kez kurulur). Her ortamın gizli değeri yalnız kendi anahtarı. RAM'deki dosyaları sil.
10. **Açık anahtarları yayımla.** Kökün açık anahtarı uygulamaya gömülür (bir PR; değer gizli değildir). `keys.json` akış sunucusuna (`<pages>/v3/keys.json`) konur.
11. **Dene.** Her kanala bir akış imzala ve doğrula (`xtask feed new … --keys keys.json --root root-1:<kök açık anahtarı>`, sonra `xtask feed verify`). Preview anahtarıyla stable akışı imzalamayı da dene: reddedilmeli.
12. **Donanım anahtarı 2'yi ve kâğıdı ayrı yerlerine götür.**

## Akışın yenilenmesi (karar 39)

Her kanalın akışı en çok 30 gün geçerlidir. CI, akışları süresi dolmadan (ör. haftada bir) yeniden imzalar: `xtask feed resign --feed <kanal>.json --key <o kanalın anahtarı> --keys keys.json --root root-1:<…>`. Komut önce var olan akışı kökten başlayarak doğrular; doğrulanmayan (elle değiştirilmiş, başka anahtarla imzalanmış) bir akışı imzalamaz. Bu zamanlanmış iş ve yayımlama akışı sürüm işinin parçasıdır; bu madde yalnız komutu sağlar.

## Yıllık döndürme

Her yıl: yeni `rel-stable-<yıl>` ve `rel-preview-<yıl>` üret; donanım anahtarı 1 ile `--serial` bir artırılmış `keys.json` imzala (eski anahtarlar `notAfter`'larına kadar listede kalır, yenileri kendi kanallarıyla eklenir); CI gizli değerlerini değiştir.

## Sürüm anahtarı çalınırsa

1. Donanım anahtarı 1 ile yeni `keys.json`: serial bir fazlası, yeni anahtar aynı kanallarla, çalınan kimlik `revoked`'da.
2. Yeni anahtarı CI'a koy, o kanalların akışlarını yeni anahtarla yeniden imzala (`xtask feed resign`).
3. İstemciler bir sonraki denetimde yeni `keys.json`'u alır; çalınan anahtarla imzalanmış her akışı reddeder.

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
