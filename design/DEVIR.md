# 0mf43w'ye devir: tasarım sisteminin alacakları

*k4asqg ekranları çizerken belirteçleri tek yerde tuttu ve bileşenleri maket katmanında (`ui.css`) topladı. Bu belge, "Tasarım sistemi: belirteçler ve bileşenler" maddesinin (0mf43w) bunlardan neyi devralacağını yazar. k4asqg Rust üretimi, bileşen kataloğu ya da `test_id` kuralı yapmadı; onlar 0mf43w'nin.*

> **0mf43w durumu:** Rust üretimi (`crates/faustian-tokens`), bileşen kataloğu (`app/screens/katalog.js`, `catalogue/components.json`), eksik durum denetimi, test_id lint'i ve kural metni ([components.md](components.md)) yapıldı. §2 tablosundaki "—" hücreleri katalogda çizildi. Yapılmayanlar: yüksek kontrast takımı, `hljs-theme.css`, ekranlara `test_id`, §4'teki ortak bileşen önerilerinin çoğu (katalog yalnız ui.css'teki bileşenleri kapsar).

## 1. Belirteçler

- **Kaynak:** `design/tokens/tokens.json` (plan 03'ün adlandırdığı yol). İçinde: `font`, `type` (boyut/satır), `weight`, `space`, `radius`, `size` (boylar: üst çubuk, ray, bölme başlığı, sekme, denetim, satır, en küçük tıklama hedefi, palet genişliği…), `density.compact`, `motion`, `color.dark`, `color.light`, `color.dark-warm` (`$extends: dark`, varyant B), `contrastPairs`.
- **Üretim:** `design/tools/tokens.mjs` yalnız CSS üretir (`tokens.css`; `--check` ile güncellik). **Alınacak:** aynı kaynaktan `tokens.rs` (GPUI teması) ve `hljs-theme.css`; `$extends` kuralı; yoğunluk ve hareketi azalt kipleri.
- **Kontrast çiftleri:** `contrastPairs` grupları: `text`, `code`, `on-soft` (yumuşak zemin her temel zeminin üstünde), `code-on-diff`, `tint` (ajan rengi kendi %16 tonunda), `on-fill`, `non-text` (≥ 3:1). Hesap `tools/contrast.mjs` + `tools/token-contrast.mjs`. **Alınacak:** bu çiftleri `xtask`'taki `--check`'e taşımak (plan 03: "CI'da `--check` denetler") ya da bu betiği CI'da tutmak.
- **Eksik olan, 0mf43w'nin:** yüksek kontrast takımı (taslağın açık sorusu 5: ayrı tema mı, kip mi), `prefers-contrast` eşlemesi, kullanıcı teması yükleme (m2d5mg: "kullanıcı temaları tek token dosyasından").
- **Yeni anlam belirteci:** `--halt` / `--halt-soft` ("Yarım kaldı", plan/16). Taslakta yoktu.
- **Ölçülen kontrastlar:** `denetim/OZET.md` (en düşük oranlar tablosu).

## 2. Bileşenler (maket katmanı `ui.css`)

Ekranlarda kullanılan sınıflar ve çizilen durumları. Katalog her biri için varsayılan, üzerinde, basılı, odakta, devre dışı ve hata durumlarını ister (0mf43w ölçütü); maketlerde çizilmiş olanlar ✓, katalogda tamamlanacaklar —.

| Bileşen | Sınıf | Rol | Varsayılan | Üzerinde | Basılı | Odak | Devre dışı | Hata |
|---|---|---|---|---|---|---|---|---|
| Düğme (birincil, normal, hayalet, tehlikeli; küçük/büyük) | `.btn` `.primary` `.ghost` `.danger` `.sm` `.lg` | button | ✓ | ✓ (CSS) | — | ✓ (`:focus-visible`) | ✓ (`aria-disabled`) | — |
| İkon düğmesi | `.ibtn` | button (`aria-label` zorunlu) | ✓ | ✓ | `.on` | ✓ | — | — |
| Kısayol tuşu | `.kbd` | süs (`aria-hidden`), düğmede `aria-keyshortcuts` | ✓ | | | | | |
| Rozet (sayaç) | `.badge` `.quiet` | metin | ✓ | | | | | |
| Çip | `.chip` `.on` | metin ya da button (`aria-pressed`) | ✓ | | | | | |
| Etiket | `.tag` `.ember` `.ok` `.err` `.info` `.halt` | metin | ✓ | | | | | |
| Worktree/dal rozeti | `.wt` | metin | ✓ | | | | | |
| Bölümlü seçici | `.seg` | radiogroup + radio | ✓ | | | ✓ | | |
| Metin alanı | `.field` | textbox (görünür `<label>`) | ✓ | | | `.focus` | — | `.err` + `aria-invalid` |
| Açılır seçici | `.field.select` | button `aria-haspopup=listbox` | ✓ | | | ✓ | — | ✓ |
| Anahtar | `.toggle` | switch | ✓ | | | ✓ | — | |
| Onay kutusu, radyo | `.check` `.radio` | checkbox, radio | ✓ (+ `mixed`) | | | ✓ | — | |
| Durum hapı | `.st.run/.wait/.sub/.halt/.limit/.done/.err/.idle` | metin (ikon + yazı) | ✓ | | | | | |
| Durum noktası | `.dot` | süs | ✓ | | | | | |
| Avatar | `.av` `.sm/.lg/.xs` `.run` | süs (ad yanında yazılı) | ✓ | | | | | |
| Ölçer | `.meter` `.ok/.hi/.full` | süs (değer yazıyla yanında) | ✓ | | | | | |
| Ray satırı | `.nav`, `.chatrow`, `.chatrow.child`, `.subs` | button; `aria-current` | ✓ | ✓ | | ✓ | | |
| Bölme | `.pane` `.focused` `.attn` | region (`section` + ad) | ✓ | | | ✓ | | |
| Sekme | `.tab`, `.htab` | tablist/tab | ✓ | | | ✓ | | |
| Sohbet öğeleri | `.m-user` `.m-agent` `.steps/.step` `.mini-diff` `.think` | metin | ✓ | | | | | |
| Yazma kutusu | `.composer` `.focus` `.ro` + `.pick` seçicileri | textbox + button | ✓ | | | ✓ | ✓ (`.ro`, salt okunur) | |
| İzin / soru kartı | `.perm` `.done`, `.opt` | group; seçenekler radio | ✓ | | | ✓ | | |
| Risk etiketi | `.risk.low/.mid/.high` | metin | ✓ | | | | | |
| Kart, liste satırı, tablo, kv | `.card` `.list-row` `.tbl` `.kv` | — | ✓ | ✓ | | ✓ | | |
| Menü, diyalog, tost, şerit | `.menu` `.dialog` `.toast` `.banner.err/.info/.halt/.wait` | menu, dialog (`aria-modal`), status, alert | ✓ | | | ✓ | | |
| Boş / iskelet / hata kutusu | `.empty` `.skel` `.errbox` `.spin` `.progress` | status (`aria-live`), alert | ✓ | | | | | |
| Kod, fark | `.code` `.diffgrid` `.hunk-h` `.cursor-tag` | — | ✓ | | | | | |

Ekran dosyalarının kendi `css` alanında tanımladığı ve ortak katmana alınması önerilen bileşenler: bkz. §4.

## 3. Ad ve rol kuralları (maketlerde uygulandı, check.mjs denetliyor)

- **Ad görünen metinden gelir.** Görünen metni olan denetimde `aria-label` yok (WCAG 2.5.3, "label in name"); ek bilgi `.sr-only` metinle eklenir (ör. "Proje: kumbara", "İzin istiyor, önemli").
- **Yalnız ikonlu denetim** `aria-label` taşır; `title` aynı ad + kısayol.
- **Kısayol:** görünen `.kbd` süstür (`aria-hidden`); düğmede `aria-keyshortcuts`.
- **Kalıplar:** bölümlü seçici = radiogroup/radio; anahtar = switch; açılır seçici = button + `aria-haspopup=listbox` + görünür değer; sekmeler = tablist (yalnız tab çocukları; "+" düğmesi tablist'in dışında); diyalog = `role=dialog` + `aria-modal` + `aria-labelledby`; palet = combobox + listbox; yükleniyor = `role=status` + `.sr-only` açıklama; hata şeridi = `role=alert`.
- **Bölgeler:** `data-region` 1 üst çubuk (`banner`), 2 ray (`navigation`), 3 tuval (`main`); F6 sırası (KLAVYE.md).
- **`test_id`:** maketlerde yok. 0mf43w'nin kuralı (design/components.md, lint) gelince ekranların her denetimi için `test_id` adı, `denetim/ADLAR.md`'deki ad tablosundan türetilebilir.

## 4. Ekranlardan gelen ortak bileşen önerileri

Ekranlar yazılırken ortak katmana alınmadan ekranın kendi `css` alanında kalan ya da bir ekrandan ötekine dışa aktarılan parçalar. Katalogda ortak bileşen olmalı:

| Öneri | Bugün nerede | Not |
|---|---|---|
| Editör ve dosya ağacı (`.ktree`, `.titem`, `.tmark`, `.kcrumb`, `.kau` yazar şeridi, `.hunkbar` parça çubuğu) | `kod.js` (`F.codeView`), terminal de kullanıyor | GPUI'de yerel bileşen |
| Kelime düzeyinde fark (`.wd-add`, `.wd-del`), katlanmış bölge (`.fold`) | `kod.js`, `fark.js` | |
| İnceleme parçası (`F.reviewHunk`) | `inceleme.js` | Gerekçe, Y/N/S, durum |
| Terminal çekmecesi (`.drawer`, `.term`, `.term-ro`) ve kenara yerleşen çekmece | `terminal.js` | Çekmece taşınabilir (sahip kararı) |
| Tuş açıklama satırı (`.rv-keys`) | `inceleme.js` | |
| Bitiş kartı: Yarım kaldı / Limit doldu / Alt işler (`.endcard`) | `odak.js` | plan/16 durumlarının tek bileşeni |
| Palet seçenek satırı (`.opt-row`), combobox + listbox | `komut-paleti.js` | |
| Çerçeve yüzeyi (`F.asImage`, `role=img`) | `onizleme-tarayici.js` | Ajan tarayıcısı ve simülatör kareleri |
| Otomatik seçici: çözülen değer + "otomatik" etiketi + yardım satırında neden (`pickerAuto`) | `yeni-ajan.js` | Seçici ilkesinin ana bileşeni |
| Temaya uyan QR | `eslestirme.js` | Her iki temada açık zemin, koyu modül |
| Sihirbaz çerçevesi (adım listesi + alt çubuk, `F.firstRun`) | `ilk-acilis.js`, `ice-aktarma.js` | |
| Diyalog arkası: `inert` pencere + örtü; diyalog `F.win({overlay})` ile | `yeni-ajan.js`, `komut-paleti.js`, `hesaplar.js` | |
| Karar satırı (`.pn-row`, satır içinde Y/N) ve kuyruk öğesi (`F.queueItem`) | `pano.js`, `bekleyenler.js` | Pano ve Bekleyenler aynı satırı kullanmalı |
| Ölçer yardımcısı `meter(değer, ad)` `role=meter` | `hesaplar.js` | Bugün ölçer süs, değer yanında yazılı |
| Ayar satırı (ad, yardım, CLI karşılığı, denetim, kullanılan değer, varsayılan) | `ayarlar.js` | "Kullanılan değer görünür" kuralı |
| Sekme grubu: kısalan sekmeler ve "+N" taşma düğmesi | `terminal.js`, `onizleme-tarayici.js` | Ortak `.tab` artık kısalıyor (en az 64 px); taşma menüsü katalogda |

Ortak katmana zaten alınanlar (ekranlardan gelen öneriyle): `.banner` uzun metinde ikonun altına düşmüyor; `.seg` öğeleri 24 px (en küçük tıklama hedefi); `.gap-2`; `.list-row[aria-current="page"]`; iç içe temada metin rengi (`[data-theme] { color: var(--tx-1) }`); yazma kutusu çubuğu dar bölmede alt satıra kayar; `bg-sel` (seçili satır) zemini kontrast denetimine girdi.

## 5. Bilinen eksikler

- İkonlar Lucide 1.96.0'dan üretiliyor (`tools/icons.mjs`, eşleme `icons/kaynak.json`, lisans `icons/LICENSE-lucide.txt`). 0mf43w aynı eşlemeyle Rust tarafına (SVG ya da yol verisi) üretebilir; ad listesi `icons/KAYNAK.md`'de.
- Basılı (`:active`) ve hata durumları birçok bileşende maketlerde çizilmedi (tablo §2).
- Yoğunluk "sıkı" yalnız boyları değiştiriyor; ekranlar sıkı kipte görüntülenmedi (canlı: `&density=compact`), yalnız denetlendi.
- Büyük yazıda (%125) 31 bilgi uyarısı var (Mac; sıkılaşan kırpma kuralıyla): Projeler tablosu (başlık sütunu daralıp kayboluyor, PR sütunu), içe aktarma tuş tablosu, Eşleştirme cihaz menüleri, Kod parça çubuğu, birkaç meta satırı: `denetim/OZET.md` › Bilgi. Uygulamada dar genişlik kuralları (sütun gizleme, satır kaydırma) gerekir.
  - **Uygulayan madde için önerilen kabul ölçütü** (`ui.fontSize` kayıtlı bir limit, 9–32): "Yazı %125 büyütüldüğünde hiçbir öğenin metni tamamen kaybolmaz ve hiçbir denetim pencerenin dışına taşmaz; tasarım denetimi bu boyutta da kırpmayı hata sayar." Bugünkü maketlerde bu ölçüt kırılır: Projeler tablosunda dokuz madde başlığı tamamen kayboluyor; Eşleştirme'de dört cihaz menüsü ve İçe aktarma'da bir düğme (toplam beş denetim; İçe aktarma'nın öbür iki düğmesi tuş düzeltmesiyle düz yazıya döndü) pencereden taşıyor. Maket 1440×900 sabit olduğu için burada düzeltilmedi; denetim %125 işlerini şimdilik yalnız uyarı sayıyor.
- Avatar baş harfleri İngilizce görünümde de Türkçe örnek adlardan geliyor ("ÖA"). Örnek veridir; gerçekte baş harfler gerçek adlardan gelir. Ertelendi.
- **Maket için uydurulan adlar; plan/18'de yok, karar verilecek.** Ekranlarda görünürler ama karar değildirler; limit kaydına girmeli ya da değişmelidirler:
  - Limitler tablosu (ekran 19): `islands.chat.budgetMb`, `chat.loadedItems`, `agents.maxConcurrent`, `accounts.handoverAt`, `jobs.maxQueue`, `preview.maxTabs`, `terminal.scrollback`, `agents.maxWriteMb`, `agents.netPerMin`, `notify.maxPerMinute`, `remote.sessionDays`, `voice.maxTier`; Fark ekranının hata durumu: `diff.maxFileMb`. Değerleri ve aralıkları da uydurmadır.
  - Hiçbir plan dosyasında olmayan ayar anahtarları: `ui.lang`, `agents.web`, `agents.screenshots` (`faustian settings set` ile gösterildi).
  - plan/11'de olmayan komutlar (Ayarlar bölümlerinde): `notify dnd`, `notify set`, `phone prewarm`, `docker engine auto`, `ui surface`, `service install`, `audit --since`, `account model`, `project auto-accept`, `settings path`, `settings reset`, `ui contrast`, `ui density`, `ui drawer`, `ui font-size`, `ui motion`, `ui rail`, `voice stt`, `voice tts`; öbür ekranlarda `pair --host` ve `project item add` (plan/11'de `item create`); `update channel beta` (plan/11 kararlı ya da önizleme der).
  - Kayıtlı adlar plan/18'in değeriyle gösterilir: `ui.maxPanes` varsayılan 6, aralık 1–64 (maketteki kullanıcı onu 12 yapmış); `ui.liveIslands` 6, 1–16. Öbür ayarlar plan/11'in `faustian settings set` komutuyla gösterilir. **Öneri, karar değil:** `crash.send`, `updates.check`, `worktree.onClose` plan/18'in limit kaydında durduğu için (plan/18-limitler-tr, kayıt tablosu; CLI `faustian limit set`, plan/18 girişi) ekranlarda `faustian limit set` ile gösterildi; plan/11-cli-deep'in settings komutlarıyla mı yazılacakları sahibin kararıdır (KLAVYE.md › "Plandan ayrılanlar" satır 16).
