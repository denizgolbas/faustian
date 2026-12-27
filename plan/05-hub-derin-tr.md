## 05 (derin) · Hub, oturumlar, MCP, terminaller ve CLI (sade Türkçe özet)

Bu, `05-agents-terminal-hub-deep.md` belgesinin kısa özetidir. Yalnız plan; henüz hiçbir şey yazılmadı.

### Beş satırda
1. **`faustiand`** her kullanıcı için tek kopya çalışan arka plan servisidir. Gerekince kendisi açılır. Alfada içinde Node hub (Node SEA) ve iki Rust yardımcısı var; **Rust hub ilk günden paralel yazılır** ve kâhin %100 yeşil olunca tek seferde yerini alır (karışık hub çıkmaz): **`faustian-mcp`** (bütün sohbetler için tek MCP sunucusu) ve **`faustian-term`** (bütün terminaller).
2. **Herkes için tek protokol (protokol 4).** Uygulama, CLI, MCP, telefon ve öteki bilgisayarlar aynı `call` / `result` / `event` mesajlarını kullanır. Eski v2 CLI'leri ve MCP istemcileri çalışmaya devam eder.
3. **Sayfalama ilk günden var.** Sohbeti açan istemci yalnız **son 50 öğeyi hafif biçimde** alır (yaklaşık 9 KB). Yukarı kaydırınca `chat.page`, bir diff açınca `chat.body` çağrılır. Sonra yalnız değişenler gelir. Telefonda 1.800 öğelik bir sohbet bugün 15–20 sn'de açılıyor ve 7–8 MB veri gidiyor. Sayfalamayla bu yaklaşık 1.000 kat küçülür.
4. **Oturumlar ve CLI.** Her oturumun açık durumları var. Bunlardan biri yeni: **blocked** (hesap limiti dolmuş). İzin kartına ilk cevap veren kazanır. Kuyruk hub yeniden başlasa da kaybolmaz. Hesap değiştirme `chat.handover` ile yapılır. Her işlem `faustian` CLI'den çalıştırılabilir (`--json`, sabit çıkış kodları, `faustian call <op>`).
5. **Öneri:** P0'da 7 işle başla (4 deneme, Node SEA kilidi, şema hattı, **kâhin düzeneği**). Rust hub kolu (iskelet ve gölge çalışma) P1'de kritik yol dışında paralel yürür; geçiş kapısı ölçütle açılır. Sonra 31 P1 işi şu sırayla yap: protokol → yaşam döngüsü → tel katmanı → oturumlar → transkript ve sayfalama → MCP, terminal, CLI.

### Bu turun kararları
| # | Karar | Neden |
|---|---|---|
| D1 | Bütün terminalleri Rust yardımcısı **`faustian-term`** tutar. Uygulama yalnız çizer. (Tur 1'i değiştirir.) | CLI, telefon ve öteki bilgisayarlar terminale bağlanabilir. Terminal, uygulama çökse ve hub güncellense de yaşar. |
| D2 | Bütün sohbetlere **tek `faustian-mcp serve`** hizmet eder. | Bugün her sohbet ayrı Node MCP süreci açıyor: 22 süreç × 14–15 MB ≈ 320 MB. Her biri ayrıca 0,3 sn açılış maliyeti. |
| D3 | Transkripti **hub tutar**. İstemci hiçbir zaman sohbetin tamamını almaz. | Sayfalama, çökme sonrası kurtarma, sınırlı bellek. |
| D4 | UI, CLI, MCP, telefon ve eşler için **tek mesaj biçimi**. Bugünkü Link biçimiyle bire bir uyumlu. | CLI her şeyi bedavaya kapsar. |
| D5 | Yerel sokette uzunluk önekli çerçeveler, ikili veri desteği. İlk bayt `{` ise eski NDJSON kullanılır. | Terminal baytları ikili veri ister. Eski istemciler bozulmasın. |
| D6 | v2 ile ayrı yaşam: Preview kendi klasörünü ve soketini kullanır. | İki hub aynı soket için kavga etmesin. |
| D7 | Güncelleme = **boşalt → uyut → kaydet → devret**. Ajan süreçleri yeniden başlamada ölür, terminaller yaşar. | Ajanın borularını hub tutuyor. Boruları devretmek Rust hub geçişinde gelir; alfada v2 ile eşit (ajan güncellemede yeniden başlar ve devam eder). |

### Bugünkü sorun (ölçüldü)
- Telefonda sohbet açmak: 53–97 öğe 9–90 ms sürüyor. 1.787 öğe **8,21 MB** ve **19,8 sn**.
- Üç neden var: sohbetin tamamı kuruluyor ve taşınıyor; satır okuyucu karesel (her parçada baştan arıyor); `zlib.deflateSync` hub'ı kilitliyor (yük altında 11,8 sn'ye kadar).
- Her güncellemede bütün `order` dizisi (69,7 KB) yeniden gönderiliyor.
- Son 50 öğe hafif biçimde: 42 KB ham, **9 KB sıkıştırılmış, 1 ms**.

