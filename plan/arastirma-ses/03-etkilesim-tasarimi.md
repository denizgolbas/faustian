# Ses kipi · 03 · Etkileşim tasarımı ve hub'a bağlanma

*Yalnız plan. Hiçbir şey yazılmadı. Ses motoru (STT/TTS) seçimi bu belgenin konusu değil; burada ne söylendiği, ne dinlendiği ve hub'a nasıl bağlanıldığı var.*
*Dayandığı belgeler: `00-ana-plan-tr.md`, `05-hub-derin-tr.md`, `11-cli-derin-tr.md`, `13-sahip-kararlari.md`.*

## Beş satırda

1. **Sahibin üç önceliği tasarımın merkezi:** (a) ajan bitirince "ne bitti, senden ne istiyor" tek nefeste söylenir; (b) izin isteği "ne için" diye söylenir ve kararı sorulur; (c) "tekrar", "anlamadım", "sonra sor", "şimdi müsaitim" her an çalışır, yanlış duyulan cevapla **asla** işlem yapılmaz.
2. **Üç öncelik + bir yasak:** *hemen* (ajan sahibi bekliyor), *boşlukta* (bitti, kırıldı), *özette* (ilerleme), *asla* (akan metin, ham log, sırlar). Bekleyen sorular **kaybolmayan bir kuyrukta** durur; cevap hub'a ulaşana kadar silinmez.
3. **Komutlar önce sabit gramerden, sonra LLM'den geçer.** Evet/hayır, tekrar, sus, sonra ve durdur yalnız gramerle anlaşılır; LLM yalnız serbest cümleleri bir işlem *önerisine* çevirir. Ajan metni komut ayrıştırıcısına hiç girmez.
4. **Güvenlik dört katlı:** okuma serbest; iç işler örtük onayla; dışa dönük işler okuma-geri + "evet" ile; silme, para ve sürüm sesle tek başına yapılmaz, telefonda ya da ekranda bir dokunuş ister.
5. **Mimari:** `faustiand`'ın yeni bir istemcisi (`voice` rolü), CLI gibi olaylara abone olur ve işlem çağırır. Bugün v2'de, `faustian` CLI + macOS `say -v Yelda` + yerel STT ile bir haftada prototip yapılabilir.

---

## 0. Ne öğrendik (önceki işler)

