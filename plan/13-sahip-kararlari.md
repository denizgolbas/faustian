# Sahibin kararları (24 Aralık 2026)

Sahip, 45 sorunun hepsini koordinatöre bıraktı. Ölçüt: **sahibin rahatı ve güvenliği.**
Sorular: `12-kararlar-sorular-tr.md`. Aşağıda yazmayan her soruda **önerilen yanıt kabul edildi.**

## Önerilenden farklı verilen kararlar

| No | Konu | Karar | Neden |
|---|---|---|---|
| 41 | Çökme raporları (Sentry) | **Varsayılan kapalı.** İlk çökmede bir kez sorulur ("gönderilsin mi?"). Bellek dökümü hiçbir zaman kendiliğinden gitmez. Temizleme (ev klasörü, jetonlar, sohbet metni) aynen kalır. | Güvenlik: yığın izleri üçüncü bir tarafa sahip istemeden gitmesin. |
| 22 | `faustiand` açılışta başlasın mı | Varsayılan kapalı kalır, ama **ilk telefon eşlenince bir kez sorulur**: "Uygulama kapalıyken de telefon bildirimleri gelsin mi?" | Rahat: telefon çok kullanılıyor; tek soru, sonra hiç sormaz. |
| 3 | Terminal komutları için ek onay | Varsayılan **"hiç sorma"** (önerilenle aynı) — ama ajanlardan gelen (`FAUSTIAN_CHAT` taşıyan) komutlar her zaman ajan kurallarına tabi. | Rahat + güvenlik: sahibi rahatsız etme, ajanı sahip yerine geçirme. |
| 45 | v2 güncelleyicisine ilerleme ve sürdürme (V2G-5) | **Yapıldı** (v2 PR #97, beta.21). | — |

## Önerilen yanıtla kabul edilenler, güvenlik açısından altı çizilenler

- 4: CI'da "hepsine izin ver" seçeneği yok.
- 5: başka bilgisayara yeni ağ kapısı yok, yalnız SSH ve eşleşmiş bilgisayarlar.
- 15: ajanlar inceleme kararı veremez (sohbet başına açılabilir).
- 26: telefonda terminal yalnız okunur.
- 28: diskteki sohbet kopyaları yalnız sahibin okuyabileceği izinlerle.
- 33, 34: ajanlara ve diğer bilgisayarlara arayüz erişimi varsayılan kapalı.
- 40, 43: imzalı güncellemeler ve imzalı kurulum betiği.

## Para ve kişi gerektiren kararlar (v3 başlarken uygulanır)

- 37: sürüm derlemeleri için ayrı Mac mini (ya da kiralık bulut Mac) — P0'da.
- 44: P1'den itibaren 4. mühendis (CLI + hub istemcisi). B19 ve B27, G2'de kesin kapı.

Bu ikisi plana yazıldı; satın alma ve işe alma v3 başlatılınca yapılır, şimdi bir şey harcanmaz.
