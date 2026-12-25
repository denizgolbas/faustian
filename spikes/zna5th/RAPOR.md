# Deneme S2 raporu: GPUI ile ekran okuyucu (zna5th)

Madde: zna5th (üst: 37fmyg). Kod: `crates/s2-a11y`. CI: `.github/workflows/s2-a11y.yml`. Plan: plan/03-ui-stack-deep.md §6 ve S2 tablosu, plan/10-testing.md T-0.8.

## Soru

Sabitlenmiş GPUI (0.3.0) ile yazılmış bir pencerede liste, düğme, metin alanı ve editör satırı üç işletim sisteminin erişilebilirlik ağacına doğru rol ve adla çıkıyor mu? Ekran okuyucunun yaptığı işler (alana yazma, düğmeye basma, imleci taşıma) bu ağaç üzerinden çalışıyor mu? Bu ağaç betikle okunabiliyor mu, yani plan/10'daki B test paketi (erişilebilirlik ağacı) kurulmalı mı?

## Kısa yanıt

**Ağaç tarafı: evet, üç sistemde.** GPUI 0.3.0'ın kendi içindeki AccessKit ile liste, düğme, metin alanı ve editör, rolleri ve adlarıyla işletim sisteminin erişilebilirlik API'sine çıkıyor; okuyucunun yaptığı işler (alana değer yazma, düğmeye basma, odak verme, imleci taşıma, imlecin olduğu satırı okuma) bu API üzerinden çalışıyor. Betikle okundu, hepsi GitHub'ın ücretsiz koşucularında: Windows'ta UI Automation (9/9 denetim), Linux'ta AT-SPI (10/10), macOS'ta başka bir süreçten AX API'si (VoiceOver'ın yolu, 8/8) ve süreç içinden NSAccessibility (8/8).

**Dinleme tarafı: denenmedi.** VoiceOver, Narrator, NVDA ve Orca ile gerçek dinleme yapılmadı; bu ajanın yapamayacağı bir iş. Sahibin ~10 dakikalık denemesi aşağıda.

**T-0.8 kararı: B test paketi kurulsun** (küçük, 10–15 denetim): üç sistemin API'si ücretsiz GitHub koşucularında betikle okunabiliyor, odak gerektirmiyor, bu denemede kararlı geçti.

## En önemli bulgu: AccessKit GPUI'nin içinde

Plan (03 §6) "GPUI'nin AccessKit desteği yalnız çatallarda var, GPUI'nin kendisinde doğrulanmadı" diyor ve iki yol bırakıyordu: GPUI'nin kancaları ya da `fa-a11y`'nin adaptörleri doğrudan sürmesi. **Sabitlediğimiz gpui 0.3.0'da AccessKit var**:

- Öğelerde `role(..)`, `aria_label`, `aria_value`, `aria_placeholder`, `aria_selected`, `aria_position_in_set`/`aria_size_of_set`, `aria_level`, `accessibility_id(..)` (UIA `AutomationId`, macOS `AXIdentifier`, AT-SPI `AccessibleId`), `on_a11y_action(..)`, `a11y_synthetic_children(..)`.
- Üç adaptör `gpui_platform`'un içinde: `accesskit_macos` 0.26 (pencerenin içerik görünümünü alt sınıflar), `accesskit_windows` 0.34, `accesskit_unix` 0.22 (X11 ve Wayland). Hepsi MIT/Apache-2.0, `Cargo.lock`'ta zaten vardı; bu iş yeni bağımlılık indirmedi.
- Ağaç tembel kurulur: bir yardımcı teknoloji istemedikçe hiç kurulmaz. İstek gelince GPUI pencereyi yeniden çizer ve ağacı karenin sonunda gönderir.
- Test için: `VisualTestContext::simulate_accessibility_activation()` ve `Window::debug_a11y_tree_json()`.

**Karar önerisi (03 §6 "S2 hangisi olduğuna karar verir"):** GPUI'nin kancaları kullanılır. `fa-a11y` kendi adaptörünü sürmez; `fa-ui`'nin `A11y` meta verisi doğrudan `role`/`aria_*`/`accessibility_id` çağrılarına çevrilir ve `test_id` AccessKit yazar kimliği olur. Planın "tek ağaç, üç kullanıcı" fikri korunur: ekran okuyucu, `faustian ui tree --json` ve test sürücüsü aynı ağacı okur.