### faustiand nasıl çalışır
- **Tek kopya:** `R/run/faustiand.lock` kilidini kim tutuyorsa hub odur. Soket yalnız buluşma noktasıdır.
- **Açılış:** önce sokete bağlanmayı dener (< 5 ms). Olmazsa `faustiand --detach` başlatır ve `hub.json` dosyası `ready` diyene kadar bekler. 10 sn yalnız "geç başlıyor" eşiğidir: başlatılan süreç yaşadıkça bekleme en çok 60 sn'ye dek sürer; süreç hatayla çıkarsa hemen hata verir.
- **Klasör:** P1–P3'te `R = ~/.faustian-preview`, P4'ten sonra `~/.faustian`. `FAUSTIAN_HOME` bunu ezer.
- **Boşta kapanma:** UI bağlıysa, uyanık sohbet, sıradaki mesaj, iş (10 dk içinde başlayacaksa), telefon/eş erişimi ya da terminal varsa açık kalır. Yoksa `hub.idleMinutes` (varsayılan 10) sonra kapanır. Uyuyan sohbetler hub'ı açık tutmaz.
- **Girişte açılma:** `faustian hub autostart on|off`. Varsayılan kapalı.
- **Log:** 10 MB × 3 dosya döner.
- **Güncelleme:** yeni uygulama `hub.upgrade` çağırır. Hub çalışan turların bitmesini bekler (`maxWaitS` 600), sohbetleri uyutur, terminalleri yardımcıya bırakır (terminal başına 8 MB tampon), kapanır. Yeni hub sohbetleri uyur halde geri yükler. Sonraki mesaj her birini uyandırır. Boşaltma sırasında gelen mesaj kuyruğa girer, kaybolmaz. Telefonlar 1012 koduyla kopar ve yeniden bağlanır.
- **Çökme:** sohbetler `sleeping` (`recovered: true`) olarak geri gelir. Transkript `items.log` dosyasından okunur. Yarım kalan tura "Faustian bu tur sırasında yeniden başladı" notu düşer.
- **Güvenli mod:** 5 dk içinde 3 çökme olursa. Otomatik uyandırma, iş, telefon ve eş kapanır.
- **Hata dayanıklılığı:** tek bir hata hub'ı düşürmez. Ama 60 sn'de 3 yakalanmamış hata olursa hub temiz bir yeniden başlama için kapanır.
- **MCP yardımcısı çökerse:** 0,2 sn, 1 sn, 5 sn, sonra 30 sn arayla yeniden açılır. **Terminal yardımcısı çökerse** terminaller kaybolur.
- **v2 ile birlikte:** Preview hub'ı varsayılan olarak 47322 portunu kullanır (v2: 47321). v3, `role:'window'` isteğine `bye V3_OWNS` ile cevap verir. Protokolü 4'ten eski istemcilerden gelen `quit`/`off` yok sayılır.

