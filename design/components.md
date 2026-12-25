# Bileşenler: katalog, rol ve test_id kuralı

*0mf43w. Yalnız kural ve katalog; ekranların görünüşünü değiştirmez. Tat kararları sahibindir (Kapı D-G, yz9pm4); iki seçenek (Pano A/B, nötr ya da sıcak koyu yüzey) açıktır ve burada seçilmedi: belirteç kaynağı üç temayı da taşır (`dark`, `light`, `dark-warm`).*

## Kaynaklar ve üretim

| Ne | Nerede | Üretim |
|---|---|---|
| Belirteçler (tek kaynak) | `design/tokens/tokens.json` | `node design/tools/tokens.mjs` → `design/tokens.css` (web adaları, maketler) ve `crates/faustian-tokens/src/generated.rs` (Rust) |
| Bileşen tanımı (tek kaynak) | `design/catalogue/components.json` | aynı komut → `catalogue/components.data.js` (maket) ve Rust'ta `COMPONENTS` tablosu |
| Bileşen çizimi (maket) | `design/app/screens/katalog.js` + `ui.css` | `view.html?screen=katalog&state=<grup>` |
| Denetimler | `tools/check.mjs`, `tools/catalogue.mjs`, `tools/lint-components.mjs` | CI: `design.yml` |

Rust tarafı: `faustian-tokens` crate'i bağımlılıksızdır (GPUI yok). Gelecekteki arayüz crate'i (`fa-ui`, plan/03) ona bağlanır ve tema katmanında `Rgba::to_rgba_u32()` ile GPUI rengine çevirir; hangi temanın açık olduğu `ThemeId::palette()` ile seçilir. `generated.rs` elle düzenlenmez; güncel olup olmadığını CI denetler (tokens.mjs `--check`).

## Altı durum

Her etkileşimli bileşen altı durumda çizilir ve altısı da CI'da denetlenir:

| Durum | Ne demek | Nasıl çizilir ve denetlenir |
|---|---|---|
| varsayılan | dinlenme | |
| üzerinde | işaretçi üstünde (`:hover`) | CDP ile gerçek `:hover` zorlanır; varsayılandan farklı çizilmezse kırmızı |
| basılı | tuşa basılı (`:active`) | `:hover` + `:active`; üzerindekinden farklı çizilmezse kırmızı |
| odakta | klavye odağı (`:focus-visible`) | zorlanmış ve zorlanmamış çekim karşılaştırılır; halka ≥ 3:1 ve çevrenin yarısından fazlası |
| devre dışı | `aria-disabled="true"` (alanda `disabled`) | varsayılandan farklı görünmeli; yazı kontrastından muaf (WCAG), ama görünür kalır |
| hata | eylem ya da değer başarısız | **yalnız renk değil:** hata rengi + ikon + yazı; yazı `aria-describedby` ile bağlı |

**Etkileşimli olmayan bileşenler** (kısayol tuşu, rozet, etiket, durum hapı, avatar, ölçer, şerit, izin kartı) için tanımdaki `na` alanı, çizilmeyen her durumun gerekçesini yazar ("Yalnız gösterir; etkileşim yok", "kartın kendisi hedef değil; hedefler içindeki düğmeler"). Katalogda o hücre "Yok" yazar; gerekçe ekran okuyucuya da gider. Kurallar:

- `interactive: true` bir bileşende `na` olamaz; altı durumun hepsi çizilir.
- `na` gerekçesiz olamaz; `default` `na` olamaz.
- Bir durum hem çizilip hem `na` yazılırsa, ne çizilip ne `na` yazılırsa CI kırmızıdır ("eksik durum").

Hata durumu bileşene göre şöyle çizilir: düğme `.err` (kırmızı çerçeve + ikon); metin alanı ve açılır seçici `.field.err` + `aria-invalid`; bölümlü seçici `.seg.err` + `aria-invalid`; anahtar, onay kutusu, radyo, seçenek kartı, çip `.err`; ray, liste, menü ve sekme öğesinde ikon ve kırmızı yazı; sohbet satırında hata durum satırı.

## Rol ve ad kuralı

1. **Ad görünen metinden gelir** (WCAG 2.5.3, "label in name"). Görünen metni olan denetimde `aria-label` yok; ek bilgi `.sr-only` metinle verilir. Yalnız ikonlu denetim `aria-label` taşır.
2. **Rol bileşenin tanımında yazılıdır** (`role`) ve erişilebilirlik ağacındaki rolle aynı olmalıdır; CI her hücrenin kök öğesini ağaçtan okuyup karşılaştırır. Kalıplar: düğme = `button`; bölümlü seçici = `radiogroup` + `radio`; anahtar = `switch`; onay kutusu = `checkbox`; sekme = `tablist` > `tab`; menü öğesi = `listbox` > `option`; açılır seçici = `button` + `aria-haspopup=listbox` + görünür değer; şerit = `status` (hata: `alert`); ölçer = `meter` + `aria-valuenow`; izin kartı = `group` + ad.
3. **Adı olması gereken bileşenin adı boş olamaz** (`name`: `text`, `aria-label` ya da `label`); CI ağaçtan okur.
4. Kısayol tuşu görsel süstür (`aria-hidden`); eylemin `aria-keyshortcuts`'u olur (KLAVYE.md).
5. Durum yalnız renkle verilmez: ikon + yazı + renk.

### GPUI (AccessKit) tarafı: ekran okuyucu denemesinin bulguları (zna5th)

