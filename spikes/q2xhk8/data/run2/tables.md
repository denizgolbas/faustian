### Düğümler

| Düğüm | UDP v4 | UDP v6 | NAT | Tercih edilen röle |
|---|---|---|---|---|
| arm | True | False | kolay NAT (sabit eşleme) | use1-1.relay.n0.iroh.link |
| u1 | True | False | kolay NAT (sabit eşleme) | use1-1.relay.n0.iroh.link |
| u2 | True | False | kolay NAT (sabit eşleme) | usw1-1.relay.n0.iroh.link |
| u3 | True | False | kolay NAT (sabit eşleme) | use1-1.relay.n0.iroh.link |
| w1 | True | False | kolay NAT (sabit eşleme) | usw1-1.relay.n0.iroh.link |
| w2 | True | False | kolay NAT (sabit eşleme) | usw1-1.relay.n0.iroh.link |

### Örgü aramaları (her yön ayrı)

| Kimden → kime | Bağlanma ms | İlk yol | Doğrudana geçiş ms | Doğrudan payı | En uzun boşluk ms | RTT p50 doğrudan / röle ms | Hata |
|---|---|---|---|---|---|---|---|
| arm → u1 | 169 | relay | 126 | 1.00 | 33 | 36.6 / 49.2 |  |
| arm → u2 | 352 | relay | 200 | 0.99 | 20 | 54.1 / 84.4 |  |
| arm → u3 | 247 | relay | 103 | 0.99 | 2 | 8.0 / 55.6 |  |
| arm → w1 | 443 | relay | 162 | 0.99 | 20 | 44.4 / 71.3 |  |
| arm → w2 | 404 | relay | 163 | 0.99 | 22 | 44.0 / 75.5 |  |
| u1 → arm | 241 | relay | 122 | 1.00 | 31 | 36.4 / 52.3 |  |
| u1 → u2 | 398 | relay | 120 | 1.00 | 4 | 18.5 / 79.1 |  |
| u1 → u3 | 203 | relay | 145 | 1.00 | 82 | 20.2 / 73.8 |  |
| u1 → w1 | 406 | relay | 141 | 1.00 | 57 | 31.9 / 63.7 |  |
| u1 → w2 | 426 | relay | 164 | 0.99 | 37 | 32.1 / 66.7 |  |
| u2 → arm | 362 | relay | 193 | 0.99 | 13 | 50.4 / 66.5 |  |
| u2 → u1 | 402 | relay | 137 | 1.00 | 21 | 18.2 / 95.0 |  |
| u2 → u3 | 407 | relay | 182 | 1.00 | 90 | 40.7 / 88.7 |  |
| u2 → w1 | 197 | relay | 138 | 1.00 | 88 | 15.8 / 81.4 |  |
| u2 → w2 | 216 | relay | 119 | 0.99 | 4 | 15.8 / 64.3 |  |
| u3 → arm | 248 | relay | 76 | 1.00 | 10 | 13.6 / 57.2 |  |
| u3 → u1 | 191 | relay | 129 | 0.99 | 9 | 21.5 / 62.0 |  |
| u3 → u2 | 424 | relay | 177 | 0.99 | 7 | 41.1 / 71.8 |  |
| u3 → w1 | 399 | relay | 158 | 0.99 | 38 | 37.0 / 68.6 |  |
| u3 → w2 | 415 | relay | 140 | 1.00 | 39 | 37.0 / 66.8 |  |
| w1 → arm | 457 | relay | 180 | 0.99 | 17 | 45.9 / 80.5 |  |
| w1 → u1 | 469 | relay | 173 | 0.99 | 28 | 32.6 / 109.1 |  |
| w1 → u2 | 222 | relay | 111 | 1.00 | 8 | 15.3 / 49.8 |  |
| w1 → u3 | 464 | relay | 170 | 0.99 | 22 | 36.8 / 87.1 |  |
| w1 → w2 | 202 | relay | 32 | 1.00 | 12 | 0.5 / – |  |
| w2 → arm | 441 | relay | 180 | 0.99 | 27 | 46.9 / 95.0 |  |
| w2 → u1 | 486 | relay | 172 | 0.99 | 11 | 33.2 / 102.3 |  |
| w2 → u2 | 234 | relay | 116 | 1.00 | 39 | 14.9 / 60.3 |  |
| w2 → u3 | 454 | relay | 173 | 0.99 | 25 | 37.8 / 87.1 |  |
| w2 → w1 | 208 | relay | 61 | 1.00 | 12 | 0.6 / 44.2 |  |

