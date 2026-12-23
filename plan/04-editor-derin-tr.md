# 04 · Editör çekirdeği, tur 2 (sade Türkçe özet)

Kaynak: [04-editor-core-deep.md](04-editor-core-deep.md). Bu belge yalnızca plan. Henüz ürün kodu yok. Zed'in GPL kodu yalnızca fikir almak için okundu, hiçbir şey kopyalanmadı.

## Kısaca

- **Yapı:** 14 küçük `kod_*` paketi var. Metin çekirdeği GPUI kullanmıyor. Böylece uygulama, `faustian` CLI ve CI aynı kodu çalıştırıyor. GPUI'ye yalnız `kod_display` ve `kod_editor` dokunuyor.
- **Ajan düzenlemeleri:** Bütün yazarların yaptığı değişiklikler tek bir tamponda tutuluyor. "Geri al", o değişiklikleri gizlemek demek. Bu yüzden bir parçayı (hunk) reddedince yalnızca ajanın yazdığı metin gidiyor. Kullanıcının o parçanın içine yazdıkları kalıyor.
- **İnceleme defteri:** Ajanların değişiklikleri sürümlü bir deftere ekleniyor; eski kayıtlar silinmiyor. Defteri yalnızca hub (`faustiand`) yazıyor. Uygulama çökse ya da kapalı olsa bile inceleme sürüyor.
- **Hız:** 1 GB dosyalar mmap ile değil `pread` ile okunacak. Yazma bütçesi yalnızca 120 Hz ekranda tutuyor. Tuş başına işlemci süresi en fazla 2 ms.
- **Öneri:** S4'e ED-S4-01…14 ile başlansın. M1'in ilk teslimi defter biçimi v1 ve `review.*` Link ops olsun. B4'ün tanımı G0'dan önce düzeltilsin.

## Tur 1'den bu yana ne değişti

| Konu | Eskisi | Yeni karar |
|---|---|---|
| Büyük dosya okuma | mmap | `pread` + paralel tarama. mmap isteğe bağlı kalıyor |
| Ajan değişiklikleri nerede | M2'de saklanacaktı | M1'de defter v1, yalnızca hub yazıyor |
| Tampon geçmişi | Yalnızca canlı kayıt | Defter zinciri yeniden oynatılıyor (replay), ardından diskteki fark ekleniyor |
| Reddetme | "Seçmeli geri al" | Değişiklikleri gizlemek + bağımlılık kuralı + `RejectMode` |
| Yazma bütçesi | p95 ≤ 10 ms | İşlemci ≤ 2 ms, tuşa basılınca hemen çiz, ölçüm 120 Hz'de |
| 50 MB vurgulama | Tam özellik | Önce ekranda görünen kısım ayrıştırılır. Tam ayrıştırma yalnızca 8 MB'a kadar (S4 ölçecek) |
| CLI | Yoktu | `open`, `diff`, `changes` grubu |

## Kurallar

- `kod_display` altındaki paketler `gpui` içe aktarmaz. CI bunu `cargo tree -i gpui` ile denetler. CLI'nin açılış hedefi ≤ 15 ms.
- Bir tamponu yalnızca sahibi olan iş parçacığı değiştirir. Kilit (`Mutex`) yok. Okuyucular anlık görüntü alır, bu da O(1) maliyetli.
- Çekirdekte async yok. Tek istisna `kod_lsp`.
- Lisans: yalnızca izin verilen lisanslar. GPL/AGPL yok. `cargo-deny` ile denetleniyor.

## Ajan düzenleme modeli

**Düzenlemeler nereden gelir:** A) ACP araç çağrısındaki diff (yazar kesin belli), B) `faustian-mcp` ile `editor.apply` (kesin), C) ajanın kabukta yaptığı yazma, izleyici yakalar (büyük olasılıkla o ajan), D) dış araçlar: git, biçimlendirici (yazar bilinmiyor, kaydedilip kendiliğinden kabul edilir), E) `faustian changes record -- <cmd>`.

**Kim neyi yazar:** Defteri yalnızca hub yazar. Açık bir tamponu yalnızca uygulama yazar. CLI defteri okur, dosyaya yalnızca hub'dan kira (lease, 10 s, yenilenebilir) alınca yazar. Hub Node'da kalıyor ve fark hesaplamıyor; farkları Rust hesaplıyor.

