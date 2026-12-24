# Güncelleme anahtarı töreni (REL-1.4)

Kaynak: `plan/08-platforms-release-deep.md` §3.5 (D6). Bu belge töreni anlatır. **Tören henüz yapılmadı.** Yapacak olan sahiptir; hiçbir ajan gerçek kök ya da sürüm anahtarı üretmez, istemez, görmez.

Durum: **yazıldı · yapılmadı.** Yapıldığında en alttaki kayıt doldurulur ve madde 6z0rqg'deki "done once" kutusu işaretlenir.

## Neden iki düzey

```
kök anahtar (Ed25519, çevrimdışı, yalnız sahip)
   └─ imzalar: keys.json {v:1, serial, generated, keys:[{id, ed25519, notAfter}], revoked, sig}
        └─ sürüm anahtarı "rel-2027" (çevrimiçi, CI ortamı "feed")
             └─ imzalar: feed/v1/<kanal>.json, SHA256SUMS.minisig, install.sh bildirimi
```

- Uygulamanın içinde **yalnız kökün açık anahtarı** vardır (`faustian_update::client::Client::roots`).
- Sürüm anahtarı her yıl değişir. Çalınırsa kök, onu `revoked` listesine koyan yeni bir `keys.json` imzalar; istemciler o anahtarın imzaladığı akışı reddeder (`crates/faustian-update/tests/chain.rs`, `revoked_key_is_refused`).
- Kök anahtar CI'a hiç girmez. Kaybolursa yedekten döner; yedek de yoksa uygulamaya yeni bir kök gömülüp herkes elle güncellenmek zorunda kalır. Bu yüzden yedek şarttır.
- İstemci `serial`'ı hatırlar; eski bir `keys.json` (iptalden öncesi) yeniden sunulursa reddeder.

## Gerekenler

- İnternete hiç bağlanmamış ya da tören süresince ağı kapalı bir bilgisayar (sahibin eski bir dizüstüsü yeter). Disk şifreli.
- Bu depodan derlenmiş `xtask` (`cargo build --release -p xtask`); derleme ağ açıkken, tören ağ kapalıyken.
- İki USB bellek (biri kasada, biri başka bir yerde) ve kâğıt yedek için yazıcı ya da el yazısı.
- Ücretli bir şey gerekmez. Donanım anahtarı (YubiKey vb.) şart değildir; varsa kök oraya konabilir, bu belge o yolu ayrıca anlatmaz.

## Adımlar

> Komutlardaki `<…>` yerleri törende doldurulur. Anahtar dosyaları **depoya, sohbete, CI kayıtlarına ya da bulut klasörüne asla konmaz.**

1. **Ağı kes.** Wi-Fi kapalı, kablo çıkık.
2. **Kök anahtarı üret.**

   ```sh
   xtask feed keygen --ceremony --id root-1 --out <USB-1>/root-1.key
   ```

   `--ceremony` yalnız bu tören içindir; kimlikte `test` geçerse reddeder, var olan dosyanın üzerine yazmaz. (Testler ve CI yalnız `--test` kullanır.) Komutun bastığı açık anahtarı (base64, 44 karakter) bir kâğıda ve bir metin dosyasına yaz.
3. **Kök yedeği.** Dosyayı ikinci USB belleğe kopyala. Dosyadaki `ed25519` değerini (gizli tohum, base64) kâğıda da yaz, iki kez okuyup karşılaştır. Biri kasaya, biri başka bir yere.
4. **Sürüm anahtarını üret.** `xtask feed keygen --ceremony --id rel-2027 --out <USB-1>/rel-2027.key`. Açık anahtarını yaz.
5. **`keys.json`'u imzala.**

   ```sh
   xtask feed keys --out keys.json --root <kök dosyası> --serial 1 \
       --add rel-2027=<sürüm açık anahtarı>@2028-06-30
   ```

   Komut, yazdığı dosyayı bir istemci gibi doğrular; hata verirse dur.
6. **Kökü kapat.** Kök dosyasını çevrimdışı makineden sil (yedekler kalır). Kök bir daha yalnız yıllık döndürmede ya da bir iptal için çıkar.
7. **Sürüm anahtarını CI'a koy.** Ağ açılınca: GitHub'da `feed` ortamı, zorunlu gözden geçiren sahip; sürüm anahtarı dosyasının içeriği o ortamın gizli değeri. Dosyayı sonra makineden sil.
8. **Açık anahtarları yayımla.** Kökün açık anahtarı uygulamaya gömülür (bir PR; değer gizli değildir). `keys.json` akış sunucusuna (`<pages>/v3/keys.json`) konur.
9. **Dene.** Test kanalına bir akış imzala ve doğrula:

   ```sh
   xtask feed new --feed /tmp/t.json --channel nightly --key <sürüm dosyası, CI'da>
   xtask feed verify --feed /tmp/t.json --keys keys.json --root root-1:<kök açık anahtarı>
   ```

## Yıllık döndürme

Her yıl Haziran'da: yeni `rel-<yıl>` üret, kökü yedekten çıkar, `--serial` bir artırılmış `keys.json` imzala (eski anahtar `notAfter`'ına kadar listede kalır, yeni anahtar eklenir), CI gizli değerini değiştir, kökü yeniden kaldır.

## Sürüm anahtarı çalınırsa

1. Kökü yedekten çıkar.
2. `xtask feed keys --serial <bir fazlası> --add <yeni anahtar> --revoke <çalınan kimlik>` ile yeni `keys.json`.
3. Yeni sürüm anahtarını CI'a koy, bütün kanalların akışlarını yeni anahtarla yeniden imzala (`xtask feed rollout` gibi herhangi bir düzenleme yeniden imzalar).
4. İstemciler bir sonraki denetimde yeni `keys.json`'u alır; çalınan anahtarla imzalanmış her akışı reddeder.

## Kayıt (tören yapılınca doldurulur)

| Alan | Değer |
|---|---|
| Tarih | — |
| Yapan | — |
| Kök kimliği ve açık anahtarı | — |
| Sürüm anahtarı kimliği, açık anahtarı, `notAfter` | — |
| `keys.json` serial | — |
| Yedeklerin yeri (yalnız "kasa", "ikinci yer" gibi) | — |