### Çiftler (iki yön birlikte)

| Çift | Arama | Bağlandı | Doğrudan | Doğrudana geçiş ms (en kısa) |
|---|---|---|---|---|
| arm ↔ u1 | 2 | 2 | 2 | 122 |
| arm ↔ u2 | 2 | 2 | 2 | 193 |
| arm ↔ u3 | 2 | 2 | 2 | 76 |
| arm ↔ w1 | 2 | 2 | 2 | 162 |
| arm ↔ w2 | 2 | 2 | 2 | 163 |
| u1 ↔ u2 | 2 | 2 | 2 | 120 |
| u1 ↔ u3 | 2 | 2 | 2 | 129 |
| u1 ↔ w1 | 2 | 2 | 2 | 141 |
| u1 ↔ w2 | 2 | 2 | 2 | 164 |
| u2 ↔ u3 | 2 | 2 | 2 | 177 |
| u2 ↔ w1 | 2 | 2 | 2 | 111 |
| u2 ↔ w2 | 2 | 2 | 2 | 116 |
| u3 ↔ w1 | 2 | 2 | 2 | 158 |
| u3 ↔ w2 | 2 | 2 | 2 | 140 |
| w1 ↔ w2 | 2 | 2 | 2 | 32 |

### Özet

- Çift: 15; bağlanan çift: 15; doğrudan yol bulunan çift: 15 (**%100**)
- Yönlü arama: 30; doğrudana geçen: 30 (%100)
- Eş henüz çalışmadığı için sayılmayan arama: 12
- Bağlanma süresi p50 / p95: 399 / 467 ms
- Doğrudana geçiş p50 / p95: 143 / 188 ms

### Geçiş ve röle denemeleri

| Tür | Kimden → kime | Kancalar (ms) | Yol değişimleri (ms → yol) | 30 ms üstü boşluklar (ms @ ms) | En uzun boşluk ms | Gönderilen / dönen | RTT p50 doğrudan / röle |
|---|---|---|---|---|---|---|---|
| handover-udp-cut | arm → u3 | 10001, 25002 | 0→relay, 67→direct-v4, 11522→relay | 1665@11687 | 1665 | 4001 / 4001 | 11.0 / 43.1 |
| handover-netns | arm → w2 | 10001, 25001 | 0→relay | 1004@11011, 42@11103 | 1004 | 4001 / 4001 | – / 65.9 |
| relay-only | u1 → u2 | – | 0→relay | – | 15 | 1201 / 1201 | – / 75.3 |
| handover-udp-cut | u1 → mac | – | – | – | – | – / – | – / – · hata: No addressing information available: No addressing information available: All address lookup services failed or produced no results
    Service 'pkarr' failed: Error resolving http request
    Service 'dns' failed: no calls succeeded: [Failed to resolve TXT recordFailed to resolve TXT recordFailed to resolve TXT recordFailed to resolve TXT recordFailed to resolve TXT recordFailed to resolve TXT recordFailed to resolve TXT record] |
| handover-netns | u1 → u2 | 10001, 25001 | 0→relay | 1075@11082, 47@11139 | 1075 | 4001 / 4001 | – / 75.4 |
| handover-udp-cut | u2 → arm | 10001, 25001 | 0→relay, 188→direct-v4, 9232→relay, 35137→direct-v4 | 1807@9541 | 1807 | 4001 / 4001 | 53.2 / 66.1 |
| handover-netns | u2 → mac | – | – | – | – | – / – | – / – · hata: No addressing information available: No addressing information available: All address lookup services failed or produced no results
    Service 'pkarr' failed: Error resolving http request
    Service 'dns' failed: no calls succeeded: [Failed to resolve TXT recordFailed to resolve TXT recordFailed to resolve TXT recordFailed to resolve TXT recordFailed to resolve TXT recordFailed to resolve TXT recordFailed to resolve TXT record] |
| handover-udp-cut | u3 → w1 | 10001, 25000 | 0→relay, 152→direct-v4, 11492→relay | 36@157, 32@3951, 1755@11752, 34@11795 | 1755 | 4001 / 4001 | 36.0 / 57.4 |
| handover-netns | u3 → arm | 10001, 25001 | 0→relay | 43@138, 950@10955 | 950 | 4001 / 4001 | – / 39.2 |
