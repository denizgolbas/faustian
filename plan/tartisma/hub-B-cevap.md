# Hub tartışması · B'nin cevabı

## Ölçü farkı nereden geliyor

**Satır.** A'nın 21.604 satırı hub, `mcp-server`, `jobs`, `core/agents` ve `docker` kodunu sayıyor. Benim 23.299 satırım bunlara ek olarak `session.js`, `sleep.js`, `usage*.js`, `workitems/`, `devices/` servisi ve `cli/faustian.js`'i de sayıyor. A bu oturum katmanının ~2.800 satırını "iki dilde de yeni kod" diye ayrı tutuyor. Fark bu: ~1.700 satır kapsam, ~2.800 satır da sınıflama.

**Saat.** A'nın hesabı 30 bin Rust satırı / 300 × 2,5 × 1,34 ≈ **335 sa**. Bu hesapta iki kalem yok:
- **30 birim test dosyasının çevrilmesi.** 10.649 test satırının ~6 binini A da çevirmek zorunda; Rust'ta ~8 bin satır eder, **+~120 sa** tutar.
- **Madde başına ek süre** (plan/15 §11, olası 3 sa). A'nın kendi tahminiyle 6 modül × 5–12 PR ≈ 50 PR, yani **+~150 sa**.

Toplam **~600 sa** ediyor. Benim 500–650 aralığım yerinde duruyor; 335 bir alt sınır.

## Haklı olduğu yerler (kabul)

1. **Oturum orkestrasyonu iki yolda da yeni kod.** HUB-12…29'un çoğu Node'da da yazılacak. Benim avantajım yalnız şu: `session.js`, `acp.js` ve `sleep.js` (vscode'suz, testli) Node'da olduğu gibi taşınıyor.
2. **Kâhin düzeneği çok iyi bir fikir.** 20 kara kutu test dosyası hub değiştirse de aynı kalıyor. Dil ne olursa olsun P0'da kurulsun.
3. **Tek statik sunucu ikilisi, yapısal H-B5 ve alfada boru devri** Rust'ın gerçek üstünlükleri. Node yolunda H-B5 disiplinle tutulur, yapıyla değil.
4. **Hub kritik yolda değil.** Tur 4'e göre kritik yol editör ve ses zincirinden geçiyor. Bu yüzden "G1 15–25 gün kayar" iddiamı geri çekiyorum. Gecikme gözden geçirme yükünden doğar ve daha küçüktür.

## A'nın en güçlü noktalarına cevap

**Boğma düzeni alfaya iki hub koyuyor.** Hub durumludur. İşler ajan başlatır, telefon sohbet okur, devices projeleri bilir. Oturumlar Rust'ta, işler Node çocuğundayken her iş çalışması süreçler arası çağrı olur. Ayrıca iki çökme modeli ve iki güncelleme (D7) olur. "Tam çalışan alfa" için en riskli an bu ara durumdur.

**%80 kapısı yanlış eşik.** Otuzuncu gün %80 yeşil demek, alfanın %20'si iletimle çıkan bir ikili hub demek. İkisinin en kötüsü.

**"Beş Rust yardımcısını yöneten tek JS adası" doğru, ama pahalı değil.** iroh da napi gerektirmez; `faustian-net` `faustian-term` gibi bir alt süreç olur. Codec iki kez yazılır, evet, ama şemadan üretilir.

**39 MB.** Kabul ediyorum: karar metni "tek statik ikili" diyor. Ama Rust hub'da da `claude-agent-acp` ve `codex-acp` için Node indiriliyor (A §6). Sunucuda Claude kullanan herkes yine ~39 MB Node indirir.

## Önerim (uzlaşma)

1. **P0, ilk 10 gün.**
   - Kâhin düzeneği (A'nın S5'i) ve şema hattı kurulur.
   - Node SEA hub'ı oturumları devralır ve alfanın varsayılanı olur.
2. **P1.** Yapısal kazanç getiren parçalar baştan Rust olur:
   - tel katmanı, sıkıştırma ve sayfalama (H-B5),
   - `faustian-net`,
   - boru devri.

   Bu parçalar ayrı süreç ya da Node hub'ın önünde ince bir Rust ön yüzdür.
3. **30. gün kapısı, ters yükle.** Rust hub kâhinin **≥%95'inde** yeşilse ve iletim tablosu yalnız durumsuz işlemleri içeriyorsa alfa Rust ile çıkar. Değilse alfa Node ile çıkar, taşıma G4'ten sonra sürer.

Böylece iki taraf da aynı kâhine bağlanır, karar ölçümle verilir, ve alfa hiçbir zaman ikili hub ile çıkmaz.
