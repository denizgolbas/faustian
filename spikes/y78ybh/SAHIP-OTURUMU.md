# macOS insan oturumu: IME, pano ve boyutlandırma (yaklaşık 15 dakika)

S1'in macOS satırı için (plan/20-s1-raporu-tr.md, "Sahibin yapacakları"). Ajan bunları yapamıyor: pencereyi öne getiremiyor, gerçek IME kullanamıyor. Adımlar `spikes/y78ybh/RAPOR.md` (Kabul) ve `spikes/esk68f/RAPOR.md`'den. Sonuçlar bu dosyanın sonundaki tabloya yazılır: her satıra **evet / hayır** ve bir cümle.

Gerçek `~/.faustian`'a dokunulmuyor: uygulama, `/tmp` altında yeni bir boş klasörle açılıyor.

## Önceden (makine çalışır, sen beklemezsin; 15 dakikaya dahil değil)

1. **Giriş kaynaklarını ekle.** Sistem Ayarları → Klavye → Metin Girişi → Giriş Kaynakları → Düzenle → "+". Eklenecekler:
   - Türkçe Q
   - Türkçe F
   - Japonca, Romaji
   - Çince, Basitleştirilmiş, Pinyin
   - Korece, 2-Set
2. **Derle.** Terminalde, olduğu gibi kopyala:

```sh
git -C ~/Projects/faustian-v3 fetch origin v3
git -C ~/Projects/faustian-v3 worktree add /tmp/faustian-sahip-v3 origin/v3
cd /tmp/faustian-sahip-v3
cargo build --release --locked -p faustian-app
cargo build --release --locked -p s11-ime --features gpui/test-support --bin faustian-ime-field
```

3. **TextEdit'i aç**, boş bir belge. Bu, karşılaştırma ve pano için yerel kutu.

## Oturum

### 1. Uygulamayı aç (1 dk)

```sh
cd /tmp/faustian-sahip-v3
FAUSTIAN_HOME="$(mktemp -d /tmp/faustian-sahip.XXXX)" target/release/faustian-app
```

- **Bak:** pencere açılıyor.
  - Solda liste var, en üstte "+ Yeni ajan ⌘N".
  - Ortada "Önce giriş yap" yazıyor. Bu normal: geçici klasör senin Claude girişini görmüyor. **Giriş yapma**, bu oturumda gerekmiyor.
  - Henüz sohbet yok, bu yüzden yazma kutusu da yok. Yazma kutusunu 2. adımda ⌘J açar.
- **Dikkat:** oturum boyunca hiçbir iletiyi göndermeyin. Return yalnız okuma açıkken basılır. Kutuyu boşaltmak için ⌘A, sonra Sil.

### 2. IME: iletişim kutusu ve yazma kutusu (7 dk)

İki yer var:
- **İletişim kutusu:** soldaki "+ Yeni ajan" düğmesi (ya da ⌘N) açar. "Görev" altındaki kutuya tıkla ve yaz. Bitince Esc kapatır; kutudaki okuma kapalıyken basılmalı.
- **Yazma kutusu:** ⌘J yeni bir sohbet açar; yazma kutusu sohbetin altında. Bir kez açmak yeter.

Her giriş kaynağında (menü çubuğundan seçilir, ya da ⌃Boşluk), önce iletişim kutusuna, sonra yazma kutusuna aşağıdakini yaz:

| Kaynak | Basılacak | Kutuda olmalı |
|---|---|---|
| Türkçe Q | `İstanbul'da hava çok güzel.` | aynısı |
| Türkçe F | aynı cümle, F düzeninin tuşlarıyla | aynısı |
| Japonca | `kyouhaiitennkidesune.` sonra Boşluk (dönüştür), sonra Return | 今日はいい天気ですね。 (aday farklı olabilir) |
| Pinyin | `nihao` Boşluk `,shijie` Boşluk `.` | 你好，世界。 |
| Korece 2-Set | `dkssudgktpdy.` | 안녕하세요. |