GPUI'nin uygulamaya bıraktığı işler (bu denemede yazıldı, `src/text.rs`):

1. **Metin alanları ve editör için metin düğümleri.** GPUI bir metin girişini AccessKit'e rolü ve adıyla verir, ama içindeki metni ve imleci vermez. Ekran okuyucunun "geçerli satırı oku", "imleç nerede" sorularını yanıtlayabilmesi için metin `TextRun` çocuklarına bölünür (her satır bir çalıştırma, satır sonu `\n` bir karakter sayılır), her karakterin UTF-8 uzunluğu ve sözcük başları verilir, imleç üst düğümde `TextSelection` olur. `a11y_synthetic_children` ile eklenir.
2. **AccessKit sınırı:** karakter uzunlukları ve sözcük başları `u8`, yani bir çalıştırma en çok 255 karakter. Uzun satırlar `previous_on_line`/`next_on_line` ile bağlanmış birkaç çalıştırmaya bölünür (yazıldı ve test edildi).
3. **Eylemler:** `SetValue` (alana değer yazma), `SetTextSelection` (okuyucunun imleci taşıması) uygulamada karşılanır. `Click` ve `Focus` GPUI'de hazır.
4. **Gizli pencere kare almaz.** Hiç gösterilmeyen bir pencere platformdan kare almaz (görüntü bağlantısı yok); ağaç kare sonunda gönderildiği için okuyucu boş pencere görür. Deneme gizli kipte kareyi kendisi çizer (`Window::draw`). Ürün penceresi görünür olduğundan üründe sorun değil; ama yerel gizli testlerde bu gerekli.

## Ne yapıldı

`crates/s2-a11y`, ikili `faustian-a11y-probe`. Pencere (başlık "Faustian S2 erişilebilirlik"):

| Denetim | AccessKit rolü | Ad | `test_id` |
|---|---|---|---|
| Başlık | Heading (düzey 1) | Ekran okuyucu denemesi | — |
| Liste | List | Ajanlar | `agent-list` |
| Liste öğeleri (3) | ListItem, seçili / sırası / sayısı | Test onarımı, Belge yazımı, Kod incelemesi | `agent-0..2` |
| Metin alanı | TextInput + TextRun çocuğu + imleç | Mesaj (yer tutucu "Mesaj yazın") | `message` |
| Düğme | Button | Gönder | `send` |
| Durum | Label, kibar canlı bölge | "Durum: hazır" / "Gönderildi: …" | `status` |
| Editör | MultilineTextInput + satır başına TextRun + imleç | Editör: main.rs | `editor` |
| İmleç etiketi | Label | "Satır 3, sütun 5: println!(…)" | `caret` |

Klavye: Tab/⇧Tab odak sırası, listede ↑↓, alanda ve editörde ok tuşları, Home/End, silme, Enter (alanda gönderir, editörde satır açar).

