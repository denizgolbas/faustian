# Ses araştırması 01 · Türkçe konuşma teknolojisi (STT, TTS, konuşmadan konuşmaya)

*Tarih: 24 Aralık 2026. Bu bir araştırma notu; henüz kod yok. Konu: "önce ses" kipi. Sahip kulaklık takar, Türkçe konuşur, ekrana az bakar. Faustian ajanların durumunu kısaca sesli söyler (biten iş, soru, izin kartı, hata) ve sesli komut alır. Bilgisayara ve telefona bağlı kulaklıkla çalışmalı. Kalabalık ve gürültülü yerlerde de çalışmalı.*

**Etiketler.** Her iddianın yanında kaynağın türü yazar:
- **[Ö]** Bu makinede biz ölçtük (macOS 26.5.1, Apple Silicon).
- **[B]** Resmî belgede ya da fiyat sayfasında biz okuduk ve doğruladık.
- **[S]** Satıcının kendi iddiası. Bağımsız ölçüm yok.
- **[T]** Üçüncü taraf ya da topluluk sonucu. Yöntemi farklı olabilir.

## Kısaca

1. **Türkçede en iyi doğruluk bulutta.** Bağımsız tek ciddi test (Aralık 2026, Türkçe çağrı merkezi sesi) şu sırayı veriyor: Soniox, Deepgram Nova-3, Gemini, ElevenLabs Scribe, OpenAI. Hata oranları %9–15. Ham Whisper large-v3 %19 ile sonuncu [T].
2. **Yerelde iki yol var:** Türkçeye ince ayar yapılmış bir Whisper-turbo (topluluk modelleri, kendi ölçümleri %7–10) ya da Apple'ın cihaz üstü dikte motoru. Apple'ın yeni `SpeechTranscriber` modeli Türkçeyi **desteklemiyor**. Eski dikte motoru (`DictationTranscriber`) destekliyor [Ö].
3. **Asıl zor iş, karışık terimler.** Apple'ın yerel motoru "PR'ı merge et" cümlesini "Peri meret", "commit" kelimesini "John it" diye yazdı [Ö]. Bu yüzden terim listesi (keyterm, phrase list, prompt) desteği şart.
4. **Gürültüde açık dikteye güvenme.** "Evet / hayır / onayla / reddet / sonra / tekrar" için **kapalı küme** (küçük sabit sözlük) kullan. Güven puanı düşükse hiçbir işlem yapma, yeniden sor.
5. **Öneri:** Önce mikrofonun yakınlığına ve işletim sisteminin ses işlemesine (yankı iptali, gürültü bastırma) güven. Sonra sohbeti ve komutları parça parça kur: **STT → niyet yönlendirici → hub işlemi → TTS**. Konuşmadan konuşmaya modeller (OpenAI Realtime, Gemini Live) yalnız açık uçlu sorular için isteğe bağlı bir "sohbet katmanı" olsun. İzin kartı onayı bu modellerden asla geçmesin.

## 1. Bu makinede ölçtüklerimiz [Ö]

**Apple konuşma çerçevesi (macOS 26.5.1).** Küçük bir Swift programı yazdık.
- `SpeechTranscriber.supportedLocales` 30 dil döndü, **Türkçe yok**. Bunlar de, en, es, fr, it, ja, ko, pt, yue ve zh türevleri.
- `DictationTranscriber` 54 dil döndü, **tr-TR var**. `SFSpeechRecognizer(tr-TR)` için `supportsOnDeviceRecognition = true`.
- Kurulu tek Türkçe sistem sesi **Yelda**, "varsayılan" kalitede. Geliştirilmiş (enhanced) sürüm indirilebilir olabilir; denemedik.

**Küçük bir karışık dil testi.** Yelda sesiyle 8 komut ürettik (16 kHz WAV). Sonra bunları `DictationTranscriber` ile cihaz üstünde yazıya çevirdik. **Uyarı:** ses yapay ve temiz. Yelda İngilizce terimleri de yanlış okuyor olabilir. Bu sonuç gerçek sesin yerine geçmez; yalnız yönü gösterir.

| Söylenen | Apple dikte (yerel) | faster-whisper large-v3-turbo (yerel, int8, CPU) |
|---|---|---|
| PR'ı merge et | ❌ "Peri meret" | WHISPER_S1 |
| test fail oldu, logları göster | ❌ "Ses fail oldu logları göster" | WHISPER_S2 |
| evet onayla | ✅ | WHISPER_S3 |
| hayır, sonra | ✅ | WHISPER_S4 |
| tekrar sor, anlamadım | ❌ "Tekrar **zor** anlamadım" | WHISPER_S5 |
| ikinci ajana build'i yeniden çalıştırmasını söyle | ❌ "...ajan **bildi**..." | WHISPER_S6 |
| izin kartını reddet | ✅ | WHISPER_S7 |
| commit mesajını oku | ❌ "**John it** mesajını oku" | WHISPER_S8 |

