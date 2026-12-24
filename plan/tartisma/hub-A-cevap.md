# Hub tartışması · A'nın cevabı

## Ölçüm farkları (yeniden ölçüldü)

**Satır.** B'nin kümesini aynen ürettim: 77 dosya, 23.299 satır. Fark iki kalemden geliyor:
- **`package.json`, 2.807 satır.** Kod değil; benim 21.604'ümde de vardı (hatam).
- **CLI ve MCP sunucusuna özel dosyalar, 2.314 satır.** `cli/*`, `jobs/cli.js`, `link/client`, `render`, `modes` ve `mcp-server/server.js`. Bu dosyalar iki planda da Rust'ta yeniden yazılıyor (HUB-31, HUB-35), yani port maliyeti değiller.
- **Kalan, gerçekten taşınacak kod: 67 dosya, 18.101 satır.** `session.js`, `sleep` ve `usage` bunun içinde.

**Test.** 50 hub test dosyası 10.649 satır tutuyor:
- 20'si kara kutu: 4.590 satır. Hub'a soketten bağlanıyorlar, **değiştirilmeden** iki hub'a karşı da koşar.
- Çevrilecek olan yalnız 30 birim test: 6.059 satır. Bu Rust'ta ~8 bin satır eder, B'nin varsaydığı ~15 bin değil.

**Saat.** Aynı yöntemi (§11) kullandım: 300 satır/sa, 2,5× v3 çarpanı, %34 düzeltme payı.

| | Kod (Rust) | Test | Toplam satır | Ajan-saati |
|---|---|---|---|---|
| B | ~33 bin | ~15 bin | 48 bin | ~536 (500–650) |
| A, eski | 28–32 bin | — | ~30 bin | 335 |
| **A, düzeltilmiş** | 18,1 bin × 1,4 ≈ 25 bin | ~8 bin | 33 bin | **~370 (160–650)** |

Benim 335'im test satırlarını eksik sayıyordu. B'nin 536'sı ise manifesti, iki planda da yazılan CLI/MCP'yi ve zaten taşınabilir olan kara kutu testleri de çeviriyor. Ortak sayı **~370 saat**, toplamın **~%5'i**.

## B'nin en güçlü noktası: "G1 15–25 gün gecikir"

Bu, portun tamamının G1 zincirine düştüğünü varsayıyor. Boğma düzeninde öyle olmuyor:
- **G1 zinciri** (protokol, yaşam döngüsü, tel katmanı, oturum durum makinesi, transkript, sayfalama, HUB-12…19/23) **iki dilde de yeni kod.** Rust'ta bir kez yazılır.
- **Zincire eklenen tek iş:** Rust iskeleti ve Node'a iletim, ~40–60 ajan-saati.
- **Zincir dışında kalanlar:** telefon, işler, proje maddeleri, Docker ve cihazlar. Bunlar ~9.000 satır ve ilk günden Node çocuğuna iletilir, yani paralel kollarda taşınır.
- **Tahminim: G1 gecikmesi 3–7 gün, 15–25 değil.** Ayrıca 2.348 doğrulama ilk günden yeşil kalır, çünkü iletilen her işlem v2 koduyla çalışıyor.

## Kabul ettiklerim

1. **HUB-14 Node'da daha ucuz.** `session.js` vscode'suz; JS'ten JS'e taşımak ~1,5–2 bin satırlık ayıklamadır. Rust'ta bu modül gerçekten yeniden yazılıyor: ~80–120 saat ve kritik yolda.
2. **Gözden geçirme darboğazı gerçek.** Rust gözden geçireni editör çekirdeğiyle yarışır. Önerim: hub PR'ları ayrı bir gözden geçirene gitsin, her PR kâhin testi yeşil olmadan incelemeye girmesin.
3. **Birikmiş bilgi riski gerçek.** Uyku/uyanma (155 doğrulama), limit ve Cloudflare kenar durumları yeniden yaşanabilir. Bu yüzden `sleep` ve `remote/methods` en son taşınır, ara kapıda Node'da kalabilir.
4. **`deflateSync` ve karesel okuyucu Node'da da düzelir.** H-B5 tek başına Rust gerekçesi değil; gerekçelerimden çıkarıyorum.
5. **Sunucuda 121 MB disk önemsiz.** "Tek statik ikili" kararı yine de bir sahip kararı; B'nin (a)–(d) çözümleri onu kısmen karşılıyor.

## Kalan ayrım

B'nin planında port P5'e, G4'ten sonraya kalıyor. O zaman bu ~370 saat yine ödenir, üstüne iki dilli codec ve şema bakımı gelir. Benim planımda en kötü durum, 30. gündeki ara kapıda (%80 kâhin eşiği) B'nin planına dönmektir. **İki planın taban durumu aynı, yalnız benimkinin tavanı daha yüksek.**