Bayraklar: `--hidden` (macOS'ta Accessory uygulama: Dock'ta yok, öne gelmez, pencere gösterilmez; 30 sn sonra kendisi çıkar), `--exit-after-ms N`, `--dump-tree yol.json` (GPUI'nin kendi gördüğü ağacı sürekli yazar), `--self-probe` (macOS, aşağıda), `--measure` (macOS, maliyet ölçümü).

Denetimler üç katmanda:

1. **Süreç içi, GPUI'nin başsız test platformu** (`tests/tree.rs`, her işletim sisteminde CI'da): roller, adlar, sıra bilgileri; alana yazılan metnin düğüme gelmesi; Enter ile gönderme; editörde ok tuşlarıyla imlecin taşınması; Tab sırası; ve editör düğümlerinin `accesskit_consumer` ile okunması. `accesskit_consumer` üç adaptörün de okuyucuya yanıt verirken kullandığı kütüphane; "imleç hangi satırda, o satır ne diyor" sorusunu onun yanıtıyla karşılaştırıyoruz.
2. **İşletim sisteminin API'si, betikle** (T-0.8):
   - Windows: `ci/probe-windows.ps1`, UI Automation (Narrator ve NVDA'nın kullandığı API), Windows PowerShell 5.1'in hazır `UIAutomationClient`'ı. Ağacı dolaşır, `AutomationId` ile bulur; `ValuePattern.SetValue`, `InvokePattern.Invoke`, `TextPattern` ile imleç satırı ve `Select` ile imleci taşıma, `SetFocus`.
   - Linux: `ci/probe-linux.sh` + `ci/probe-linux.py`, AT-SPI (Orca'nın kullandığı API), Xvfb ve özel bir D-Bus oturumu içinde; erişilebilirlik bayrağı (`org.a11y.Status.IsEnabled`) Orca'nın açılışta yaptığı gibi açılır. Python `gi` + `Atspi`. Gerçek tuşlar xdotool ile yalnız Xvfb ekranına gider (yalnız CI'da).
   - macOS: iki yol, aşağıda. (a) `ci/probe-macos.swift`: başka bir süreçten AX API'si (`AXUIElementCreateApplication`, VoiceOver'ın kullandığı API); yalnız betiği koşturan süreç zaten Erişilebilirlik iznine sahipse çalışır. (b) `--self-probe`: uygulamanın kendi içinden NSAccessibility.
3. **Gerçek ekran okuyucuyla dinleme:** yapılmadı, yapılamaz (aşağıda "Sahibin denemesi gerekenler").

### macOS: iki yol

Başka bir süreçten AX ağacı okumak (VoiceOver'ın yaptığı) Erişilebilirlik iznini ister. Bu makinedeki araçların izni yok (`AXIsProcessTrusted() == false`) ve izin değiştirmek yasak; betik izin istemez, izin yoksa yalnız bunu kaydeder. **GitHub'ın `macos-15` koşucusunda betiği koşturan süreç izinli çıktı (`ax_trusted: true`)**, bu yüzden dışarıdan okuma orada yapıldı ve 8/8 geçti. (Koordinatörün notunda macOS koşucusu gelmiyordu; bu koşuda ~1 saat kuyruktan sonra geldi.)

İkinci yol, yerelde de koşabilen süreç içi yoklama: deneme kendi penceresinin içerik görünümünde NSAccessibility yöntemlerini kendisi çağırıyor: `accessibilityChildren`, `accessibilityRole`, `accessibilityTitle`, `accessibilityIdentifier`, `accessibilityValue`, `setAccessibilityValue:`, `accessibilityPerformPress`, `accessibilityInsertionPointLineNumber`, `accessibilityRangeForLine:`, `accessibilityStringForRange:`, `setAccessibilitySelectedTextRange:`. Dışarıdan okumanın sonunda çağrılan nesneler ve yöntemler bunlar; ilk çağrı AccessKit'i gerçekten etkinleştiriyor. Bu makinede yalnız bu yol koşabildi (5 koşuda 5).

macOS'ta doğrulanmayan tek şey VoiceOver'ın kendisi (dinleme).

Bu makinede uygulama gizli kipte koştu; koşu boyunca LaunchServices her 50 ms'de örneklendi: yalnız `UIElement` türü görüldü, hiç `Foreground` (Dock uygulaması) olmadı. Pencere hiç gösterilmedi. CI'daki dışarıdan okumada pencere normal açıldı (koşucuda kimse yok).

## Sonuçlar

Kaynak: CI koşusu **51690588924** (baş `6b7d296`; `windows-2025`, `ubuntu-24.04`, `macos-15` işlerinin üçü de başarılı; ham çıktı `ci-windows/`, `ci-linux/`, `ci-macos/`). Windows ve Linux bir önceki baş `d2660db`'de de (koşu 51684629925) aynı sonucu verdi. macOS süreç içi yoklama ayrıca bu makinede 5 koşu (debug, gizli kip; ham çıktı `macos/`).

| Denetim | macOS (AX API, başka süreçten, CI) | Windows (UIA, CI) | Linux (AT-SPI, Xvfb, CI) |
|---|---|---|---|
| Liste rolü + adı | AXList "Ajanlar" ✔ | List "Ajanlar" ✔ | list "Ajanlar" ✔ |
| Liste öğeleri (3) | AXGroup ×3, adlarıyla ✔ | ListItem ×3 ✔ | list item ×3 ✔ |
| Düğme | AXButton "Gönder" ✔ | Button "Gönder" ✔ | push button "Gönder" ✔ |
| Metin alanı | AXTextField "Mesaj" ✔ | Edit "Mesaj" ✔ | entry "Mesaj" ✔ |
| Editör | AXTextArea "Editör: main.rs" ✔ | Edit "Editör: main.rs" ✔ | entry, multi-line durumu ✔ |
| Alana yazma, geri okuma | `AXValue` yazıldı, "merhaba ğüş" geri okundu ✔ | `ValuePattern.SetValue` "merhaba ğüş" ✔ | gerçek tuşlar (xdotool) "merhaba" ✔ |
| Düğmeye basma → durum metni | `AXPress` ✔ | `InvokePattern.Invoke` ✔ | Action "click" ✔ |
| İmleç satırı (okuyucu taşır) | `AXSelectedTextRange` yazıldı → `AXInsertionPointLineNumber` 2, `AXStringForRange` "println!…" ✔ | `TextPattern` `Select` → satır "println!…" ✔ | `set_caret_offset` → "let ad…" ✔ |
| İmleç satırı (klavye ile taşınır) | — (yalnız başsız testte) | — (yalnız başsız testte) | ↓↓→→→→ → "println!…", etiket "Satır 3, sütun 5" ✔ |
| Odak eylemi | — | `SetFocus` → GPUI odağı "Belge yazımı" ✔ | — |
| Toplam | **8/8** (süreç içi yoklama da 8/8: CI'da 1, yerelde 5 koşu) | **9/9** | **10/10** |

Başsız GPUI testleri (`cargo test -p s2-a11y`, 13 test) üç sistemde CI'da geçti (s2-a11y ve crates iş akışları). Bunlar ayrıca klavyeyle Tab sırasını (liste öğeleri → Mesaj → Gönder → Editör), alana tuşla yazmayı, Enter ile göndermeyi ve ok tuşlarıyla imleci denetliyor; editör düğümleri `accesskit_consumer` ile her imleç konumunda doğru satırı veriyor.

**İlk koşuda bulunan hata** (düzeltildi, kayda değer): durum ve imleç etiketleri Windows'ta adsız çıktı. AccessKit'te `Label` rolünün metni `label`'dan değil `value`'dan okunuyor (`label_comes_from_value`); macOS etiketi başlık olarak gösterdiği için orada görünmüyordu. Ürün için kural: durağan metin `aria_value` ile verilir, `aria_label` ile değil. Bu `fa-ui` lint'ine eklenmeli.

## Ölçümler

- **Ağacın maliyeti (macOS, release, gizli kip, `--measure`, 3 koşu):** tam kare çizimi AccessKit kapalıyken ortalama 100 / 92 / 89 µs, açıkken 199 / 184 / 196 µs (her biri 20 kare). Bu pencerede 11 düğüm + 6 metin çalıştırması var; açıkken GPUI'nin hata ayıklama kopyası (`debug_a11y_tree_json` için ağacın klonu) da bu süreye dahil. Kapalıyken maliyet yok (ağaç kurulmuyor). Büyük bir görünümde (yüzlerce düğüm, uzun editör) ölçülmedi: P1'de UI-1.28 ile ölçülmeli. Ham: `macos/measure-release.jsonl`.
- **Etkinleşme:** macOS'ta ilk AX isteğinden sonra tam ağaç bir sonraki karede geliyor; gizli kipte bu ~150 ms'lik çizim döngüsüne bağlı (5 koşuda `a11y_active` olayı açılıştan 577–688 ms sonra, bunun ~400 ms'si yoklamanın bilerek beklemesi).
- **Windows (CI, debug):** ilk kare 216 ms; ilk UIA isteğinden sonra ağaç 20 ms içinde hazır; `a11y_active` açılıştan 374 ms sonra (önceki başta 260 / 22 / 413 ms).
- **Linux (CI, debug, Xvfb):** ilk kare 6184 ms, `a11y_active` 6558 ms (önceki başta 601 / 995 ms; fark koşucunun soğuk açılışı, ağaçla ilgisi yok: etkinleşme iki koşuda da ilk kareden ~0,4 sn sonra).
- **macOS (CI, debug):** dışarıdan okumada ilk AX isteğinden tam ağaca 1047 ms (uygulamanın açılışı dahil); ilk kare 332 ms, `a11y_active` 634 ms.

## Bulgular

1. **macOS'ta başlık rolü `"Heading"`.** `accesskit_macos` 0.26 `Role::Heading` için standart bir AX rolü değil `"Heading"` dizgesini veriyor (Chromium `AXHeading` verir). VoiceOver'ın başlığı "başlık" olarak okuyup okumadığı ve başlıklar arasında gezinmenin (VO-⌘-H) çalışıp çalışmadığı dinlenerek denenmeli.
2. **macOS'ta liste öğesi `AXGroup`.** `ListItem` → `AXGroup` (Chromium'un `li` için yaptığı gibi). VoiceOver muhtemelen "Test onarımı, grup" der; "1/3" sırası okunuyor mu dinlenmeli.
3. **Çok satırlı alanın `AXValue`'su boş.** `accesskit_consumer` çok satırlı alanlar için değeri metinden üretmiyor (büyük belgelerde pahalı olmasın diye). Satır ve aralık sorguları (`AXInsertionPointLineNumber`, `AXStringForRange`) çalışıyor; VoiceOver'ın editörü "boş metin alanı" diye duyurup duyurmadığı dinlenmeli. Gerekirse editör düğümüne değer olarak görünen satırlar verilir.
4. **Linux'ta metin yazma eylemi yok.** `accesskit_atspi_common` `EditableText` arayüzünü vermiyor; AT-SPI üzerinden alana metin yazılamaz. Orca kullanıcısı klavyeyle yazar, bu sorun değil; ama Linux'ta ağaç testi alana yazmayı gerçek tuşla (xdotool) yapmak zorunda.
5. **Gizli pencere kare almaz** (yukarıda 4. madde). Yerel gizli testler kareyi kendileri çizmeli.
6. **Canlı bölge (durum etiketi) okunuyor mu bilinmiyor.** Düğüm `live: polite` ile işaretli; bir okuyucunun bunu duyurduğunu ancak dinleyerek görebiliriz.

## Sahip için bir sayfalık özet

**Ne sorduk:** Faustian v3'ün arayüzü (GPUI) ekran okuyuculara açık mı?

**Ne bulduk:** Evet, temel düzeyde. Kullandığımız GPUI sürümünde erişilebilirlik desteği hazır geliyor; planın korktuğu "kendi adaptörümüzü yazmak" gerekmiyor. Bir liste, bir düğme, bir metin alanı ve bir editörden oluşan deneme penceresinde:

| | Okunan | Okunmayan | Denenmemiş |
|---|---|---|---|
| macOS | 8 / 8 | 0 | VoiceOver dinlemesi |
| Windows | 9 / 9 | 0 | Narrator ve NVDA dinlemesi |
| Linux | 10 / 10 | 0 | Orca dinlemesi, Wayland oturumu |

"Okunan" = işletim sisteminin ekran okuyucu API'si betikle sorulduğunda doğru rol, ad, değer ya da satır döndü; ayrıca alana yazma, düğmeye basma ve imleci taşıma o API üzerinden çalıştı.

**Bilinen pürüzler** (dinlerken bakılacak): macOS'ta başlık rolü standart değil, liste öğeleri "grup" olarak görünüyor, editörün bütün metni tek değer olarak verilmiyor (satır satır veriliyor). Linux'ta okuyucu alana kendisi yazamıyor (kullanıcı klavyeyle yazar, sorun değil).

**Öneri:**
1. G0 için S2'yi "ağaç tarafı geçti, dinleme bekliyor" say. Sahip üç sistemde aşağıdaki ~10 dakikalık denemeyi yaparsa S2 kapanır.
2. Erişilebilirlik için kendi adaptörümüzü yazmayalım; GPUI'ninkini kullanalım. Metin alanları ve editör için metin düğümlerini biz üretiriz (bu denemede yazıldı).
3. B test paketi (erişilebilirlik ağacı) kurulsun, küçük tutulsun: üç sistem de ücretsiz CI koşucusunda (macOS koşucusu geç geliyor; macOS işi ana PR kapısı yapılmamalı, gece koşusunda durmalı).
4. Q17 çıtası (3.0'da ne kadar derinlik) bu sonuçla değişmez: liste, düğme, alan, editör satırı ve duyurular; uçbirim ve derin editör desteği 3.0 sonrası.

## Sahibin denemesi gerekenler (dinleme, insan işi)

Deneme penceresi: `cargo run -p s2-a11y --release` (macOS'ta Metal araç takımı yoksa `--features runtime-shaders`). Her sistemde aynı 6 adım, toplam ~10 dakika:

1. Pencereye geç, Tab'a bas: "Test onarımı, liste öğesi, 1/3" benzeri bir şey duyulmalı (liste adı "Ajanlar" ile).
2. ↓ ile ikinci öğeye: "Belge yazımı, 2/3".
3. Tab ile "Mesaj" alanına; "merhaba" yaz: harfler yazarken okunmalı.
4. Tab ile "Gönder" düğmesine, Boşluk/Enter: "Gönderildi: merhaba" duyurulmalı (canlı bölge).
5. Tab ile "Editör: main.rs"; ↓ iki kez: her basışta geçerli satır okunmalı ("println!(…)").
6. → ile birkaç karakter: karakterler okunmalı.

- **UI-S2.1 (macOS, VoiceOver):** ⌘F5 ile VoiceOver'ı aç, adımlar 1–6; ayrıca VO-⌘-H ile başlığa gitmeyi dene (Bulgu 1).
- **UI-S2.2 (Windows, Narrator ve NVDA):** Ctrl+Win+Enter (Narrator), sonra NVDA (ücretsiz) ile adımlar 1–6.
- **UI-S2.3 (Linux, Orca):** X11 oturumunda Super+Alt+S (Orca), adımlar 1–6; Wayland oturumunda bir kez daha.
- **UI-S2.5 (üç sistem):** yalnız adım 5–6.

## Kabul ölçütleri

- [x] **Üç işletim sisteminde sonuç yazıldı.** Yukarıdaki tablo (API tarafı, üçü de CI'da); dinlemenin yapılmadığı açıkça yazılı.
- [x] **Sahip için bir sayfalık özet.** Yukarıda.
- [x] **T-0.8.** Ağaç betikle okundu (Windows UIA, Linux AT-SPI, macOS AX; üçü CI'da). Karar önerisi: B paketi var, küçük. (Son söz sahibin; plan/10 "S2 geçerse" diyor, ağaç tarafı geçti.)
- [ ] **UI-S2.1 (VoiceOver).** AX tarafı (başka süreçten) CI'da geçti; dinleme yapılmadı. Sahip: VoiceOver ile 6 adım + VO-⌘-H.
- [ ] **UI-S2.2 (Narrator, NVDA).** UIA tarafı CI'da geçti; dinleme yapılmadı. Sahip: Narrator ve NVDA ile 6 adım.
- [ ] **UI-S2.3 (Orca).** AT-SPI tarafı CI'da (X11/Xvfb) geçti; dinleme ve Wayland yapılmadı. Sahip: Orca ile 6 adım, X11 ve Wayland.
- [ ] **UI-S2.4.** Başlanmadı: odak devri (h5mf9j) gerekiyor.
- [ ] **UI-S2.5 (editör satırı).** Üç sistemde API tarafı geçti (imleç satırı okundu, okuyucu imleci taşıyabiliyor; Linux'ta gerçek ok tuşlarıyla da). Dinleme yapılmadı. Sahip: adım 5–6, üç sistemde.
- [ ] **UI-S2.6.** Yoklama CI'da koşuyor (`s2-a11y` iş akışı). Sahibin çıtayı (Q17) kabul etmesi bekleniyor.

## Kalan iş

- UI-S2.4 (adanın alt ağacının bölme grubundan sonra birleşmesi, Tab sırasının adayı da kapsaması) odak devri maddesi h5mf9j'ye bağlı; o başlamadı, bu kutu açık.
- Gerçek ekran okuyucuyla dinleme (yukarıdaki liste).
- macOS koşucusunun AX izni GitHub görüntüsünün bir özelliği; görüntü değişirse dışarıdan okuma kendiliğinden atlanır (betik `ax_trusted: false` yazar ve geçer). Süreç içi yoklama o durumda da koşar.
- Editör düğümlerinin büyük dosyadaki maliyeti (yalnız görünen satırlar mı, hepsi mi) P1'de UI-1.28 ile ölçülecek.
- Uçbirim (son 200 satır, belge rolü) bu denemenin dışında.