- **Apple işlem süresi:** 1–3 sn'lik ses için 0,08–0,28 sn. İlk çağrı ısınmayla 0,72 sn.
- **Whisper işlem süresi:** WHISPER_TIME
- **Sonuç:** saf Türkçe kısa cevaplar kolay. İngilizce kod terimleri ve tek harf farkları ("sor" / "zor") zor. Bu durum terim listesini ve kapalı kümeyi zorunlu kılıyor.

## 2. STT (konuşmadan yazıya)

**Bağımsız Türkçe ölçüm [T].** Kaynak: ThinkVoice-Santral (arXiv 2612.36347, Aralık 2026). 2,45 saat ve 21.392 kelimelik Türkçe çağrı merkezi sesi kullanıyor. Hepsi toplu (batch) ölçüm. Dil Türkçeye sabitlenmiş. Karışık dil ölçülmemiş.

| Sistem | Genel WER | Temiz | Zor koşul |
|---|---|---|---|
| Soniox stt-async-v6 | **9,44** | 6,43 | **17,81** |
| Deepgram nova-3 | 10,77 | **5,51** | 25,39 |
| Google gemini-transcribe-1 | 11,91 | 6,88 | 25,90 |
| ElevenLabs scribe_v3 | 12,35 | 7,47 | 25,94 |
| OpenAI gpt-transcribe | 13,73 | 8,10 | 29,37 |
| AssemblyAI stt-3-7 | 14,39 | 9,54 | 27,88 |
| Speechmatics enhanced | 15,42 | 10,68 | 28,60 |
| Whisper large-v3 (açık) | 18,89 | 12,20 | 37,48 |

Zor koşulda hata oranı 2,7–4,6 kat artıyor. **Gürültülü kalabalıkta bizi bu sütun ilgilendiriyor.**

**Karşılaştırma.** Fiyatlar liste fiyatıdır (USD, vergi hariç).