**Neye bakılacak:**
- Metin doğru mu?
- Aday penceresi imlecin yanında mı?
- Okuma yazılırken altı çizili mi?

Sonra, **yalnız yazma kutusunda**, iki deneme daha yap:
- **Japonca Return:** `nihongo` yaz, okuma açıkken Return bas. Beklenen: にほんご kutuda kalır, ileti gitmez.
- **Japonca ve Pinyin Esc:** Japonca'da `nihongo`, Pinyin'de `nihao` yaz, okuma açıkken Esc bas. Beklenen: okuma silinir, kutu boş kalır. Windows'ta bu kırmızı; macOS'ta ne olduğu önemli.

### 3. GPUI alanı (2 dk)

İkinci bir terminalde:

```sh
/tmp/faustian-sahip-v3/target/release/faustian-ime-field
```

Küçük bir pencerede tek bir metin alanı açılır. Japonca ve Pinyin satırlarını yukarıdaki tablodan bir kez yaz.
- **Bak:** metin doğru mu, aday penceresi yerinde mi?
- Bitince terminalde ⌃C ile kapat.

### 4. Pano, yazma kutusunda (3 dk)

1. TextEdit'e `İstanbul'da hava çok güzel.` yaz, seç ve ⌘C. Yazma kutusuna ⌘V. **Bak:** aynı metin geldi mi?
2. Yazma kutusunda ⌘A, ⌘C; TextEdit'e ⌘V. **Bak:** aynı metin geldi mi?
3. Yazma kutusunda ⌘A, ⌘X, sonra ⌘Z. **Bak:** kesilen metin geri geldi mi?
4. Yazma kutusunda sağ tık. **Bak:** Kes, Kopyala, Yapıştır olan bir menü açıldı mı?
5. ⌘⌃⇧4 ile ekranın küçük bir parçasını panoya al; yazma kutusuna ⌘V. **Bak:** kutunun üstünde bir ek (resim) çıktı mı? Çıktıysa ek üstündeki ✕ ile kaldır.

### 5. Boyutlandırma (1 dk)

- Pencerenin sağ alt köşesinden tutup hızlıca büyütüp küçült, birkaç kez.
- **Bak:** sayfanın kenarı pencereyi izliyor mu? Pencereyle sayfa arasında bir an boş ya da renkli bir şerit görünüyor mu?
- İstersen kayıt al: ⌘⇧5 → "Seçili bölümü kaydet". Kayıt dosyasını bu dosyanın yanına koy, yeter.

Bitince uygulamayı ⌘Q ile kapat. Geçici klasörü ve derlemeyi silmek için:

```sh
cd ~ && git -C ~/Projects/faustian-v3 worktree remove --force /tmp/faustian-sahip-v3 && rm -rf /tmp/faustian-sahip.*
```

## Sonuçlar

| # | Ne | Evet / hayır | Bir cümle |
|---|---|---|---|
| 1 | Uygulama açıldı | | |
| 2a | Türkçe Q ve F, iki yerde doğru | | |
| 2b | Japonca, iki yerde doğru; aday penceresi yerinde | | |
| 2c | Pinyin, iki yerde doğru | | |
| 2d | Korece, iki yerde doğru | | |
| 2e | Japonca Return: metin kaldı, ileti gitmedi | | |
| 2f | Japonca Esc: okuma silindi | | |
| 2g | Pinyin Esc: okuma silindi | | |
| 3 | GPUI alanı: Japonca ve Pinyin doğru | | |
| 4a | TextEdit'ten yapıştırma | | |
| 4b | TextEdit'e kopyalama | | |
| 4c | Kes ve geri al | | |
| 4d | Sağ tık menüsü | | |
| 4e | Resim ek olarak geldi | | |
| 5 | Boyutlandırmada şerit ya da gecikme görünmedi | | |