**Birleştirme:**
- Diskten bir değişiklik gelirse `apply_at(eski_görüntü, ...)` ile tampona eklenir.
- Kullanıcının kaydetmediği metinle çakışmayan düzenlemeler hemen uygulanır.
- Çakışan düzenlemeler bekletilir ve `Conflicted` durumuna geçer. Çakışma asla sessizce çözülmez.
- Kullanıcının yazması hiç beklemez ve hiç ezilmez. Ajanın yazdığı da kaybolmaz.
- Ajan düzenlemesi tek başına tamponu "kaydedilmemiş" yapmaz.

**Kabul / ret:**
- Kabul metni değiştirmez, yalnızca durumu `Accepted` yapar.
- Ret, ajanın yazdığını gizler ve sildiğini geri getirir.
- Başka bir ajan bu metnin üstüne yazdıysa üç seçenek var: `Refuse` (varsayılan, hiçbir şey değişmez), `Cascade` (ikisi de reddedilir), `KeepLater` (yalnızca görünen kısım reddedilir).
- Ajan B, A'nın metnini değiştirdiyse A `Superseded` olur. B reddedilirse A yeniden `Pending` olur.
- Ajan hâlâ çalışırken ret gelirse ajana kuyruklu bir not gider. Bunu `review.notifyAgentOnReject` ayarı yönetir, varsayılanı açık.

**Yeniden oynatma:** Zincir şöyle ilerler: temel → after₁ → … → afterₙ. Sonra kararlar uygulanır, ardından diskle fark alınır. Uygulama, CLI ve yeniden başlatma aynı yolu kullanır. Dosya başına en fazla 50 halka olur (`review.maxChainPerFile`). 10 bin satırlık dosyada 50 halka 50 ms'nin altında sürmeli. `diff_texts` (`histogram-v1`) her işletim sisteminde aynı sonucu verir, bu yüzden hunk id'leri sabit kalır.

**Zor durumlar (K1–K18), birkaç örnek:**
- K2: Kullanıcı ile ajan aynı satırı değiştirdi. Satır içinde 3 yollu blok çıkar: benimkini tut / ajanınkini al / ikisi.
- K8: Dal değişti. Bekleyen hunk'lar `Stale` olur.
- K11: Uygulama kapalıyken ajan yazdı, sonra biri daha yazdı. `faustian changes reject` hiçbir şey yazmaz ve çakışma koduyla çıkar.
- K12: 8 MB'tan büyük ya da ikili dosyada parça yok. Yalnızca dosyanın tamamı geri alınabilir.
- K13: CRLF→LF dönüşümü tek hunk sayılır.
- K14: Cmd-Z ajanın yaptığını asla geri almaz.

## İnceleme defteri