| Seçenek | Akış | Türkçe | Yer | Fiyat | Terim desteği | Not |
|---|---|---|---|---|---|---|
| **Soniox stt-rt-v6** | ✅ | ✅ | Bulut | **0,12 $/sa** [B] | bağlam metni [S] | Santral'da 1. P99 son kelime → metin 0,35 sn (Pipecat belgesi) [T]. Türkçe-İngilizce karışımı destekliyor [S] |
| **Deepgram Nova-3** (`tr`) | ✅ | ✅ (Eki 2025) | Bulut | 0,29 $/sa tek dil, 0,35 çok dil [B] | **keyterm ≤ 100 terim** [B] | Temiz seste 1. Kelime başına güven puanı veriyor |
| **ElevenLabs Scribe v2 Realtime / v3 Live** | ✅ | ✅ | Bulut | 0,22 $/sa [B] | anahtar terim [S] | ~150 ms [S]. μ-Bench'te %9,4 [T] |
| **Gemini Transcribe Live 1** | ✅ | 70+ dil [B] | Bulut | ~0,0064 $/dk [B] | prompt | Toplu sürümü Santral'da 3. |
| **OpenAI gpt-transcribe / gpt-live-transcribe** | canlı sürümü ✅ | ✅ | Bulut | 0,0045 $/dk toplu; **0,017 $/dk canlı** [B] | prompt | Santral'da 5. |
| **Google Chirp 3** | ✅ (V2 API) | ✅ [T] | Bulut | 0,016 $/dk [B] | PhraseSet ≤ 1.000 [B] | **Gerçek güven puanı yok** [B]. Gürültü giderici var ama insan sesini silmiyor [B] |
| **Azure Speech** tr-TR | ✅ | ✅ [B] | Bulut / konteyner | 1,0 $/sa [B, fiyat API'si] | phrase list, Custom Speech [B] | μ-Bench'te %14 [T] |
| **AssemblyAI** Universal-3.5 Pro Streaming | ✅ | ✅ (18 dil) [B] | Bulut | Türkçe akış fiyatını doğrulayamadık | keyterm [S] | Santral'da 6. Eski "Multilingual" modelinde Türkçe yok |
| **Whisper large-v3-turbo** (whisper.cpp / faster-whisper / WhisperKit) | parça parça (gerçek akış değil) | ham hâli zayıf | **Yerel** | 0 $ | `initial_prompt` | Ham turbo μ-Bench'te %27–71 [T]. **Türkçe ince ayarlı turbo** %7–10 [T, model sahibi] |
| **balbal-v2, seda-v0.1** (Türkçe açık modeller) | ✅ | ✅ | Yerel | 0 $ | — | balbal FLEURS'ta %5,2, telefon sesinde %9,5 [T]. seda: 66M parametre, sherpa-onnx, %15 [T] |
| **Apple** `DictationTranscriber` / `SFSpeechRecognizer` | ✅ | ✅ cihaz üstü [Ö] | Yerel (Mac, iPhone) | 0 $ | `contextualStrings` | Yeni `SpeechTranscriber`'da Türkçe yok [Ö]. Kod terimlerinde zayıf [Ö] |
| **Android** ML Kit GenAI Speech | ✅ | tr-TR **beta** [B] | Yerel | 0 $ | — | Basic: API 31+. Advanced: Pixel 10/11, Galaxy S26 ve benzerleri [B]. Platform `SpeechRecognizer`'ının Türkçe yerel desteği cihaza bağlı; çalışırken sorulmalı |
| **Vosk** small-tr-0.3 | ✅ | ✅ | Yerel, 35 MB | 0 $ | **gramer (kapalı liste)** [B] | Açık dikte zayıf: FLEURS'ta %34 [T]. **Kapalı küme için iyi aday** |

**Gizlilik.** Bulutta ses ve metin sağlayıcıya gider. Kod adları, dosya adları ve müşteri adları buna dahil. Yerel seçenekte ses cihazdan çıkmaz. Bulut için sağlayıcının "veri saklama yok" ve "eğitimde kullanma" seçenekleri sözleşmeye bakılarak ayrıca doğrulanmalı (açık soru 4).

## 3. TTS (yazıdan konuşmaya)

| Seçenek | Türkçe sesler | Akış / ilk ses | Yer | Fiyat | Not |
|---|---|---|---|---|---|
| **Azure** | Emel, Ahmet (Neural); Elif, Aydın, Harper, Grant (MAI-Voice-2.1 HD ve **Flash**); Seda ve Ahmet (Dragon, çok dilli) [B] | ✅ | Bulut | Neural **15 $/1M karakter**, HD **22 $/1M** [B, fiyat API'si, West Europe]. Ayda 0,5M karakter ücretsiz [B] | Çok dilli Dragon sesleri cümle içi İngilizce terimi doğal okuyabilir; denenmeli. SSML `<lang>` ve sözlük var |
| **ElevenLabs** Flash v2.5 / v3 Conversational | ✅ Türkçe [B], ses klonlama | Flash ~75 ms [S]; ölçülen medyan 197 ms [T, Vapi] | Bulut | Flash 0,04 $/1K, v3 Conv 0,04 $/1K (~280 ms), v3 0,08 $/1K [B] | En doğal adaylardan; en pahalısı |
| **Google** Chirp 3 HD / Gemini TTS | Chirp 3 HD'de tr-TR var [T, belge çevirileri]; ses adları `list_voices` ile alınır | ✅ | Bulut | Chirp 3 HD 30 $/1M (ilk 1M ücretsiz) [B]. gemini-3.8-flash-tts ses çıkışı 9 $/1M token, **1 Ocak 2027'den 18 $** [B] | Gemini TTS ile tonu komutla yönetmek mümkün |
| **OpenAI** gpt-4o-mini-tts / tts-1 | Çok dilli; Türkçe aksanı denenmeli | ✅ | Bulut | mini-tts 12 $/1M ses token; tts-1 15 $/1M karakter [B] | Talimatla ton ("kısa, sakin") |
| **Soniox TTS** | Türkçe tam çift yönlü akış [S] | ✅ | Bulut | ~0,70 $/saat ses [B] | Yeni; dinleyip karar verilmeli |
| **Apple** AVSpeechSynthesizer | **Yelda** [Ö]; geliştirilmiş sürüm olabilir | ✅ anında | Yerel (Mac, iPhone) | 0 $ | Robotik ama sıfır gecikme ve sıfır maliyet. Yerel yedek ses |
| **Android** TextToSpeech | Google Türkçe sesleri (cihaza bağlı) | ✅ | Yerel | 0 $ | Telefonda yerel yedek |
| **Piper** tr_TR (dfki, fahrettin, fettah) | 3 ses, ~63 MB | ✅, çok hızlı | Yerel | 0 $ | **dfki sesi CC BY-NC-SA 4.0** [B, model kartı]. Ticari dağıtıma uygun değil; ses başına lisans kontrolü gerekir |
| **Coqui XTTS-v2** | ✅, klonlama | yavaş, GPU ister | Yerel | 0 $ | **CPML: yalnız ticari olmayan kullanım.** Ticari lisans artık satılmıyor [T]. Faustian ile dağıtılamaz |
| **EMA Lightning, FreyaTTS-small** | Türkçe | CPU'da RTF 0,17–0,7 [T] | Yerel | 0 $ | Apache-2.0 [T]. Kalitesini dinlemedik; yerel yedek için aday |

## 4. Konuşmadan konuşmaya (gerçek zamanlı) API'ler

| Seçenek | Türkçe | Fiyat (liste) [B] | Artı | Eksi |
|---|---|---|---|---|
| **OpenAI gpt-realtime-2.1** / **-mini** | Var. Bağımsız Türkçe ölçüm yok. İngilizce dışındaki dillerde sürümler arası gerileme şikâyetleri var [T] | 32 $/1M ses girdi, 64 $/1M ses çıktı (mini: 10 / 20) | Araç çağırma, semantik VAD, `near_field` gürültü azaltma [B], söz kesme | Her turda bağlam yeniden gönderilir, maliyet şişer. Kod terimleri için terim listesi yok. Sesin tamamı OpenAI'ye gider |
| **Gemini 4 Live / Gemini Live 1** | tr-TR listede [B]. Kullanıcılar eski önizlemelerde robotik Türkçe ve kelime atlama bildirdi [T] | Girdi 0,005 $/dk, çıktı 0,018 $/dk | En ucuzu. Araçlar, söz kesme, otomatik veya elle VAD [B] | Türkçe kalitesi sürüme göre değişiyor. "Duplex 1" İngilizceye odaklı |
| **ElevenLabs Agents ("Speech Engine")** | ✅ (Scribe + Flash) | 0,08 $/dk [B] | Türkçe STT ve TTS kalitesi iyi | Beyin olarak LLM'i ayrıca seçmek gerekir. Bulut |
| **Azure Voice Live** | tr-TR STT ve TTS var | token başına (Std ses girdi 0,015 $/1K token) [B] | Azure gürültü bastırma ve yankı iptali, Türkçe HD sesler | Bağlanmak karmaşık |
| **Deepgram Voice Agent** | Nova-3 `tr`; Aura-2'de Türkçe olduğunu doğrulayamadık | 0,075 $/dk [B] | Keyterm | Türkçe TTS belirsiz |

**Hub'ın önünde "sohbet katmanı" olarak uyar mı?** Kısmen.
- **Uyduğu iş:** "Ne oldu?", "ikinci ajan neden takıldı, özetle" gibi açık uçlu sorular. Model, hub'ın **salt okunur** işlemlerini araç olarak çağırır: `chat list`, `chat page`, `events`.
- **Uymadığı iş:** izin kartı onayı, merge ve silme. Bunların sonucu belirleyici (deterministik) olmalı. Model yanlış duyarsa ya da kendi kafasına göre araç çağırırsa geri alınamaz. Bu işler §5.5'teki kapalı küme ve güven kuralıyla, modelin dışında yapılmalı.
- **Maliyet ve gizlilik:** mikrofon sürekli açıksa her dakika faturalanır (§8). Bu nedenle ses yalnız konuşma algılanınca gönderilmeli.

## 5. Yardımcı parçalar

**5.1 Uyandırma kelimesi ya da bas-konuş.**
- **Porcupine:** resmî dil listesinde Türkçe yok [B]. Ticari müşteriye "duruma göre" ekleniyor.
- **openWakeWord ve livekit-wakeword** (Apache-2.0): ses kaydı gerekmiyor, eğitim verisi yapay TTS ile üretiliyor. "Her dil olabilir" diyor [B]. Türkçe sonuç yayımlanmamış.
  - ~7 MB ONNX model. Rust tarafında `tract` ile çalışıyor [B].
  - Varsayılan eşikte saatte 0,5–2,5 yanlış uyanma [S]. Kalabalıkta bu çok fazla.
- **Öneri:** varsayılan **bas-konuş**. Kulaklığın tuşu (medya tuşu veya uzun basma), klavye kısayolu ya da telefonda kilit ekranı düğmesi.
  - Uyandırma kelimesi isteğe bağlı olsun. "Faust" gibi kısa ve nadir bir kelime seçilsin, eğitimi biz yapalım.
  - Faustian soru sorduktan sonra 8 sn'lik bir **cevap penceresi** açılsın. Bu sürede uyandırma kelimesi gerekmesin.

**5.2 VAD ve tur sonu.**
- **Silero VAD** (MIT): 30 ms'lik çerçevelerle çalışıyor. Gürültüde v6 daha iyi [S].
- **TEN VAD:** daha hızlı [S], ama lisansı kısıtlayıcı. Kullanmayalım.
- **Smart Turn v3.2** (Pipecat, açık): **Türkçe dahil 23 dil**, CPU'da 7–12 ms [B/S]. Duraklamayı tur sonundan ayırıyor.
- Türkçe tur sonu üzerine yeni bir makale var (arXiv 2611.25489). Metin ve zamanlama sinyallerini birleştirmek yanıt gecikmesini düşürüyor [T].

**5.3 Söz kesme (barge-in) ve yankı iptali.**
- **Kulaklıkta** hoparlör sesi mikrofona pek sızmaz, yani yankı sorunu küçüktür. Yine de işletim sisteminin ses işlemesini açalım:
  - Apple: `setVoiceProcessingEnabled` (yankı iptali, gürültü bastırma ve otomatik kazanç birlikte) [B]. Engine durmuşken açılmalı, kanal sayısını değiştirebilir [T].
  - Android: `VOICE_COMMUNICATION` kaynağı ve `AcousticEchoCanceler`.
  - Windows: iletişim kipi.
  - Ortak yedek: Rust'ta WebRTC APM (AEC3).
- **Kural:** TTS çalarken VAD açık kalsın. Kullanıcı konuşursa TTS 150 ms içinde sussun. Kesilen duyuru kuyruğa "kısaltılmış" olarak geri dönsün.

**5.4 Türkçe ve İngilizce karışık terimler.**
- Ölçümümüzde Apple'ın motoru terimleri bozdu [Ö]. Çözüm üç katmanlı:
  1. **Terim listesi.** Deepgram keyterm (≤ 100), Azure phrase list, Chirp PhraseSet, Whisper `initial_prompt`, Apple `contextualStrings`. Liste her açılışta güncellensin: proje adları, dal adları, ajan adları, sık kullanılan fiiller (merge, commit, push, build, deploy, test, fail, PR).
  2. **Niyet yönlendirici.** Metni küçük bir LLM'e ya da kurallara verir. "Peri meret" gibi bozuk çıktıyı bağlamla "PR'ı merge et" niyetine eşler. Ama bu niyet her zaman **geri okunup onaylanır**.
  3. **Ek tanıma.** Türkçe ekleri (PR'**ı**, build'**i**, test**ler**) kök terimden ayıran küçük bir normalizasyon.

**5.5 Gürültüde dayanıklılık** (sahibin ek isteği: kalabalık ve gürültülü yerler)

| Katman | Ne | Seçenekler | Öneri |
|---|---|---|---|
| 1. Mikrofon | Yakın mikrofon ve hüzme oluşturma (beamforming) | Çubuk mikrofonlu kulaklık en iyisi. Hüzme oluşturan kulak içi kulaklıklar (AirPods Pro, Jabra vb.) iyi. Klasik Bluetooth HFP mikrofonu tek kanal ve en çok 16 kHz [T]. LE Audio (LC3) 32 kHz'e kadar çıkıyor [B] | Desteklenen kulaklık listesi ve bir "mikrofon testi" ekranı. **En büyük kazanç burada** |
| 2. İşletim sistemi | Gürültü bastırma ve ses ayırma | Apple **Voice Isolation** mikrofon kipini kullanıcı seçer. Uygulama yalnız menüyü açabilir (`showSystemUserInterface(.microphoneModes)`). Ayrıca Apple ses işleme birimi, Android `NoiseSuppressor`, Windows Voice Clarity | Açık olsun. İlk kullanımda Voice Isolation önerilsin |
| 3. Uygulama | Gürültü bastırma | **RNNoise** (`nnnoiseless`, saf Rust, ~10 ms) [T]. **DeepFilterNet3** (~40 ms, gürültülü kalabalıkta daha iyi, ONNX; son sürümü 2023) [T]. **Krisp** (ticari; Voice Isolation API 0,18 $/sa, SDK fiyatı teklifle) [B]. Bulutta OpenAI `near_field`, Chirp denoiser (insan sesini silmiyor) [B] | Varsayılan RNNoise. "Çok gürültülü" kipinde DeepFilterNet3. **Uyarı:** aşırı bastırma STT doğruluğunu düşürebilir; açık ve kapalı hâli A/B ölçülmeli |
| 4. Başka sesler | Konuşanın sahip olduğunu doğrulama | **Yakın mikrofon kapısı:** enerji eşiği ve VAD; uzaktaki ses daha kısıktır. **Konuşmacı doğrulama:** Picovoice Eagle (cihaz üstü, 0–1 puan, ticari anahtar) [B]; sherpa-onnx konuşmacı gömmeleri (açık); Azure Speaker Verification 5 $/1K işlem [B]. Krisp'in arka plan sesi iptali [S] | Kapı her zaman açık. Konuşmacı doğrulama yalnız **yazma işlemlerinde**: onay, merge, gönderme. Kayıt 3 cümle; puan eşiğin altındaysa işlem yok |
| 5. Güven puanı | Düşük güvende harekete geçme | Kelime veya cümle güveni: Deepgram, Apple (`SFTranscriptionSegment.confidence`), Vosk, Whisper (`avg_logprob`, `no_speech_prob`). **Chirp 3'te gerçek güven puanı yok** [B]. OpenAI ve Soniox: doğrulanacak | Eşik altında **hiç işlem yok**. "Anlayamadım. Onaylamak için 'onayla', vazgeçmek için 'reddet' de." İki başarısızlıktan sonra telefona veya ekrana titreşimli kart gönderilsin |
| 6. Kapalı küme | Evet / hayır / tekrar için sabit sözlük | Vosk gramer kipi (yalnız listedeki kelimeler ve `[unk]`) [B], yerel ve 35 MB. Ya da küçük bir anahtar kelime sınıflandırıcı (openWakeWord yöntemiyle). Ana STT ile **iki motor uyuşmalı** | Cevap penceresinde yalnız şu küme geçerli: **onayla, evet, reddet, hayır, sonra, tekrar (sor), anlamadım, dur, iptal**. "Onayla" ve "reddet" ses olarak birbirinden uzak; bunları "evet" ve "hayır"dan daha güvenli say |

**İzin kartı akışı (öneri).**
1. "İkinci ajan `npm install` çalıştırmak istiyor. Onayla ya da reddet."
2. Yalnız kapalı küme dinlenir.
3. Kapalı küme motoru ve ana STT uyuşmalı, güven eşiğin üstünde olmalı, konuşmacı doğrulanmalı.
4. Sistem işlemi geri okur: "Onaylandı."
5. Uyuşmazlık olursa yeniden sorulur. 2 denemeden sonra karar ekrana veya telefona bırakılır.

## 6. Önerilen yığın

**Mimari.** Ses katmanı, hub'ın yeni bir istemcisi olur (önerilen rol: `voice`). Telefon ve CLI gibi o da protokol 4'ü konuşur.
- Olayları `events.subscribe` ile alır.
- Komutları normal hub işlemleri olarak çağırır.
- Ses işleme **kulaklığın bağlı olduğu cihazda** yapılır: bilgisayarda Rust yardımcısı, telefonda Expo uygulaması. Hub'a yalnız metin ve niyet gider.
- Duyuruları kısaltma ("biten iş" özeti) hub'da ya da ses katmanında küçük bir LLM ile yapılır. Ne çok konuşulacağı ayardan gelir (yalnız soru ve izin / her şey).

**A) Önce gizlilik: yerel (ses cihazdan çıkmaz)**

| Parça | Bilgisayar (macOS / Windows / Linux) | Telefon |
|---|---|---|
| Tetik | Bas-konuş; isteğe bağlı openWakeWord (kendi Türkçe modelimiz) | Kulaklık tuşu, bas-konuş |
| Ses ön işleme | İşletim sisteminin ses işlemesi, `nnnoiseless`, Silero VAD, Smart Turn v3.2 | iOS ses işleme birimi, Voice Isolation; Android `VOICE_COMMUNICATION` |
| Açık dikte | Türkçe ince ayarlı **Whisper-turbo** (whisper.cpp / `whisper-rs`, Metal veya CUDA) ya da balbal-v2. macOS'ta yedek: Apple `DictationTranscriber` | iOS: `DictationTranscriber`. Android: ML Kit GenAI tr-TR (beta) |
| Kapalı küme | Vosk small-tr gramer kipi | Aynı (Vosk Android / iOS) |
| TTS | macOS: Yelda (geliştirilmiş). Windows / Linux: EMA Lightning veya FreyaTTS. Piper yalnız ticari lisanslı bir ses bulunursa | Sistem TTS'i |
| Bedel | Robotik ses. Whisper'da gerçek akış yok, parça parça 0,5–1 sn gecikme. Gürültüde doğruluk bulutun gerisinde | |

**B) En iyi kalite: bulut (yereldeki güvenlik katmanları aynen kalır)**

