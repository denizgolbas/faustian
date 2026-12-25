# Deneme S2 raporu: GPUI ile ekran okuyucu (zna5th)

Madde: zna5th (üst: 37fmyg). Kod: `crates/s2-a11y`. CI: `.github/workflows/s2-a11y.yml`. Plan: plan/03-ui-stack-deep.md §6 ve S2 tablosu, plan/10-testing.md T-0.8.

## Soru

Sabitlenmiş GPUI (0.3.0) ile yazılmış bir pencerede liste, düğme, metin alanı ve editör satırı üç işletim sisteminin erişilebilirlik ağacına doğru rol ve adla çıkıyor mu? Ekran okuyucunun yaptığı işler (alana yazma, düğmeye basma, imleci taşıma) bu ağaç üzerinden çalışıyor mu? Bu ağaç betikle okunabiliyor mu, yani plan/10'daki B test paketi (erişilebilirlik ağacı) kurulmalı mı?

## Kısa yanıt

**Ağaç tarafı: evet, üç sistemde, iki pürüzle.** Penceredeki 10 öğenin (başlık, liste, 3 liste öğesi, metin alanı, düğme, durum, editör, imleç etiketi) hepsi üç sistemde de işletim sisteminin erişilebilirlik API'sinden betikle, kimliği, beklenen rolü ve tam adıyla okundu. Amaçlandığı gibi çıkmayanlar: başlık (macOS'ta standart dışı `"Heading"` rolü, Windows'ta düz `Text`) ve liste öğeleri (macOS'ta `AXGroup`). Okuyucunun yaptığı işler (alana değer yazma, düğmeye basma, imleci taşıma ve imlecin olduğu satırı okuma; Windows'ta odak verme) bu API üzerinden çalışıyor. Sayılar ve kaynaklar aşağıdaki "Sonuçlar"da.

**Yoklamaların kendisi de denendi.** Uygulama `S2_A11Y_BREAK` ile 10 ayrı bozuk ağaç kurabiliyor (ad yok, rol yanlış, imleç düğüme yazılmıyor…). Her yoklama her bozuklukta en az bir denetimi düşürerek kırmızı oldu: 10/10 Windows, 10/10 Linux (CI), 10/10 macOS süreç içi (yerel).

**Dinleme tarafı: denenmedi.** VoiceOver, Narrator, NVDA ve Orca ile gerçek dinleme yapılmadı; bu ajanın yapamayacağı bir iş. Hiçbir yoklama okuyucunun konuşurken dayandığı olayları (odak değişti, imleç taşındı, canlı bölge) da gözlemiyor; durumu sorarak okuyor. Sahibin ~15 dakikalık denemesi aşağıda.

**T-0.8 kararı: B test paketi kurulsun** (küçük): üç sistemin API'si ücretsiz GitHub koşucularında betikle okunabiliyor, odak gerektirmiyor, bu denemede kararlı geçti ve bozuk ağaçları yakaladı.

## En önemli bulgu: AccessKit GPUI'nin içinde

Plan (03 §6) "GPUI'nin AccessKit desteği yalnız çatallarda var, GPUI'nin kendisinde doğrulanmadı" diyor ve iki yol bırakıyordu: GPUI'nin kancaları ya da `fa-a11y`'nin adaptörleri doğrudan sürmesi. **Sabitlediğimiz gpui 0.3.0'da AccessKit var**:

- Öğelerde `role(..)`, `aria_label`, `aria_value`, `aria_placeholder`, `aria_selected`, `aria_position_in_set`/`aria_size_of_set`, `aria_level`, `accessibility_id(..)` (UIA `AutomationId`, macOS `AXIdentifier`, AT-SPI `AccessibleId`), `on_a11y_action(..)`, `a11y_synthetic_children(..)`. Canlı bölge, devre dışı, salt okunur, zorunlu, meşgul için ayar yok; bunlar `a11y_synthetic_children(|b| b.parent_node()…)` ile verilir (deneme canlı bölgeyi böyle verdi).
- Üç adaptör `gpui_platform`'un içinde: `accesskit_macos` 0.26 (pencerenin içerik görünümünü alt sınıflar), `accesskit_windows` 0.34, `accesskit_unix` 0.22 (X11 ve Wayland). Hepsi MIT/Apache-2.0, `Cargo.lock`'ta zaten vardı; bu iş yeni bağımlılık indirmedi. GPUI adaptörü her pencereye kendisi kurar (yalnız `Application::new_inaccessible` kapatır).
- **Ağaç yalnız bir yardımcı teknoloji bağlıyken kurulur.** Bağlı değilken `Window::is_a11y_active()` yanlış, ağaç yok, `debug_a11y_tree_json()` boş. Etkinleştirmenin tek açık çağrısı test içindir (`VisualTestContext::simulate_accessibility_activation()`, `test-support` özelliği). İstek gelince GPUI pencereyi yeniden çizer ve ağacı karenin sonunda gönderir; etkinken ağaç her karede baştan kurulur.

**Karar önerisi (03 §6 "S2 hangisi olduğuna karar verir"):**

- **Okuyucular için GPUI'nin kancaları kullanılır; `fa-a11y` adaptörleri kendisi sürmez.** GPUI her pencereye kendi adaptörünü zaten kuruyor; ikinci bir adaptör aynı pencerede çakışır. `fa-ui`'nin `A11y` meta verisi doğrudan `role`/`aria_*`/`accessibility_id` çağrılarına çevrilir, `test_id` AccessKit yazar kimliği olur. Planın `SemanticTree::to_accesskit()` fikrinin GPUI'de giriş noktası yok: GPUI rolleri öğe öğe prepaint sırasında alıyor, hazır bir `TreeUpdate` almıyor.
- **Planın "tek ağaç, üç kullanıcı" fikri bu haliyle tutmuyor.** GPUI'nin ağacı yalnız okuyucu bağlıyken var; `faustian ui tree --json` ve test sürücüsü normal bir koşuda onu okuyamaz. İki yol var, seçim ürün maddelerine (fa-ui, fa-a11y, test sürücüsü) bırakılıyor:
  1. **Ayrı, her zaman var olan bir anlam ağacı.** `fa-ui` aynı meta veriden hem GPUI çağrılarını hem de CLI ve sürücü için kendi ağacını üretir. Okuyucu ağacı ile bu ağacın aynı şeyi söylediğini B paketi denetler (bu denemenin yoklamaları tam bunu yapıyor). Maliyeti: iki yerde üretilen ağaç, uyuşmazlık riski (B paketi yakalar).
  2. **GPUI'nin ağacını zorla açık tutmak.** 0.3.0'da bunun test dışı bir yolu yok; GPUI'ye yama ya da üst depoya bir API gerekir. Maliyeti bu denemede ölçüldü (macOS, release, 16 düğüm): tam kare çizimi kapalıyken ortalama 100 / 92 / 89 µs, açıkken 199 / 184 / 196 µs, yani bu küçük pencerede kare başına ~90–100 µs, kabaca iki katı. Ağaç her karede baştan kurulduğu, klonlandığı ve karşılaştırıldığı için büyük görünümlerde düğüm sayısıyla artması beklenir; ölçülmedi.

GPUI'nin uygulamaya bıraktığı işler (bu denemede yazıldı, `src/text.rs`):

1. **Metin alanları ve editör için metin düğümleri.** GPUI bir metin girişini AccessKit'e rolü ve adıyla verir, ama içindeki metni ve imleci vermez. Ekran okuyucunun "geçerli satırı oku", "imleç nerede" sorularını yanıtlayabilmesi için metin `TextRun` çocuklarına bölünür (her satır bir çalıştırma, satır sonu `\n` bir karakter sayılır), her karakterin UTF-8 uzunluğu ve sözcük başları verilir, imleç üst düğümde `TextSelection` olur. `a11y_synthetic_children` ile eklenir.
2. **AccessKit sınırı:** karakter uzunlukları ve sözcük başları `u8`, yani bir çalıştırma en çok 255 karakter. Uzun satırlar `previous_on_line`/`next_on_line` ile bağlanmış birkaç çalıştırmaya bölünür (yazıldı ve test edildi).
3. **Eylemler:** `SetValue` (alana değer yazma), `SetTextSelection` (okuyucunun imleci taşıması) uygulamada karşılanır. `Click` ve `Focus` GPUI'de hazır (`Click` düğümün ortasına yapay bir fare tıklaması; aşağıda sınır 5).
4. **Gizli pencere kare almaz.** Hiç gösterilmeyen bir pencere platformdan kare almaz (görüntü bağlantısı yok); ağaç kare sonunda gönderildiği için okuyucu boş pencere görür. Deneme gizli kipte kareyi kendisi çizer (`Window::draw`). Ürün penceresi görünür olduğundan üründe sorun değil; ama yerel gizli testlerde bu gerekli.

## Ne yapıldı

`crates/s2-a11y`, ikili `faustian-a11y-probe`. Pencere (başlık "Faustian S2 erişilebilirlik"), kökün altında 10 öğe:

| Öğe | AccessKit rolü | Ad | `test_id` |
|---|---|---|---|
| Başlık | Heading (düzey 1) | Ekran okuyucu denemesi | `heading` |
| Liste | List | Ajanlar | `agent-list` |
| Liste öğeleri (3) | ListItem, seçili / sırası / sayısı | Test onarımı, Belge yazımı, Kod incelemesi | `agent-0..2` |
| Metin alanı | TextInput + TextRun çocuğu + imleç | Mesaj (yer tutucu "Mesaj yazın") | `message` |
| Düğme | Button | Gönder | `send` |
| Durum | Label, kibar canlı bölge | "Durum: hazır" / "Gönderildi: …" | `status` |
| Editör | MultilineTextInput + satır başına TextRun + imleç | Editör: main.rs | `editor` |
| İmleç etiketi | Label | "Satır 3, sütun 5: println!(…)" | `caret` |

Klavye: Tab/⇧Tab odak sırası, listede ↑↓, alanda ve editörde ok tuşları, Home/End, silme, Enter (alanda gönderir, editörde satır açar).

Bayraklar: `--hidden` (macOS'ta Accessory uygulama: Dock'ta yok, öne gelmez, pencere gösterilmez; 30 sn sonra kendisi çıkar), `--exit-after-ms N`, `--dump-tree yol.json` (GPUI'nin kendi gördüğü ağacı sürekli yazar), `--self-probe` (macOS, aşağıda), `--measure` (macOS, maliyet ölçümü). Ortam değişkeni `S2_A11Y_BREAK=<ad>`: on bozukluktan birini kurar (aşağıda "Yoklamaların denetimi").

Denetimler üç katmanda:

1. **Süreç içi, GPUI'nin başsız test platformu** (`tests/tree.rs` ve birim testleri, her işletim sisteminde CI'da): roller, adlar, sıra bilgileri; alana yazılan metnin düğüme gelmesi; Enter ile gönderme; editörde ok tuşlarıyla imlecin taşınması ve imlecin düğüme (`TextSelection`) yazılması; Tab sırası; ve editör düğümlerinin `accesskit_consumer` ile okunması. `accesskit_consumer` üç adaptörün de okuyucuya yanıt verirken kullandığı kütüphane; "imleç hangi satırda, o satır ne diyor" sorusunu onun yanıtıyla karşılaştırıyoruz.
2. **İşletim sisteminin API'si, betikle** (T-0.8). Her yoklama 10 öğenin her birini kimliğiyle bulur ve **tam rolünü ve tam adını** bekler (macOS'ta ayrıca `AXSubrole`); sonra okuyucu işlerini yapar ve sonucu geri okur; yazdığı denetim satırı sayısı beklenenden farklıysa da kırmızıdır.
   - Windows: `ci/probe-windows.ps1`, UI Automation (Narrator ve NVDA'nın kullandığı API), Windows PowerShell 5.1'in hazır `UIAutomationClient`'ı. `ValuePattern.SetValue`, `InvokePattern.Invoke`, `TextPattern` ile imleç satırı ve `Select` ile imleci taşıma, `SetFocus`. 14 denetim.
   - Linux: `ci/probe-linux.sh` + `ci/probe-linux.py`, AT-SPI (Orca'nın kullandığı API), Xvfb ve özel bir D-Bus oturumu içinde; erişilebilirlik bayrağı (`org.a11y.Status.IsEnabled`) Orca'nın açılışta yaptığı gibi açılır. Python `gi` + `Atspi`. Gerçek tuşlar xdotool ile yalnız Xvfb ekranına gider (yalnız CI'da). 14 denetim.
   - macOS: iki yol, aşağıda. (a) `ci/probe-macos.swift`: başka bir süreçten AX API'si (`AXUIElementCreateApplication`, VoiceOver'ın kullandığı API); yalnız CI'da (`CI=true`) ve yalnız betiği koşturan süreç zaten Erişilebilirlik iznine sahipse çalışır. (b) `--self-probe`: uygulamanın kendi içinden NSAccessibility. İkisi de 13 denetim.
3. **Gerçek ekran okuyucuyla dinleme:** yapılmadı, yapılamaz (aşağıda "Sahibin denemesi gerekenler").

### Yoklamaların denetimi (bozuk ağaçlar)

Bir yoklamanın yeşil olması, bozuk bir ağaçta kırmızı olacağını göstermez; bağımsız incelemede iki yoklama liste öğelerinin adı silinince ve düğme `PasswordInput` yapılınca yeşil kaldı. Bu yüzden uygulama `S2_A11Y_BREAK` ile şu on bozukluğu kurabiliyor: `list-label` (liste adsız), `list-as-group` (liste `Group`), `item-names` (öğeler adsız), `items-as-group` (öğeler `Group`), `button-role` (düğmenin rolü yok), `button-password` (düğme `PasswordInput`), `status-as-label` (durum metni `aria_value` yerine `aria_label`), `editor-label` (editör adsız), `caret-node` (imleç uygulamada taşınıyor ama düğüme yazılmıyor), `heading-label` (başlık adsız). `ci/mutations.sh` yoklamayı her bozuklukla bir kez koşturur; yoklama sıfırdan farklı çıkmaz **ve** en az bir denetimi düşmüş yazmazsa (çökme sayılmaz) iş kırmızı olur. CI bunu Windows ve Linux'ta her koşuda, macOS'ta macOS işinin koştuğu her seferde yapar. `caret-node` için başsız testte de ayrı bir test var (`caret_node_mutation_is_caught`).

### macOS: iki yol

Başka bir süreçten AX ağacı okumak (VoiceOver'ın yaptığı) Erişilebilirlik iznini ister. Bu makinedeki araçların izni yok (`AXIsProcessTrusted() == false`) ve izin değiştirmek yasak; betik izin istemez, izin yoksa yalnız bunu kaydeder ve CI'da `::warning::` yazar. **GitHub'ın `macos-15` koşucusunda betiği koşturan süreç izinli çıktı (`ax_trusted: true`, koşu 51690588924)**; dışarıdan okuma orada yapıldı ve o başın denetimleriyle 8/8 geçti. O denetimler gevşekti (ad boş olmasın yeterliydi), ama aynı koşunun ham döküm satırları (`ci-macos/ax-external.jsonl`, `ax_node`) 10 öğenin hepsini beklenen rol ve tam adla gösteriyor. Sıkılaştırılmış dışarıdan yoklama (tam rol, alt rol, ad; 13 denetim) henüz koşmadı: macOS işi artık PR'larda koşmuyor (aşağıda), `v3`'e itmede ve elle başlatmada koşacak.

İkinci yol, yerelde de koşabilen süreç içi yoklama: deneme kendi penceresinin içerik görünümünde NSAccessibility yöntemlerini kendisi çağırıyor: `accessibilityChildren`, `accessibilityRole`, `accessibilitySubrole`, `accessibilityTitle`, `accessibilityIdentifier`, `accessibilityValue`, `setAccessibilityValue:`, `accessibilityPerformPress`, `accessibilityInsertionPointLineNumber`, `accessibilityRangeForLine:`, `accessibilityStringForRange:`, `setAccessibilitySelectedTextRange:`. Dışarıdan okumanın sonunda çağrılan nesneler ve yöntemler bunlar; ilk çağrı AccessKit'i gerçekten etkinleştiriyor. Bu makinede yalnız bu yol koşabildi: yeni başta (`d5bbcfc`) 13/13 ve on bozuklukta 10/10 kırmızı (ham: `macos-d5bbcfc/`); önceki başta 5 koşuda 5 (ham: `macos/`).

macOS'ta doğrulanmayanlar: VoiceOver'ın kendisi (dinleme); odak eylemi ve klavyeyle imleç taşıma AX tarafından (yalnız başsız testte); ve her sistemde olduğu gibi okuyucunun dayandığı olaylar.

Bu makinede uygulama gizli kipte koştu; koşu boyunca LaunchServices her 50 ms'de örneklendi: yalnız `UIElement` türü görüldü, hiç `Foreground` (Dock uygulaması) olmadı. Pencere hiç gösterilmedi. CI'daki dışarıdan okumada pencere normal açıldı (koşucuda kimse yok); betik `CI=true` değilse hiç açmaz.

## Sonuçlar

Kaynaklar:
- **Windows ve Linux:** CI koşusu **51705242108** (baş `d5bbcfc`; `windows-2025`, `ubuntu-24.04` işlerinin ikisi de başarılı; denetim, bozukluk ve test satırları `ci-run-51705242108.txt`; ham çıktı `ci-windows/`, `ci-linux/`, bozukluklar `ci-windows/mutations/`, `ci-linux/mutations/`).
- **macOS:** süreç içi yoklama bu makinede, baş `d5bbcfc` (ham `macos-d5bbcfc/`); başka süreçten okuma CI koşusu 51690588924, baş `6b7d296` (ham `ci-macos/`; o başta yoklama gevşekti, öğe satırı döküm satırlarından okundu).

Öğeler (10):

| Öğe | macOS (AX) | Windows (UIA) | Linux (AT-SPI) |
|---|---|---|---|
| Başlık | `Heading` "Ekran okuyucu denemesi" — standart dışı rol | Text "Ekran okuyucu denemesi" — başlık olarak değil | heading ✔ |
| Liste | AXList "Ajanlar" ✔ | List "Ajanlar" ✔ | list "Ajanlar" ✔ |
| Liste öğeleri (3) | AXGroup / AXUnknown, tam adlarıyla — liste öğesi olarak değil | ListItem ×3, tam adlarıyla ✔ | list item ×3, tam adlarıyla ✔ |
| Metin alanı | AXTextField "Mesaj" ✔ | Edit "Mesaj" ✔ | entry "Mesaj" ✔ |
| Düğme | AXButton "Gönder" ✔ | Button "Gönder" ✔ | push button "Gönder" ✔ |
| Durum | AXStaticText "Durum: hazır" ✔ | Text "Durum: hazır" ✔ | label "Durum: hazır" ✔ |
| Editör | AXTextArea "Editör: main.rs" ✔ | Edit "Editör: main.rs" ✔ | entry, multi-line ✔ |
| İmleç etiketi | AXStaticText "Satır 1, sütun 1: …" ✔ | Text "Satır 1, sütun 1: …" ✔ | label "Satır 1, sütun 1: …" ✔ |
| **Okunan / amaçlandığı gibi** | **10 / 6** | **10 / 9** | **10 / 10** |

Okuyucu işleri:

| İş | macOS (süreç içi; dışarıdan 6b7d296'da) | Windows (UIA) | Linux (AT-SPI) |
|---|---|---|---|
| Alana yazma, geri okuma | `AXValue` "merhaba ğüş" ✔ | `ValuePattern.SetValue` "merhaba ğüş" ✔ | gerçek tuşlar (xdotool) "merhaba" ✔ |
| Düğmeye basma → durum metni | `AXPress` ✔ | `InvokePattern.Invoke` ✔ | Action "click" ✔ |
| İmleç satırı (okuyucu taşır) | `AXSelectedTextRange` → satır 2 "println!…", etiket "Satır 3, sütun 5" ✔ | `TextPattern` `Select` → "println!…", etiket "Satır 3, sütun 5" ✔ | `set_caret_offset` → "let ad…", etiket "Satır 2, sütun 3" ✔ |
| İmleç satırı (klavye ile taşınır) | — (yalnız başsız testte) | — (yalnız başsız testte) | ↓↓→→→→ → "println!…", etiket "Satır 3, sütun 5" ✔ |
| Odak eylemi | — | `SetFocus` → GPUI odağı "Belge yazımı" ✔ (işletim sistemi tarafındaki odak yalnız kaydedildi) | — |
| **Denetim satırı (toplam)** | **13/13** | **14/14** | **14/14** |

Başsız GPUI testleri (`cargo test -p s2-a11y`: 8 birim testi, macOS'ta 9; 7 ağaç testi) koşu 51705242108'de Windows ve Linux'ta geçti, macOS'ta bu makinede. Bunlar ayrıca klavyeyle Tab sırasını (liste öğeleri → Mesaj → Gönder → Editör), alana tuşla yazmayı, Enter ile göndermeyi ve ok tuşlarıyla imleci (düğümdeki `TextSelection` dahil) denetliyor; editör düğümleri `accesskit_consumer` ile her imleç konumunda doğru satırı veriyor.

**İlk koşuda bulunan hata** (düzeltildi, kayda değer): durum ve imleç etiketleri Windows'ta adsız çıktı. AccessKit'te `Label` rolünün metni `label`'dan değil `value`'dan okunuyor (`label_comes_from_value`); macOS etiketi başlık olarak gösterdiği için orada görünmüyordu. Ürün için kural: durağan metin `aria_value` ile verilir, `aria_label` ile değil. Bu `fa-ui` lint'ine eklenmeli (bozukluk `status-as-label` bunu yakalıyor).

## Ölçümler

- **Ağacın maliyeti (macOS, release, gizli kip, `--measure`, 3 koşu):** tam kare çizimi AccessKit kapalıyken ortalama 100 / 92 / 89 µs, açıkken 199 / 184 / 196 µs (her koşuda 20 karelik birer örnek). Bu pencerede 16 düğüm var: 11 öğe düğümü (kök + 10) ve 5 metin çalıştırması (alan 1, editör 4 satır). Açıkken GPUI'nin hata ayıklama kopyası (`debug_a11y_tree_json` için ağacın klonu) da bu süreye dahil. Kapalıyken maliyet yok (ağaç kurulmuyor). Büyük bir görünümde (yüzlerce düğüm, uzun editör) ölçülmedi: P1'de UI-1.28 ile ölçülmeli. Ham: `macos/measure-release.jsonl`; bu dosya üç koşunun çıktısından elle birleştirildi (`pid` yerine `run` numarası yazıldı).
- **Etkinleşme:** macOS'ta ilk AX isteğinden sonra tam ağaç bir sonraki karede geliyor; gizli kipte bu ~150 ms'lik çizim döngüsüne bağlı (5 koşuda `a11y_active` olayı açılıştan 577–688 ms sonra, bunun ~400 ms'si yoklamanın bilerek beklemesi).
- **Windows (CI, debug):** ilk kare 207 ms; ilk UIA isteğinden sonra ağaç 19 ms içinde hazır; `a11y_active` açılıştan 364 ms sonra (önceki başlarda 216 / 20 / 374 ve 260 / 22 / 413 ms).
- **Linux (CI, debug, Xvfb):** ilk kare 1282 ms, `a11y_active` 1758 ms (önceki başlarda 6184 / 6558 ve 601 / 995 ms; ilk kare koşucunun soğuk açılışına göre oynuyor, etkinleşme hep ilk kareden ~0,4–0,5 sn sonra).
- **macOS (CI, debug, koşu 51690588924):** dışarıdan okumada ilk AX isteğinden tam ağaca 1047 ms (uygulamanın açılışı dahil); ilk kare 332 ms, `a11y_active` 634 ms.

## Bulgular

1. **Başlık iki sistemde başlık değil.** `accesskit_macos` 0.26 `Role::Heading` için standart bir AX rolü değil `"Heading"` dizgesini veriyor (Chromium `AXHeading` verir); `accesskit_windows` 0.34 başlığı düz `Text` olarak veriyor. VoiceOver'ın başlıklar arasında gezinmesi (VO-⌘-H) büyük olasılıkla çalışmaz. Ürün yapısı başlıklara dayanmamalı; bölgeler adlandırılmalı. Dinlemede denenecek.
2. **macOS'ta liste öğesi `AXGroup`.** `ListItem` → `AXGroup` (Chromium'un `li` için yaptığı gibi). Seçilebilir bir liste için doğru rol aslında `ListBox` / `ListBoxOption` (macOS'ta `AXList` / `AXStaticText`); dinleme denemesinden önce bu rollerle de denenmeli. VoiceOver'ın "seçili" ve "2/3" bilgisini okuyup okumadığı dinlenmeli.
3. **Çok satırlı alanın `AXValue`'su boş.** `accesskit_consumer` çok satırlı alanlar için değeri metinden üretmiyor (büyük belgelerde pahalı olmasın diye). Satır ve aralık sorguları (`AXInsertionPointLineNumber`, `AXStringForRange`) çalışıyor. VoiceOver editörü "boş metin alanı" diye duyurursa uygulama editör düğümüne açıkça değer verebilir (açık değer önceliklidir).
4. **Linux'ta metin yazma eylemi yok.** `accesskit_atspi_common` `EditableText` arayüzünü vermiyor; AT-SPI üzerinden alana metin yazılamaz. Orca kullanıcısı klavyeyle yazar, bu sorun değil; ama Linux'ta ağaç testi alana yazmayı gerçek tuşla (xdotool) yapmak zorunda.
5. **Gizli pencere kare almaz** (yukarıda 4. madde). Yerel gizli testler kareyi kendileri çizmeli.
6. **Canlı bölge (durum etiketi) okunuyor mu bilinmiyor.** Düğüm `live: polite` ile işaretli; bir okuyucunun bunu duyurduğunu ancak dinleyerek görebiliriz.

## Sonraki maddelere taşınacak sınırlar

Bağımsız inceleme (PR #151, "Uşak 78") bunları kaynaktan ve başsız denemeyle buldu; 2 ve 6 vzc23z ve UI-S2.4 için önemli.

1. **Dinleme yapılmadı; olaylar da gözlenmedi.** Hiçbir yoklama odak değişti, imleç taşındı, değer değişti, canlı bölge olaylarını dinlemiyor; durumu soruyor. Okuyucunun konuşup konuşmadığı tam olarak bilinmeyen şey.
2. **Önbellekli görünümler düğümlerini kaybeder.** GPUI bir önbellekli görünümün (`Entity::cached` / `AnyView::cached`) prepaint'ini yeniden kullandığı karede o görünümün bütün alt ağacı erişilebilirlik ağacında yok: düğümler yalnız öğe prepaint'inde ekleniyor, `reuse_prepaint` hiçbirini yeniden oynatmıyor. Başsız denemede gösterildi: önbellekli çocuğu olan bir üst görünüm; ilk karede `["Inner", "Outer 0"]`, yalnız üst bildirilince `["Outer 1"]`. Okuyucu bağlıyken bölmeler önbelleklenmemeli ya da üst depoda düzeltilmeli. (Bu denemenin penceresinde önbellekli görünüm yok; bu yüzden yoklamalar bunu görmedi.)
3. **Ağaç yalnız okuyucu bağlıyken var** (yukarıda "En önemli bulgu"); etkinken bütün ağaç her karede baştan kuruluyor, hata ayıklama dökümü için klonlanıyor ve karşılaştırılıyor. Maliyet yalnız 16 düğümde ölçüldü.
4. **Sanal listeler:** yalnız prepaint edilen öğeler düğüm olur; `list` ve `uniform_list`'in erişilebilirlik kodu yok. Ekran dışı satırlar yok; küme boyu ve sıra uygulamanın işi; hazır `ScrollIntoView` yok.
5. **Hazır `Click` yapay bir fare tıklaması** (düğümün ortasına). Bir web adasının altında kalan ya da kaydırılıp görünmez olmuş bir denetim kendi `on_a11y_action(Click)`'ini vermeli.
6. **Web adasının alt ağacı (UI-S2.4) denenmedi ve macOS'ta risk altında:** adaptör içerik görünümünün `accessibilityChildren`'ını AccessKit düğümleriyle değiştiriyor (`accesskit_macos-0.26.3/src/adapter.rs`), bu yüzden o görünümün altındaki bir WKWebView listelenmeyebilir; GPUI tek ağaç (`TreeId::ROOT`) gönderiyor ve alt ağaç aşısı vermiyor. Kaynaktan okundu, denenmedi.
7. **Metin:** yalnız imleç denendi; seçim aralığı, IME, BMP dışı karakterler denenmedi; editör 4 satır. Uzun dosyalar ve "yalnız görünen satırlar" açık.
8. **Linux yalnız X11 (Xvfb) altında;** Wayland oturumu yok. macOS'ta dışarıdan okuma koşucu görüntüsünün izinli kalmasına bağlı.

## Sahip için bir sayfalık özet

**Ne sorduk:** Faustian v3'ün arayüzü (GPUI) ekran okuyuculara açık mı?

**Ne bulduk:** Temel düzeyde evet. Kullandığımız GPUI sürümünde erişilebilirlik desteği hazır geliyor; planın korktuğu "kendi adaptörümüzü yazmak" gerekmiyor. Deneme penceresinde 10 öğe var (başlık, bir liste ve 3 öğesi, bir metin alanı, bir düğme, bir durum metni, bir editör ve imleç satırı etiketi). İşletim sisteminin ekran okuyucu API'sine betikle soruldu:

| | Okunan öğe | Okunmayan öğe | Okunan ama amaçlandığı gibi değil | Denenmemiş |
|---|---|---|---|---|
| macOS | 10 / 10 | 0 | 4: başlık standart dışı rolle; 3 liste öğesi "grup" olarak | VoiceOver dinlemesi; odak ve klavyeyle imleç (API tarafında) |
| Windows | 10 / 10 | 0 | 1: başlık düz metin olarak | Narrator ve NVDA dinlemesi |
| Linux | 10 / 10 | 0 | 0 | Orca dinlemesi, Wayland oturumu |

"Okunan" = API kimliğiyle bulundu, tam adı ve bir rolü var; "amaçlandığı gibi" = rolü de uygulamanın istediği. Ayrıca üç sistemde de alana yazma, düğmeye basma ve imleci taşıma o API üzerinden çalıştı. Testlerin kendisi de denendi: ağaç bilerek on ayrı şekilde bozulunca her test her seferinde hata verdi.

**Bilinen pürüzler** (dinlerken bakılacak): başlık macOS ve Windows'ta başlık olarak görünmüyor; macOS'ta liste öğeleri "grup"; editörün bütün metni tek değer olarak verilmiyor (satır satır veriliyor). GPUI ağacı yalnız bir ekran okuyucu bağlıyken kuruyor; bu yüzden `faustian ui tree` ve test sürücüsü ya ayrı bir ağaç kullanacak ya da GPUI'ye ağacı açık tutturacak (bu küçük pencerede kare başına ~0,1 ms ek). Bu seçim ürün maddelerinde yapılacak.

**Öneri:**
1. G0 için S2'yi "ağaç tarafı geçti, dinleme bekliyor" say. Sahip üç sistemde aşağıdaki ~15 dakikalık denemeyi yaparsa S2 kapanır (UI-S2.4 hariç; o odak devri maddesini bekliyor).
2. Erişilebilirlik için kendi adaptörümüzü yazmayalım; GPUI'ninkini kullanalım. Metin alanları ve editör için metin düğümlerini biz üretiriz (bu denemede yazıldı).
3. B test paketi (erişilebilirlik ağacı) kurulsun, küçük tutulsun: Windows ve Linux her PR'da; macOS koşucusu geç geldiği için macOS işi PR kapısı değil, `v3`'e itmede ve elle başlatılınca koşar.
4. Q17 çıtası (3.0'da ne kadar derinlik) bu sonuçla değişmez: liste, düğme, alan, editör satırı ve duyurular; uçbirim ve derin editör desteği 3.0 sonrası.

## Sahibin denemesi gerekenler (dinleme, insan işi)

**Deneme penceresini almak:** depoyu `item/zna5th` dalında (birleştikten sonra `v3`) açıp `cargo run -p s2-a11y --release`. Rust sürümü `rust-toolchain.toml`'dan gelir (rustup). macOS'ta Metal araç takımı yoksa `--features runtime-shaders`. Windows'ta Visual Studio Build Tools (C++ iş yükü) gerekir. Linux'ta derleme paketleri `.github/workflows/s2-a11y.yml`'deki "Linux packages" adımında (Orca için ayrıca `orca`). Pencere normal açılır ve 30 sn sınırı yoktur; kapatmak için pencereyi kapatın.

Her sistemde aynı adımlar, toplam ~15 dakika:

1. Pencereye geç, Tab'a bas: "Test onarımı, liste öğesi, seçili, 1/3" benzeri bir şey duyulmalı (liste adı "Ajanlar" ile). Seçili olduğu ve "1/3" söyleniyor mu?
2. ↓ ile ikinci öğeye: "Belge yazımı, 2/3".
3. Tab ile "Mesaj" alanına; "merhaba" yaz: harfler yazarken okunmalı.
4. Tab ile "Gönder" düğmesine, Boşluk/Enter: "Gönderildi: merhaba" kendiliğinden duyurulmalı (canlı bölge).
5. Tab ile "Editör: main.rs": editöre gelince "boş" diye mi duyuruluyor, ilk satırı mı okuyor (Bulgu 3)? ↓ iki kez: her basışta geçerli satır okunmalı ("println!(…)").
6. → ile birkaç karakter: karakterler okunmalı.
7. Başlığa gitme: VoiceOver'da VO-⌘-H, NVDA'da H, Orca'da H. "Ekran okuyucu denemesi, başlık düzey 1" duyuluyor mu (Bulgu 1)?

- **UI-S2.1 (macOS, VoiceOver):** ⌘F5 ile VoiceOver'ı aç, adımlar 1–7.
- **UI-S2.2 (Windows, Narrator ve NVDA):** Ctrl+Win+Enter (Narrator), sonra NVDA (ücretsiz) ile adımlar 1–7.
- **UI-S2.3 (Linux, Orca):** X11 oturumunda Super+Alt+S (Orca), adımlar 1–7; Wayland oturumunda bir kez daha.
- **UI-S2.5 (üç sistem):** yalnız adım 5–6.

**Sonucu yazmak:** her okuyucu için adım başına "duyuldu / duyulmadı / başka bir şey duyuldu (ne)" bir satır; madde dosyasına (`zna5th`) ya da PR #151'e yorum olarak. Örnek:

| Okuyucu | Adım | Sonuç | Duyulan |
|---|---|---|---|
| VoiceOver | 1 | başka | "Test onarımı, grup" (seçili ve 1/3 yok) |

## Kabul ölçütleri

- [x] **Üç işletim sisteminde sonuç yazıldı.** Yukarıdaki tablolar (API tarafı; Windows ve Linux CI'da, macOS süreç içi yerelde ve dışarıdan CI'da); dinlemenin yapılmadığı açıkça yazılı.
- [x] **Sahip için bir sayfalık özet.** Yukarıda; öğe sayılarıyla.
- [x] **T-0.8.** Ağaç betikle okundu (Windows UIA, Linux AT-SPI, macOS AX); yoklamalar bozuk ağaçları yakalıyor. Karar önerisi: B paketi var, küçük. (Son söz sahibin; plan/10 "S2 geçerse" diyor, ağaç tarafı geçti.)
- [ ] **UI-S2.1 (VoiceOver).** AX tarafı geçti; dinleme yapılmadı. Sahip: VoiceOver ile adımlar 1–7.
- [ ] **UI-S2.2 (Narrator, NVDA).** UIA tarafı CI'da geçti; dinleme yapılmadı. Sahip: Narrator ve NVDA ile adımlar 1–7.
- [ ] **UI-S2.3 (Orca).** AT-SPI tarafı CI'da (X11/Xvfb) geçti; dinleme ve Wayland yapılmadı. Sahip: Orca ile adımlar 1–7, X11 ve Wayland.
- [ ] **UI-S2.4.** Başlanmadı: odak devri (h5mf9j) gerekiyor. macOS'ta risk var (sınır 6).
- [ ] **UI-S2.5 (editör satırı).** Üç sistemde API tarafı geçti (imleç satırı okundu, okuyucu imleci taşıyabiliyor; Linux'ta gerçek ok tuşlarıyla da). Dinleme yapılmadı. Sahip: adım 5–6, üç sistemde.
- [ ] **UI-S2.6.** Yoklama CI'da koşuyor (`s2-a11y` iş akışı). Sahibin çıtayı (Q17) kabul etmesi bekleniyor.

## Kalan iş

- UI-S2.4 (adanın alt ağacının bölme grubundan sonra birleşmesi, Tab sırasının adayı da kapsaması) odak devri maddesi h5mf9j'ye bağlı; o başlamadı, bu kutu açık.
- Gerçek ekran okuyucuyla dinleme (yukarıdaki liste).
- Sıkılaştırılmış macOS yoklamaları ve bozukluk denetimi CI'da ilk kez `v3`'e itmede ya da elle başlatmada koşacak. Birleştirme iletisinde `[skip ci]` satırı kalırsa `v3`'teki itme koşusu hiç başlamaz; satır çıkarılmalı.
- macOS koşucusunun AX izni GitHub görüntüsünün bir özelliği; görüntü değişirse dışarıdan okuma kendiliğinden atlanır (betik `ax_trusted: false` ve bir uyarı yazar). Süreç içi yoklama o durumda da koşar.
- Ürün için seçim: ayrı anlam ağacı mı, GPUI ağacını açık tutmak mı ("En önemli bulgu").
- Editör düğümlerinin büyük dosyadaki maliyeti (yalnız görünen satırlar mı, hepsi mi) P1'de UI-1.28 ile ölçülecek.
- Uçbirim (son 200 satır, belge rolü) bu denemenin dışında.
