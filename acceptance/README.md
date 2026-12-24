# acceptance/

"Her v2 özelliği hâlâ çalışıyor" listesi (plan/10 §3.2, plan/17). v3, v2'nin yerini ancak bu liste yeşilken alır (G2, G3, G4).

| Dosya | Ne | Kim yazar |
|---|---|---|
| `v2-parity.yaml` | Özellik satırları: id, alan, özellik, kaynak, maddeler, faz, denetim, Tur 4 bulgusu, CLI karşılığı, durum | Elle; `durum`u CI yazar, `birakildi`yı yalnız sahip |
| `v2-parity-envanter.yaml` | plan/01 §3 ve §6'daki her özellik başlığı → satırlar | Elle |
| `v2-pass-names.json` | v2 test koşusunun bütün PASS adları, test dosyasına göre | `tools/v2-pass-names.mjs` |
| `v2-parity-pass.md` | PASS adları, onları gösteren satırların altında; hiçbir satırın göstermediği v2 test dosyaları | `faustian-parity expand --write` |

## Denetim (CI: `.github/workflows/v2-parity.yml`)

```sh
cargo run -p faustian-parity -- check
```

Şunlardan biri bozuksa kırılır:

- **Şema.** Her satırda bütün alanlar var; bilinmeyen alan yok; `id` `ABC-12` biçiminde ve tek; aynı önekli satırlar aynı `alan`da.
  - `faz`: P0–P5 ya da CLI (plan/11'in CLI dalgaları).
  - `tur4_bulgu`: var, kismi-olcut-eklendi, eksik-yeni-madde, t09-eklendi (T-0.9'un envanter denetiminin eklediği satır).
  - `durum`: kirmizi, yesil, birakildi. `birakildi` için `birakma: {sahip, tarih, gerekce}` zorunlu.
- **CLI sütunu.** `cli` her satırda zorunlu ve boş olamaz. `cli_durum`: `var`, `yeni-madde <madde>` ya da `istisna`. İstisnada `cli` "İSTİSNA: <gerekçe>" ile başlar. "İSTİSNA" ile `var` birlikte olamaz; "İSTİSNA" ile `yeni-madde` olabilir (bir kısmı pencereye ait, kalanını yeni madde getirir; ERS-01).
- **Maddeler.** Her satır en az bir maddeye bağlı. Bağlı madde yoksa `sahip_karari_bekliyor` gerekçeyi yazar. Adı geçen her madde `.faustian/project/items` içinde var.
- **Envanter.** plan/01'deki her özellik başlığı (§3.1–3.17, §6.1–6.10) eşlemede aynı adla ve en az bir var olan satırla duruyor. plan/01'e başlık eklenirse ya da adı değişirse kırılır.
- **PASS listesi.** `v2-parity-pass.md`, `v2-pass-names.json` ve satırlarla uyuşuyor.

Satırı olmayan v2 test dosyaları kırmızı değil, uyarıdır. Onları satıra bağlamak T-2.1'in (jgysjx) işi.

## PASS adlarını yeniden üretmek

```sh
node acceptance/tools/v2-pass-names.mjs --v2 ~/Projects/faustian --dry-run   # lists what would run; runs nothing
node acceptance/tools/v2-pass-names.mjs --v2 ~/Projects/faustian [--ref v2.0.0-beta.22]
cargo run -p faustian-parity -- expand --write
```

Betik üç v2 testini (`cli.test.js`, `device-shims.test.js`, `mac-update.test.js`) koşmaz: uygulamayı ya da pencereyi açabilirler. Liste `EXCLUDED` içinde, her biri gerekçesiyle. Liste boşsa, bir gerekçe eksikse ya da hariç tutulan bir dosya koşulacaksa betik çalışmayı reddeder. Koşuda `FAUSTIAN_LAUNCH` boş bırakılır ve `FAUSTIAN_LAUNCH_COMMAND` silinir.

PASS adları ölçüm değeri taşıyabilir (`(1930 ms, …)`, `{"device": …}`). `stableName` bunları keser, böylece her koşu aynı adları verir. Sabit eşikler (`within 300 ms`) olduğu gibi kalır.

Varsayılan `--ref HEAD`dir. Bir sürümü yeniden üretirken etiketi açıkça verin.

Betik v2'yi `git archive` ile geçici bir klasöre çıkarır; v2 kopyasına yazmaz. `node test/run.js`'i orada, HOME'u geçici bir klasöre çevirerek koşar. Kaydedilmiş bir koşu çıktısı için `--log <dosya>` kullanılır. v2 P2'de dondurulunca (00 R9) dondurulan etiketle yeniden koşulur.
