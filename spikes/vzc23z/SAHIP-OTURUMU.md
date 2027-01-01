# Ekran okuyucu oturumu: pencerenin kendi ağacı (en çok 10 dakika)

UI-1.28 (vzc23z) için. Pencerenin GPUI'nin çizdiği kısmı artık erişilebilirlik ağacında: üst çubuk (başlık, dal, durum, ayar düğmesi) ve altındaki bantlar. CI bu ağacı sistemin kendi API'siyle okuyor: Linux'ta AT-SPI, Windows'ta UI Automation, macOS'ta süreç içinden NSAccessibility. Ama bir ekran okuyucunun gerçekte ne söylediğini CI duyamıyor. Bu oturum onu duymak için.

Asıl soru: **her satır bir kez mi okunuyor?** macOS'ta bazı satırları hâlâ `mac::announce` da söylüyor (`skeleton::MAC_ANNOUNCES`). Bu satırların ağaçta canlı bölgesi yok. Ama odaklanılan bir düğmeyi VoiceOver zaten kendisi okuyor, `mac::announce` da bir kez daha söylüyor. 3. adımdaki "bir kez / iki kez" cevabı, `mac::announce`'un kaldırılacağı ayrı PR'ın ön koşulu.

Sonuçlar sondaki tabloya yazılır: her satıra **evet / hayır** ve bir cümle. VoiceOver zorunlu. NVDA (Windows) ve Orca (Linux) yalnız o makineler elindeyse; yoksa o satırlara "yok" yaz.

Gerçek `~/.faustian`'a dokunulmuyor: uygulama `/tmp` altında boş bir klasörle açılıyor.

## Önceden (10 dakikaya dahil değil)

Terminalde, olduğu gibi kopyala:

```sh
git -C ~/Projects/faustian-v3 fetch origin v3
git -C ~/Projects/faustian-v3 worktree add /tmp/faustian-sahip-a11y origin/v3
cd /tmp/faustian-sahip-a11y
cargo build --release --locked -p faustian-app
cargo build --release --locked -p faustian-app --example skeleton_probe
```

VoiceOver'ı ⌘F5 açar ve kapatır. VO tuşu ⌃⌥'dir. VO+→ ve VO+← öğeler arasında gezer; VO+⇧↓ bir gruba girer, VO+⇧↑ gruptan çıkar.

## Oturum

### 1. Sınama penceresi: üst çubuk ve bant (3 dk)

```sh
/tmp/faustian-sahip-a11y/target/release/examples/skeleton_probe --exit-after-ms 180000
```

"Faustian a11y skeleton probe" adlı küçük bir pencere açılır. İçinde bir sohbetin üst çubuğu var: "Ödeme", "main", bir durum ve dişli. Altında kırmızı bir bant var: "Hub'a ulaşılamadı." Bant satırı ve durum 4 saniyede bir değişiyor. Pencere 3 dakika sonra kendiliğinden kapanır.

1. Pencereye tıkla, ⌘F5 ile VoiceOver'ı aç. VO+→ ile baştan sona gez. **Dinle:** sırayla "Üst çubuk, araç çubuğu", "Ödeme, başlık", "main", durum ("Bağlanıyor" ya da "Bağlı değil"), "Ayarlar, düğme", bant satırı.
2. Hiçbir şeye basmadan 15 saniye bekle. **Dinle:** bant satırı her değiştiğinde ("Hub'a ulaşılamadı." ↔ "Hub'a yine ulaşılamadı.") bir kez, araya girerek okunuyor mu? Durum değişimi, konuşma bitince nazikçe okunuyor mu (ya da hiç okunmuyor mu)? Aynı satır iki kez okunuyorsa tabloya yaz.

### 2. Uygulama: üst çubuğun durakları (3 dk)

Sınama penceresini ⌘Q ile kapat, sonra:

```sh
cd /tmp/faustian-sahip-a11y
FAUSTIAN_HOME="$(mktemp -d /tmp/faustian-sahip.XXXX)" target/release/faustian-app
```

"Önce giriş yap" yazısı normal. **Giriş yapma.**

1. VoiceOver açıkken VO+→ ile pencerenin üstünü gez. **Dinle:** "Üst çubuk", "Faustian, başlık", "Ayarlar, düğme" geliyor mu? Sonra kabuk sayfası (liste ve orta alan) geliyor mu? Sayfa üst çubuğun içinde değil, yanında okunur; bu beklenen davranış.
2. VoiceOver'ın imleci "Ayarlar" üstündeyken VO+Boşluk. **Bak:** ayarlar açılıyor mu? Esc ile kapat.

### 3. Tek mi, çift mi okunuyor? (2 dk) — asıl soru

1. F6 bas, klavye üst çubuğa geçsin. Sonra Tab ile durakları gez: başlık, ardından "Ayarlar". **Dinle:** her durakta adı **bir kez** mi söyleniyor, yoksa iki kez mi ("Ayarlar, düğme … Ayarlar düğme")? İlk F6'da başlığı pencere söyler; bu sayılmaz.
2. Sonucu tabloda 3a'ya tam olarak yaz: "bir kez" ya da "iki kez". İki kezse hangisinin önce geldiğini de yaz.

Bitince VoiceOver'ı ⌘F5 ile kapat, uygulamayı ⌘Q ile kapat.

### 4. NVDA ya da Orca (varsa, 2 dk)

- **Windows, NVDA:** `cargo build --release --locked -p faustian-app --example skeleton_probe`, sonra `target\release\examples\skeleton_probe.exe --exit-after-ms 180000`. NVDA+F7 öğe listesini açar; Tab ile pencerede gez. **Dinle:** "Üst çubuk araç çubuğu", "Ayarlar düğme". 15 saniye bekle: bant satırı her değiştiğinde bir kez okunuyor mu?
- **Linux, Orca:** aynı derleme, `target/release/examples/skeleton_probe --exit-after-ms 180000`. Orca'yı Super+Alt+S açar. Aynı iki soru. Orca canlı bölgeyi "duyuru" olarak alır; bant satırı kesip araya girmeli.

Temizlik:

```sh
cd ~ && git -C ~/Projects/faustian-v3 worktree remove --force /tmp/faustian-sahip-a11y && rm -rf /tmp/faustian-sahip.*
```

## Sonuçlar

| # | Ne | Evet / hayır | Bir cümle |
|---|---|---|---|
| 1a | VO: sınama penceresinde üst çubuk, başlık, dal, durum, Ayarlar ve bant sırayla okundu | | |
| 1b | VO: bant satırı her değişimde bir kez, araya girerek okundu | | |
| 1c | VO: durum değişimi nazikçe okundu (ya da hiç; hangisi?) | | |
| 2a | VO: uygulamada üst çubuk, başlık ve Ayarlar okundu; sayfa yanında | | |
| 2b | VO: VO+Boşluk ile Ayarlar açıldı | | |
| 3a | VO: Tab ile gelen duraklar **bir kez / iki kez** okundu | | |
| 4a | NVDA: Ayarlar ve bant okundu; bant değişimi bir kez | | |
| 4b | Orca: Ayarlar ve bant okundu; bant değişimi bir kez | | |