| Parça | Seçim | Neden |
|---|---|---|
| Akış STT | **Soniox stt-rt-v6** (birinci). **Deepgram Nova-3 `tr` + keyterm** (ikinci veya yedek) | Santral'da zor koşulda en iyi ve en ucuz (Soniox). Temiz seste en iyi ve keyterm desteği güçlü (Deepgram) |
| Kapalı küme | Yerel Vosk gramer + bulut STT uyuşması | Gürültüde ve ağ kopunca da çalışır |
| Niyet ve özet | Küçük hızlı bir LLM, hub işlemlerini araç olarak çağırır | Yazma işlemleri yalnız §5.5 kuralıyla |
| TTS | **Azure tr-TR MAI-Voice-2.1-Flash** ya da Dragon çok dilli (fiyat / gecikme); kalite isteyene **ElevenLabs Flash v2.5** | Azure ucuz ve Türkçe HD; ElevenLabs en doğal |
| İsteğe bağlı sohbet katmanı | **Gemini 4 Live** (ucuz) ya da **gpt-realtime-2.1-mini**, yalnız salt okunur araçlarla | Açık uçlu sorular. Türkçe kalitesi bizim seslerimizle sınanmadan varsayılan yapılmasın |

## 7. Gecikme bütçesi (bir sesli tur)