### Protokol
- **Çerçeve:** `FHP\x04` ile başlar. Her çerçeve en çok 16 MiB olabilir. Türler: JSON, ikili, ping, pong. NDJSON satırında da sınır 16 MiB.
- **Mesajlar:** `hello`, `welcome`, `call`, `result`, `event`, `cancel`, `ack`, `bye`, `chunk`.
- **Hata kodları ve CLI çıkışları:** `BAD_ARGS` 2, `NOT_FOUND` 4, `REFUSED` 5, `PERMISSION_WAITING` 6, `SKIPPED` 7, `OFFLINE` 8, `TIMEOUT` 124, `DRAINING` 3, **`LIMIT` 12**, **`AUTH` 13**. Geri kalanların hepsi 1.
- **Sürüm:** `protocol` yalnız var olan bir mesajın anlamı değişince artar. Yeni özellikler `features` ile anlaşılır: `page`, `text-delta`, `bin`, `credits`, `term`, `acp-mcp`, `notify`, `limits`, `handover`, `items-ui:2`. Bir işlem ancak 2 küçük sürüm boyunca "eskidi" diye işaretlendikten sonra kaldırılır.
- **Şema:** tek kaynak `schema/hub/*.json`. Rust, TS ve JS kodu `cargo xtask schema` ile üretilir. CI'da `--check` çalışır.
- **Öğeler (items-ui 2):** yeni alanlar `n`, `rev`, `decidedBy`, yeni öğe türü `limit`. Hafif öğe 0,2–1 KB tutar. 16 KB'tan uzun metinler kesilir.

