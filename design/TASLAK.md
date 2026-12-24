# Eski taslaktan ne alındı, ne atıldı

*k4asqg. Eski taslak olduğu gibi `design/taslak-0/` altında duruyor (25 ekran HTML'i, görüntüleri, `tokens.css`, `ui.css`, README). Karşılaştırmak için oradaki `index.html` açılabilir. Taslak gözden geçirilmemişti; plan onu yalnız başlangıç malzemesi sayar (plan/00 §10).*

## Kısaca

Taslağın **görsel dili ve ilkeleri** iyiydi; çoğu alındı. **Yapısı** (25 elle yazılmış sayfa, tek bir "durumlar" ekranı, iki açık tema ekranı) bu maddenin istediğine yetmiyordu: her ekranın her durumu, iki temada ve iki dilde. Bu yüzden ekranlar sıfırdan, tek bir çizicinin (view.html) ve veriden üretilen sayfaların üstünde yeniden yazıldı. Taslaktan sonra gelen sahip kararları (esnek düzen, seçici ilkesi, sol liste kuralları, durum adları, Pano) taslakta yoktu; onlar eklendi.

## Alınanlar

| Ne | Taslakta | Şimdi | Not |
|---|---|---|---|
| Renk yönü | Nötr grafit koyu tema, sıcak nötr açık tema | Aynı yön | Değerler yeniden ölçüldü; bazıları değişti (aşağıda) |
| Kor (#ff6a3d) tek anlamlı | "Burada sen davranırsın": birincil eylem, seni bekliyor | Aynı | v2'deki kor/sarı/kırmızı karışıklığı yok |
| Odak mavisi, 8 ajan rengi, sözdizimi renkleri | Var | Aynı aileler, açık temada koyulaştırıldı | Ajan rengi kendi tonunun üstünde de ≥ 4,5:1 |
| Yazı ölçeği | micro 10,5 … h1 26, code 12,5 | Aynı | Sistem yazı tipi; dışarıdan yazı tipi indirilmiyor |
| 4 px ızgarası, köşeler, yükseklikler, hareket süreleri | Var | Aynı | Ray 248 → 256 px (aşağıda) |
| İkonlar | 103 çizgi ikon (`icons.css`, projenin kendi çizimi) | Aynen alındı, 6 ikon eklendi | Lisans: projenin kendi çizimi (MIT). Üreten betik `/tmp`'deydi, depoda yok; bkz. DEVIR.md |
| İlkeler | Ajan önce; durum asla yalnız renk değil; klavye birinci sınıf; Türkçe önce; büyük harf etiket yok; yerel his | Aynen | README §İlkeler |
| Ray (Filo), bölme başlığı, sohbet adası anatomisi | Adım çizgisi, küçük fark kartı, yazma kutusu | Alındı, genişletildi | Yazma kutusunda model/efor/kip görünür (seçici ilkesi) |
| İzin kartı ve Y / A / N | Var | Aynı | Risk etiketi korundu |
| Bekleyenler kuyruğu (⌘I) | Var | Aynı fikir, kendi ekranında beş durumla | |
| Komut paleti ⌘K, önekler `>` `@` `#` `!`, son satır "Ajana iş ver" | Var (plan 03'ten) | Aynı | |
| İpucu kipi (⌘ basılı), F6 bölgeleri | Var | Aynı | KLAVYE.md |
| Web adası kuralı | Adanın üstüne yerel bir şey çizilmez; palet açılınca ada donuk görüntü olur | Aynı | Plan 03 kuralı |
| Boş / yükleniyor / hata kalıbı | İkon + tek satır başlık + tek cümle + tek açık eylem | Aynı kalıp, her ekranda | |

## Atılanlar ve değişenler

| Taslakta | Şimdi | Neden |
|---|---|---|
| 25 ayrı, elle yazılmış HTML sayfası; kabuk her sayfaya kopyalanmış | Tek çizici `view.html` + `app/` (çekirdek, kabuk, veri, ekran başına bir dosya). Her ekran `?screen&state&theme&lang` ile açılır | ~100 durum × 2 tema × 2 dil elle tutarlı tutulamaz. Denetim betiği her birleşimi sayabilmeli |
| Tek "Durumlar" ekranı (20), her kalıptan bir örnek | Her ekranın kendi boş, yükleniyor, hata ve çok veri durumu | Madde bunu istiyor |
| Yalnız iki ekranın açık teması (21, 22) | Her ekran ve her durum iki temada | Madde bunu istiyor |
| TR/EN yalnız bileşen örneği (24) ve %40 uzatılmış sözde dil | Her ekran TR ve EN; sözde dil yok | Uzun dil zaten Türkçe. Gerçek metinde kırpma denetimi daha doğru sonuç veriyor |
| Erişilebilirlik ekranı (25) ve `/tmp`'deki kontrast betiği (depoda yok) | `design/tools/check.mjs` + CI (`design.yml`); sonuçlar `design/denetim/` | Ölçülebilir ve tekrarlanabilir olsun |
| Taslağın yazdığı kontrast oranları | Yeniden ölçüldü. Değişenler: koyu `--tx-3` #85858f → #93939d; açık temada ok/err/info ve sözdizimi renkleri biraz koyulaştı; fark satırlarındaki satır numarası `--tx-2` | Taslağın oranları yalnız bölme zemininde ölçülmüştü; yumuşak zeminler (rozet, fark satırı, ajan tonu) ölçülmemişti |
| Izgara "en çok 6 bölme; 7. bölmede Yığın'a geç" | Serbest düzen: bölme, sekme grubu, sürükle bırak, yeni pencere; Izgara/Yığın/Odak yalnız şablon; bölme sayısı `ui.maxPanes`; fazla adalar uyur | Sahip kararı "esnek arayüz" (plan/13, plan/03 derin) |
| Ray hep solda | Sol / sağ / gizli / dar (56 px) | Sahip kararı; seçici tablosu |
| Ray 248 px | 256 px | "Bekleyenler" + sayaç ve uzun Türkçe sohbet adları 248'de sıkışıyordu |
| Sol listede bütün ajanlar | Yalnız sahibin sohbetleri; alt ajanlar "2 alt ajan" altında kapalı; seni bekleyen alt sohbet gizlenmez; "Takipte" grubu en üstte; Önemli bayrağı önce | Sahip istekleri (plan/16, beta.22) |
| Durum adları: Düzenliyor, Okuyor, İzin istiyor, Bitti | Çalışıyor · İzin istiyor · Soru soruyor · **Alt işler yürütülüyor** · **Yarım kaldı** · **Limit doldu (açılış saatiyle)** · Bitti (yalnız gerçekten bitince) · Hata. Yeni renk belirteci `--halt` (Yarım kaldı) | plan/16 |
| "Pano kalksın" önerisi (taslak açık soru 4) | Pano kalıyor; iki varyant (VARYANTLAR.md) | Madde Pano'yu sayıyor; plan/13 "son 24 saatte uzaktan yapılanlar" listesini Pano'ya koyuyor |
| Yeni ajan: araç, hesap, çalışma yeri, izin kipi | + model, efor; çalıştığı yer (Bu bilgisayarda / Konteynerde); worktree (Otomatik varsayılan / Aynı klasör / Yeni / Var olan); Otomatik ne seçtiğini yazar; zorlanan seçim düşerse sessizce değişmez | Seçici ilkesi ve worktree kararı (plan/13) |
| Sayfa kısayolları ⌘0 Ajanlar, ⌘⇧R İnceleme | Sayfalar ⌃⌘1…7 (Windows/Linux Ctrl+Shift+1…7) | ⌘0 ve ⌘⇧ harfleri VS Code tabanındaki tuşlarla çakışıyordu; Ctrl+Alt Türkçe Q klavyede AltGr'dir (KLAVYE.md) |
| `tokens.css` elle yazılmış | `design/tokens/tokens.json` tek kaynak → `tokens.css` üretilir; kontrast çiftleri de bu dosyada | Plan 03: tek belirteç kaynağı. Rust üretimi 0mf43w'nin işi |
| Tasarım notu iğneleri her görüntüde | Aynı notlar, `&notes=off` ile gizlenebilir | Temiz görüntü de alınabilsin |

## Taslağın açık soruları

| Soru | Durum |
|---|---|
| 1. Ajan renklerini kim seçer? | Taslağın önerisi korundu: sırayla verilir, kullanıcı değiştirir, bir projede iki ajan aynı rengi almaz. Sahibin kararı. |
| 2. Aynı işi üç ajana verme (×3) | Bu turda çizilmedi; Yeni ajan ekranı tek ajan başlatıyor. Sahip isterse Yeni ajan'a bir "aynı işi N ajana ver" seçeneği ve İnceleme'ye karşılaştırma sekmesi eklenir. Sahibin kararı. |
| 3. Çalışırken yazılan mesaj: sıraya al mı, araya gir mi? | Öneri korundu: sıraya al (yazma kutusunda yazıyor), ⌘↵ araya girer. |
| 4. Pano kalksın mı? | Hayır (yukarıda). |
| 5. Yüksek kontrast ayrı tema mı, kip mi? | 0mf43w'ye bırakıldı (belirteç kümeleri onun işi). |