Ölçüt: kullanıcının sustuğu an → kulakta ilk ses. Değerler ilk P0 hedefidir. Bileşen sayıları satıcı iddiası ya da üçüncü taraf ölçümüdür; uçtan uca ölçümü biz yapmalıyız.

| Adım | Kapalı küme ("onayla") | Komut ("ikinci ajanı durdur") | Bulut S2S (karşılaştırma) |
|---|---|---|---|
| Tur sonu (VAD sessizliği + Smart Turn) | 200 ms (kısa pencere) | 300–500 ms | 300–600 ms (sunucu VAD'ı) |
| Son metin | 50 ms (yerel Vosk) | 100–350 ms (Soniox P99 0,35 sn [T]) | modelin içinde |
| Niyet | 5 ms (tablo) | 150–400 ms (küçük LLM ilk token) | modelin içinde |
| Hub işlemi | ≤ 30 ms (B19 p95) | ≤ 30 ms | araç çağrısı + 30 ms |
| TTS ilk ses | 0 ms (hazır klip: "Onaylandı") | 75–300 ms [S/T] | 300–800 ms toplam [T] |
| Ağ ve Bluetooth çıkışı | 100–200 ms | 100–250 ms | 100–250 ms |
| **Hedef toplam** | **≤ 500 ms** | **≤ 1,2 sn (p50), ≤ 1,8 sn (p95)** | ~0,8–1,5 sn |

**Duyurular** (ajan bitti, izin kartı) kullanıcı beklemediği için farklı bir bütçeye tabidir: olay → kulakta ses ≤ 1,5 sn. Ama izin kartı **öncelikli** okunur ve sıradaki duyuruyu keser.

## 8. Aylık maliyet tahmini (yoğun kullanıcı)

**Varsayım.** Ayda 22 iş günü, ses kipi günde 8 saat açık. Kullanıcı günde ~60 dk konuşur; **VAD ile kapılanmış, ayda 22 sa**. Sistem günde ~150 duyuru × ~120 karakter + cevaplar söyler; **ayda ~400 bin karakter, ~7,5 sa ses**.

| Yığın | STT | TTS | Toplam / ay |
|---|---|---|---|
| A) Yerel | 0 $ | 0 $ | **0 $** (+ ~1–2 GB model, pil ve CPU) |
| B) Soniox + Azure Neural HD | 2,6 $ | 8,8 $ (Neural: 6 $; 0,5M ücretsiz kotayla ~0 $) | **~3–12 $** |
| B') Deepgram + ElevenLabs Flash | 6,4 $ | 16 $ | **~22 $** |
| OpenAI gpt-live-transcribe + gpt-4o-mini-tts | 22,4 $ | ~6,5 $ (token tahmini) | **~29 $** |
| Google Chirp 3 + Chirp 3 HD | 21 $ | 0 $ (ayda ilk 1M karakter ücretsiz [B]) | **~21 $** |
| S2S Gemini 4 Live (yalnız konuşurken gönderilirse) | 6,6 $ girdi | 8,1 $ çıktı | **~15 $ + bağlam** |
| S2S gpt-realtime-2.1 | ~25 $ girdi | ~35 $ çıktı | **~60 $ ×2–3 (bağlam yeniden gönderimi) ≈ 120–180 $** |
| **Uyarı:** mikrofon 8 sa boyunca sürekli akarsa | Soniox 21 $, Gemini Live girdi 53 $, Chirp 1 $/sa × 176 = 169 $ | | Kapı (bas-konuş / VAD) maliyeti **5–10 kat** düşürür |

