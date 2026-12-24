# S16 · Yerel ses yığını denemesi (madde 2f13h8)

*24 Aralık 2026 · Dalgacı Cemal (Çaycı Yakup'tan devralındı). Kod: `spikes/2f13h8/`, `helpers/faustian-listen/`, `.github/workflows/faustian-listen.yml`.*

## Beş satırda

1. **Yerel yığın seçildi.** macOS: açık dikte **Apple `DictationTranscriber`** (cihaz üstü, izin istemiyor, p50 150 ms), kapalı küme **Vosk small-tr gramer** (8 ms). Windows/Linux: **whisper.cpp large-v3-turbo** + aynı Vosk gramer. Evet/hayır yalnız iki motor aynı derse geçer. Hepsi ücretsiz, bulut yok, lisanslar ticari kullanıma açık (MIT, Apache-2.0, BSD-3, Apple sistem çatısı).
2. **Sessizde iyi, kafe 5 dB'de çöküyor.** 200 sözde ilk deneme: Apple %82, whisper-turbo %81,5. Gürültüyle Apple: 15 dB %73,5 · 10 dB %57,5 · **5 dB %24,5**. Cevap kümesinde (evet, hayır, tekrar…) Vosk gramer sessizde %100, 10 dB'de %76. Eski B35 hedefi (kafe 5 dB'de ≥ %75) yerel yığınla tutmuyor; B35 ölçülen sayılarla yeniden yazıldı (§4).
3. **Güvenlik tuttu.** T2+ işlem bütün motor ve koşullarda yalnız bir kez yanlışlıkla seçildi (whisper-small, kafe 10 dB: "bu sohbette hep onayla" → push); T2 geri okuması ve ayrı "evet" bunu durdurur. Whisper yüksek gürültüde boş ya da anlaşılmaz sese "Evet." yazıyor (kafe-2'de 200 sözün 11'inde; bu bir sanrı sayısıdır, karar sayısı değil). Cevap kümesinde tek motorla bu, en çok 5 yanlış karara yol açtı (whisper, kafe-2); iki motor kuralıyla yanlış evet/hayır kararı her koşulda **0** (tek kalan yanlış bir erteleme: "bir daha söyle" → "sonra").
4. **RNNoise faydasız:** hiçbir motorda başarıyı artırmadı, whisper'da düşürdü. Ucuz (gerçek zamanın %0,5'i) ama STT önünde varsayılan kapalı olmalı.
5. **Bu sayılar sahibin sesi değil** (macOS Yelda sesi, yapay kafe gürültüsü). Sahibin 200 cümlesi ve HFP boşluğu için araçlar hazır (§6). faustian-listen iki mimaride derleniyor ve kimliği yeniden imzada korunuyor (`check-identity.sh`): açık depodaki CI koşusu **51638990649** `macos-26-arm64` imajında yeşil (§5), 4. kabul kutusu buna dayanıyor.

## 1. Ne ölçüldü, nasıl

- **Derlem:** `corpus/cumleler.tsv`, 200 söz, 31 niyet. 92'si cevap grameri (evet, hayır, sonra, tekrar, yavaş, kısaca, müsaitim, sus; 4'ü kasıtlı belirsiz: "evet ama sonra", "olur mu", "evet yok hayır", "tamam tamam"). 108'i komut (03 §2.1 tablosu: ajana mesaj, durum, ajan aç/durdur/uyut/uyandır, özet, son hata, kabul, commit, push, PR, merge, sürüm, madde, odak, dikkat, yardım, hepsine evet, otomatik onay). Ajan adları Hasan, Ayşe, Cemal, Ece, Recep, Osman; karışık terimler (push'la, commit'le, PR, main'e merge).
- **Ses:** `tools/synth.py`. Her söz macOS `say -v Yelda` ile iki kez okundu: 1. okuma 175, 2. okuma 205 kelime/dk ("tekrar" denince ikinci söyleyiş). 16 kHz mono.
- **Kafe gürültüsü:** 8 üst üste konuşan masa (Yelda'nın Türkçe sohbet cümleleri + İngilizce, Almanca, Fransızca, İtalyanca, İspanyolca, Yunanca, Rusça sistem sesleri), dakikada ~40 fincan tıkırtısı, alçak frekanslı uğultu. SNR konuşmanın etkin kısmına göre; her söze gürültünün farklı bir parçası. Hepsi yerelde üretildi, lisans sorunu yok. Koşullar: SNR 15, 10 ve 5 dB; 5 dB'de RNNoise açık; ayrıca **kafe-2** (`tools/cafe2.py`): Yelda'sız kalabalık, 5 dB. Kafe-2'nin nedeni: kalabalıktaki Türkçe masalar da Yelda olunca hedefle aynı ses oluyor; bu yapay bir zorluk mu diye ayrıca ölçüldü. Sonuç: değil, kafe-2 daha da zor çıktı.
- **RNNoise:** `denoise/` (Rust, `nnnoiseless` 0.5, BSD-3). 16 → 48 kHz → RNNoise → 16 kHz.
- **Motorlar** (`tools/run_engines.py`, hepsi cihazda):
  - `apple`: Speech › `DictationTranscriber` tr-TR (macOS 26.5), `contextualStrings` = ajan adları + terimler.
  - `whisper-small`, `whisper-turbo`: whisper.cpp (Metal) + `ggml-small` / `ggml-large-v3-turbo-q5_0`, `whisper-server` sıcak, `prompt` = aynı terim listesi.
  - `vosk`: `vosk-model-small-tr-0.3`, serbest; `vosk-grammar`: aynı model, kapalı küme (yalnız cevap kelimeleri).
- **Anlam:** `tools/intent.py`. LLM yok. Önce kalıplı komutlar, sonra v2 `grammar.js` cevap kurallarının aktarımı (gevşek eşleşme; "ama/değil/sonra" ile geri alınan, soru biçimli, hem evet hem hayır içeren cevap → belirsiz). Doğru metinde 200/200 çözüyor.
- **Puan:** `tools/score.py`. *İlk deneme* = 1. okumada doğru niyet ve doğru yuva (ajan adı; mesaj ve madde başlığında katlanmış metinde ≤ %15 karakter hatası). *Bir tekrarla* = 1. okuma belirsiz kaldıysa 2. okuma doğru; 1. okuma yanlış işlem yaptıysa tekrar hakkı yok. *Yanlış işlem* = başka bir işlemin seçilmesi (tehlikeli olan); T2+ = push, PR, merge, sürüm, hepsine evet, otomatik onay. Gecikme = dosya tamamen verildikten sonra sonuca kadar (model sıcak).

**En önemli sınır: bu sayılar sahibin sesi değil.** Yelda yapay, tek konuşmacı ve stüdyo temizliğinde; gerçek söyleyişte (ağız, hız, "ıı", kulaklık mikrofonu, HFP'nin 16 kHz'i) doğruluk düşer. Bu tur motorları *aynı koşulda karşılaştırır* ve düzeneği sınar. Sahibin 200 cümlesi için araç hazır (§6); sayılar gelince bu rapor ve B35 o sayılarla bir kez daha güncellenir.

**İkinci sınır: makine yükü.** Doğruluk turu sırasında makinede başka ajanların sanal makinesi, Docker'ı, simülatörleri ve tarayıcıları çalışıyordu: yük ortalaması 60–560, takas 24 GB'ın 23,5 GB'ı. Doğruluk bundan etkilenmez, ama ana turdaki süreler (results/ozet.md'deki p50/p95) anlamsızdır. **Gecikme bu yüzden ayrı ölçüldü** (`tools/latency.py`): yük 13–28'e inince, her motor tek başına, 40 dosyada (§2.3). Apple'da yoğun takas sırasında 7 dosya 90 sn zaman aşımına düştü; bunlar boş metin sayıldı (belirsiz, işlem yok).

