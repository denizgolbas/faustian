# Deneme S5 (nbhdjh): uygulama paketinde Node SEA hub ve ortak Rust `faustian-mcp`

Atılacak deneme kodu. Soru: v2 hub'ı tek dosyalık Node (SEA) olarak uygulama paketinden çalışır mı, tek kopya kilidi tutar mı, ve bütün sohbetlere tek bir Rust `faustian-mcp serve` süreci yeter mi? Tur 2 alt işleri: HUB-01, HUB-02, HUB-05.

Ölçüm makinesi: Apple Silicon Mac (arm64), macOS 26, Node 24.18.0, Rust 1.100.1. Linux: Docker `node:24-bookworm-slim` (aarch64, Node 24.24.0). **Not:** Ölçümlerin büyük kısmı, makinede başka ajanların işleri sürerken yapıldı (yük ortalaması 140–630). Zamana bağlı sonuçlar bu yüzden ikiye ayrıldı: sakin koşu ve yük altındaki koşu.

## 1. Sonuç (kabul ölçütleri)

| Ölçüt | Sonuç |
|---|---|
| Hub paketten başlıyor | **Evet.** `Faustian.app/Contents/Resources/bin/faustiand` (macOS) ve `faustian/bin/faustiand` (Linux, Docker). v2 `link-hub` testi paketteki SEA'ya karşı 41/41. |
| Rust faustian-mcp akış testlerini geçiyor | **Evet** (Node hub, stdio röle, sock). Sakin koşu 8/9 dosyaydı: `agent-browser` 68/74 düştü (uzun soket yolu, §5 madde 1). Düzeltmeden sonra `agent-browser` tek başına koşuldu, 74/74. "9/9, 596" bu ikisinin birleşimi; öbür sekiz dosya düzeltilmiş ikiliyle sakin bir koşuda yeniden koşulmadı. İnceleme düzeltmelerinden sonra `mcp-server` 42/42 ve `mcp-agents` 81/81 yeniden geçti (§3.1). |
| Paketli Node + hub boyutu, B18 ile karşılaştırma | **Raporda (§4).** faustiand arm64: 121,1 MB ham, 38,3 MB gzip. B18 kapısı (mimari başına ≤ 130 MB indirme) için hub tek başına bütçenin ~%30'u. |
| T-0.4: v2 hub testleri SEA hub'a karşı yeşil | **Neredeyse.** Sakin koşuda 23 dosyadan 22'si yeşil (940/941 kontrol). Düşen tek kontrol `devices-hub.test.js:49`; bu kontrol `welcome.built`'i v2'nin diskteki `remote/hub.js` dosyasının mtime'ıyla karşılaştırıyor, yani paketlenmiş hiçbir hub geçemez (§5 madde 2). Yük altındaki koşularda ayrıca zamana bağlı düşmeler var (§3). |
| HUB-01: 7 aracın `initialize` tablosu plan klasöründe | **6/7.** Tablo: `plan/05-hub01-mcp-yetenekleri-tr.md`. Antigravity, sahibin kuralı yüzünden başlatılmadı (§6). |
| HUB-02: `link-hub` ve `mcp-agents` üç taşımada tek `serve` ile; RSS | **Düzeltildi, yeniden koşuldu.** İlk turdaki "HTTP" ve "ACP" satırları aslında soket üstünden koşmuştu (kâhinin seçenek ayrıştırma hatası, §3). Düzeltmeden sonra, gerçekten seçilen taşımayla: `mcp-agents` 81/81 ve `mcp-server` 42/42, sock, HTTP ve ACP'nin üçünde de geçti, her biri tek `serve` ile (§3.1). `link-hub` hiç MCP sunucusu başlatmadığı için taşıma hakkında bir şey göstermez; yalnız hub'ın etkilenmediğini gösterir. Bellek: 20 sohbetle `serve` 1,9 MB RSS / 4,6 MB phys_footprint; tek röle 1,9 MB RSS / 1,2 MB phys_footprint (§4.2; bu ölçüm taşımayı kendi argümanıyla seçtiği için ilk turda da doğruydu). |
| HUB-05: SEA 3 işletim sisteminde paketten; 10 paralel başlatıcı → 1 hub; `hub.json`; eski soketi yalnız kilit sahibi siler | **macOS ve Linux: 11/11.** Windows bu makinede denenemedi (§6). |

## 2. Ne yapıldı