Niyet ve özet LLM'i ayrıca ayda birkaç dolar tutar (küçük model). S2S token / dakika dönüşümleri üçüncü taraf tahminidir (girdi ~600, çıktı ~1.200 token/dk); Türkçede farklı olabilir.

## 9. Açık sorular

1. **Gerçek ses testi.** Sahibin sesi, kulaklığı ve gürültülü bir kafe ortamında 100 cümlelik bir Türkçe + kod terimi seti. Soniox, Deepgram (keyterm ile), Scribe, gpt-transcribe, ince ayarlı Whisper-turbo ve Apple dikte karşılaştırılsın. Karışık dil için yayımlanmış hiçbir Türkçe ölçüm yok.
2. **Gürültü bastırma faydalı mı?** RNNoise ve DeepFilterNet3 açıkken ve kapalıyken bulut STT'nin WER değeri nasıl değişiyor?
3. **Bluetooth.** Klasik HFP'ye geçiş TTS kalitesini düşürüyor mu? LE Audio kulaklıklar ve AirPods'ta mikrofon gecikmesi ve örnekleme hızı ne?
4. **Gizlilik sözleşmesi.** Hangi sağlayıcı "sıfır saklama" sunuyor, Türkiye/AB veri yeri seçeneği var mı? Sahip kod adlarını buluta göndermeyi kabul ediyor mu?
5. **Apple Türkçe.** `SpeechTranscriber`'a Türkçe gelirse (macOS / iOS 27?) yerel yığın ciddi biçimde iyileşir. iPhone'da `DictationTranscriber` Türkçe cihaz üstü çalışıyor mu? Mac'te doğruladık, iPhone'da değil.
6. **Uyandırma kelimesi.** Kendi Türkçe modelimiz kalabalıkta saatte kaç yanlış uyanma veriyor? Bas-konuş yeterli mi?
7. **Lisans.** Piper'ın Türkçe seslerinden ticari kullanıma açık olan var mı? EMA Lightning ve FreyaTTS'in eğitim verisi lisansı ne?
8. **S2S Türkçe kalitesi.** Gemini 4 Live ve gpt-realtime-2.1 Türkçe teknik özet okurken terimleri doğru söylüyor mu? Sürüm sabitleme (snapshot) gerekli mi?
9. **Konuşmacı doğrulama.** Picovoice Eagle'ın lisans maliyeti, sherpa-onnx gömmelerinin kalabalıktaki yanlış kabul oranı.
10. **Ses katmanı nerede çalışacak?** Ayrı bir Rust yardımcısı mı (`faustian-voice`), yoksa uygulamanın içinde mi? Hub'a `voice` rolü ve `notify` özelliği şemaya nasıl eklenecek?