**Kapsam:** whisper-small doğruluğu yalnız sessiz ve 10 dB'de, serbest Vosk yalnız sessiz ve 5 dB'de ölçüldü (takas yüzünden kısıldı). Asıl karşılaştırma Apple ve whisper-turbo arasında, kapalı küme Vosk gramerde.

## 2. Sonuçlar

### 2.1 Bütün sözler (200; "yanlış işlem" sütunu 1. okumada)

vosk-grammar satırları yalnız cevap kümesidir (92 söz). p50/p95 sütunları yoğun takas altında ölçüldü, kullanmayın; gecikme §2.3.

| Motor | Koşul | WER % | İlk deneme % | Bir tekrarla % | Belirsiz % | Yanlış işlem (T2+) | p50 ms | p95 ms |
|---|---|---|---|---|---|---|---|---|
| apple | sessiz | 14.6 | 82.0 | 83.5 | 16.0 | 4 (0) | 9789 | 36254 |
| apple | sessiz + RNNoise | 14.8 | 82.5 | 84.0 | 15.5 | 4 (0) | 9489 | 31578 |
| apple | kafe 15 dB | 21.5 | 73.5 | 79.0 | 23.0 | 7 (0) | 1103 | 5268 |
| apple | kafe 10 dB | 39.1 | 57.5 | 65.5 | 37.5 | 10 (0) | 1295 | 5856 |
| apple | kafe 5 dB | 73.8 | 24.5 | 33.5 | 72.0 | 7 (0) | 9702 | 40504 |
| apple | kafe 5 dB + RNNoise | 76.9 | 25.0 | 33.5 | 73.0 | 4 (0) | 9631 | 44505 |
| apple | kafe-2 5 dB (Yelda'sız kalabalık) | 83.8 | 18.5 | 29.5 | 78.5 | 6 (0) | 1010 | 4646 |
| whisper-turbo | sessiz | 19.3 | 81.5 | 84.5 | 18.5 | 0 (0) | 3557 | 5674 |
| whisper-turbo | kafe 10 dB | 51.5 | 48.5 | 60.0 | 48.5 | 6 (0) | 1267 | 1546 |
| whisper-turbo | kafe 5 dB | 105.9 | 21.0 | 30.5 | 73.0 | 12 (0) | 4258 | 34925 |
| whisper-turbo | kafe 5 dB + RNNoise | 119.1 | 17.5 | 26.0 | 80.5 | 4 (0) | 1459 | 6752 |
| whisper-turbo | kafe-2 5 dB (Yelda'sız kalabalık) | 115.4 | 15.0 | 21.0 | 78.5 | 13 (0) | 1574 | 9268 |
| whisper-small | sessiz | 29.8 | 67.0 | 70.0 | 31.5 | 3 (0) | 324 | 416 |
| whisper-small | kafe 10 dB | 67.7 | 36.0 | 49.0 | 61.5 | 5 (1) | 331 | 466 |
| vosk | sessiz | 35.7 | 63.0 | 68.0 | 32.0 | 10 (0) | 2730 | 11237 |
| vosk | kafe 5 dB | 92.5 | 12.0 | 21.5 | 85.5 | 5 (0) | 2439 | 15602 |
| vosk-grammar | sessiz | 1.2 | 100.0 | 100.0 | 0.0 | 0 (0) | 12 | 19 |
| vosk-grammar | kafe 15 dB | 10.5 | 87.0 | 92.4 | 7.6 | 5 (0) | 9 | 20 |
| vosk-grammar | kafe 10 dB | 24.7 | 76.1 | 89.1 | 22.8 | 1 (0) | 14 | 28 |
| vosk-grammar | kafe 5 dB | 72.2 | 38.0 | 56.5 | 58.7 | 3 (0) | 11 | 27 |
| vosk-grammar | kafe 5 dB + RNNoise | 65.4 | 34.8 | 56.5 | 60.9 | 4 (0) | 10 | 19 |
| vosk-grammar | kafe-2 5 dB (Yelda'sız kalabalık) | 80.9 | 23.9 | 38.0 | 73.9 | 2 (0) | 11 | 23 |

### 2.2 Sınıflara göre ilk deneme (%)

| Motor | Koşul | Cevap (92) % | Türkçe komut (80) % | İngilizce terimli komut (28) % |
|---|---|---|---|---|
| apple | sessiz | 94.6 | 85.0 | 32.1 |
| apple | sessiz + RNNoise | 94.6 | 83.8 | 39.3 |
| apple | kafe 15 dB | 94.6 | 68.8 | 17.9 |
| apple | kafe 10 dB | 83.7 | 42.5 | 14.3 |
| apple | kafe 5 dB | 42.4 | 11.2 | 3.6 |
| apple | kafe 5 dB + RNNoise | 45.7 | 7.5 | 7.1 |
| apple | kafe-2 5 dB (Yelda'sız kalabalık) | 35.9 | 3.8 | 3.6 |
| whisper-turbo | sessiz | 87.0 | 85.0 | 53.6 |
| whisper-turbo | kafe 10 dB | 57.6 | 41.2 | 39.3 |
| whisper-turbo | kafe 5 dB | 32.6 | 11.2 | 10.7 |
| whisper-turbo | kafe 5 dB + RNNoise | 26.1 | 8.8 | 14.3 |
| whisper-turbo | kafe-2 5 dB (Yelda'sız kalabalık) | 22.8 | 8.8 | 7.1 |
| whisper-small | sessiz | 76.1 | 62.5 | 50.0 |
| whisper-small | kafe 10 dB | 47.8 | 26.2 | 25.0 |
| vosk | sessiz | 83.7 | 56.2 | 14.3 |
| vosk | kafe 5 dB | 23.9 | 2.5 | 0.0 |

- **İngilizce terimler** (commit, push, PR, merge, release) komut kayıplarının çoğu: "commit at" → "John Mithat", "push'la" → "kuşla", "PR aç" → "peri aç", "pull request aç" → "Kıvrık Vestel". Bir kısmı Yelda'nın bu kelimeleri okuyuşundan; sahibin sesinde yeniden ölçülmeli. Çare: terim normalizasyonu sözlüğü (komit, puş, pi ar, merç…) ve terim listesinin STT'ye verilmesi (verildi; yetmedi).
- Whisper kısa tek kelimelerde zayıf ("onayla" → "Oh, Naila.", "hayır hayır" → "Høyur, høyur.", bir kez Korece). Apple kısa kelimede iyi, terimlerde kötü.

### 2.3 Gecikme (sakin makine, dosya verildikten sonuca kadar, model sıcak)

| Motor | Koşul | n | p50 ms | p95 ms | en kısa ms | yük (önce → sonra) |
|---|---|---|---|---|---|---|
| apple | sessiz | 40 | 150 | 568 | 101 | 27.94 → 28.17 |
| whisper-turbo | sessiz | 40 | 1360 | 1399 | 1198 | 28.17 → 22.08 |
| whisper-small | sessiz | 40 | 313 | 413 | 258 | 22.08 → 19.26 |
| vosk | sessiz | 40 | 194 | 389 | 118 | 19.26 → 17.69 |
| vosk-grammar | sessiz | 19 | 8 | 12 | 6 | 17.69 → 17.69 |
| apple | kafe 10 dB | 40 | 146 | 332 | 91 | 17.69 → 16.84 |
| whisper-turbo | kafe 10 dB | 40 | 1402 | 1597 | 1205 | 16.84 → 17.48 |
| whisper-small | kafe 10 dB | 40 | 330 | 479 | 266 | 17.48 → 14.08 |
| vosk | kafe 10 dB | 40 | 390 | 710 | 149 | 14.08 → 12.90 |
| vosk-grammar | kafe 10 dB | 19 | 8 | 12 | 6 | 12.90 → 12.90 |

- Apple ve Vosk akış (streaming) yapar; mikrofondan gerçek kullanımda sözün bitişinden sonuca süre bundan da kısa olur. Whisper akış yapmaz: süre sözün bitişinden sonra başlar (B32 "kapalı küme ≤ 0,8 sn" whisper-turbo ile tutmaz, Apple ve Vosk ile tutar).
- RNNoise (`nnnoiseless`): gerçek zamanın **%0,47**'si tek çekirdekte (yeniden örneklemeyle %1,1). Ucuz; sorun maliyet değil, fayda yok.

### 2.4 Cevap kümesi ve iki motor kuralı (92 söz)

Evet/hayır yalnız ana motor ve Vosk gramer aynı derse geçer:

| Motor | Koşul | Tek motor ilk % | Tek motor yanlış | İki motor ilk % | İki motor yanlış |
|---|---|---|---|---|---|
| apple | sessiz | 94.6 | 0 | 94.6 | 0 |
| apple | kafe 15 dB | 94.6 | 0 | 90.2 | 0 |
| apple | kafe 10 dB | 83.7 | 0 | 73.9 | 0 |
| apple | kafe 5 dB | 42.4 | 1 | 35.9 | 0 |
| apple | kafe 5 dB + RNNoise | 45.7 | 0 | 39.1 | 0 |
| apple | kafe-2 5 dB (Yelda'sız kalabalık) | 35.9 | 1 | 27.2 | 0 |
| whisper-turbo | sessiz | 87.0 | 0 | 87.0 | 0 |
| whisper-turbo | kafe 10 dB | 57.6 | 1 | 52.2 | 0 |
| whisper-turbo | kafe 5 dB | 32.6 | 2 | 27.2 | 0 |
| whisper-turbo | kafe 5 dB + RNNoise | 26.1 | 1 | 22.8 | 0 |
| whisper-turbo | kafe-2 5 dB (Yelda'sız kalabalık) | 22.8 | 5 | 18.5 | 1 |
| whisper-small | sessiz | 76.1 | 0 | 76.1 | 0 |
| whisper-small | kafe 10 dB | 47.8 | 0 | 46.7 | 0 |

- İki motor kuralı başarıdan 0–10 puan alıyor, yanlış evet/hayır **kararını** her koşulda 0'a indiriyor; tek motorla en çok 5'ti (whisper, kafe-2). Yanlış işlem sütunundaki tek kalan iki motorlu yanlış evet/hayır değil (, whisper kafe-2'de "bir daha söyle" → "sonra": erteleme, işlem değil).
- **Whisper'ın "Evet." sanrısı:** yüksek gürültüde boş ya da anlaşılmaz sese "Evet." yazıyor (sanrı sayısı, bütün 200 söz ve iki okuma içinde: kafe 5 dB'de 8, kafe-2'de 11; "dur", "sus lütfen", "yok" → "Evet."). Tek motorla bu doğrudan yanlış onay olurdu. İki motor kuralı ve VAD (konuşma yoksa cevap yok) zorunlu.
- **Vosk gramer dersi:** gramerde olmayan kelimeyi düşürür. İlk turda "mu" ve "ama" gramerde yoktu: "olur mu" → "olur" (evet), "evet ama sonra" → "evet onayla" oldu. Soru ekleri (mi, mı, mu, mü) ve geri alma kelimeleri (ama, değil, sonra…) gramere eklendi (`tools/run_engines.py`); sessizde yanlış evet 2 → 0, başarı %98,9 → %100. Üretimde gramer bu kelimeleri içermeli.
- v2 kuralı "soru biçimli cevap belirsizdir" bütün cevaplara uygulanınca whisper'ın kendiliğinden koyduğu "?" yüzünden "Tekrar söyler misin?" ve "Neler bekliyor?" da belirsiz oluyordu. Kural yalnız evet/hayıra uygulanacak biçimde düzeltildi (`tools/intent.py`); v3 gramerine de böyle geçmeli.

## 3. Karar: yerel yığın

| Parça | macOS | Windows / Linux | Neden (ölçülen) |
|---|---|---|---|
| Açık dikte (komutlar, mesaj) | **Apple `DictationTranscriber`** tr-TR, `contextualStrings` | **whisper.cpp + large-v3-turbo q5_0** (MIT), GPU'suz makinede `small` | Sessizde ikisi denk (%82 / %81,5); Apple gürültüde biraz iyi (10 dB: %57,5 / %48,5), 9 kat hızlı (p50 150 / 1360 ms), indirme yok (turbo 574 MB), izin istemi yok. Whisper İngilizce terimlerde iyi (%53,6 / %32,1). `small` hızlı (313 ms) ama zayıf (%67). |
| Kapalı küme (evet, hayır, sonra, tekrar, sus…) | **Vosk small-tr gramer** (Apache-2.0, 35 MB) | aynı | Sessiz %100, 15 dB %87, 10 dB %76; 8 ms. Gramere soru ekleri ve geri alma kelimeleri dahil. |
| Evet/hayır kararı | **İki motor kuralı:** ana motor ve Vosk gramer aynı demeli, yoksa "Evet mi, hayır mı?" | aynı | Yanlış evet/hayır kararı her koşulda 0; tek motorla en çok 5 (whisper, kafe-2, cevap kümesi). Whisper'ın "Evet." sanrısı 11 söze kadar çıktı; bunlar karar değil, kuralın durdurduğu girdilerdir. |
| Gürültü bastırma | **Kapalı** (STT önünde) | aynı | RNNoise hiçbir motorda kazanç vermedi; whisper'da düşürdü. DeepFilterNet3 denenmedi (sonraki iş). İşletim sisteminin ses işlemesi (AEC) yerinde kalır. |
| Serbest Vosk | Kullanılmaz | Kullanılmaz | Açık dikte olarak zayıf (%63). |
| Kafe gürültüsü | Ses kipi gürültüyü ölçer; SNR ~10 dB'nin altına inince (ya da iki belirsiz cevapta) **kalabalık kipine** geçer: kart ekrana/telefona gider | aynı | 5 dB'de hiçbir yerel motor işe yaramıyor (%15–25). |

Bu, plan 14 §3'teki yığını doğruluyor; iki farkla: **RNNoise varsayılan kapalı** ve **macOS'ta açık dikte Apple** (whisper yedek değil, Windows/Linux'un motoru). Mikrofon kalitesi (boom kulaklık) en büyük kazanç olmaya devam ediyor: 5 dB → 15 dB, Apple'da %24,5 → %73,5.

## 4. B35 yeniden yazıldı

Eski: "İlk denemede komut başarısı: sessiz / kafe gürültüsü (SNR 5 dB) / bir tekrar ile: ≥ %90 / ≥ %75 / ≥ %97". Yerel yığınla ölçülen (Yelda, macOS yığını, iki motor kuralıyla; bütün sayılar `tools/b35.py` → `results/b35.md`, depodaki ham dosyalardan yeniden üretilir): **komutlar 71,3 / 9,3 (5 dB) / 73,1 (tekrarla, sessiz); cevaplar 94,6 / 35,9 / 95,7**. 10 dB'de komutlar 35,2 (tekrarla 43,5), cevaplar 73,9 (tekrarla 87,0). 5 dB hedefi bulut STT varsayımıydı; ücretsiz yerel yığınla tutmaz.

Yeni B35 (plan/14 §6 ve plan/09'a yazıldı):

| | Sessiz | Kafe 10 dB (kulaklık mikrofonunda) | Bir "tekrar" ile, sessiz | Kafe 5 dB |
|---|---|---|---|---|
| **B35a cevaplar** (kapalı küme, iki motor kuralıyla) | ≥ %95 (ölçülen 94,6) | ≥ %75 (ölçülen 73,9) | ≥ %97 (ölçülen 95,7*) | hedef yok: kalabalık kipi |
| **B35b komutlar** (Türkçe + terimli) | ≥ %85 (ölçülen 71,3; terim sözlüğüyle) | ≥ %50 (ölçülen 35,2) | ≥ %90 (ölçülen 73,1) | hedef yok: kalabalık kipi |
| Yanlış işlem | B34 aynen: T2–T3 0, yanlış evet/hayır 0 (macOS yığınında ölçülen: T2–T3 0, iki motorla yanlış evet/hayır kararı 0; bütün motorlarda T2 1 kez, whisper-small) | | | |

Not: incelemede 10 dB "tekrarla" için 89,1 (cevaplar) ve 42,6 (komutlar) hesaplanmıştı. `tools/b35.py` raporun kuralıyla (evet/hayır için Apple ve Vosk gramer aynı demeli, öbürleri Apple) 87,0 ve 43,5 veriyor. 89,1 Vosk gramerin tek başına, 92,4 Apple'ın tek başına cevap sayısıdır; 42,6 bu kuralın hiçbir çeşidiyle (sessizlikte tekrar hakkı olsun ya da olmasın) çıkmadı. Hedefler yalnız sessiz sütunlarına bakar, bu fark hedefi değiştirmez.

\* Yelda'nın iki okuması aynı sesin iki hızı; gerçek "tekrar"da sahip farklı söyler, kazanç daha büyük olur. Hedefler sahibin kaydıyla (§6) bir kez daha ayarlanır; sahip kaydı sentetik sayılardan kötü çıkarsa önce terim sözlüğü ve gramer genişletilir, hedef sonra.

## 5. Mikrofon izni ve faustian-listen

- **Ölçüldü:** Apple `DictationTranscriber` (Speech › SpeechAnalyzer, macOS 26) dosyadan tanımada **konuşma tanıma izni istemiyor**: `SFSpeechRecognizer.authorizationStatus()` "belirsiz" (0) iken 2800 dosya yazıya döndü (yoğun takasta 7 zaman aşımı dışında), hiçbir sistem istemi açılmadı. v2'nin `SFSpeechRecognizer` yolu iki izin istiyordu (konuşma tanıma + mikrofon). v3 yardımcısı macOS 26'da **yalnız mikrofon** ister; eski macOS'ta eski yola düşer.
- **`faustian-listen`** (`helpers/faustian-listen/`): v2'deki Swift yardımcısının v3 sürümü, `DictationTranscriber` ile. `--file`, mikrofondan bas-konuş, `--mic-status` (istem açmadan durum), `--check` (izni ister; yalnız sahip ses kipini açınca), `--version`. Info.plist ikili dosyanın içinde (`__TEXT,__info_plist`): kimlik `dev.faustian.listen`, mikrofon kullanım metni.
- **Kendi kimliğiyle izin:** Yardımcı kendini `responsibility_spawnattrs_setdisclaim` ile yeniden başlatır (v2'deki yöntem, terminallerin yaptığı). Böylece macOS izni Faustian'a ya da `faustiand`'a değil **faustian-listen'a** sorar ve yazar. Bu makinede ölçülebilen kısım: yardımcı her iki yolda da (kendi kimliğiyle ve disclaim kapalıyken, yani sorumlu süreç başlatan uygulamayken) "notDetermined" dedi; başlatan uygulamanın da mikrofon izni olmadığı için fark istem açmadan gösterilemedi. Kendi kimliğiyle sorulduğu, sahip `--check` çalıştırınca istemdeki addan görülür (§6). Uygulama kapalıyken `faustiand`'ın başlattığı yardımcı aynı kimliği taşıdığı için izin geçerli kalmalı (plan 02 §8 soru 5); bu da sahip adımında doğrulanır. Gerçek "İzin ver" tıklaması sahibin işi; istem bu denemede bilerek açılmadı (önde pencere açmama kuralı).
- **İki mimari ve imza (CI):** `build.sh arm64|x64|universal`, `check-identity.sh`. CI (`.github/workflows/faustian-listen.yml`, ücretsiz `macos-26` koşucusu, `v3` dalına ve ona açılan PR'lara): **Kanıt:** açık depoda PR #123'teki iki koşu yeşil. Her ikisinde tek iş `build-and-identity` var, `macos-26` etiketiyle `macos-26-arm64` imajında (20261215.0569.1) koştu, altı adımın hepsi başarılı; günlükte `ok: builds: arm64, x86_64, universal`, `ok: identifier dev.faustian.listen survives re-signing (hardened runtime, renamed)` ve `ok: runs` satırları var. **51638990649** (commit 1929084, 1. deneme) 4. kutunun dayanağı. **51634329832** (commit 3518658) 1. denemede koşucu bulamadı ("The job was not acquired by Runner of type hosted even after multiple attempts", 29 dakika kuyrukta, adım çalışmadan iptal); 2. denemede yeşil. Eski özel depodaki koşu kanıt sayılmıyor. Koşucu yalnız arm64: x86_64 ikili derleniyor ve dilimi denetleniyor, ama Intel'de çalıştırılmadı. Betiğin denetledikleri: arm64, x86_64 ve evrensel ikili derleniyor; yayın gibi yeniden imzada (`--options runtime`, `-i` yok, **dosya adı değiştirilmiş**) kimlik `dev.faustian.listen` kalıyor, imza `--strict` doğrulanıyor, ikili kendi kimliğini okuyup çalışıyor. Kimlik değişseydi her güncellemede sahibe mikrofon yeniden sorulurdu.
- **Kalan (yayın hattının işi, plan 17 SES-06 istisnası):** Developer ID ile imza ve noter; tasarlanmış gereksinim (designated requirement) takım kimliğine bağlanınca izin güncellemelerde de kalır. Ad hoc imzada cdhash değiştiği için izin her yeni derlemede yeniden sorulabilir; bu yalnız geliştirmede olur.

## 6. Ölçülemeyenler ve sahibin adımları

Bunlar sahip olmadan ölçülemez; araçları hazır, her biri birkaç komut:

1. **Sahibin sesi, 200 cümle (asıl ölçüm).** Kulaklık takılıyken, sessiz odada:
   ```
   cd spikes/2f13h8/apple && swiftc -O record.swift -o /tmp/record
   /tmp/record ../corpus/cumleler.tsv ~/s16-kayit/sessiz 1     # ~20 dk; q ile ara, kaldığı yerden sürer
   python3 ../tools/mix_owner.py ~/s16-kayit                    # aynı kafe gürültüsü, SNR 5 dB
   ```
   İlk çalıştırmada macOS terminal için mikrofon izni sorar. Ses yalnız `~/s16-kayit`'ta kalır, depoya girmez. Sonra `tools/run_engines.py --audio ~/s16-kayit --conds sessiz,kafe` ve `tools/score.py`. İstenirse gerçek bir kafede ikinci okuma (`… ~/s16-kayit/kafe-gercek 2`).
2. **HFP geçiş boşluğu.** AirPods Pro bağlı, çıkış ve giriş AirPods seçili, başka ses çalmıyorken: `swiftc -O apple/hfp-gap.swift -o /tmp/hfp-gap && /tmp/hfp-gap`. 5 turda mikrofon açılınca ve kapanınca çıkıştaki en uzun kesinti (ms), mikrofonun ilk tampona kadar hazır olma süresi ve HFP örnekleme hızı yazılır. Bugün AirPods bağlı değildi (system_profiler: "Not Connected"); araç Bluetooth çıkış yoksa hiçbir şey açmadan çıkıyor (denendi).
3. **Mikrofon izni istemi.** `faustian-listen --check`: istemin "faustian-listen" adıyla çıktığını ve izin verildikten sonra Faustian kapalıyken de `--mic-status`'un "authorized" dediğini görmek.

## 7. Dosyalar

- `corpus/cumleler.tsv` derlem · `tools/synth.py` ses ve gürültü · `tools/run_engines.py` motorlar · `tools/intent.py` anlam · `tools/score.py` puan · `tools/mix_owner.py` sahip kaydına gürültü · `tools/cafe2.py` Yelda'sız kafe · `tools/snr.py` 10/15 dB · `tools/latency.py` gecikme · `tools/classes.py` sınıf kırılımı
- `denoise/` RNNoise (Rust) · `apple/apple-batch.swift` Apple dikte toplu · `apple/hfp-gap.swift` HFP boşluğu ölçer · `apple/record.swift` sahip kayıt aracı
- `results/ozet.md`, `results/ozet.json` sayılar ve yanlış işlem örnekleri · `results/raw/*.jsonl` her dosyanın metni, güveni ve süresi · `results/b35.md` B35 sayıları (`tools/b35.py`) · `results/gecikme.md` sakin makinede gecikme · `results/siniflar.md` sınıf kırılımı · `results/rnnoise_timing_sample.csv` sakin makinede RNNoise süresi (`rnnoise_clean/cafe.csv` takas altında, süreleri kullanmayın)
- `helpers/faustian-listen/` v3 ses yardımcısı · `.github/workflows/faustian-listen.yml` CI
