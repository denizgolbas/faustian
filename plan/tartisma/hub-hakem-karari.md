# Hakem kararı: hub dili (A: Rust, B: Node)

*Sahibin ölçütü: "v3de tam anlamıyla herşeyi çalışır bir alfa sürüm bekliyorum."*

## Karar

**Alfa, kanıtlanmış Node hub (Node SEA) ile çıkar. Rust hub ilk günden paralel yazılır. Alfa hiçbir zaman karışık (Rust + Node çocuk) hub ile çıkmaz. Kâhinin tamamı yeşil olunca hub tek seferde Rust'a geçer.** Kriter alfadan önce tutarsa alfa Rust ile çıkar.

## Denetlenen sayılar (v2 deposu)

| İddia | Sonuç |
|---|---|
| `hub.js` kapanışı 53 dosya, ~14 bin satır | Doğru (13.931) |
| npm bağımlılığı 0; 76 test dosyası; 9 `new AgentSession` | Doğru |
| Hub'a soketten bağlanan kara kutu testler "20" | En az 20; geniş aramada 29 dosya |
| `deflateSync` hub'ı 11,8 sn kilitliyor | **Artık değil.** v2'de düzeltildi (`c67cb40`, eşzamansız `deflate`) |
| 2.348 doğrulama yeşil | Yeniden koşulmadı |

## Kazanan argümanlar

| Argüman | Kazanan | Neden |
|---|---|---|
| "Her şey çalışsın" için çalışan kod | B | Kenar durum bilgisi bu kodda (%34 düzeltme PR'ı). |
| HUB-14 Node'da ucuz | B | A kabul etti. |
| Boğma düzeni ve %80 kapısı | B | Durumlu hub iki sürece bölünür; iki çökme modeli olur. Alfaya konmaz. |
| Kâhin düzeneği | A | B de kabul etti. Dilden bağımsız, en değerli fikir. |
| "Sonra taşırız" P5'e kalmasın | A | Port ertelenmez, paralel yürür; geçiş bir ölçüme bağlanır. |
| Saat farkı (370 / 600) | — | İkisi de %5–9 ve kritik yol dışı. |
| H-B5 Rust gerekçesi | B | En büyük kilit v2'de zaten giderildi. |
| "Tek statik ikili" | berabere | Claude ve Codex adaptörleri npm paketi; Rust hub'da da Node iner. |
| "İnce Rust ön yüzü" (B) | reddedildi | Yine iki süreçli hub. |

## Somut karar

1. **Alfa:** `faustiand` = Node SEA. HUB-14 oturumları JS'ten JS'e taşır.
2. **İlk günden Rust:** `faustian` CLI, `faustian-mcp`, `faustian-term`, `faustian-net` (iroh, alt süreç), `faustian-proto`/`faustian-link`, şema üretimi (JS + Rust), kâhin düzeneği, Rust hub iskeleti (`hub-*` crate'leri). Rust hub editör gözden geçireninden pay almaz.
3. **Kâhin testleri:**
   - v2'nin hub'a soketten bağlanan bütün kara kutu testleri. Değiştirilmeden `--hub=node|rust` ile koşar.
   - Kalan ~30 birim test Rust testine ya da altın dosyaya çevrilir (kripto: `remote-vectors.json`).
   - Ekransız uçtan uca hat ve `v2-parity.yaml`'ın CLI sütunu.
4. **Geçiş kriteri (hepsi birden):**
   - kâhin **%100** yeşil, üç işletim sisteminde ve ekransız Linux'ta;
   - iletim tablosu **boş**;
   - H-B5 ve bellek bütçeleri tutuyor;
   - Rust hub sahibin günlük kullanımında **en az 3 ardışık Preview sürümü** boyunca gölgede ve sıfır gerilemeyle çalıştı.

   O zamana kadar Rust hub yalnız CI'da ve bayrakla açılır.
5. **Boru devri (D7)** Rust hub ile gelir. Alfada v2 ile eşit kalır: ajan güncellemede yeniden başlar ve devam eder.

## Ekransız tek kurulum

- Tek komut (`curl … | sh`, deb/rpm): statik Rust `faustian` ve imzası denetlenen tek dosya `faustiand` SEA iner.
- Adaptörler (`tools install`) aynı Node'u paylaşır.
- Alpine musl derlemesi CI'da.
- Sahip için dürüst not: alfada "tek ikili" yerine "tek komut, iki dosya" gelir. Geçişten sonra hub da statik Rust olur.

## Plan değişiklikleri

**plan/00** (`00-ana-plan-tr.md` ve `00-master-plan.md`)
- §1 madde 4, Dil satırı ve §2 çizimi: "sonra modül modül Rust'a" yerine "alfa Node SEA; Rust hub paralel, kâhin %100 olunca tek seferde geçiş".
- §1 tablo, "Ajanlar ve hub" alternatifi: "+3–4 ay" kalkar.
- §5 P0 S5: "Node SEA hub'a karşı v2 hub testleri" yerine "kâhin düzeneği `--hub=node|rust`".
- §5 P1 madde 11: kâhine bağlanır.
- §5 P5: "hub'ın modül modül taşınması" silinir, geçiş kriterine bağlanır.
- §7 soru 13 ve 14: yanıtlar bu karara göre yazılır.
- §8: "59 hub test dosyası" yerine "kâhin kümesi".

**plan/05**
- `05-hub-derin-tr.md`, "Beş satırda" madde 1 ve 5: Rust hub kolu eklenir.
- D7 satırı: "P5" yerine "Rust hub geçişinde".
- İş tablosu: HUB-05 kalır. Yeni maddeler: **kâhin düzeneği** (P0), **Rust hub iskeleti ve gölge çalışma** (P1, kritik yol dışı), **geçiş kapısı**.
- `05-agents-terminal-hub.md` §4: hub çekirdeği, `session.js` ve işler/docker satırlarında "Port later" yerine "paralel port, kâhinle".
- `05-agents-terminal-hub-deep.md`: özet madde 1, D7 ("Later (Rust hub, P5)") ve "Rust port P5" ifadeleri.

**plan/13**
- "Editörsüz CLI" kararı, Kurulum maddesi: "tek statik ikili" ifadesine alfa notu eklenir. **Sahip onayı gerekir.**
- Yeni bölüm: "Karar: hub dili (24 Aralık 2026)". Yukarıdaki 1–5 buraya yazılır.