| Kaynak | Ders | Bizde |
|---|---|---|
| **Talon** (sabit gramer, `.talon` dosyaları, "pop/hiss" sesleri) | Sabit komutlar hızlı ve öngörülebilir; ama her komutu ezberlemek gerekir. Gürültü sesleri konuşmaya benzememeli. | Güvenlik kelimeleri sabit gramerde. "Pop" gibi sesler yok; kulaklık tuşu var. |
| **Cursorless** (her kelimeye bir "şapka", yapısal hedefler) | Hedefi kısa ve tekil adla göstermek belirsizliği bitirir. | Ajanlara kısa takma ad (Hasan, Cemal), dosyalara yalnız ad, kodda sembol adı. |
| **Serenade** (koda özel STT + doğal dil katmanı) | "delete import" gibi gevşek söz de çalışabilir. | Serbest cümleler için LLM katmanı. |
| **Copilot Voice** (Nisan 2024'te kapandı, VS Code Speech'e devredildi) | Sesle *kod yazdırmak* ürün olmadı. | Biz sesle kod yazmıyoruz; **ajanları yönetiyoruz**. Bu daha kısa ve az kelimeli bir iş. |
| **Home Assistant Assist** ("önce yerel cümleler, sonra LLM") | Yerel eşleşme hızlı ve ucuz; LLM yalnız eşleşmeyince. Sahada yerel adımın atlandığı ve yavaşladığı hatalar görülmüş. | Aynı sıra; ama güvenlik kelimeleri LLM'e hiç gitmez. Gecikme ölçülür (§5). |
| **Apple "Bildirimleri Seslendir"** (yalnız "zamana duyarlı" ve doğrudan mesaj kendiliğinden; cevap okunur, "göndereyim mi?") | Kendiliğinden konuşmayı az sayıda türe bağla; cevabı geri oku. | *Hemen* düzeyi yalnız "ajan seni bekliyor". Ajana giden mesaj kısa okunur. |
| **Uçak uyarıları** (FAA AC 25.1322-1: warning / caution / advisory; "farkındalık gerektirmeyen durum uyarı üretmez") | Tek, tutarlı bir aciliyet felsefesi; gereksiz uyarı yok. | Üç düzey + "asla" düzeyi. |
| **Steril kokpit** (14 CFR 121.542: kritik evrede yalnız uçuşla ilgili konuşma) | Sahibin kritik anında konuşma. | Sahip toplantıda / telefonda / kalabalıktayken yalnız kısa ses. |
| **ATC okuma-geri / duyma-geri** (ICAO Annex 11, Doc 9432) | Standart, kısa söz; önemli talimat geri okunur, hata hemen yakalanır. | Dışa dönük işlerde Faustian geri okur, sahip "evet" der. |
| **ARIA canlı bölgeler** (`assertive` / `polite` / `off`) ve **NVDA** (noktalama düzeyi, girintiyi tonla söyleme) | Kesen konuşma nadir olmalı; ayrıntı düzeyi kullanıcıda. | *Hemen* = assertive, *boşlukta* = polite, *özette* = off. "kısa / normal / tam" okuma düzeyi. |
| **Alexa "tek nefes" testi**, Google "onaylar" rehberi | Cümle tek nefese sığmalı; açık onay yalnız geri alınamaz işte, yoksa diyalog yavaşlar. | Kesen cümle ≤ 12 kelime; açık onay yalnız T2–T3. |
| **Sıra alma araştırması** (Stivers 2009: diller arası boşluk ~0–200 ms) ve **OpenAI Realtime VAD** (araya girince sesi kes, söylenmeyeni kayda geçirme) | İnsan konuşması hızlıdır; araya girme (barge-in) desteklenmeli; kısa "evet"ler kaçabilir. | Barge-in ≤ 300 ms; kesilen öğe "duyulmadı" sayılır ve kuyrukta kalır. |
| **Ses taklidi araştırması** (Waterloo 2023: banka ses doğrulamasını 6 denemede %99'a kadar geçme; DolphinAttack: duyulmayan ultrasonik komutlar) | Ses tek başına kimlik kanıtı değildir. | Ses kimliği yalnız zayıf işaret; riskli işte ikinci kanal (dokunuş). |

## 1. Ne söylenir

### 1.1 Öncelik düzeyleri

| Düzey | Ne zaman konuşur | Hangi olaylar | Kalabalık kipinde |
|---|---|---|---|
| **H · Hemen** | Sahip konuşmuyorsa hemen; Faustian başka bir şey söylüyorsa o cümle bitince. | İzin kartı (`ask`), ajanın sorusu (`item.ask`, soru soran tur sonu), bütün sohbetlerin limite takılması (tek cümle), bilinmeyen cihaz eşleşme denemesi. | İki tonlu kısa ses + "Cemal, izin." Sonra bekler. |
| **B · Boşlukta** | Sahibin bir sonraki sessizliğinde (≥ 2 sn), 20 sn içinde gelenler birleşir. | Ajan bitirdi (ve senden ne istiyor), testler kırıldı, ajan çöktü, iş (job) bitti/kırıldı, inceleme istendi. | Konuşmaz; 10 dk'da en çok bir yumuşak ton. "Söyle" deyince okur. |
| **Ö · Özette** | Yalnız sorulunca: "özetle", "ne oldu", sahip dönünce tek özet. | İlerleme, düzenlenen dosyalar, araç çağrıları, limit sonrası başarılı yeniden denemeler, güncellemeler. | Aynı. |
| **A · Asla** | — | Akan metin, düşünme metni, ham log, tam yol, karma (hash), uzun URL, jeton ve sır benzeri her şey. | — |

Kural: **bir öğe tek kanaldan gider.** Sesle söylenip duyulan öğe için telefon bildirimi ve masaüstü bildirimi gitmez (§4.4). Sahibin "20 bildirim saçma" şikâyeti sesle tekrar yaşanmamalı.

### 1.2 Öncelik 1 · Ajan bitirince

Kalıp: **[kim] bitirdi: [ne]. [sonuç]. [senden ne istiyor]?** Tek nefes, en çok ~12 kelime. Veriler hub'ın tur sonu özetinden gelir (§4.2), LLM gerekmez.

- "Hasan bitirdi: giriş sayfası. 3 dosya, testler geçti. İnceleyecek misin?"
- "Hasan bitirdi ama 2 test kırık. Düzelttireyim mi?"
- "Ayşe bitirdi, bir sorusu var: tablo adı *users* mı, *members* mı?"
- "Cemal bitirdi, senden bir şey istemiyor." (Sahip "sessiz bitişler" ayarını açtıysa bu cümle hiç söylenmez, yalnız özete girer.)

"Senden ne istiyor" alanı yoksa soru sorulmaz; cümle bilgi olarak biter. Soru varsa öğe **bekleyen sorular kuyruğuna** girer (§1.5).

### 1.3 Öncelik 2 · İzin isteği

Kalıp: **[kim] izin istiyor: [kısa iş]. Onaylayayım mı?** İşin kısa adı hub'daki kart başlığından üretilir (komutun ilk iki kelimesi, dosyanın yalnız adı).

- "Cemal izin istiyor: npm install. Onaylayayım mı?"
- "Hasan dosya silmek istiyor: eski-test.ts. Onaylayayım mı?"
- Riskli kart (T2, §3): "Cemal izin istiyor: git push, *main*'e, zorla. Bu dışarı gider. Gerçekten onaylıyor musun?"

Cevaplar: **evet / onayla / izin ver** → bir kez izin; **hayır / reddet / olmaz** → ret (ret ajana kendiliğinden bildirilir); **sonra** → kuyrukta bekler; **detay / ne yapacak** → komutun tamamı kısaca okunur; **ekrana göster** → kart ekranda/telefonda öne gelir. Sahibin cevabından sonra tek kelimelik örtük onay: "Verdim." / "Reddettim." Karta ikinci bir "emin misin" sorulmaz (sahibin "onay alma işi saçma" kuralı).

### 1.4 Öncelik 3 · Tekrar ve açıklama

| Sahip der | Faustian yapar |
|---|---|
| "tekrar", "bir daha söyle", "ne dedin", "anlamadım" | Son cümleyi **aynı kelimelerle**, %15 daha yavaş söyler (aynı kelime tanımayı kolaylaştırır). |
| İkinci kez "anlamadım" | Çekirdek biçimi söyler: "Cemal: npm install. Evet mi, hayır mı?" |
| Üçüncü kez | "Telefona yazdım." Öğe kuyrukta kalır, işlem yapılmaz. |
| "yavaş", "hızlı", "kısaca", "detay" | Hızı/uzunluğu değiştirir; ayar oturum boyunca kalır. |
| "Cemal'inki neydi?", "son soruyu tekrar sor" | O öğeyi yeniden okur. |
| "neler bekliyor?" | "2 soru var: Cemal izin, Ayşe soru. Cemal'den başlayayım mı?" |
| "sonra sor", "yarım saat sonra sor" | Öğeyi (ya da hepsini) erteler; süre yoksa "müsaitim" diyene kadar. |
| "şimdi müsaitim", "döndüm" | Kuyruğu sırayla sorar; önce tek cümlelik özet: "Sen yokken: 2 bitti, 1 izin bekliyor." |
| "sus", "dur" | Konuşmayı keser. Ajanı durdurmaz. (Ajanı durdurmak için "Hasan'ı durdur".) |

**Yanlış duyulan cevapla asla işlem yok.** Cevap dört sınıftan birine düşer: *evet*, *hayır*, *sonra*, *belirsiz*. Belirsiz sayılanlar: STT güveni eşiğin altında, aynı cümlede hem evet hem hayır ("evet... yok, hayır"), soru tonu ("olur mu?"), dolgu ("ıı", "tamam tamam" kendi başına), Faustian konuşurken söylenen "evet" (T2–T3'te sayılmaz). Belirsizse bir kez: "Evet mi, hayır mı?" Yine belirsizse: "Sonraya bıraktım." Sessizlik hiçbir zaman cevap değildir; 8 sn cevap gelmezse öğe sessizce park edilir.

**Kalabalık kipi** ("kalabalıktayım", "meşgulüm", ya da üst üste iki belirsiz cevaptan sonra oturumda bir kez önerilir): H düzeyi yalnız ton + iki kelime ("Cemal, izin."), B düzeyi sessiz. Sahip "söyle" der ya da kulaklık tuşuna basarsa tam cümle gelir. Bu kipte T1 kartlar telefondaki bildirime tek dokunuşla da cevaplanabilir; T2–T3 sesle hiç cevaplanmaz. Sahip toplantıdaysa (başka uygulama mikrofonu kullanıyor) ya da ekran paylaşıyorsa kip kendiliğinden "steril" olur: yalnız ton.

### 1.5 Bekleyen sorular kuyruğu (kayıpsız)

- **Gerçeğin kaynağı hub'dır.** Sohbet kartlarında süre sınırı yok (05). Ses istemcisi yalnız bir görünüm tutar; çökse de yeniden bağlanınca `events.subscribe` + `seq` ile ve açık kart listesinden kuyruğu yeniden kurar.
- **Öğe alanları:** `id` (ask/olay), `tür` (izin, soru, bitti-istek), `sohbet`, `düzey`, `geldi`, `söylenme sayısı`, `son söylenme`, `duyuldu mu` (yok / yarım / tam), `erteleme bitişi`, `belirsiz deneme`.
- **Silme:** yalnız hub "çözüldü" deyince (başka istemciden cevap, sohbet durdu/kapandı, ajan soruyu geri çekti). Başka yerden cevaplanan öğe sessizce düşer; o anda okunuyorsa kısa bir ton çalınır, cümle kesilir.
- **Sıra:** H öğeleri en eski önce (en uzun bekleyen ajan önce), sonra B öğeleri.
- **Yeniden sorma:** yalnız (a) "müsaitim/döndüm", (b) "neler bekliyor", (c) sahibin bir komutu bitince doğal boşlukta "Bu arada Cemal'in izni bekliyor." (öğe başına 15 dk'da en çok bir), (d) erteleme bitince. Kendiliğinden ısrar yok.
- **Barge-in:** okunurken kesilen öğe "yarım duyuldu" olur ve kuyrukta kalır; tam duyulmamış öğeye verilen "evet" T2–T3'te geçmez.
- **Yedek kanal:** sahip ses oturumunda değilse ya da öğe 10 dk duyulmadıysa hub öğeyi telefona tek bildirim olarak gönderir (bugünkü kural). Duyulmuşsa göndermez.

### 1.6 Birden çok ajanı özetleme

Sıra: **kararlar → bitenler → sayı.** En çok 3 ad, gerisi "ve 2 tane daha"; "devam" ile sürer.
- "5 ajan: 1 izin bekliyor, 2 bitti, 2 çalışıyor. İzin: Cemal, npm install. Onaylayayım mı?"
- "ne oldu" sahibin son duyduğu ana göre çalışır (sahip başına bir imleç): "Son 20 dakikada: Hasan bitirdi, Ayşe'nin testleri kırıldı. Başka bir şey yok."
- Aynı türden olaylar birleşir: "Üç ajan bitirdi: Hasan, Ayşe, Cemal. Hepsinde testler geçti."

### 1.7 Kod, fark ve hatayı sesle anlatma

- **Kod okunmaz, anlatılır.** Fark için: dosya sayısı, +/− satır, değişen sembol adları (tree-sitter): "auth.ts'de 2 fonksiyon değişti: *login*'e zaman aşımı eklendi."
- **Hata:** tür + yer + ilk anlamlı satır: "TypeScript hatası, login.ts satır 42: *user* boş olabilir." Test: "2 test kırık, ilki *giriş reddedilmeli*."
- **Adlar:** camelCase ve snake_case bölünür ("get user by id"); yol yerine dosya adı; sayılar yuvarlanır; URL'de yalnız alan adı.
- **Okuma düzeyi** (NVDA'nın noktalama düzeyleri gibi): *kısa* (varsayılan, işaret yok), *normal*, *tam* ("satırı tam oku": parantez ve işaretler söylenir, girinti tonla).
- **"Ekrana bak" kuralı:** söylenecek şey iki cümleyi aşıyor ve düzyazı değilse (20 satırdan büyük fark, yığın izi, tablo, ekran görüntüsü, önizleme, seçenek karşılaştırma) ya da T3 onayı gerekiyorsa. Sahip uzaktaysa "ekrana bak" yerine: "Telefona gönderdim" ya da "Masaya dönünce bakarsın, sıraya koydum." Saatte 2'den fazla "ekrana bak" bir tasarım hatası sayılır (§5).
- **Türkçe ekler:** ad sonuna doğru ek gelir (Hasan'a, Ayşe'ye, Cemal'in, Ece'nin). Küçük bir ünlü uyumu yardımcısı gerekir; İngilizce adlarda ("Bob'a", "Mike'a") okunuşa göre seçilir.

## 2. Komutlar

### 2.1 Türkçe komut kümesi → hub işlemleri

İşlem adları v2'nin `link/ops.js` tablosundan ve 11'in komut ağacından. "yeni" = bu belgenin önerdiği işlem.

| Sahip der (örnek) | Hub işlemi | CLI | Kat (§3) |
|---|---|---|---|
| "evet", "onayla", "izin ver" (kart sorulmuşken) | `permission.answer` (bir kez) | `faustian perm allow <id>` | T1 (riskli kartta T2) |
| "hayır", "reddet" | `permission.answer` (ret) | `faustian perm reject <id>` | T1 |
| "hepsine evet" | her kart için `permission.answer` | — | T2 (kartlar tek tek okunur) |
| "bu sohbette hep izin ver" | `chat.autoApprove` | `faustian chat auto-approve` | T2 |
| "Hasan'a söyle: testleri de yaz" | `chat.send` | `faustian chat send Hasan "…"` | T1 (2 sn geri alma) |
| "Hasan ne yapıyor?" | `chat.read` → özet | `faustian chat show Hasan` | T0 |
| "web projesinde yeni ajan aç, giriş sayfasını yapsın" | `agent.start` | `faustian chat start` | T1 |
| "Hasan'ı durdur" / "uyut" / "uyandır" | `chat.stop` / `chat.sleep` / `chat.wake` | `faustian chat stop|sleep|wake` | T1 |
| "özetle", "ne oldu" | `chats.list` + olay geçmişi (yerel) | `faustian voice brief` (yeni) | T0 |
| "son hatayı oku" | son hata öğesi, `chat.body` | `faustian chat body` | T0 |
| "değişiklikleri kabul et" | `changes.accept` (P2) | `faustian changes accept` | T1 (geri alınabilir) |
| "commit at" | `project.commit` | `faustian project commit` | T1 (yerel) |
| "push'la", "PR aç" | yeni `git.push` / `review.start` | — | T2 |
| "main'e merge et" | `item.accept` / yeni `git.merge` | — | T2 |
| "sürüm çıkar", "release" | iş (`job.run release`) | `faustian job run release` | T3 |
| "madde ekle: çıkış düğmesi", "madde 12 bitti" | `items.create` / `item.setStatus` | `faustian item add|status` | T1 |
| "Hasan'a odaklan" / "odaktan çık" | yerel durum | `faustian voice focus Hasan` (yeni) | — |
| "kalabalıktayım", "sessiz ol bir saat" | yeni `attention.set` | `faustian attention set busy|dnd` | — |
| "ne diyebilirim?" | yerel yardım: o anki duruma uyan 3 komut | — | T0 |

Ajana dikte edilen mesaj kısaca geri okunur ve **2 sn sonra gider**: "Hasan'a: testleri de yaz. Gönderiyorum." Sahip bu sürede "dur" ya da "geri al" derse gitmez. Bu, "evet" istemekten çok daha az yorucu.

### 2.2 Karışık Türkçe–İngilizce terimler

STT'ye önceden verilen sözlük (ajan takma adları, proje adları ve şu terimler) + yazım normalizasyonu: *merge* (merç, mörc, merge'le), *push* (puş, pushla), *pull request / PR* (pi ar), *commit* (komit, commitle), *branch* (branç, dal), *main* (meyn, ana dal), *build* (bild), *deploy* (diploy), *release* (rilis, sürüm), *diff* (dif), *npm install* (en pi em install), *test koş*. Türkçe ek alan İngilizce kök ("push'la", "merge'ledin mi") normalizasyonda köke indirilir.

### 2.3 Belirsizlik

- **Ad:** hub adları çözer (11, F1); `ambiguous` (çıkış 4) gelirse adaylar sorulur: "İki Hasan var: web, mobil. Hangisi?"
- **Hedefsiz cevap:** önce son okunan öğe, sonra odak, sonra tek bekleyen kart. Birden çok kart bekliyorsa "evet" yalnız **az önce okunanı** etkiler ve örtük onay adı söyler: "Cemal'e verdim."
- **Fiil karışması:** "dur/sus" = konuşmayı kes; "X'i durdur" = ajanı durdur. "tamam" tek başına evet sayılmaz (dolgu olarak çok kullanılır); kart sorulmuşken "tamam, ver" sayılır.

### 2.4 LLM mi, sabit gramer mi? → **İkisi, sırayla**

- **Sabit gramer önce** (yerel, belirlenimci, < 50 ms): evet/hayır/sonra/tekrar/sus/durdur, kuyruk komutları, kalıplı komutlar ("X'e söyle: …"). Güvenlik kelimeleri **yalnız** buradan anlaşılır.
- **LLM sonra**, yalnız gramer eşleşmezse: serbest cümle → `{op, args, güven, açıklama}` önerisi. Öneri doğrudan çalışmaz; §3'ün kapısından geçer ve açıklama sahibe okunur.
- **İki LLM rolü ayrı:** *komut ayrıştırıcı* yalnız sahibin sözünü + ad listesini görür; *özetleyici* ajan metnini görür ama yalnız metin üretir, işlem öneremez. Ajan çıktısındaki bir "hepsine izin ver" cümlesi (istem enjeksiyonu) böylece hiçbir işleme dönüşemez. Bu, 13'teki "ajan sahibin yerine geçmez" kuralının ses karşılığı.
- LLM yoksa (limit, çevrimdışı) ses kipi **gramerle çalışmaya devam eder**: "Serbest komutlar şu an yok, basit komutlar çalışıyor."

## 3. Sesle güvenlik

### 3.1 Katlar

| Kat | Örnek | Ses kuralı |
|---|---|---|
| **T0 okuma** | özetle, oku, ne oldu | Onay yok. |
| **T1 iç ve geri alınabilir** | sıradan izin kartı, ajana mesaj, ajan aç/durdur, yerel commit, değişiklik kabulü, madde işleri | Sorunun kendisi onaydır; sonrasında tek kelimelik örtük onay ("Verdim."). Mesajda 2 sn geri alma. |
| **T2 dışa dönük** | push, PR, main'e merge, `npm publish`, otomatik onayı açmak, hepsine evet, riskli kart (zorla push, `rm -rf`, ağdan betik çalıştırma, deploy) | **Okuma-geri + ayrı bir "evet"**: "main'e merge: Hasan'ın giriş dalı, 3 dosya. Evet mi?" "Evet" okuma bittikten sonra, ayrı bir söz olarak ve yüksek güvenle gelmeli; okuma sırasında söylenen sayılmaz. |
| **T3 yıkıcı, para, sürüm** | sürüm yayını, Docker'da silme, `device erase`, proje/veri silme, ücretli hesap/kredi | **Ses tek başına yetmez.** Faustian okur ve "Telefona gönderdim, dokunarak onayla" der; telefonda (biyometrik) ya da ekranda tek dokunuş. 11'deki "Docker silme ve `device erase` her seferinde insana sorulur, `--yes` yetmez" kuralıyla aynı: ses `--yes` gibidir. |

Kartın riskini hub belirler (araç, komut, hedef); ses istemcisi kendi başına risk düşürmez. 13'teki kurallar aynen geçerli: ajanlar kart cevaplayamaz; ses istemcisi ajanların ulaşabileceği bir rol değildir; telefonda terminal salt okunur olduğu için **sesle terminale yazı yazılmaz**; CI'daki "hepsine izin ver" yasağı sesi etkilemez ama "hepsine evet" T2'dir.

### 3.2 Taklit ve yakında konuşan biri

- **Varsayılan açık mikrofon yok.** Dinleme yalnız: (a) Faustian bir soru sorduktan sonra 8 sn, (b) kulaklık tuşu ya da kısayol tuşu, (c) isteğe bağlı cihaz içi uyandırma kelimesi. Odadaki konuşmalar böylece çoğunlukla hiç işlenmez.
- **Yalnız kulaklık mikrofonu.** Bilgisayarın dahili mikrofonu varsayılan kapalı; kulaklık çıkınca ses kipi T1 ve üstünü kapatır.
- **Kendi sesini duymama:** yankı giderme (AEC) zorunlu; Faustian'ın söylediği "evet" kelimesi girdi sayılmaz.
- **Ses kimliği zayıf işarettir**, kilit değildir (Waterloo 2023, Lloyds örneği). Yalnız T1'de "başka biri mi?" şüphesinde yeniden sormak için kullanılır; T2–T3'ü asla tek başına açmaz.
- **Ultrasonik saldırı** (DolphinAttack): 20 kHz üstü filtrelenir; kulaklık mikrofonu riski zaten azaltır.
- **İz:** sesle verilen her karar hub'da `decidedBy: {client: "voice", transcript, güven}` olarak kayda geçer (items-ui 2'deki `decidedBy` alanı); kayıt yalnız sahibin okuyabileceği izinlerle (13, madde 28). Ses kaydı tutulmaz, yalnız metin.
- **Uzaktan kapatma:** telefondan "sesi kapat" tek dokunuştur.

### 3.3 Yorucu olmayan onay

- Çoğu iş T1'dir ve **ikinci soru yoktur**. Açık "evet" yalnız T2'de; dokunuş yalnız T3'te.
- T2 okuma-geri 1 cümle, en çok 3 anahtar ad (ne, nereye, ne kadar). ATC'deki gibi sahip okumayı tekrar etmez; Faustian okur, sahip "evet" der.
- Oturumda aynı T2 işi ikinci kez istenirse (aynı hedef, 10 dk içinde) okuma kısalır ama "evet" yine ister.

## 4. Konuşma katmanının mimarisi

### 4.1 Parçalar

```
 kulaklık (PC)  ─┐                       ┌──────────── faustian-voice (Rust, PC'de) ────────────┐
                 ├─ ses ucu: VAD · AEC · │ gramer → (LLM ayrıştırıcı) → güvenlik kapısı → işlem │
 telefon (P3)  ──┘  STT · TTS (cihazda)  │ durum makinesi · söz kuyruğu · bekleyen sorular      │
       metin + güven ↑↓ söylenecek metin │ şablonlar (+ LLM özetleyici, yalnız metin)           │
                                         └───────────────┬──────────────────────────────────────┘
                                                         │ hub.sock, protokol 4, rol "voice"
                                              faustiand: olaylar · kartlar · tur özeti · dikkat
```

- **Bir beyin, birden çok ses ucu.** Ses ucu yalnız duyar ve konuşur (STT/TTS mümkünse cihazda). Anlam, kuyruk ve güvenlik tek yerde, PC'deki `faustian-voice`'da. Telefon ucu mevcut eşleşmiş bağlantıyı kullanır (yeni ağ kapısı yok, 13 madde 5); ses değil **metin** taşır, bu yüzden veri küçük ve gizlidir.
- **`voice` rolü:** CLI gibi `hello` ile bağlanır. Yetkiler: read, message, start, permissions, items. Yok: control (otomatik onay yalnız T2 kapısıyla), Docker yıkıcı katı, `device erase`. Çağrı sınırı telefonla aynı (10 sn'de 30).
- **Abonelik:** `events.subscribe {ask, ask.resolved, chat.state, turn.end, item.ask, job.end, limit}`; kopunca `seq` ile devam (HUB-19).

### 4.2 Hub'dan gereken yeni şeyler

1. **Tur sonu özeti** (`turn.end.summary`): değişen dosya sayısı, test sonucu (biliniyorsa), son mesajın ilk cümlesi, "sahipten istek var mı". Hub hesaplar, LLM'siz. Telefon bildirimi ve arayüz de kullanır.
2. **Dikkat durumu** (`attention.get/set`: serbest, kalabalık, steril, uzakta, sessiz): bütün istemciler paylaşır.
3. **Bildirim yönlendirici + teslim kaydı** (`notice.ack {id, channel, heard}`): bir öğe tek kanaldan gider; sesle duyulana telefon bildirimi gitmez.
4. **Kartta risk sınıfı** (T1/T2/T3) ve kısa başlık.
5. Her yeni işlem için CLI karşılığı (`faustian voice status|mode|queue|brief|focus|stats|say`, `faustian attention`), `ops_coverage` kuralı gereği.

### 4.3 Durum makinesi

```
 KAPALI ──başlat──▶ BEKLİYOR ◀──────────────────────────────┐
                     │ tuş/uyandırma        │ H/B öğesi      │
                     ▼                      ▼                │
                 DİNLİYOR ──söz bitti──▶ DÜŞÜNÜYOR ──▶ KONUŞUYOR
                     ▲                                  │   │ soru sordu
                     │◀──── barge-in (≤300 ms kes) ─────┘   ▼
                     └────────────── 8 sn ──────────── CEVAP BEKLİYOR ──sessiz──▶ park → BEKLİYOR
 Dik eksenler: ODAK (tek ajan, "odaktan çık"a kadar) · KİP (serbest / kalabalık / steril / sessiz)
```

- KONUŞUYOR'da sahip konuşursa ses keser; kesilen öğe "yarım duyuldu".
- ODAK'ta adsız komutlar o ajana gider; B düzeyindeki öbür ajanlar yalnız özete girer, H düzeyi yine söylenir.
- CEVAP BEKLİYOR'da soruya cevap yalnız gramerden alınır (evet/hayır/sonra/tekrar/detay). Başka bir komut gelirse sahip ısrarla sorulmaz: soru park edilir, yeni komut işlenir (sahip konuyu değiştirdi).

### 4.4 LLM nerede, hangi hesapla

- **Gramer ve şablonlar yerel**, LLM gerektirmez; bitiş ve izin cümlelerinin tamamı bunlarla söylenir (en sık iki olay, en düşük gecikme).
- **LLM iki iş için:** serbest komut ayrıştırma ve "ne oldu / Hasan ne yapıyor" özeti.
- **Hesap:** ayarlarda `voice.account`. A seçeneği (prototip ve varsayılan): hub'da araçsız, sürekli uyanık gizli bir "ses yardımcısı" oturumu, sahibin seçtiği hesapla; yeni bir sır gerekmez, kullanım normal hesap ekranında görünür. B seçeneği: sahibin API anahtarlı hesabı varsa doğrudan akan istek (daha hızlı). Limit dolunca (çıkış 12) gramer kipine düşer, ajanların hesabından sessizce pay almaz.
- Ses metni seçilen sağlayıcıya gider; ham ses gitmez (STT cihazdaysa). Bu, ilk açılışta bir kez söylenir; başka soru sorulmaz.

### 4.5 Bugün v2 ile prototip (v3'ten önce)

v2'de gereken her şey var: `chats.list` (durum `permission`), `chat.read`, `chat.follow` (tur başına olay), `chat.send`, `permission.answer` (ajanlara kapalı), `agent.start`, `chat.stop`; CLI'da `faustian permissions` ve `faustian allow`. Sahibin terminalinden çalışan bir istemcinin bu yetkileri zaten var.

- **V0 · Mac'te, kulaklıkla (1 hafta):** ürün dışında küçük bir betik. `faustian chats --json` her 1 sn (ya da `chat.follow`), bitiş ve kart olaylarını şablonla söyler (`say -v Yelda`, macOS'un Türkçe sesi), kulaklık/kısayol tuşuyla yerel STT (ör. whisper.cpp), yalnız sabit gramer: evet, hayır, sonra, tekrar, anlamadım, sus, özetle, "X'e söyle: …". Kuyruk ve "belirsizse işlem yok" kuralı burada denenir; gecikme ve başarı oranı kaydedilir. v2 koduna dokunmaz.
- **V1 · Telefonla (isteğe bağlı, sahip karar verir):** v2 telefon uygulamasına "Sesli" ekranı (`expo-speech` ile TTS, yerel konuşma tanıma), aynı işlemler mevcut bağlantıdan. Plan P2'den sonra v2'ye yeni özellik istemediği için ancak sahip isterse.
- Prototipin çıktısı: §5'teki ölçülerin ilk değerleri ve gerçek Türkçe söz örnekleri (gramer ve gürültü testleri için).

## 5. Başarı ölçüleri

| # | Ölçü | Nasıl | Hedef |
|---|---|---|---|
| S-1 | **Bitti → duyuldu:** hub `turn.end` zamanı → ilk ses örneği | ses istemcisi günlüğü | serbest kipte p50 ≤ 1,5 sn, p95 ≤ 3 sn |
| S-2 | **Kart → duyuldu** | aynı | p50 ≤ 1,0 sn, p95 ≤ 2,5 sn |
| S-3 | Söz bitti → işlem sonucu | aynı | gramer p95 ≤ 1,0 sn; LLM p95 ≤ 3 sn |
| S-4 | Barge-in: sahip başladı → ses durdu | aynı | ≤ 300 ms |
| S-5 | **Komut başarısı**, ilk denemede | kayıtlı Türkçe söz seti, sessiz ve kafe gürültüsü (SNR 5 dB) | sessiz ≥ %90, gürültülü ≥ %75; bir "tekrar" ile ≥ %97 |
| S-6 | **Yanlış işlem** (istenmeyen bir şey yapıldı) | aynı + günlük | T1 ≤ 1/1000; **T2–T3 = 0 (kapı)** |
| S-7 | **Kesme / saat** (H + B düzeyinde söylenen cümle) | günlük | medyan ≤ 4; yoğun saatte ≤ 10 |
| S-8 | "anlamadım/tekrar" oranı | günlük | sözlerin ≤ %10'u |
| S-9 | Kaybolan soru | hub kartları ↔ ses kuyruğu karşılaştırması | 0 |
| S-10 | Çift bildirim (aynı öğe ses + telefon) | `notice.ack` | 0 |
| S-11 | "Ekrana bak" / saat | günlük | ≤ 2 |

Günlük yalnız sahibin okuyabileceği JSONL dosyasıdır; `faustian voice stats --since 1d` özetler. S-5 ve S-6 her gece ölçüm düzeneğinde (S12) sahte ajan + kayıtlı söz + gürültü ile koşar; S-6'daki T2–T3 sıfırı G2'de kesin kapı önerilir.

## Kaynaklar

- Talon belgeleri: https://talonvoice.com/docs/ · Talon değişiklikleri: https://talonvoice.com/dl/latest/changelog.html
- Cursorless: https://github.com/cursorless-dev/cursorless-talon · https://mjtsai.com/blog/2023/11/14/cursorless-is-alien-magic-from-the-future
- Serenade (IEEE Spectrum): https://spectrum.ieee.org/programming-by-voice-may-be-the-next-frontier-in-software-development
- Copilot Voice: https://githubnext.com/projects/copilot-voice · https://visualstudiomagazine.com/Articles/2024/03/04/copilot-voice.aspx
- Home Assistant, yerel önce sonra LLM: https://www.home-assistant.io/blog/2025/09/11/ai-in-home-assistant · https://home-assistant.io/blog/2025/02/13/voice-chapter-9-speech-to-phrase · gecikme sorunu: https://community.home-assistant.io/t/why-prefer-handling-commands-locally-increases-the-time-from-2-5s-to-52s/947662
- Apple, Siri ile bildirimleri seslendirme: https://support.apple.com/102536
- FAA AC 25.1322-1 ve 14 CFR 25.1322: https://www.faa.gov/documentLibrary/media/Advisory_Circular/AC_25.1322-1.pdf · https://www.law.cornell.edu/cfr/text/14/25.1322
- Steril kokpit, 14 CFR 121.542: https://www.law.cornell.edu/cfr/text/14/121.542
- Okuma-geri / duyma-geri ve standart söz: https://skybrary.aero/articles/read-back-or-hear-back · https://skybrary.aero/articles/standard-phraseology
- ARIA canlı bölgeler: https://developer.mozilla.org/docs/Web/Accessibility/ARIA/Attributes/aria-live
- NVDA (girinti tonları, noktalama düzeyi): https://api.nvaccess.org/documentation/changes.html · https://www.deque.com/blog/dont-screen-readers-read-whats-screen-part-1-punctuation-typographic-symbols/
- Google, onaylar ve tekrar: https://developers.google.com/assistant/conversation-design/confirmations · https://medium.com/google-design/you-can-say-that-again-the-role-of-repetition-in-conversation-design-55937ef0f0ba
- Alexa, tek nefes ve kısalık: https://developer.amazon.com/blogs/alexa/post/531ffdd7-acf3-43ca-9831-9c375b08afe0/things-every-alexa-skill-should-do-pass-the-one-breath-test · https://developer.amazon.com/en-US/alexa/alexa-haus/design-principles/be-brief
- OpenAI Realtime VAD ve araya girme: https://developers.openai.com/api/docs/guides/realtime-vad
- Sıra alma (Stivers vd. 2009): https://pubmed.ncbi.nlm.nih.gov/19553212/
- Ses taklidi: https://cs.uwaterloo.ca/~uhengart/publications/oakland23.pdf · https://www.schneier.com/blog/archives/2023/03/fooling-a-voice-authentication-system-with-an-ai-generated-voice.html
- DolphinAttack: https://arxiv.org/abs/1708.09537
- Picovoice Rhino (sabit bağlamlı konuşmadan niyete; Türkçe desteği doğrulanmadı): https://picovoice.ai/docs/rhino/

## Yeni proje görevleri

Boyut (11'deki gibi): S ≤ 2 gün, M 3–5 gün, L 1–2 hafta. Sahibin üç önceliği ilk altı satırda.

| id | iş | boyut | faz | bağlı | kabul ölçütü |
|---|---|---|---|---|---|
| SES-01 | Bitti cümlesi: "ne bitti, senden ne istiyor" şablonları ve tur sonu özeti alanı | M | P1 | HUB-16, HUB-23, CLI-1.18 | Sahte ajan bitince cümle p50 ≤ 1,5 sn'de başlar; 30 örnek cümlenin hepsi ≤ 12 kelime; "istek" alanı varsa öğe kuyruğa girer; tur özeti LLM'siz hesaplanır ve CLI'da `--json` ile görünür. |
| SES-02 | İzin sorusu ve sesli cevap (evet / hayır / sonra / detay) | M | P1 | HUB-24, CLI-1.7 | Kart p50 ≤ 1,0 sn'de okunur; "evet" `permission.answer` çağırır ve `decidedBy: voice` yazar; başka istemci önce cevaplarsa ses sessizce düşer; ikinci bir onay sorusu sorulmaz. |
| SES-03 | Tekrar ve açıklama: tekrar, anlamadım (3 basamak), yavaş, kısaca, detay, "X'inki neydi" | S | P1 | SES-01, SES-02 | 12 tekrar ifadesinin her biri gramerde tanınır; ikinci "anlamadım" çekirdek biçimi, üçüncüsü telefona yazar; hiçbir basamak işlem yapmaz. |
| SES-04 | Bekleyen sorular kuyruğu: kayıpsız, erteleme, "müsaitim", "neler bekliyor" | M | P1 | HUB-24, HUB-19 | Ses istemcisi öldürülüp açılınca kuyruk hub'dan aynen kurulur; 200 olaylık senaryoda kaybolan soru 0; kendiliğinden yeniden sorma öğe başına 15 dk'da ≤ 1. |
| SES-05 | Belirsiz cevapta işlem yok: güven eşiği, karışık evet/hayır, dolgu, sessizlik | S | P1 | SES-02 | Kayıtlı 300 belirsiz söz örneğinde yanlış işlem 0; belirsizde tek "Evet mi, hayır mı?" sonra park; sessizlik hiçbir zaman cevap sayılmaz. |
| SES-06 | Kalabalık ve steril kip: ton + iki kelime, sonra bekle; toplantıda kendiliğinden steril | M | P1 | SES-04, SES-09 | Kalabalık kipte H düzeyi ≤ 2 kelime, B düzeyi sessiz; başka uygulama mikrofonu kullanırken yalnız ton; "söyle" ya da tuş tam cümleyi getirir. |
| SES-V0 | v2 prototipi (Mac + kulaklık): CLI yoklama, `say -v Yelda`, yerel STT, sabit gramer | M | P0 (v2) | — | v2 koduna dokunmadan bitiş ve kart okunur, evet/hayır/tekrar/sonra çalışır; S-1, S-2, S-5 ilk değerleri ve 200 gerçek Türkçe söz örneği raporlanır. |
| SES-V1 | v2 telefon prototipi, "Sesli" ekranı (sahip isterse) | M | P0 (v2) | SES-V0, sahip kararı | Telefona bağlı kulaklıkla V0'daki akışlar mevcut bağlantıdan çalışır; yeni ağ kapısı açılmaz. |
| SES-07 | Hub: dikkat durumu, bildirim yönlendirici, teslim kaydı (tek öğe tek kanal) | M | P1 | HUB-14, HUB-24 | `attention.set` bütün istemcilerde görünür; sesle duyulan öğe için telefon bildirimi 0 (S-10); duyulmayan öğe 10 dk sonra telefona tek bildirim olarak gider. |
| SES-08 | `faustian-voice` istemcisi: `voice` rolü, yetkiler, olay aboneliği, `seq` ile devam | L | P1 | HUB-10, HUB-11, CLI-1.18 | Rol yalnız tanımlı yetkileri alır, Docker yıkıcı katı ve `device erase` reddedilir (çıkış 5); kopma sonrası olay kaybı 0. |
| SES-09 | Durum makinesi, barge-in, yankı giderme, 8 sn cevap penceresi | L | P1 | SES-08 | Barge-in ≤ 300 ms (S-4); Faustian'ın kendi "evet"i girdi sayılmaz (testte 0); kesilen öğe "yarım duyuldu" olarak kalır. |
| SES-10 | Sabit gramer: Türkçe komutlar, karışık terimler, ad ekleri (Hasan'a, Ayşe'ye) | M | P1 | SES-08 | §2.1'deki her satır gramerde; 40 karışık terim normalizasyonu testli; ünlü uyumu yardımcısı 100 adda doğru. |
| SES-11 | LLM niyet katmanı ve ayrı özetleyici (istem enjeksiyonuna kapalı) | M | P1 | SES-10, HUB-27 | Ayrıştırıcı ajan metni görmez (test); özetleyici işlem öneremez; ajan metnindeki enjeksiyon örneklerinde işlem 0; limitte gramer kipine düşer. |
| SES-12 | Güvenlik katları T0–T3, okuma-geri + evet, T3 için telefonda dokunuş, kartta risk sınıfı | M | P1 | HUB-24, SES-02 | T2'de okuma sırasında söylenen "evet" geçmez; T3 sesle hiç tamamlanmaz; S-6 T2–T3 = 0 gece testinde. |
| SES-13 | Kod, fark ve hatayı sesle anlatma; okuma düzeyleri; "ekrana bak" kuralı | M | P2 | CLI-2.1, SES-01 | Fark sembol adlarıyla anlatılır; yığın izi hiç ham okunmaz; "ekrana bak" ≤ 2/saat (S-11) bir haftalık sahip kullanımında. |
| SES-14 | Çok ajan özeti ve sahip başına "ne oldu" imleci | S | P1 | SES-01, SES-04 | 8 ajanlı senaryoda özet ≤ 3 ad + sayı; "ne oldu" yalnız son duyulandan sonrasını söyler. |
| SES-15 | Telefon ses ucu (metin taşır, STT/TTS cihazda) | L | P3 | HUB-20, HUB-21, SES-08 | Telefona bağlı kulaklıkla S-1 p95 ≤ 3,5 sn; ham ses ağdan gitmez; yeni ağ kapısı yok. |
| SES-16 | Ölçüm: `faustian voice stats`, gece testi (kayıtlı söz + kafe gürültüsü) | M | P1 | S12, SES-V0 | S-1…S-11 her gece hesaplanır; T2–T3 yanlış işlem > 0 olursa gece kırmızı. |
| SES-17 | `faustian voice …` ve `faustian attention` komutları, `ops_coverage` | S | P1 | SES-07, SES-08, CLI-1.2 | Her yeni ses işleminin CLI komutu ve altın testi var; `ops_coverage` yeşil. |
