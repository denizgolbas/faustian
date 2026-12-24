# Hub tartışması · A: `faustiand` v3.0'da (alfada) Rust olsun

*24 Aralık 2026. Ölçümler v2 deposundan (`extension/`).*

## Ölçülenler

| Ölçü | Değer |
|---|---|
| Hub sürecinin JS'i (`remote/hub.js`'den `require` kapanışı) | 53 dosya, **13.984 satır** |
| Hub tarafının tamamı (hub + `mcp-server` + `jobs` + `core/agents` + `docker`) | 73 dosya, **21.604 satır**, `vscode` kullanan dosya 0 |
| Oturum katmanı (bugün pencerede: `session.js`, `acp.js`, `sleep.js`, `usage*.js` …) | ~2.800 satır + `extension.js` 3.201 satır (vscode'a bağlı) |
| npm bağımlılığı (hub kodunun kendisi) | **0.** Yalnız Node'un kendi modülleri ve `node:sqlite` |
| `node-pty` | **Hiç yok.** Terminaller v3'te zaten Rust `faustian-term`'de |
| Claude Agent SDK | Hub'da değil. Ayrı süreç olan `claude-agent-acp` paketinin içinde (10 MB, `claude-agent-sdk` 0.3.337) |
| ACP'yi kendisi konuşan araçlar | 7 araçtan 5'i (Gemini, Grok, OpenCode, DeepSeek, Antigravity) |
| Hub testleri | 76 test dosyasından **50'si** hub tarafında (10.649 satır). **20'si** hub'a `hub.sock` ya da `link/client` üzerinden, kara kutu olarak bağlanıyor |

## Neden alfada Rust

1. **"Taşıma" sanıldığından küçük, Node yolu da yeni kod yazdırıyor.** v2'de oturumlar pencerede yaşıyor. v3'te oturumların, transkriptin, sayfalamanın, kredi penceresinin, durum makinesinin ve handover'ın hub'a taşınması (HUB-12…29) **her iki dilde de sıfırdan kod.** Dil seçimi yalnız var olan ~21,6 bin satırı etkiliyor. Bu kod Rust'ta ~28–32 bin satır eder. plan/15 §11'in yöntemiyle hesap: 300 satır/sa, v3 çarpanı 2,5, %34 düzeltme payı. Sonuç **~335 ajan-saati** (aralık 140–600). Bu, 7.004 saatlik planın **~%5'i** ve 8 ajanlık filonun (günde ~84 ajan-saati) **~4 günlük işi**. Hub kritik yolda değil (kritik yol editör zinciri, `m9v7bv`).
2. **"Sonra taşırız" iki kez ödetir.** Plan zaten Rust'ta yazıyor: `faustian-proto`, `hub-client`, CLI, `faustian-mcp`, `faustian-term`, `faustian-voice` ve `faustian-net` (iroh 1.0, Rust). Node hub, **beş Rust yardımcısını** yöneten tek JS adası olur. Şema hem JS'e hem Rust'a üretilir, çerçeve ve codec iki kez yazılıp iki kez test edilir. iroh'u Node hub'a bağlamak napi ya da bir süreç daha ister.
3. **Sahibin sunucu kararı tek ikili istiyor.** 13'teki karar şöyle: "tek komutla kurulur … tek statik ikili gelir". Node SEA buna **~39 MB sıkıştırılmış / 121 MB disk** ekler (08'in ölçümü). Rust hub ile `faustian` + `faustiand` musl ile statik derlenir.
4. **Bütçeler yapısal olarak tutar.** v2'de `zlib.deflateSync` hub'ı yük altında **11,8 sn** kilitledi. H-B5 ise "olay döngüsü hiçbir işlemde 20 ms'den uzun kilitlenmez" diyor. tokio'da sıkıştırma ve JSON işi `spawn_blocking`'e gider, kilit tasarım gereği olmaz.
5. **Alfa daha iyi bir ürün olur.** D7, "ajan borularını devretmeyi" (güncellemede ajanların ölmemesi) P5'e, yani Rust hub'a bırakıyor. Rust ile fd devri (`SCM_RIGHTS` / `DuplicateHandle`) alfada gelir. Docker/Git/worktree birinci sınıf olduğu için şu crate'ler hazır: `bollard` (Docker API), `gix` (MIT/Apache) ve `git` CLI yedeği. Hepsi ücretsiz ve izinli lisanslı.
6. **Node kalkmıyor, ama hub'dan çıkıyor.** `claude-agent-acp` ve `codex-acp` dış süreç. Rust hub onları v2'nin bugün yaptığı gibi `~/.faustian/adapters`'tan başlatır. Node yalnız bu iki adaptörün çalışma zamanı olur: `faustian tools install` ile bir kez indirilir ya da adaptörün bun ile derlenmiş tek dosyası kullanılır (`codex-acp`'nin paketinde bu derleme betikleri var). Claude Code doğrudan ACP konuşunca Node tamamen gider (madde 38).