```
spikes/nbhdjh/
  sea/       faustiand: Node SEA (esbuild ile tek dosya: v2 hub + Link + işler), tek kopya kilidi, hub.json
    entry.js       giriş: kilit → eski soket → hub.json → v2 remote/hub.js; runner.js/tick.js ve diskteki betikler
    lock.js        kilit: macOS O_EXLOCK (flock), Linux soyut soket, Windows adlı boru; hepsini süreç ölünce OS bırakır
    build.sh       paket: esbuild → SEA blob → postject → Faustian.app (LSUIElement) içine imzalı kopya
    lock-test.js   HUB-05 testi;  linux-docker.sh: aynı paket ve test Docker'da Linux'ta
  mcp/       Rust faustian-mcp (1,0 MB): serve + stdio röle; ops.json v2 ops tablosundan üretilir (gen-ops.js)
    src/hub.rs     Link istemcisi (NDJSON, hello/welcome/call/result/bye), token başına tek hub bağlantısı
    src/tools.rs   server.js'in MCP anlamı satır satır: sürümler, izinlere göre araç listesi, görüntü, hata metinleri, wait süreleri
    src/serve.rs   tek süreç: R/run/mcp.sock (stdio röleleri + hub'ın ACP rölesi), 127.0.0.1 Streamable HTTP, mcp.lock, mcp.json
    src/relay.rs   `faustian-mcp stdio`: serve yoksa başlatır, satırları kopyalar (araç mantığı yok)
  oracle/    kâhin: v2 testleri DEĞİŞTİRİLMEDEN, --hub=node|sea --mcp=node|rust ile
    preload.js     NODE_OPTIONS=--require: `<node> remote/hub.js` ve `<node> mcp-server/server.js` başlatmalarını yönlendirir
    run.js, matrix.sh, rss-20.js (bellek ölçümü)
  probe/hub01-probe.js   HUB-01: 7 aracın ACP initialize yoklaması (boş HOME ile)
```

Kâhin, plandaki `--hub=node|rust` düzeneğinin ilk hâlidir: v2'nin 23 kara kutu hub testi ve MCP testleri hiç değişmeden SEA hub'a ve Rust MCP'ye karşı koşar. Rust hub gelince yalnızca `--hub=<yol>` değişir.

## 3. Test matrisi

Sakin koşu (yük düşükken):

| Hub | MCP | Dosya | Sonuç |
|---|---|---|---|
| node | node (v2 temel) | 23 hub testi | 23/23 yeşil, 941 kontrol |
| **SEA** | node | 23 hub testi | 22/23, 940/941; `devices-hub` 15/16 (`welcome.built`, §5 madde 2) |
| node | **Rust, stdio röle (sock)** | 9 MCP dosyası | 9/9 yeşil, 596 kontrol (`agent-browser` 74/74, uzun yol düzeltmesinden sonra) |