Kaynak: `spikes/zna5th/RAPOR.md`. Her bileşenin tanımında `gpui.role` (AccessKit rolü) ve `gpui.text` (metnin nereden verildiği) vardır; lint ikisini de zorunlu tutar.

- **Durağan metin `aria_value` ile verilir, `aria_label` ile değil.** AccessKit'te `Label` rolünün metni `label`'dan değil `value`'dan okunuyor; `aria_label` ile verilen durum ve imleç etiketleri Windows'ta adsız çıktı (RAPOR › "İlk koşuda bulunan hata", bozukluk `status-as-label`). Lint: `text`, `status`, `alert` rollü bir bileşenin `gpui.text` değeri `value` olmalı; `label` ise kırmızı. Denetimler (`button`, `switch`…) adını `label`'dan alır.
- **Başlık platform tuhaflığı taşır.** macOS'ta `Heading` standart dışı bir rol dizgesi, Windows'ta düz `Text` çıkar (RAPOR › Bulgular 1). Ürün yapısı başlıklara dayanmaz; bölgeler adlandırılır (`data-region`, F6). Lint: `heading` ya da `listitem` rollü bir bileşen, tanımında `quirk` alanıyla bu bulguya (zna5th) atıf yapmadan kabul edilmez. Şu an katalogda başlık rollü bileşen yok.
- **Liste öğesi macOS'ta `AXGroup` çıkar** (Bulgu 2). Seçilebilir listede `ListBox` + `ListBoxOption` (maketteki `listbox` + `option`) kullanılır; `menu-item` bu yüzden `option`'dır ve tanımı bulguya atıf yapar. Dinleme (VoiceOver, Narrator, NVDA, Orca) yapılmadı; sahibin denemesine kalır.
- Çok satırlı alanın `AXValue`'su boş, canlı bölgenin okunup okunmadığı bilinmiyor, önbellekli görünümler düğümlerini kaybeder (RAPOR › Bulgular, "Sonraki maddelere taşınacak sınırlar"): bunlar `fa-ui` maddelerinin işi; bu katalog etkilemez.

## test_id kuralı

Her bileşenin kalıcı bir **test_id parçası** vardır (`components.json` › `testId`, bileşen `id`'siyle aynı, kebab-case). Her örneğin ve her etkileşimli öğenin `test_id`'si şu biçimdedir:

```
<kapsam>.<bileşen>.<ad>[.<alt>]       örnek: pano.button.open · katalog.toggle.hover · katalog.segmented.default.1
```

- `kapsam`: ekran ya da alan kimliği (katalogda `katalog`); `bileşen`: tanımdaki `testId`; `ad`: kapsam içinde anlamlı ad (katalogda durum adı); `alt`: bileşik denetimin öğeleri (bölümlü seçicinin 1., 2. öğesi; iznin `allow`, `deny` düğmeleri).
- Her parça `[a-z][a-z0-9]*(-[a-z0-9]+)*`; en az üç parça (desen `components.json` › `testIdPattern`).
- Sayfada tektir. Görünen metinden ya da sıra numarasından türetilmez (dil değişince bozulur).
- HTML'de `data-test-id`; GPUI'de AccessKit yazar kimliği (`accessibility_id`, UIA `AutomationId`, macOS `AXIdentifier`, AT-SPI `AccessibleId`: RAPOR › "AccessKit GPUI'nin içinde"). A ve B test paketleri (plan/10) aynı kimliği kullanır.
- Ekranlardaki mevcut denetimlere `test_id` verilmesi bu maddede yapılmadı (aşağıda "Açık"); kural yeni bileşenler ve katalog için geçerlidir, ekranlar için `denetim/ADLAR.md`'deki ad tablosu türetme girdisidir.

### Lint (CI'da kırmızı olan hâller)

`tools/lint-components.mjs` (tanım) ve `tools/catalogue.mjs` (çizilmiş katalog); ikisi `check.mjs` içinde, her sayfada:

| Hata | Nerede |
|---|---|
| bileşenin `testId`'si yok, kebab-case değil, `id`'den farklı | tanım |
| örnek ya da etkileşimli öğe `data-test-id`'siz | katalog |
| `test_id` desene uymuyor ya da sayfada tek değil ya da `katalog.<bileşen>.<durum>`'a eşit değil | katalog |
| rol ya da ad eksik; ağaçtaki rol tanımdakiyle aynı değil | tanım + katalog |
| durağan metin `aria_label` ile veriliyor; başlık ya da liste öğesi tuhaflık atfı olmadan | tanım |
| eksik durum, ayırt edilemeyen durum, ikonsuz/yazısız hata, odak halkası yok | katalog |

`tools/selftest.mjs` bu hatalardan her birinin bilerek yapılmış bir örneğini (planted fault) çalıştırır ve her birinin kırmızı verdiğini sınar; biri yeşil kalırsa CI kırmızıdır.

## Yeni bileşen eklemek

1. `components.json`'a ekle: `id`, `title`, `group`, `role`, `interactive`, `name`, `testId`, `gpui`; etkileşimli değilse çizilmeyen durumlar için `na` gerekçesi.
2. `katalog.js`'e çizici yaz (altı durum; `data-test-id`, `data-force` ve hata için `aria-describedby`); durum CSS'ini `ui.css`'in "BİLEŞEN DURUMLARI" bölümüne yaz, yalnız belirteç değişkenleriyle.
3. `node design/tools/tokens.mjs` (Rust ve veri dosyası), `node design/tools/check.mjs --screen katalog --quick`.