## Riskler ve nasıl sınırlanır

| Risk | Önlem |
|---|---|
| v2'nin yazılı olmayan davranışları kaybolur (v2'de PR'ların %34'ü düzeltme) | **v2 hub testleri kâhin olur.** 20 kara kutu test dosyası `FAUSTIAN_HOME` ve soket yoluyla hangi hub'a yönlendirilirse ona karşı **değiştirilmeden** koşar (D4: tel biçimi v2 ile birebir). Kalan 30 birim test Rust testine ya da altın dosyaya çevrilir (kripto için `remote-vectors.json` hazır). |
| Takvim kayar | **Boğma (strangler) düzeni.** Rust hub öndedir; henüz taşınmamış `op`'ları aynı şema üzerinden bir Node çocuğuna (`link/ops.js`) iletir. Bir modül, ancak kendi v2 testleri Rust'a karşı yeşilken iletim tablosundan çıkar. |
| G1'de tablo hâlâ boş değil | **Node yedeği.** Alfa, Node SEA'yı yalnız iletilen modüller için paketler. Ürün yine tam çalışır. En kötü durum bugünkü planın kendisidir. |
| Rust derleme döngüsü yavaş | Her modül ayrı crate'tir (`hub-link`, `hub-phone`, `hub-jobs`, `hub-docker` …); artımlı derleme küçük kalır. |
| Rust gözden geçireni | Karar 15 bu kişiyi zaten P1'den önce istiyor. Yük artar ama yeni bir gereksinim değil. |
| `node:sqlite` | `rusqlite`. |

## Tam çalışan alfaya iş sırası

1. **P0, ilk ~10 gün.**
   - S5 değişir: kâhin düzeneği kurulur. 20 v2 testi, `--hub=node|rust` seçeneğiyle hem v2 hub'a hem yeni hub'a karşı koşar.
   - Şema hattı (HUB-06) kurulur.
   - Rust iskeleti yazılır: kilit, `hub.json`, `FHP\x04` + NDJSON (HUB-05/10/12/13). İskelet `link-hub.test.js`'ten geçer, geri kalan her şeyi Node'a iletir.
2. **P1, modüller kâhin testleriyle, şu sırayla:**
   - (a) link işlemleri + transkript + sayfalama: `link-hub`, `remote-paging`
   - (b) oturumlar ve ACP: `stub-agent`, `session-crash`, `session-exit`, `zero-balance`, `deepseek`
   - (c) telefon (ws, kripto, eşleme): `remote-crypto`, `remote-flows`, `phone-*`, `pair-*`
   - (d) işler ve proje maddeleri: `jobs-hub`, `workitems-hub`
   - (e) Docker/Git/worktree: `docker.test` ve yeni DGW testleri
   - (f) cihazlar ve bilgisayarlar: `devices-hub`, `machines-hub`
   - Adım başına ~5–12 PR; ölçülen hızla (günde ~18 PR) 1–2 gün.
3. **Ara kapı (P1'in ortası, ~30. gün):** kâhin testlerinin %80'inden azı Rust'a karşı yeşilse alfa Node yedeğiyle çıkar, taşıma 3.0'dan sonra sürer.
4. **G1 öncesi:** iletim tablosu boştur. Editörsüz hat her PR'da üç işletim sisteminde ve ekransız Linux'ta koşar: kurulum → servis → hesap → sohbet → telefon. `v2-parity.yaml`'ın CLI sütunu yeşildir.

## Sonuç

Rust hub alfaya ~%5 iş ekler; karşılığı tek dil, tek codec, tek statik sunucu ikilisi, yapısal H-B5 ve alfada boru devri. Kâhin testleri, boğma düzeni ve ara kapıyla en kötü sonuç bugünkü plandır; "tam çalışan alfa" riske girmez.