### Sayfalama ve geri basınç
- Gövde önbelleği bütün sohbetler için en çok 32 MB. 8 KB'tan büyük gövdeler diske yazılır. Halka 2.000 işlem ya da 4 MB tutar.
- 1.800 öğelik sohbet hafif biçimde 1–2 MB tutar (bugün 20 MB'tan fazla).
- Değişiklikler toplanıp gönderilir: UI 50 ms, CLI 100 ms, telefon 100–500 ms arayla.
- Kayıt (journal) her öğe bittiğinde ya da en geç 2 sn'de bir yazılır. 1.000 satırda bir sıkıştırılır.
- **Bütçeler:** H-B1 ilk sonuç ≤ 64 KB · H-B2 hub işlemcisi ≤ 20 ms · H-B3 telefonda ilk görüntü LAN'da ≤ 1,0 sn, tünelde ≤ 2,0 sn · H-B4 akış ≤ 2 × metin hızı · H-B5 olay döngüsü hiçbir işlemde 20 ms'den uzun kilitlenmez.
- **Bağlantı başına bayt sınırı:** `ui` 32 MB, `cli` 8 MB, `mcp` 4 MB, telefon 4 MB, eş 8 MB. 30 sn boyunca sınırın üstünde kalan istemci `TOO_SLOW` ile kapatılır.
- **Kredi penceresi:** 256 KB (telefonda 128 KB). 4 öncelik şeridi var. Büyük mesajlar 256 KB'lık parçalara bölünür, böylece izin kartı hiç beklemez.
- **Ajan hiç bekletilmez:** yavaşlık, değişiklikleri birleştirerek karşılanır.
- **Çağrı sınırları:** bağlantı başına aynı anda 64 çağrı. Telefon ve ajan için 10 sn'de 30 çağrı. UI ve CLI için saniyede 1.000.

### Oturum durumları
- **Durumlar:** Starting, Idle, Running, Permission, Cancelling, **Blocked**, Sleeping, Waking, Failed, Closed. Eski istemciler bunları v2'deki `state` adlarıyla görür.
- **İzin kartı:** herkese bir `ask` olayı gider. İlk cevap kazanır, ötekiler "already answered" alır. Ajanlar kart cevaplayamaz. Sohbet kartlarında süre sınırı yok. Durdurma ya da güncelleme açık kartları iptal eder.
- **Limit:** hata metni, `notice` ya da kullanım okuyucusundan anlaşılır. Sohbet Blocked olur. Kuyruk bekletilir, silinmez. Sıfırlanma saatinden 30 sn sonra tekrar denenir. Saat bilinmiyorsa 5, 15, 30, sonra 60 dk arayla denenir. İşlerin sonucu `limited` olur.
- **Hesap değiştirme:** `chat.handover`, `summary` ya da `transcript` modunda. Blocked veya Failed sohbette yalnız `transcript` kullanılabilir. Eski sohbet açık kalır.

### MCP
- Seçim sırası: önce `acp` (ek süreç yok), sonra `http` (127.0.0.1, ek süreç yok), en son `stdio` (küçük bir röle). `mcp.transport` ayarı bu seçimi ezer.
- MCP-over-ACP henüz taslak. Bu yüzden `acp-mcp` özelliğinin arkasında durur, hata olursa `http` kullanılır.
- Belirteçler sohbet başına üretilir, yalnız bellekte durur. Bilinmeyen belirteç 401 alır. `Origin` başlığı reddedilir.

### Terminaller
- Terminaller giriş ekranı (oturum açma kartı), `docker exec` ve kullanıcının terminal paneli için kullanılır. Ajanların PTY'ye ihtiyacı yok.
- Hub yoksa terminal `term.orphanMinutes` (varsayılan 30) boyunca yaşar. Terminal başına 8 MB bayt halkası ve 10.000 satır geri kaydırma var.
- `term.close` önce SIGHUP gönderir, 3 sn sonra SIGKILL. İzleyici 2 MB geride kalırsa anlık görüntü alıp devam eder. `--raw` okuyucu 1 MB geride kalırsa gerçek geri basınç uygulanır.

### CLI (komut ağacının sahibi 11. belge)
- **Hub:** `faustian hub start|stop|restart|upgrade|status|logs|doctor|autostart|tick`
- **Sohbet:** `show --before N --limit N --full`, `follow --since EPOCH:SEQ`, `find`, `body`, `queue`, `sleep|wake|restart|close`, `rename`, `handover --account A [--transcript]`
- **Kart:** `asks [--follow]`, `answer <ask-id> allow|deny`
- **Hesap:** `sessions`, `account signin <A>`, `usage [--refresh] [--history D]`
- **Terminal:** `faustian term ls|open|attach|send|resize|kill|wait`
- **MCP:** `faustian mcp status|clients|servers|stdio`
- **Genel:** `faustian call <op> [--args JSON|-]`, `faustian events`, `ops`. Ayrıca `--root` / `FAUSTIAN_HOME`, `--machine`, `--launch` bayrakları.
- **CI:** `faustiand --foreground --root /tmp/x` ile pencere olmadan çalışır. Çıkış 6 = kart bekledi, 12 = hesap limiti doldu.

### İşler
Boyut: S ≤ 2 gün, M 3–4 gün, L 5 gün. P0 = deneme, P1 = iskelet.

| id | iş | boyut | faz |
|---|---|---|---|
| HUB-01 | Ajanların MCP yeteneklerini yokla | S | P0 |
| HUB-02 | Ortak faustian-mcp denemesi (serve + röleler) | M | P0 |
| HUB-03 | faustian-term denemesi, hub yeniden başlarken PTY yaşasın | M | P0 |
| HUB-04 | Sayfalama prototipi, 1.800 öğe ölçümü | M | P0 |
| HUB-05 | Node SEA açılışı ve tek kopya kilidi | S | P0 |
| HUB-06 | Şema taslağı ve kod üretim hattı | M | P0 |
| HUB-10 | faustian-proto: mesajlar, hata kodları, codec'ler | M | P1 |
| HUB-11 | faustian-hub-client: bağlan, çağır, abone ol, devam et | M | P1 |
| HUB-12 | Yaşam döngüsü: kilit, hub.json, boşta kapanma, log | M | P1 |
| HUB-13 | Tel katmanı: okuyucu, şeritler, parçalama | L | P1 |
| HUB-14 | Oturumları hub'a taşı | L | P1 |
| HUB-15 | ui rolü, pencere protokolünü kaldır | M | P1 |
| HUB-16 | Transkript deposu ve kayıt | L | P1 |
| HUB-17 | Sayfalama işlemleri ve deltalar | L | P1 |
| HUB-18 | Akan metin deltaları, birleştirme | M | P1 |
| HUB-19 | Yeniden bağlanınca devam | M | P1 |
| HUB-20 | Eski telefonlar için hafif yol | M | P1 |
| HUB-21 | Telefon uygulamasında sayfalama | M | P1 |
| HUB-22 | Sohbet adasında sayfalama | M | P1 |
| HUB-23 | Oturum durum makinesi | M | P1 |
| HUB-24 | İzin kartları v3 | M | P1 |
| HUB-25 | Kuyruk yeniden başlamada korunsun | S | P1 |
| HUB-26 | Limit/bakiye: blocked, yeniden deneme | M | P1 |
| HUB-27 | Hesap değiştirme (chat.handover) | M | P1 |
| HUB-28 | Çökme kurtarma ve güvenli mod | M | P1 |
| HUB-29 | Yerinde güncelleme | M | P1 |
| HUB-30 | v2 ile birlikte yaşama | S | P1 |
| HUB-31 | faustian-mcp üretim sürümü | L | P1 |
| HUB-32 | MCP belirteçleri ve izinleri hub'a | S | P1 |
| HUB-33 | faustian-term üretim sürümü | L | P1 |
| HUB-34 | Oturum açma kartı ve docker exec | M | P1 |
| HUB-35 | Rust CLI: v2 komutları, JSON v1, çıkış kodları | L | P1 |
| HUB-36 | Yeni CLI komutları (hub, term, mcp, call…) | M | P1 |
| HUB-37 | Geri basınç testleri | M | P1 |
| HUB-38 | Uyumluluk paketi (v2 CLI, telefon, eş) | M | P1 |
| HUB-39 | Gözlem: hub.metrics, hub doctor | S | P1 |
| HUB-40 | Ölçümü bench düzeneğine ekle (phone-open-1800) | S | P1 |
| HUB-41 | Kâhin düzeneği: v2 kara kutu hub testleri değiştirilmeden `--hub=node|rust` | M | P0 |
| HUB-42 | Rust hub iskeleti (`hub-*` crate'leri) ve paralel port | L | P1 (kritik yol dışı) |
| HUB-43 | Rust hub gölge çalışma: sahibin günlük kullanımında bayrakla, fark kaydı | M | P1→P3 |
| HUB-44 | Hub geçiş kapısı: kâhin %100, iletim tablosu boş, H-B5 ve bellek, 3 Preview gölgede sıfır gerileme | S | kapı |

### Sahibe sorular (önerilen yanıtla)
1. **Çalışan tur varken güncelleme:** turların bitmesini bekleyelim mi? → Evet, kullanıcıya "Şimdi güncelle" seçeneği de verilsin.
2. **Hub bilgisayar açılınca başlasın mı?** → İsteğe bağlı olsun, varsayılan kapalı.
3. **Telefonlar için aracı (relay) sunucu 3.0'da olsun mu?** → Hayır, 3.0'dan sonra.
4. **MCP-over-ACP (taslak) kullanılsın mı?** → Evet, `acp-mcp` özelliğinin arkasında, `http` yedekte.
5. **Aynı araçta hesap değişince oturum dosyası kopyalansın mı?** → Hayır, yalnız handover.
6. **Telefonda ve öteki bilgisayarlarda terminal olsun mu?** → P3'te izinle salt okunur, yazma 3.0'dan sonra.
7. **Limit sıfırlanınca otomatik yeniden deneme varsayılan açık mı olsun?** → Evet, kuyrukta mesaj olan sohbetlerde, bildirimle.
8. **Sohbetlerin kopyası diskte tutulsun mu?** → Evet, yalnız sahibi okuyabilsin, sohbetle birlikte silinsin. Kapalı sohbetler varsayılan 30 gün tutulsun.