Yük altındaki koşular (yük ortalaması 150–630; başka ajanların derlemeleri, simülatörleri, Docker VM'i):

| Hub | MCP | Dosyalar | Yeşil dosya | Kontrol (geçen / düşen) | `link-hub` | `mcp-agents` | Düşen kontroller |
|---|---|---|---|---|---|---|---|
| SEA | node | 23 hub testi | 20/23 | 887 / 4 | ✓ | ✓ | ...and its window answered in under 200 ms; compressing a whole chat does not hold up the hub 1339 answers, longes; the agent was asked to cancel first; the hub says when its code was written, for a newer build to replace i |
| SEA | Rust sock | 9 MCP | 8/9 | 595 / 1 | ✓ | ✓ | the reloaded window follows it again (whole first, with the earlier te |
| SEA | ~~Rust HTTP~~ → **sock** † | 9 MCP | 8/9 | 595 / 1 | ✓ | ✓ | the reloaded window follows it again (whole first, with the earlier te |
| SEA | ~~Rust HTTP (2. koşu)~~ → **sock** † | 9 MCP | 6/9 | 543 / 3 | ✓ | ✓ | real processes: a stand-in agent with a background child is not put to; the agent was asked to cancel first; the stable command starts the server |
| SEA | ~~Rust ACP~~ → **sock** † | 9 MCP | 6/9 | 504 / 2 | ✗ | ✗ | removing a client cuts it off within a second not connected: run "Faus; the agent was asked to cancel first; yarıda kaldı: link-hub.test.js |
| SEA | ~~Rust ACP (2. koşu)~~ → **sock** † | 9 MCP | 8/9 | 595 / 1 | ✓ | ✓ | the reloaded window follows it again (whole first, with the earlier te |
| SEA | Rust sock (2. koşu) | 9 MCP | 7/9 | 595 / 1 | ✓ | ✓ | the reloaded window follows it again (whole first, with the earlier te; yarıda kaldı: sleep.test.js |
| node | Rust sock | 9 MCP | 6/9 | 538 / 7 | ✓ | ✓ | an agent sees its tools and the browser's, never answer_permission; an unlisted command makes the run "needs you" null; create_project requires folder and title, and says where an agent may ; real processes: a stand-in agent with a background child is not put to; real processes: its agent process and its MCP server are ended; the stable command starts the server; with agentsMayCreate on, an agent also sees create_project |
| node | ~~Rust HTTP~~ → **sock** † | 9 MCP | 7/9 | 544 / 1 | ✓ | ✓ | the stable command starts the server; yarıda kaldı: jobs-hub.test.js |
| node | ~~Rust ACP~~ → **sock** † | 9 MCP | 6/9 | 509 / 5 | ✓ | ✓ | an agent creates a project in its own folder not allowed: agents may n; an unlisted command makes the run "needs you" null; the agent was asked to cancel first; the stable command starts the server; with the setting on, an agent is offered create_project |

† **Düzeltme (inceleme):** Bu altı satır HTTP ve ACP diye koşuldu ama **soket üstünden koştu**. `oracle/run.js` seçenekleri `=` ile bölüp yalnız iki parçayı tutuyordu; `--mcp-args="stdio --via=http"` böylece `stdio --via` oldu ve `faustian-mcp` varsayılan soket taşımasına düştü. Bunu ele veren: gerçek HTTP'de jetonsuz bir röle o zaman 401 alırdı ve `mcp-server`'ın "no token" kontrolü geçemezdi, ama bu koşularda geçti. Satırlar yük altındaki soket koşularının sonucu olarak kalıyor; gerçek HTTP ve ACP sonuçları §3.1'de.

Yük altındaki düşmeler zamana bağlı kontroller: 200 ms'lik pencere ölçümleri, `settle()` (450 ms) sonrası ayarın hub'a ulaşmış olması, 1,8 sn'lik iş zaman aşımında ajanın başlamış olması, v2 Node sunucusunun `sh` üstünden 5 sn'de açılması ("the stable command starts the server": Rust yolu değil, test onu doğrudan çalıştırıyor). Aynı dosyalar sakin koşuda geçti ve düşen kontroller koşudan koşuya değişti; hiçbiri bir taşımaya bağlı değil.

Bir istisnaya dikkat: `jobs-hub`'daki "the reloaded window follows it again" kontrolü yük altında yalnız SEA hub'lı koşularda düştü (4 kez), Node hub'lı koşularda hiç düşmedi. Sakin SEA koşusunda `jobs-hub` 74/74 geçti. SEA'ya özgü bir zamanlama farkı olabilir (pencere yeniden bağlanırken SEA hub'ın yanıtı); sakin bir makinede tekrar bakılmalı.

Yukarıdaki tablonun `link-hub` ve `mcp-agents` sütunları yalnız soket taşımasını gösterir (†). `link-hub` MCP sunucusu başlatmaz; taşıma hakkında bir şey söylemez.

"Tek `serve`": Her test dosyası kendi HOME'unda (veri kökünde) çalışır. Kâhin günlüğüne göre her veri kökünde aynı anda tek `serve` vardı (mcp.lock) ve o kökteki bütün sohbetler (testte 1–9 oturum) ona bağlandı. Testin yeni sohbet oturumları tek süreçte toplandı; v2'de her biri ayrı bir Node süreciydi.

### 3.1 Gerçek HTTP ve ACP koşuları (inceleme düzeltmelerinden sonra)

Kâhinin seçenek ayrıştırması düzeltildi (§5.1). Taşımanın gerçekten seçildiği, `serve`'in çıkışta yazdığı taşıma sayaçlarıyla doğrulandı. Koşulan: Node hub, `faustian-mcp` debug derlemesi, her seferinde tek dosya. Günlükler: `logs/real-*.txt`.

| Taşıma | `mcp-server` | `mcp-agents` | `serve` süreci | Trafik (kâhin günlüğü, `mcp-server` / `mcp-agents`) |
|---|---|---|---|---|
| sock (stdio röle) | 42/42 | 81/81 | her dosyada 1 | 8 / 8 stdio oturumu, HTTP 0, ACP 0 |
| HTTP (Streamable HTTP) | 42/42 | 81/81 | her dosyada 1 | 55 / 97 HTTP isteği, stdio 0, ACP 0 |
| ACP (`mcp/message` çerçeveleri) | 42/42 | 81/81 | her dosyada 1 | 47 / 89 ACP çerçevesi, stdio 0, HTTP 0 |

- HUB-02 ölçütü (`mcp-agents` üç taşımada tek `serve` ile) bu koşularla karşılanıyor. `link-hub` MCP sunucusu başlatmadığı için bu tabloda yok.
- HTTP'de jetonsuz istek artık stdio gibi yanıtlanıyor (§5.1). İlk düzeltilmemiş sürüm bu yüzden `mcp-server`'da 25. kontrolde asılı kalıyordu.
- Kâhin HTTP oturum süresini testte 60 sn'ye indiriyor. Testler rölelerini öldürdüğü için DELETE gelmiyor; böylece `serve` testten sonra 10 dk değil, ~1 dk içinde çıkıyor. 5 sn'de bir akış takıldı (§5 madde 10).
- SEA hub ile ve bütün MCP dosyalarıyla gerçek HTTP/ACP koşusu bu turda yapılmadı. Koordinatör yükü düşük tutmayı istedi: tek dosya, Node hub, SEA yeniden derlenmedi.

## 4. Ölçümler

### 4.1 Boyut (B18)

| Parça | Ham | Sıkıştırılmış |
|---|---|---|
| Node 24.18.0, evrensel (x64 + arm64) | 244,3 MB | — |
| Node arm64 tek mimari (`lipo -thin`) | 121,0 MB | — |
| SEA blob (hub + Link + işler, kod önbelleğiyle) | 1,0 MB | 0,26 MB (gzip -9) |
| esbuild paketi `faustiand.js` | 0,99 MB | — |
| **faustiand (arm64, blob gömülü, imzalı)** | **121,1 MB** | **38,3 MB** (gzip -9) |
| Faustian.app (faustiand + telefon sayfaları 0,25 MB), zip | — | 38,6 MB |
| faustiand Linux aarch64 | 119 MB | — |
| Rust faustian-mcp (arm64, release, strip) | 1,0 MB | 0,48 MB (gzip -9) |

B18 ile karşılaştırma: kapı mimari başına **≤ 130 MB indirme**; v2 bugün 210–230 MB. Node SEA hub tek başına ~38 MB sıkıştırılmış indirme ekler, yani bütçenin ~%30'u; kurulu boyutta ise 121 MB. Hub'ın kendi kodu bunun yalnızca 1 MB'ı; geri kalanı Node çalışma zamanı (V8 + ICU + OpenSSL). Sonuç:
- Node SEA hub ile B18 tutulabilir ama editör + GPUI + diğer ikililere ~90 MB kalır.
- Ucuz kazanç: `small-icu` ile derlenmiş bir Node (tam ICU ~30 MB) ve `--without-inspector --without-npm`; bu denemede ölçülmedi.
- Rust hub (paralel iz) bu 38 MB'ın neredeyse tamamını siler; `faustian-mcp` 0,5 MB sıkıştırılmış.
- Evrensel macOS paketi iki mimari taşır: SEA'yı evrensel Node'a gömmek çalışmadı (süreç 137 ile öldü); mimari başına ince ikili gerekli (§5.4).

### 4.2 Bellek: tek `serve`, 20 sohbet (HUB-02)

Gerçek v2 hub'ı (SEA), v2'nin sahte penceresi, 20 sohbet; her sohbet `initialize` + `list_chats` çağırır, sonra ölçülür (`ps` RSS ve macOS `footprint` phys_footprint).

| Düzen | 20 sohbet yanıtladı | serve RSS | serve phys_footprint | tek röle RSS | tek röle phys_footprint | toplam RSS (süreç) | toplam phys_footprint |
|---|---|---|---|---|---|---|---|
| v2: 20 × `node server.js` | evet | — | — | 36,1 MB | 16,0 MB | 737,1 MB (20) | 321,0 MB |
| Rust: serve + 20 stdio röle | evet | 1,8 MB | 3,9 MB | 1,9 MB | 1,2 MB | 31,0 MB (21) | 28,8 MB |
| Rust: serve, 20 HTTP oturumu | evet | 1,9 MB | 4,5 MB | — (0 süreç) | — | 1,9 MB (1) | 4,5 MB |
| Rust: serve, 20 ACP sohbeti | evet | 1,9 MB | 4,6 MB | — (0 süreç) | — | 1,9 MB (1) | 4,6 MB |

- v2'nin 20 Node MCP sunucusu 321 MB phys_footprint tutuyor; ortak Rust `serve` 4,6 MB. **~70 kat az.** B19'un "5 sohbette ortak MCP ≤ 25 MB" hedefi rahatça tutuluyor.
- HUB-01'e göre 7 aracın 6'sı `http` ya da `acp` diyor; bu araçlarda sohbet başına MCP süreci **sıfır**.
- SEA hub'ın kendisi aynı ölçümde (20 sohbet bilinirken) 47,8 MB RSS / 26,0 MB phys_footprint. B13 (bütün ağaç boşta ≤ 150 MB) için hub payı makul.

### 4.3 Tek kopya kilidi ve hub.json (HUB-05)

`sea/lock-test.js`, paketteki faustiand ile:

| Kontrol | macOS | Linux (Docker) |
|---|---|---|
| 10 başlatıcı aynı anda → tam 1 kilit sahibi, 9'u "meşgul" çıkar | ✓ | ✓ |
| Tam 1 süreç çalışmaya devam eder, o da hub'dır | ✓ | ✓ |
| `hub.json`: `state: ready`, canlı pid, soket ve kilit adı, `build: node-sea`; yalnız sahibi okur (0600) | ✓ | ✓ |
| Hub yaşarken gelen başlatıcı 0 ile çıkar, soket dosyasına dokunmaz | ✓ | ✓ |
| SIGKILL sonrası soket dosyası kalır (eski) | ✓ | ✓ |
| Kilit başka süreçteyken başlatıcı eski soketi silmez, çıkar | ✓ | ✓ |
| Kilit boşalınca sonraki başlatıcı eski soketi temizler ve hizmet verir | ✓ | ✓ |
| Kapanan hub `hub.json`'a `stopping` yazar | ✓ | ✓ |

Kilit türleri, hepsi süreç ölünce OS tarafından bırakılır, pid tahmini yok:
- macOS: `open(O_EXLOCK | O_NONBLOCK)`. Node `fs.constants`'ta adı yok ama libuv bayrağı olduğu gibi geçiriyor; native eklenti gerekmedi.
- Linux: soyut ad alanında dinleyen soket (`\0faustiand-<kullanıcı>-<hash>-lock`); dosyası yok, bayatlamaz.
- Windows: adlı boru (`\\.\pipe\…-lock`); kod yazıldı, **denenmedi**.

Açılış süresi (başlatma → `hub.json` `ready`, 5 soğuk açılışın ortancası): macOS 600 ms ve Linux 2,0 sn, ikisi de **yük altında** (yük ortalaması ~250). Sakin makinede ölçülmedi; bu sayılar üst sınır sayılmalı.

### 4.4 HUB-01: ajanların MCP yetenekleri

Tablo plan klasöründe: `plan/05-hub01-mcp-yetenekleri-tr.md` (`probe/hub01-probe.js` üretir).

| Araç | CLI sürümü | ACP yolu | ACP sürümü | agentInfo | mcp `http` | mcp `sse` | mcp `acp` | `loadSession` | Not |
|---|---|---|---|---|---|---|---|---|---|
| Claude Code | 2.1.337 (Claude Code) | claude-agent-acp 0.116.0 | 1 | @agentclientprotocol/claude-agent-acp 0.116.0 | ✓ | ✓ | ✓ | ✓ | 30964 ms; mcpCapabilities = `{"http":true,"sse":true,"acp":true}` |
| Codex | codex-cli 0.174.0 | codex-acp 2.13.0 | 1 | @agentclientprotocol/codex-acp 2.13.0 | ✓ | ✗ | ✓ | ✓ | 27481 ms; mcpCapabilities = `{"acp":true,"http":true,"sse":false}` |
| Gemini CLI | 0.72.1 ¹ | native `--acp` | 1 | gemini-cli 0.72.1 | ✓ | ✓ | ✗ | ✓ | 100819 ms; mcpCapabilities = `{"http":true,"sse":true}` |
| Grok | grok 1.0.106 (f5c6f2a85b5a) [stable] | native `agent stdio` | 1 | — | ✓ | ✓ | ✗ | ✓ | 17570 ms; mcpCapabilities = `{"http":true,"sse":true}` |
| OpenCode | 1.19.6 | native `acp` | 1 | OpenCode 1.19.6 | ✓ | ✓ | ✗ | ✓ | 41813 ms; mcpCapabilities = `{"http":true,"sse":true}` |
| DeepSeek (on OpenCode) | 1.19.6 ¹ | native `acp` + DeepSeek model | 1 | OpenCode 1.19.6 | ✓ | ✓ | ✗ | ✓ | 92958 ms; mcpCapabilities = `{"http":true,"sse":true}` |
| Antigravity | (not run) | native `acp` | — | — | — | — | — | — | not started: owner rule (never use the Antigravity account; its sign-in is in the system keyring, which an empty HOME does not hide) |

¹ `--version` bu koşuda yük yüzünden 20 sn'de yanıt vermedi; bu iki sürüm elle yazıldı: aynı gün ayrı bir `--version` çağrısından ve `initialize` yanıtındaki `agentInfo`'dan.

Önemli sonuçlar:
- **codex-acp 2.13.0 da `acp: true` diyor.** Plan (05-deep §1) bunu bilinmiyor diye bırakmıştı. Claude ve Codex için sohbet başına süreç sıfır: MCP-over-ACP.
- Gemini, Grok, OpenCode, DeepSeek: `http` var, `acp` yok → Streamable HTTP ile yine sıfır süreç.
- Hiçbir araç yalnız stdio'ya muhtaç değil. stdio rölesi bugün yalnız dış istemciler (Claude Desktop, Cursor…) için gerekli.

## 5. Bulgular (plan için)

1. **Uzun Unix soket yolları.** macOS'ta Node (libuv), `sun_path`'tan (104 bayt) uzun yolları `sun_len` ile bağlıyor; Rust std bunları reddediyor. v2 testlerinin geçici HOME'ları tam 104–108 bayt. Rust istemci `connect(2)`'yi uzun sockaddr ile kendisi yapmalı (`hub.rs::connect_unix`), yoksa Node hub'ı bulamaz. v3 hub'ın kendi soketleri için kural: kısa yol, ya da aynı uzun-sockaddr yöntemi.
2. **`welcome.built` (düzeltildi: 0 değil).** İlk raporda "SEA'da 0" yazmıştım; bu ölçülmemişti ve yanlıştı. `oracle/built.js` ile gerçek değer: SEA hub `built = 1798118332209.769` gönderiyor, bu faustiand ikilisinin mtime'ı (Node'un SEA belgesindeki gibi gömülü ana betikte `__filename` = `process.execPath`). Node hub ise v2'nin `remote/hub.js` mtime'ını gönderiyor. `devices-hub.test.js:49` değeri v2'nin diskteki `remote/hub.js` mtime'ıyla karşılaştırdığı için **paketlenmiş hiçbir hub** bu kontrolü geçemez, ne gönderirse göndersin; bu bir SEA kusuru değil, testin dosya düzenine bağlı olması. v2'nin "daha yeni derleme eskisini değiştirir" kuralı SEA'da çalışır (ikili yeniden kurulunca mtime artar). v3'te bu kural yine de sürüm/protokolle yapılmalı (05-deep §2.6); bu kontrol kâhine girerken "paketli hub" durumunu bilmeli.
3. **SEA ve `process.execPath`.** v2 kodu kendi betiklerini `<execPath> <dir>/x.js` diye başlatıyor (iş koşucusu, alarm, MCP sunucusu). SEA'da `execPath` faustiand olduğundan giriş noktası bu biçimleri tanıyıp gömülü modüle yönlendiriyor (`entry.js`). Gömülmeyenler (v2 `mcp-server/server.js`, iş koşucusunun yerleşik MCP sunucusu için) pakette yok: Rust `faustian-mcp` bunun yerine geçmeli.
4. **`__dirname` ile okunan dosyalar.** esbuild paketinde `__dirname` ikilinin klasörü oluyor; `jobs/schema.json` ve telefon sayfaları (`media/`) pakete kopyalanmalı (`build.sh`).
5. **Evrensel Node + SEA: yalnız denenen yol çalışmadı.** Blob evrensel (iki mimarili) ikiliye doğrudan gömülünce süreç 137 ile öldü; `lipo -thin` ile tek mimariye indirince çalıştı. Her dilimi ayrı inceltip blob'u gömmek ve sonra `lipo -create` ile birleştirmek **denenmedi**; "evrensel olmaz" demek fazla. B18 zaten mimari başına olduğu için mimari başına ince faustiand sonucu geçerli.
6. **HTTP'de token türü.** server.js "ajan mı, dış istemci mi" kararını hangi ortam değişkeninin dolu olduğundan veriyor; HTTP'de yalnız bearer var. Denemede `Faustian-Token-Kind: chat|client` başlığı kullanıldı (hub, sohbetin `mcpServers` girişine yazar). Üretimde hub token türünü zaten bilir; `serve` hub'a sorabilir.
7. **v2 hub'da "adına çağır" yok.** Plan, `serve`'in hub'a tek bağlantıyla `as: <token>` göndermesini öneriyor; v2 hub bunu bilmediğinden deneme her token için ayrı Link bağlantısı açıyor (aynı süreçte, son oturum kapanınca kapanıyor). Rust hub'da tek bağlantı + `as` ile yapılmalı.
8. **MCP-over-ACP zarfı (bilgi).** SDK (`@agentclientprotocol/sdk` `mcp/core.js`): `mcp/message {serverId, requestId, method, params:{_meta:{protocolVersion:"2026-07-28", clientCapabilities}}, sessionId?, toolCallId?}` → `{result}` ya da `{error}`. `serve` bunu `mcp.sock` üstünde hub çerçevesi olarak alıyor; `server/discover` da yanıtlanıyor.

9. **Derlenmiş araç tablosu eskir.** `ops.json` v2'nin ops tablosundan derleme anında üretiliyor. Bu deneme sürerken v2'ye yeni bir araç (`set_chat_option`) eklendi ve `mcp-server` testi "Unknown tool" ile düştü; tablo yeniden üretilince geçti. Planın "`serve` araç tablosunu hub'dan alır (`hub.ops`), derlenmiş tablo yok" kararını doğruluyor (05-deep §5.2).
10. **HTTP oturumu süresi dolunca durumsuz devam.** Oturum (`Mcp-Session-Id`) artık süre aşımıyla düşüyor (aşağıda §5.1). Testte süre 5 sn'ye indirilince, süresi dolmuş oturumdan sonraki durumsuz bir istek (`mcp-agents`: ajanın başlattığı ajan için telefondan "İzin ver") yanıt vermeden kaldı; süre 60 sn ve 10 dk iken geçti. Nedeni bulunmadı. Durumsuz istekte her çağrı yeni bir hub bağlantısı açıyor; hub'ın bağlantıya bağlı tuttuğu bir durum (soru, hız sınırı) olabilir. HUB-31'de bakılmalı.

### 5.1 İnceleme sonrası düzeltilenler (kod)

- **Kâhin taşımayı seçemiyordu:** `oracle/run.js` seçenekleri ilk `=`'ten bölüyor artık (`--mcp-args="stdio --via=http"` bozulmuyor). `serve` çıkışında taşıma başına trafiği yazıyor, kâhin bunu basıyor (§3.1); böylece hangi taşımanın gerçekten koştuğu günlükte görünüyor.
- **HTTP'de jetonsuz istek:** artık stdio ve ACP gibi davranıyor: `initialize` ve `tools/list` yanıtlanıyor, araç çağrısı "not connected" diyor (eskiden 401 ve `id: null`; v2 test istemcisi bunu bekliyordu, test asılı kalıyordu).
- **HTTP oturumları:** yalnız hub'ın kabul ettiği jeton için açılıyor (`whoami` başarılıysa); 10 dk istek gelmeyince düşüyor (`FAUSTIAN_MCP_HTTP_IDLE_MS`); en çok 256 (en eski düşer). Uydurma 300 jetonla `initialize` → 0 oturum; boşta çıkış 3 sn'de geldi. Oturum dışındaki istekler sürümü `MCP-Protocol-Version` başlığıyla söylüyor; röle süresi dolmuş oturumda 404 alınca oturumsuz bir kez yeniden dener.
- **`Host` denetimi:** yalnız `127.0.0.1:<port>`, `localhost:<port>`, `[::1]:<port>`; başka Host 403. `Bearer` şeması büyük/küçük harf duyarsız.
- **Oturum kimliği:** `/dev/urandom` okunamazsa artık tahmin edilebilir bir yedek üretilmiyor; oturum açılmıyor.
- **Uzun soket yolu:** üst sınır 252 bayt (253'te `sun_len` taşıyordu); soket `FD_CLOEXEC`; engelleyen `connect(2)` `spawn_blocking`'de; hub bağlantı havuzu artık bağlanırken genel bir kilit tutmuyor (iki eş zamanlı ilk çağrı ikisi de bağlanabilir, ikincisi birincinin bağlantısını kullanır).

### 5.2 Üretim maddeleri için bulgular (kod değişmedi)

Bu deneme kodu atılacak; aşağıdakiler HUB-12, HUB-31 ve 5xfp0y (paket) için kural olarak plana girmeli.

- **Bırakılan port ve jetonlar.** `serve` HTTP'yi `127.0.0.1:0`'a bağlıyor ve boşta ya da çöküşte çıkıyor. Bir ajanın `mcpServers` girişi eski portu göstermeye devam ederse sohbet jetonunu o portu sonradan alan sürece (başka bir yerel kullanıcınınki olabilir) gönderir. Kural gerekli: port faustiand'ın ömrü boyunca sabit kalsın ve `serve` yeniden başlarken aynı portu geri alsın; alamazsa jetonlar döndürülsün ve ajanlara yeni giriş verilsin; ya da HTTP yerine sahibine özel bir Unix soketi/boru kullanılsın.
- **Linux kilidi soyut soket.** Soyut adların sahibi ve izni yok: aynı ağ ad alanındaki başka bir yerel kullanıcı adı önce bağlayabilir ve hub "meşgul" diye çıkar (`lock.js` ayrıca `EACCES`'i de meşgul sayıyor). Aynı ağ ad alanını paylaşan, kullanıcı adı ve yolu aynı iki kapsayıcı da birbirini kilitler. `lock.js` yolu küçük harfe çeviriyor (büyük/küçük harf duyarlı dosya sistemlerinde iki ayrı kök aynı kilidi alır). Üretimde: `R/run/` altında `flock` edilen dosya (macOS'taki gibi), soyut soket değil.
- **`build.sh` PATH'teki `node`'u paketliyor.** Sürüm sabit değil, nodejs.org'dan indirme ve `SHASUMS256` denetimi yok, `npm ci --ignore-scripts` yerine `npm i` var, `postject` bir alfa sürümü, başarısız `lipo -thin` sessizce şişman ikiliyi kopyalıyor. 5xfp0y: sabit ve doğrulanmış Node, `npm ci --ignore-scripts`, hata yutulmasın.
- **`faustiand <dosya.js>` her betiği çalıştırıyor.** Testlerin sahte ajanları için gerekli (`entry.js`), ama imzalı hub ikilisini genel bir Node yorumlayıcısına çeviriyor (ayrıca `NODE_OPTIONS`'u dinliyor). Üretim ikilisi bunu taşımamalı; testler ayrı bir test derlemesi kullanmalı.
- **Jeton türü başlığını arayan seçiyor.** HTTP'de `Faustian-Token-Kind` istemciden geliyor. Sohbet jetonu `client` diye gönderilirse `serve`'in yereldeki "ajanlar izin sorusunu yanıtlayamaz" denetimi atlanıyor. v2 hub bunu kendisi de reddediyor (test geçiyor), bugün yetki yükselmesi yok; ama `serve` başlığa güvenmemeli, türü hub'a sormalı ve v3 hub bu denetimi kendisi yapmayı sürdürmeli.
- **`serve`'in dinleyen soketi uzun yolu desteklemiyor.** `run/mcp.sock`, `remote/hub.sock`'tan üç bayt kısa olduğu için v2 testlerinin HOME'ları şans eseri sığıyor; biraz daha uzun bir veri kökünde `serve` bağlanamaz, röle 10 sn bekleyip düşer.
- **Boşta çıkışta iki yarış (okuyarak bulundu, üretilmedi):** bağlanmış ama `hello` satırı henüz okunmamış bir röle sayılmıyor, `serve` onun altından çıkabilir; ve `serve` `mcp.sock`'u kilidi bırakmadan önce siliyor, o aralıkta başlayan bir röle yeni bir `serve` başlatır, o da "already running" diye çıkar, röle 10 sn bekler. HUB-12'nin boşta kalma kuralı bunları kapsamalı.
- **Test günlükleri:** ilk turdaki sayılar `/tmp`'deki günlüklere dayanıyordu ve depoda değildi. İnceleme sonrası gerçek taşıma koşularının günlükleri `logs/` altında (ev yolları `~` ile kısaltılmış).

## 6. Yapılamayanlar ve kalanlar

- **Windows:** HUB-05'in üçüncü işletim sistemi denenmedi (bu Mac'te Windows yok). Adlı boru kilidi yazıldı; Windows CI'da `lock-test.js` koşmalı. Rust `faustian-mcp` şimdilik yalnız Unix (mcp.sock adlı boruya taşınmalı).
- **Codex başlatıldı (açıkça):** HUB-01 yoklaması Codex'i `codex-acp` üstünden, boş bir `CODEX_HOME` ve boş HOME ile, yalnız `initialize` göndererek başlattı. Oturum açılmadı, hesap kullanılmadı, istem gönderilmedi; ama Codex ikilisi oturum açılmamış hâlde çalıştırıldı. Sahibin kuralı Codex hesaplarını hiç kullanmamak; bu yoklama bir daha Codex'i başlatmayacak (`probe/hub01-probe.js`'te Codex artık atlanıyor, tablodaki satır bu tek koşudan).
- **Antigravity:** HUB-01'de başlatılmadı. Oturumu sistem anahtar zincirinde; boş HOME bunu gizlemiyor. Sahibin kuralı ajanların Antigravity hesabını hiç kullanmaması. Sahip isterse kendi makinesinde `node probe/hub01-probe.js` içinden `skip` kaldırılarak bir kez koşulabilir.
- **Sakin makinede zamanlama:** açılış süresi ve yük altında düşen zamana bağlı v2 kontrolleri sakin bir makinede (ya da CI'da) yeniden koşulmalı: `oracle/matrix.sh`.
- **ACP ve HTTP taşımaları testte bir röle üstünden:** v2 testleri stdio konuştuğu için `faustian-mcp stdio --via=http|acp` yalnız kâhin içindir; HTTP'de istekleri `serve`'e kendisi gönderir, ACP'de hub'ın göndereceği `mcp/message` çerçevelerini kendisi üretir. Gerçek bir ajanla uçtan uca ACP denemesi (claude-agent-acp'nin `mcp/message`'ı) hesap gerektirdiği için yapılmadı.
- **Dış istemci kararlı yolu:** `~/.faustian/bin/faustian-mcp` hâlâ v2'nin Node sunucusunu çalıştırıyor (test bunu doğrudan çalıştırıyor, yönlendirilmedi). HUB-31'in işi.
- `small-icu` Node ile boyut ölçümü yapılmadı.

## 7. Nasıl koşulur

```bash
cd spikes/nbhdjh
(cd sea && ./build.sh)                         # faustiand + Faustian.app (macOS) — V2=<v2 extension>
(cd mcp && node gen-ops.js && cargo build --release)
node oracle/run.js --hub=sea                   # v2'nin 23 hub testi SEA'ya karşı
node oracle/run.js --hub=sea --mcp=rust --suite=mcp --mcp-args="stdio --via=acp"   # sock | http | acp
./oracle/matrix.sh /tmp/nbhdjh-matrix          # bütün matris
node oracle/rss-20.js --hub=sea/out/Faustian.app/Contents/Resources/bin/faustiand
node sea/lock-test.js && sea/linux-docker.sh   # HUB-05 macOS + Linux
node oracle/built.js --hub=sea/out/Faustian.app/Contents/Resources/bin/faustiand   # welcome.built
node probe/hub01-probe.js --out=../../plan/05-hub01-mcp-yetenekleri-tr.md   # Codex ve Antigravity atlanır
```