- Yer: `<data root>/review/<project-key>/`. İçinde `ledger/000001.jsonl` (16 MB'ta yeni dosyaya geçilir), `state.json` (yalnızca önbellek) ve `blobs/` bulunur.
- Kayıt türleri: `cs.open`, `file.observed`, `hunk.decided`, `cs.closed`, `path.moved`, `ask.sent`, `chain.folded`, `stale.marked`. Şema dosyası: `schema/review-ledger.json`.
- **Sürüm:** Okuyucu daha yüksek bir `v` görürse yalnızca okur, yazmaz. CLI 5 koduyla çıkar (`ledger-newer`). Yeni alanlar `v`'yi değiştirmez.
- **Çökmeye dayanıklılık:** Gözlemler 100 ms içinde fsync edilir. Kararlar onaydan önce fsync edilir. Yarım kalan son satır yok sayılır.
- **Tek yazar:** `.lock` dosyası var. CLI deftere hiç eklemez. Hub çalışmıyorsa `faustiand --headless` başlatılır.
- **Sınırlar:** Blob başına en fazla 8 MB (`review.maxBlobBytes`). Karara bağlanmış setler 14 gün tutulur (`review.keepDecidedDays`). Toplam sınır 1 GB (`review.maxBytes`). Bekleyen setler hiçbir zaman kendiliğinden silinmez.
- **Gizlilik:** Klasör izni 0700, dosya izni 0600. Çökme raporuna eklenmez. v2'den içe aktarılacak bir şey yok.
- **Link ops:** Adları `changes.*` oldu (`changes.list`, `changes.get`, `changes.diff`, `changes.watch`, `changes.decide`, `changes.lease` …). Yetkiler: `edit`, `changes`, `changesDecide`. Ajanlar varsayılan olarak yalnızca okuyabilir. `changesDecide` yetkisi her sohbete ayrı ayrı verilebilir.

## Hız bütçeleri

**Yazma (B4):** 60 Hz ekranda p95 ≤ 10 ms'yi hiçbir uygulama tutturamaz; en iyi durumda ≈ 15,8 ms olur. 120 Hz'de tuşa basılınca hemen çizilirse p95 ≈ işlemci süresi + 7,9 ms olur. Bu yüzden işlemci ≤ 2 ms olmalı. B4 üçe bölünüyor:
- B4a: giriş → GPU'ya gönderim ≤ 2 ms (işlemci)
- B4b: 120 Hz'de ekranda görünme ≤ 10 ms
- B4c: 60 Hz'de ≤ bir yenileme + 2 ms (≤ 18,7 ms)

2 ms'nin dağılımı: tuş eşleme 0,10 · tampon 0,10 · sözdizimi 0,05 · inceleme 0,05 · ekran haritası 0,25 · satır düzeni 0,70 · çizim 0,60 · pay 0,15 ms. Yazma hiçbir zaman ayrıştırmayı, LSP'yi, farkı, kaydetmeyi, hub'ı ya da diski beklemez. Ana iş parçacığı 16 ms'den uzun takılırsa test düşer. 100 imleç tek işlem sayılır; bütçesi 2 ms + ek imleç başına 10 µs. Ajan yazması ana iş parçacığında en fazla 1 ms sürer. Yazmadan hunk'ın görünmesine kadar ≤ 100 ms.

**1 GB dosya (B9–B11):** Deneme ölçümleri gürültülüydü (makinenin yük ortalaması ~50'ydi). pread 4 iş parçacığıyla dizini ~0,1–0,4 s'de kuruyor ve bellek +16 MB artıyor. mmap ise RSS'yi +1 GB artırıyor. mmap'in sorunları: Linux PSS bütçesi aşılıyor, dosya kısalınca SIGBUS geliyor, Windows'ta log döndürme bozuluyor. İlk ekran tek bir 64 KB okumayla geliyor. Arama ≤ 2 s. Seyrek dizin 77 KB.

**Boyut kademeleri:**

| Boyut | Mod | Ayrıştırma | LSP | İnceleme |
|---|---|---|---|---|
| ≤ 8 MB | Tam editör | Tam | Var | Var |
| 8–50 MB | Tam editör | Yalnızca ekrandaki kısım | Yok | Var |
| 50 MB – 1 GB | Kısıtlı editör | Kapalı | Yok | Yalnızca kabul |
| > 1 GB / ikili | BigFile görüntüleyici, salt okunur | Kapalı | Yok | Yalnızca kabul |

**Yeni bütçeler (B20–B24, ilk adları B19–B23'tü):** B20 tuşta hunk işi ≤ 0,05 ms · B21 100 bin satırlık dosyada tam fark ≤ 100 ms · B22 500 dosya / 10.000 hunk ile ilk kare ≤ 200 ms, ek bellek ≤ 150 MB · B23 ACP olayından hunk'ın görünmesine ≤ 100 ms · B24 `faustian changes list --json` ≤ 150 ms, `faustian diff --stat` ≤ 300 ms.

**Bellek ve iş parçacıkları:** Tampon başına ayrı iş parçacığı yok. Arka plan havuzu `min(4, cores−1)`. Gramerler ve LSP yalnızca gerektiğinde yüklenir.

## CLI

```
faustian open <path>[:line[:col]] [--diff <base>] [--viewer] [--readonly] [--wait]
faustian diff [<path>...] [--base head|index|<ref>|merge-base:<ref>|chat:<chat>|cs:<id>|call:<id>] [--stat|--patch|--json] [--exit-code]
faustian changes list|show|watch|wait|record|gc ...
faustian changes accept|reject <target> [--chat C] [--path GLOB] [--cascade|--keep-later] [--force] [--dry-run] [--json]
faustian changes ask <hunk> <text> [--verb ask|fix|test|explain] [--wait]
```

- Hedef biçimleri: `01jg7k:2:3` (bir hunk), `01jg7k` (bir set), `src/a.rs:120`, `src/a.rs`, `--chat Recep`.
- En üst düzeyde `accept` / `reject` yok, çünkü v2'deki `faustian reject` izin kartını reddediyor.
- `faustian diff` hub olmadan çalışır. CI, git kancaları ve ajanlar için güvenli.
- Çıkış kodları (11 §4.4): 0 tamam · 3 hub yok · 4 bulunamadı · 5 izin yok · 8 çevrim dışı · 9 pencere yok · 11 çakışma · 124 bekleme süresi doldu ve hâlâ bekleyen hunk var.
- Git ile kullanım: `git config core.editor "faustian open --wait"`.
- CI örneği: `faustian changes wait --until idle --timeout 1800`, sonra `faustian changes list --state pending --json`.
- Başka makine için: `faustian -m studio changes list`.
- CLI hiçbir zaman GPUI penceresi açmaz.

## Görevler

Boylar: S = 1–2 gün, M = 3–4 gün, L = 5 gün. S4 toplamda 14 görev, ~40 gün (~8 kişi-hafta). M1 toplamda 69 görev, ~240 gün (~48 kişi-hafta).

| id | iş | faz |
|---|---|---|
| ED-S4-01 | Çalışma alanı, `gpui_sum_tree`, `cargo-deny` | P0 |
| ED-S4-02 | `kod_rope` ve dönüşümler | P0 |
| ED-S4-03 | Paralel rope kurma, parça boyu ölçümü (100 MB ≤ 1 s, bellek ≤ 1,5×) | P0 |
| ED-S4-04 | Fragment ağacı, `Anchor`, yazarlı işlemler (10.000 anchor ≤ 2 ms) | P0 |
| ED-S4-05 | Seçmeli geri alma, `RejectMode` | P0 |
| ED-S4-06 | `apply_at` ve çakışma tespiti | P0 |
| ED-S4-07 | Çoklu imleç ölçümü (100 imleç ≤ 3 ms) | P0 |
| ED-S4-08 | tree-sitter arka plan ayrıştırma, iptal ≤ 5 ms | P0 |
| ED-S4-09 | Büyük dosya prototipi, 3 işletim sistemi | P0 |
| ED-S4-10 | proptest ve fuzz | P0 |
| ED-S4-11 | Ölçüm takımı | P0 |
| ED-S4-12 | Defter yeniden oynatma prototipi | P0 |
| ED-S4-13 | Yazma gecikmesi sondası (GPUI girişte çizebiliyor mu) | P0 |
| ED-S4-14 | S4 raporu ve karar (sum-tree mi Ropey mi) | P0 |
| ED-M1-01…14 | Rope, tampon, geri alma, kodlama, kaydetme, IME, seçim, çoklu imleç, `MultiBuffer` | P2 |
| ED-M1-15…20 | Dil algılama, sözdizimi, vurgulama, 20 dil | P2 |
| ED-M1-21…23 | Büyük dosya ve boyut kademeleri | P2 |
| ED-M1-24…28 | İzleyici, `DiskSync`, fark, git tabanları | P2 |
| ED-M1-29 | Defter biçimi v1 | P1 |
| ED-M1-30…36 | Blob deposu, atıf, yeniden oynatma, `ReviewStore`, kira, red bildirimi | P2 |
| ED-M1-37…38 | Proje araması ve değiştirme | P2 |
| ED-M1-39 | Link ops ve yetkiler | P1 |
| ED-M1-40…45 | CLI: `diff`, `changes …`, `open`, sözleşme testleri | P2 |
| ED-M1-46…54 | Görüntü haritası, editör görünümü, satır içi inceleme, tümünü incele, yan yana fark, 3 yollu blok, bulucu | P2 |
| ED-M1-55…58 | Bench, komut sayımı, özellik testleri, fuzz | P2 |
| ED-M1-59…69 | LSP: taşıma, `servers.toml`, yaşam döngüsü, tanılar, tamamlama, `faustian check`, 5 gerçek sunucu | P3 |

## Açık sorular (önerilen yanıtla)

1. B4 üçe bölünsün mü (B4a/B4b/B4c)? → **Evet** (plan/12'de kabul edildi).
2. B20–B24 kapı değeri olsun mu? → **B22 ve B23 kapı olsun, diğerleri hedef kalsın.**
3. Ajanlar varsayılan olarak karar veremesin, yetki sohbet başına verilsin mi? → **Evet.**
4. Yazarı bilinmeyen dış değişiklikler ne olsun? → **Kaydedilsin ve kendiliğinden kabul edilsin.** İsteyen ayarla incelemeye açabilir.
5. Çıkış kodları → **Çözüldü:** çakışma = 11, süre doldu = 124.
6. Defter saklama: 14 gün, en fazla 1 GB, bekleyenler hiç silinmesin mi? → **Evet.**
7. Reddedince ajana not gitsin mi? → **Evet, varsayılan açık.** Ayardan kapatılabilir.
8. 8–50 MB dosyalarda yalnızca ekrandaki kısım mı ayrıştırılsın? → **Evet.** Sınırı S4 ölçümü belirler.
9. `changes record` M1'de mi gelsin? → **Evet**, ~4 gün sürer.