## Kaynaklar

- Türkçe STT bağımsız ölçüm (ThinkVoice-Santral): https://arxiv.org/html/2612.36347v1
- Türkçe Whisper-turbo ve μ-Bench karşılaştırması: https://huggingface.co/darkem0/whisperturbo-fp
- balbal-v2: https://huggingface.co/erayyapagci/balbal-v2 · seda-v0.1: https://huggingface.co/atasoglu/seda-v0.1
- Soniox fiyat: https://soniox.com/pricing · Türkçe: https://soniox.com/speech-to-text/turkish · Pipecat Soniox: https://docs.pipecat.ai/server/services/stt/soniox
- Deepgram fiyat: https://deepgram.com/pricing · Türkçe Nova-3: https://deepgram.com/learn/deepgram-expands-nova-3-with-italian-turkish-norwegian-and-indonesian-support · keyterm: https://developers.deepgram.com/docs/keyterm
- ElevenLabs API fiyat: https://elevenlabs.io/pricing/api · Scribe v2 Realtime: https://elevenlabs.io/blog/introducing-scribe-v2-realtime · modeller: https://elevenlabs.io/docs/models
- OpenAI fiyat: https://developers.openai.com/api/docs/pricing · Realtime VAD: https://developers.openai.com/api/docs/guides/realtime-vad · istemci olayları (noise_reduction): https://developers.openai.com/api/reference/resources/realtime/client-events
- OpenAI İngilizce dışı gerileme şikâyeti: https://community.openai.com/t/realtime-regression-in-non-english-production-voice-agents-gpt-realtime-mini-vs-gpt-realtime-mini-2025-10-06/1380643
- Gemini Live: https://aistudio.google.com/docs/live-api · fiyat: https://aistudio.google.com/docs/pricing · diller: https://docs.cloud.google.com/vertex-ai/generative-ai/docs/live-api/configure-language-voice · Türkçe ses şikâyeti: https://discuss.ai.google.dev/t/turkish-voice-degrades-to-robotic-tone-in-12-2025-model-and-3-1-preview-has-phonetic-skipping-errors-e-g-emre-emir/142851
- Google Chirp 3: https://docs.cloud.google.com/speech-to-text/docs/models/chirp-3 · STT fiyat: https://cloud.google.com/speech-to-text/pricing · TTS fiyat: https://cloud.google.com/text-to-speech/pricing
- Azure dil desteği: https://learn.microsoft.com/en-us/azure/ai-services/speech-service/language-support · fiyat API'si: https://prices.azure.com/api/retail/prices (productName 'Azure Speech', westeurope)
- AssemblyAI çok dilli akış: https://www.assemblyai.com/docs/streaming/multilingual-transcription
- Apple SpeechTranscriber: https://developer.apple.com/documentation/speech/speechtranscriber · DictationTranscriber: https://developer.apple.com/documentation/speech/dictationtranscriber · WWDC25: https://developer.apple.com/videos/play/wwdc2025/277/
- Android ML Kit GenAI Speech: https://developers.google.com/ml-kit/genai/speech-recognition/android · SpeechRecognizer: https://developer.android.com/reference/android/speech/SpeechRecognizer
- Vosk modelleri: https://alphacephei.com/vosk/models
- Piper Türkçe sesleri: https://huggingface.co/rhasspy/piper-voices/tree/main/tr/tr_TR · dfki model kartı: https://huggingface.co/rhasspy/piper-voices/blob/main/tr/tr_TR/dfki/medium/MODEL_CARD
- Açık Türkçe TTS karşılaştırması (lisanslar, XTTS): https://www.ssdnodes.com/learn/open-source-turkish-tts-models-compared
- Porcupine dilleri: https://picovoice.ai/docs/porcupine/ · Eagle: https://github.com/picovoice/eagle · livekit-wakeword: https://github.com/livekit/livekit-wakeword
- Smart Turn: https://github.com/pipecat-ai/smart-turn · Türkçe tur sonu: https://arxiv.org/abs/2611.25489 · TEN VAD: https://github.com/TEN-framework/ten-vad
- Gürültü bastırma karşılaştırması: https://www.forasoft.com/learn/ai-for-video-engineering/articles-ai/real-time-noise-suppression-krisp-rnnoise-deepfilternet · Krisp fiyat: https://krisp.ai/pricing/
- Apple ses işleme (yankı iptali): https://developer.apple.com/videos/play/wwdc2019/510/ · Bluetooth LE Audio: https://developer.android.com/develop/connectivity/bluetooth/ble-audio/overview · HFP sınırları: https://spectrum.ieee.org/bluetooth-low-energy-audio
- Vapi TTS ölçümü (Flash v2.5): https://humannessindex.vapi.ai/models/elevenlabs-flash-v2-5
